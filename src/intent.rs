//! Compares a contract with what a reader takes a function to do: by its name, and
//! by the examples and promises in its comment. A proof shows that the code meets
//! the contract, and only a person knows what was meant. Where the name says that
//! without doubt, as `max` does, this can tell. `site/intent.js` has the same code.

use std::collections::BTreeSet;

use crate::eval::{Expr, List, Op, Value};
use crate::lexer::{clean_rt, find_word, is_ident_char, FnDecl, LineIndex};
use crate::model::{Finding, Severity};
use crate::passes::{contract, functions_in, public, show, Contract, Function, Type};
use crate::scanner::{push_finding, split_top_level_commas};
use crate::specs::Specs;

/// The endings of a name that only say for which type it is.
const TYPES: [&str; 8] = [
    "_u8", "_u16", "_u32", "_u64", "_u128", "_usize", "_nat", "_bytes",
];

fn list(items: &[u128]) -> Option<Value> {
    List::new(items).map(Value::List)
}

/// What a function of this name gives back for these inputs. `None` if the name
/// doesn't settle it.
fn meant(name: &str, inputs: &[Value]) -> Option<Value> {
    use Value::{Bool, List as Items, Nothing, Num, SomeNum};
    let name = TYPES
        .iter()
        .find_map(|t| name.strip_suffix(t))
        .unwrap_or(name);
    let held = |n: Option<u128>| n.map_or(Nothing, SomeNum);
    Some(match (name, inputs) {
        ("max" | "larger", [Num(a), Num(b)]) => Num(*a.max(b)),
        ("min" | "smaller", [Num(a), Num(b)]) => Num(*a.min(b)),
        ("max3", [Num(a), Num(b), Num(c)]) => Num(*a.max(b).max(c)),
        ("min3", [Num(a), Num(b), Num(c)]) => Num(*a.min(b).min(c)),
        ("abs_diff", [Num(a), Num(b)]) => Num(a.abs_diff(*b)),
        ("add", [Num(a), Num(b)]) => Num(a.checked_add(*b)?),
        ("mul" | "multiply", [Num(a), Num(b)]) => Num(a.checked_mul(*b)?),
        ("double", [Num(a)]) => Num(a.checked_mul(2)?),
        ("square", [Num(a)]) => Num(a.checked_mul(*a)?),
        ("gcd", [Num(a), Num(b)]) => {
            let (mut a, mut b) = (*a, *b);
            while b != 0 {
                (a, b) = (b, a % b);
            }
            Num(a)
        }
        ("clamp", [Num(x), Num(low), Num(high)]) if low <= high => Num(*x.max(low).min(high)),
        ("is_even", [Num(a)]) => Bool(a % 2 == 0),
        ("is_odd", [Num(a)]) => Bool(a % 2 == 1),
        ("is_zero", [Num(a)]) => Bool(*a == 0),
        ("xor", [Bool(a), Bool(b)]) => Bool(a != b),
        (_, [Items(xs), rest @ ..]) => {
            let xs = xs.items();
            match (name, rest) {
                (
                    "sort" | "sorted" | "insertion_sort" | "merge_sort" | "quick_sort"
                    | "quicksort" | "bubble_sort" | "selection_sort",
                    [],
                ) => {
                    let mut out = xs;
                    out.sort_unstable();
                    list(&out)?
                }
                ("reverse" | "reversed", []) => {
                    let out: Vec<u128> = xs.into_iter().rev().collect();
                    list(&out)?
                }
                ("sum", []) => Num(xs.iter().sum()),
                ("len" | "length", []) => Num(xs.len() as u128),
                ("is_empty", []) => Bool(xs.is_empty()),
                ("is_sorted", []) => Bool(xs.windows(2).all(|w| w[0] <= w[1])),
                ("contains", [Num(x)]) => Bool(xs.contains(x)),
                ("first" | "head", []) => held(xs.first().copied()),
                ("last", []) => held(xs.last().copied()),
                ("max" | "maximum" | "largest", []) => held(xs.iter().max().copied()),
                ("min" | "minimum" | "smallest", []) => held(xs.iter().min().copied()),
                _ => return None,
            }
        }
        _ => return None,
    })
}

/// Whether a value has this type. An `Option` can hold less than the name's answer.
fn fits(value: Value, ty: Type) -> bool {
    match (value, ty) {
        (Value::Bool(_), Type::Bool) | (Value::List(_), Type::List(_)) => true,
        (Value::Num(n), Type::Unsigned(most)) => n <= most,
        (Value::Num(n), Type::Size) => n <= ty.most_tried(),
        (Value::Nothing, _) => ty.inner().is_some(),
        (Value::SomeNum(n), Type::MaybeUnsigned(most)) => n <= most,
        (Value::SomeNum(n), Type::MaybeSize) => n <= ty.most_tried(),
        (Value::SomeBool(_), Type::MaybeBool) => true,
        _ => false,
    }
}

/// Where a contract parts from its function's name.
fn against_name(contract: &Contract) -> Option<String> {
    let constants = contract.constants();
    let mut loose = None;
    // Arithmetic is often modulo something, which a large input shows.
    let mut is_arithmetic = false;
    for input in contract.inputs(&constants) {
        let Some(right) = meant(&contract.name, &input).filter(|v| fits(*v, contract.result))
        else {
            continue;
        };
        let call = contract.call(&input);
        let allowed = contract.allows(&input, right);
        match allowed {
            Some(false) if is_arithmetic => return loose,
            Some(false) => {
                return Some(format!("By its name, `{call}` is {}, and this contract refuses that answer. The name or the contract is wrong.", show(right)));
            }
            Some(true) if loose.is_none() => {
                let other = contract
                    .results(&input, &constants)
                    .into_iter()
                    .find(|r| *r != right && contract.allows(&input, *r) == Some(true));
                loose = other.map(|r| {
                    format!("By its name, `{call}` is {}, and this contract also lets it return {}. Code that is wrong can have this proof.", show(right), show(r))
                });
            }
            _ => {}
        }
        is_arithmetic |= allowed == Some(true)
            && ["add", "mul", "double", "square", "sum"]
                .iter()
                .any(|n| contract.name.starts_with(n));
    }
    loose
}

/// A value as a comment writes it.
fn read_value(text: &str) -> Option<Value> {
    let text = text.trim();
    let text = text.strip_prefix('&').unwrap_or(text);
    let text = text.strip_prefix("vec!").unwrap_or(text);
    match text {
        "true" => return Some(Value::Bool(true)),
        "false" => return Some(Value::Bool(false)),
        "None" => return Some(Value::Nothing),
        _ => {}
    }
    if let Some(inner) = text.strip_prefix("Some(").and_then(|t| t.strip_suffix(')')) {
        return match read_value(inner)? {
            Value::Num(n) => Some(Value::SomeNum(n)),
            Value::Bool(b) => Some(Value::SomeBool(b)),
            _ => None,
        };
    }
    if let Some(inner) = text.strip_prefix('[').and_then(|t| t.strip_suffix(']')) {
        let mut items = Vec::new();
        for item in inner.split(',').filter(|i| !i.trim().is_empty()) {
            let Value::Num(n) = read_value(item)? else {
                return None;
            };
            items.push(n);
        }
        return list(&items);
    }
    let digits: String = text.chars().filter(|c| *c != '_').collect();
    let digits = ["u8", "u16", "u32", "u64", "u128", "usize"]
        .iter()
        .find_map(|t| digits.strip_suffix(t))
        .unwrap_or(&digits);
    let is_number = !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit());
    (is_number && digits.len() < 30)
        .then(|| digits.parse().ok().map(Value::Num))
        .flatten()
}

/// The end of the value that `text` starts with.
fn value_end(text: &str) -> usize {
    let mut depth = 0i32;
    for (at, c) in text.char_indices() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' if depth == 0 => return at,
            ')' | ']' => depth -= 1,
            _ if depth > 0 || is_ident_char(c) || "&!".contains(c) => {}
            _ => return at,
        }
    }
    text.len()
}

/// The calls of a function that its comment gives an answer for, such as
/// `max(1, 2) == 2`, as (what it says, the inputs, the answer).
fn examples(name: &str, doc: &str) -> Vec<(String, Vec<Value>, Value)> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(at) = doc[from..].find(name) {
        let start = from + at;
        from = start + name.len();
        let is_whole = !doc[..start].ends_with(|c: char| is_ident_char(c) || c == '.');
        let Some(rest) = doc[from..].strip_prefix('(').filter(|_| is_whole) else {
            continue;
        };
        let mut depth = 1i32;
        let close = rest.char_indices().find(|(_, c)| {
            depth += i32::from(matches!(c, '(' | '[')) - i32::from(matches!(c, ')' | ']'));
            depth == 0
        });
        if let Some((close, _)) = close {
            out.extend(read_example(name, &rest[..close], &rest[close + 1..]));
        }
    }
    out
}

fn read_example(name: &str, args: &str, after: &str) -> Option<(String, Vec<Value>, Value)> {
    let after = after.trim_start_matches(['`', ' ']);
    let is = [
        "==", "=>", "->", "→", "≡", "=", ",", "returns ", "gives ", "is ",
    ]
    .iter()
    .find_map(|sign| after.strip_prefix(sign))?
    .trim_start_matches(['`', ' ']);
    let answer = &is[..value_end(is)];
    // `1.5`, `2 * n` and `3 or 4` say something else.
    let next = is[answer.len()..].trim_start_matches(['`', ')']);
    let ends = next.trim_start();
    let is_all = ends.is_empty()
        || next[..next.len() - ends.len()].contains('\n')
        || ends.starts_with([';', ','])
        || ends.starts_with('.') && !ends[1..].starts_with(|c: char| c.is_ascii_digit())
        || ends.starts_with("and ")
        || ends.starts_with("//");
    if !is_all {
        return None;
    }
    let inputs: Vec<Value> = split_top_level_commas(args)
        .into_iter()
        .filter(|a| !a.trim().is_empty())
        .map(read_value)
        .collect::<Option<_>>()?;
    let said: Vec<String> = inputs.iter().map(|v| show(*v)).collect();
    let call = format!("{name}({})", said.join(", "));
    Some((call, inputs, read_value(answer)?))
}

/// Whether each value has the type of its parameter.
fn are_inputs(contract: &Contract, inputs: &[Value]) -> bool {
    inputs.len() == contract.params.len()
        && inputs
            .iter()
            .zip(&contract.params)
            .all(|(v, (_, ty))| fits(*v, *ty))
}

/// An example in the comment that the contract refuses.
fn against_example(contract: &Contract, doc: &str) -> Option<String> {
    for (call, inputs, answer) in examples(&contract.name, doc) {
        if !are_inputs(contract, &inputs) || !fits(answer, contract.result) {
            continue;
        }
        if !contract.accepts(&inputs) {
            continue;
        }
        if contract.allows(&inputs, answer) == Some(false) {
            return Some(format!("The comment says that `{call}` is {}, and this contract refuses that answer. One of the two is wrong.", show(answer)));
        }
    }
    None
}

/// A promise of the comment that no clause makes.
fn against_promise(decl: &FnDecl, doc: &str, is_total: bool) -> Option<String> {
    const NEVER: [&str; 6] = [
        "never panics",
        "cannot panic",
        "can't panic",
        "can not panic",
        "does not panic",
        "doesn't panic",
    ];
    let doc = doc.to_lowercase();
    let says = NEVER.iter().find(|w| {
        doc.find(**w).is_some_and(|at| {
            // "never panics if n is small" is another promise.
            let rest = doc[at + w.len()..].trim_start_matches([' ', '\n']);
            ![
                "if", "when", "unless", "as long", "on ", "for ", "because", "with",
            ]
            .iter()
            .any(|c| rest.starts_with(c))
        })
    })?;
    let is_kept = is_total
        || decl.prefix.contains("never_panics")
        || decl.has("panics_only_if")
        || decl.has("total_if")
        || decl.clauses.is_empty();
    (!is_kept).then(|| format!("The comment says \"{says}\", and nothing in this contract does: it has no `#[total]`, `#[never_panics]` or `panics_only_if`."))
}

/// Words for a definition that says a list is in order, and for one that says it
/// has the items that it had.
const ORDER: [&str; 4] = ["sorted", "ordered", "ascending", "nondecreasing"];

/// A sort that promises order and not that each item is still there, when the
/// clauses can't be worked out.
fn against_sort(decl: &FnDecl) -> Option<String> {
    let name = decl.name.as_str();
    let is_sort =
        name == "sort" || name == "sorted" || name.ends_with("_sort") || name.starts_with("sort_");
    // `sorted(..) -> bool` asks whether it is.
    if !is_sort
        || decl.return_type.as_deref() == Some("bool")
        || decl.clauses.iter().any(|c| c.keyword == "spec")
    {
        return None;
    }
    let text: String = decl
        .clauses
        .iter()
        .filter(|c| c.keyword == "ensures")
        .map(|c| c.body.to_lowercase() + " ")
        .collect();
    // Any other word may be the one that says it.
    let known = |word: &str| {
        ORDER.iter().any(|o| word.contains(o))
            || [
                "result", "specs", "now", "new", "old", "self", "length", "len", "path", "list",
                "vec", "items", "views",
            ]
            .contains(&word)
            || find_word(&decl.params.to_lowercase(), word).is_some()
            || word.bytes().all(|b| b.is_ascii_digit())
    };
    let words = || text.split(|c| !is_ident_char(c)).filter(|w| !w.is_empty());
    let says_order = words().any(|w| ORDER.iter().any(|o| w.contains(o)));
    (says_order && words().all(known)).then(|| format!("`{name}` promises that its answer is in order, and not that it has the items that it was given. Zeros are in order too."))
}

/// Whether a claim has only comparisons, sums and logic, so that it changes only at
/// or beside a number that it names or that a caller gives.
fn is_simple(e: &Expr) -> bool {
    match e {
        Expr::Is(_) | Expr::Name(_) => true,
        Expr::Call(name, args) => ["min", "max"].contains(name) && args.iter().all(is_simple),
        Expr::Bin(op, a, b) => {
            matches!(
                op,
                Op::Le | Op::Lt | Op::Same | Op::Differs | Op::And | Op::Or | Op::To | Op::Add
            ) && is_simple(a)
                && is_simple(b)
        }
        _ => false,
    }
}

/// The most work for one contract, going by the size of its claims.
const MOST_WORK: usize = 100_000_000;

/// The most inputs to try here for one contract.
const MOST: usize = 70_000;

/// Inputs that settle what these claims say: each one of a small type, or for simple
/// claims, those around each number that they name. The second is whether it is all.
fn settling(contract: &Contract, claims: &[Expr], most: usize) -> Option<(Vec<Vec<Value>>, bool)> {
    let is_small = |t: &Type| matches!(t, Type::Bool | Type::Unsigned(255));
    let of = |all: &mut dyn Iterator<Item = u128>| all.map(Value::Num).collect::<Vec<_>>();
    let every: Vec<Vec<Value>> = contract
        .params
        .iter()
        .filter(|(_, t)| is_small(t))
        .map(|(_, t)| match t {
            Type::Bool => vec![Value::Bool(false), Value::Bool(true)],
            _ => of(&mut (0..=255)),
        })
        .collect();
    let count = |lists: &[Vec<Value>]| lists.iter().fold(1usize, |n, l| n.saturating_mul(l.len()));
    let is_all = every.len() == contract.params.len() && count(&every) <= most;
    let lists = if is_all {
        every
    } else {
        if !contract.params.iter().all(|(_, t)| t.is_plain()) || !claims.iter().all(is_simple) {
            return None;
        }
        let mut near: BTreeSet<u128> = (0..=4).collect();
        near.extend(contract.constants());
        contract
            .params
            .iter()
            .map(|(_, t)| match t {
                Type::Bool => vec![Value::Bool(false), Value::Bool(true)],
                _ => {
                    let top = t.most_tried();
                    let own: BTreeSet<u128> = near
                        .iter()
                        .copied()
                        .chain([top - 1, top])
                        .filter(|n| *n <= top)
                        .collect();
                    of(&mut own.into_iter())
                }
            })
            .collect()
    };
    if count(&lists) > most {
        return None;
    }
    let mut all: Vec<Vec<Value>> = vec![Vec::new()];
    for list in &lists {
        all = all
            .iter()
            .flat_map(|head| {
                list.iter().map(move |v| {
                    let mut row = head.clone();
                    row.push(*v);
                    row
                })
            })
            .collect();
    }
    Some((all, is_all))
}

/// Why no caller can meet what a contract asks for, if so.
fn unmeetable(contract: &Contract) -> Option<&'static str> {
    if contract.requires.is_empty() || !contract.inputs(&contract.constants()).is_empty() {
        return None;
    }
    let (all, is_all) = settling(contract, &contract.requires, MOST)?;
    // A claim about many numbers takes seconds for each input of two bytes.
    let size: usize = contract.requires.iter().map(Expr::size).sum();
    if all.len().saturating_mul(size) > MOST_WORK / 10 {
        return None;
    }
    if all.iter().any(|row| contract.accepts(row)) {
        return None;
    }
    Some(if is_all {
        "No argument meets every `requires` of"
    } else {
        "No value that we tried meets every `requires` of"
    })
}

/// An example of two answers, if a contract lets every answer through.
fn empties(contract: &Contract) -> Option<String> {
    let result = contract.result.inner().unwrap_or(contract.result);
    let is_settled = result.is_plain() && contract.ensures.iter().all(is_simple);
    // Any other claim is looked at for each input and each answer, if those are few.
    let is_small = matches!(result, Type::Bool | Type::Unsigned(255));
    if !is_settled && !(is_small && contract.params.len() == 1) {
        return None;
    }
    let claims: Vec<Expr> = contract
        .requires
        .iter()
        .chain(&contract.ensures)
        .cloned()
        .collect();
    let (inputs, is_all) = settling(contract, &claims, 2_000)?;
    if !is_settled && !is_all {
        return None;
    }
    // A claim about many numbers takes too long for that.
    let size: usize = contract.ensures.iter().map(Expr::size).sum();
    if !is_settled && inputs.len().saturating_mul(256).saturating_mul(size) > MOST_WORK {
        return None;
    }
    let constants = contract.constants();
    let mut shown = None;
    for input in inputs.iter().filter(|i| contract.accepts(i)) {
        let tried = contract.results(input, &constants);
        if !tried
            .iter()
            .all(|r| contract.allows(input, *r) == Some(true))
        {
            return None;
        }
        if shown.is_none() && tried.len() > 1 {
            shown = Some(format!(
                "This contract lets every answer through that we tried. `{}` may return {} or {}.",
                contract.call(input),
                show(tried[0]),
                show(tried[tried.len() - 1])
            ));
        }
    }
    shown
}

/// `ensures { (n : ℕ) × P }` says only that some number meets `P`. An example, if one
/// does for each input and each answer, as in `(n : ℕ) × result ≤ n`.
fn empty_for_some(decl: &FnDecl, line: usize, specs: &Specs) -> Option<String> {
    let mut opened = decl.clone();
    let mut ensures = opened.clauses.iter_mut().filter(|c| c.keyword == "ensures");
    let clause = ensures.next().filter(|c| !c.io)?;
    if ensures.next().is_some() {
        return None;
    }
    let (name, rest) = clause.body.trim().strip_prefix('(')?.split_once(':')?;
    let rest = rest.trim_start().strip_prefix('ℕ')?.trim_start();
    let rest = rest.strip_prefix(')')?.trim_start().strip_prefix('×')?;
    let name = name.trim().to_string();
    clause.body = rest.to_string();
    let params = opened.params.trim().trim_end_matches(',').to_string();
    opened.params = if params.is_empty() {
        format!("{name}: u64")
    } else {
        format!("{params}, {name}: u64")
    };
    let contract = contract(&opened, line, specs)
        .filter(|c| c.requires.is_empty() && c.ensures.iter().all(is_simple))?;
    let constants = contract.constants();
    let mut shown = None;
    for input in contract.inputs(&constants) {
        let mut given = input.clone();
        given.pop();
        let tried = contract.results(&input, &constants);
        for result in &tried {
            let mut near: Vec<u128> = (0..=3).collect();
            for value in given.iter().chain([result]) {
                if let Value::Num(n) = value {
                    near.extend([n.saturating_sub(1), *n, n.saturating_add(1)]);
                }
            }
            let is_met = near.iter().any(|n| {
                let mut row = given.clone();
                row.push(Value::Num(*n));
                contract.allows(&row, *result) == Some(true)
            });
            if !is_met {
                return None;
            }
        }
        if shown.is_none() && tried.len() > 1 {
            let args: Vec<String> = given.iter().map(|v| show(*v)).collect();
            shown = Some(format!(
                "This contract only asks that some `{name}` exists, and one does for every answer that we tried. `{}({})` may return {} or {}.",
                decl.name,
                args.join(", "),
                show(tried[0]),
                show(tried[tried.len() - 1])
            ));
        }
    }
    shown
}

/// The rules that say of a contract that it is empty, or can't be met.
const SAID: [&str; 6] = ["RG001", "RG002", "RG014", "RG016", "RG020", "RG021"];

/// The comment above a function, as one text with its lines.
fn doc_of(lines: &[&str], line: usize) -> String {
    let mut out: Vec<&str> = Vec::new();
    for text in lines[..line.saturating_sub(1).min(lines.len())]
        .iter()
        .rev()
    {
        let text = text.trim();
        if let Some(doc) = text.strip_prefix("///") {
            out.push(doc.trim());
        } else if !(text.starts_with("#[") || text.starts_with("//") && !out.is_empty()) {
            break;
        }
    }
    out.reverse();
    out.join("\n")
}

/// How many contracts there are, and how many of them this can work out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Decided {
    pub of: usize,
    pub known: usize,
}

/// What a file's public contracts say against their names and comments.
pub fn check(
    file: &str,
    raw: &str,
    specs: &Specs,
    never_panics: bool,
    findings: &mut Vec<Finding>,
) -> Decided {
    let lines: Vec<&str> = raw.lines().collect();
    let code = crate::macros::text(raw);
    let clean: Vec<char> = clean_rt(&code).chars().collect();
    let places = LineIndex::new(&clean);
    let mut decided = Decided::default();
    for Function {
        decl,
        line,
        contract: known,
        pinned,
        outs,
        changed,
    } in public(functions_in(&code, specs))
    {
        if !decl.has("ensures") && !decl.has("spec") {
            continue;
        }
        decided.of += 1;
        decided.known += usize::from(match &outs {
            Some(outs) => {
                changed.is_some()
                    || crate::changed::pinned(&decl, outs).is_some()
                    || !crate::changed::open(&decl, outs).is_empty()
            }
            None => known.is_some() || pinned.is_some(),
        });
        let doc = doc_of(&lines, line);
        let snippet = lines.get(line - 1).copied().unwrap_or_default();
        let read = known.as_ref();
        let last = decl
            .clauses
            .iter()
            .map(|c| places.locate(c.offset).0)
            .fold(line, usize::max);
        let is_said = findings
            .iter()
            .any(|f| SAID.contains(&f.rule_id) && (line..=last).contains(&f.line));
        if let Some(why) = empty_for_some(&decl, line, specs).filter(|_| read.is_none() && !is_said)
        {
            push_finding(findings, "RG001", file, line, 1, snippet, why);
            continue;
        }
        if let Some(c) = read.filter(|_| !is_said) {
            if let Some(why) = unmeetable(c) {
                let message = format!(
                    "{why} `{}`, so nothing can call it, and its proof says nothing.",
                    decl.name
                );
                push_finding(findings, "RG002", file, line, 1, snippet, message);
                continue;
            }
            if let Some(why) = empties(c) {
                push_finding(findings, "RG001", file, line, 1, snippet, why);
                continue;
            }
        }
        let strong = read
            .and_then(against_name)
            .or_else(|| read.and_then(|c| against_example(c, &doc)))
            .or_else(|| {
                if read.is_none() {
                    against_sort(&decl)
                } else {
                    None
                }
            });
        if let Some(message) = strong {
            push_finding(findings, "RG055", file, line, 1, snippet, message);
        } else if let Some(message) = against_promise(&decl, &doc, never_panics || decl.is_total) {
            push_finding(findings, "RG055", file, line, 1, snippet, message);
            if let Some(last) = findings.last_mut() {
                last.severity = Severity::Low;
            }
        } else if let Some(answer) = crate::always::answer(&decl).filter(|_| !is_said) {
            let message = format!(
                "Function `{}` can always answer {}`{answer}`, whatever it is given, and meet this contract.",
                decl.name,
                if answer == "Err" { "with an " } else { "" }
            );
            push_finding(findings, "RG057", file, line, 1, snippet, message);
        }
    }
    decided
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(code: &str) -> Vec<String> {
        let mut out = Vec::new();
        check("a.rt", code, &Specs::default(), false, &mut out);
        out.into_iter()
            .map(|f| format!("{} {}", f.line, f.message))
            .collect()
    }

    fn says(code: &str, part: &str) {
        let found = of(code);
        assert!(
            found.len() == 1 && found[0].contains(part),
            "{code}\n{found:?}"
        );
    }

    #[test]
    fn compares_a_contract_with_the_name() {
        says(
            "pub fn max(a: u64, b: u64) -> u64 ensures { (result ≥ a) × (result ≥ b) } { a }",
            "`max(1, 2)` is 2, and this contract also lets it return 3",
        );
        says(
            "pub fn is_even(n: u64) -> bool ensures { result ≡ true } { true }",
            "`is_even(1)` is false, and this contract refuses",
        );
        says(
            "pub fn min_u8(a: u8, b: u8) -> u8 ensures { result ≡ max a b } { a }",
            "`min_u8(1, 2)` is 1, and this contract refuses",
        );
        says(
            "pub fn sort(xs: Vec<u64>) -> Vec<u64> ensures { specs.Sorted result } { xs }",
            "Zeros are in order too",
        );
        for fine in [
            "pub fn max(a: u64, b: u64) -> u64 ensures { result ≡ max a b } { a }",
            "pub fn maxes(a: u64, b: u64) -> u64 ensures { result ≥ a } { a }",
            "pub fn sort(xs: Vec<u64>) -> Vec<u64> ensures { specs.Sorted result × specs.Perm xs result } { xs }",
            "pub fn sort(xs: Vec<u64>) -> Vec<u64> ensures { specs.IsSortOf xs result } { xs }",
            "fn is_odd(n: u64) -> bool ensures { result ≡ true } { true }",
        ] {
            assert!(of(fine).is_empty(), "{fine} {:?}", of(fine));
        }
    }

    #[test]
    fn compares_a_contract_with_its_comment() {
        let with = |doc: &str| {
            format!("{doc}\npub fn next(n: u8) -> u8 requires {{ n < 9 }} ensures {{ result ≡ n + 1 }} {{ n + 1 }}")
        };
        for bad in [
            "/// `next(3) == 3`",
            "/// So next(3) is 3.",
            "/// assert_eq!(next(3), 3);",
            "/// Adds one:\n/// `next(3)` returns `3`, always.",
            "/// next(3) -> 3 // same",
        ] {
            says(&with(bad), "comment says that `next(3)` is 3");
        }
        for fine in [
            "/// `next(3) == 4`",
            "/// `next(3) == 3.5`",
            "/// `next(3) == 3 + 1`",
            "/// `next(3)` is 3 or 4",
            "/// `next(9) == 1`",
            "/// `my_next(3) == 3`",
            "/// `next(n) == 3`",
            "/// next(3) == 3\n\n",
        ] {
            assert!(of(&with(fine)).is_empty(), "{fine} {:?}", of(&with(fine)));
        }
        says(&with("/// Never panics."), "says \"never panics\"");
        assert!(of(&with("/// Never panics if n is small.")).is_empty());
        assert!(of(&with("/// Never panics.\n#[total]")).is_empty());
    }
}
