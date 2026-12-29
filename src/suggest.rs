//! `rattle-guard suggest`: a contract that says all of what a function returns,
//! where the one it has leaves several answers. It comes from the body if that
//! is one plain expression, or else from the contract and from examples. Each is
//! tried on the same inputs as `passes`. `site/suggest.js` has the same code.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::io;
use std::path::Path;

use crate::always;
use crate::eval::{eval, parse, show, Expr, Op, Value};
use crate::lexer::{clean_rt, find_clauses, is_ident_char, parse_fns, FnDecl, LineIndex};
use crate::model::Finding;
use crate::output::json::escape_json;
use crate::output::text::visible;
use crate::passes::{self, judge, parameters, specs_of, Contract, Type, Verdict};
use crate::says::tidy;
use crate::scanner::split_top_level_commas;
use crate::scanner::{in_parallel, wrong_constructor, ScanOptions};
use crate::specs::Specs;

/// The longest body to read, in characters, and how deep it can nest.
const MAX_BODY: usize = 2_000;
const MAX_DEPTH: usize = 40;
/// The largest value to keep while reading a body, in operations and names.
const MAX_SIZE: usize = 300;

/// The tokens of a function's body, or `None` if one isn't understood here.
fn tokens(body: &[char]) -> Option<Vec<String>> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < body.len() {
        let c = body[i];
        if c.is_whitespace() {
            i += 1;
        } else if is_ident_char(c) {
            let len = body[i..].iter().take_while(|c| is_ident_char(**c)).count();
            out.push(body[i..i + len].iter().collect());
            i += len;
        } else {
            let two: String = body[i..].iter().take(2).collect();
            let known = ["<=", ">=", "==", "!=", "&&", "||"];
            if known.contains(&two.as_str()) {
                out.push(two);
                i += 2;
            } else if ["<<", ">>", "->", "=>", "::", ".."].contains(&two.as_str())
                || !"(){}+-*/%<>=!&|^.,;".contains(c)
                || body.get(i + 1) == Some(&'=')
            {
                return None;
            } else {
                out.push(c.to_string());
                i += 1;
            }
        }
    }
    Some(out)
}

/// Reads a body such as `if x < y { y } else { x }` as the value it returns, in
/// AnTT's terms. Where the code would panic, no answer has to fit.
struct Body<'a> {
    tokens: Vec<String>,
    at: usize,
    depth: usize,
    /// What each name stands for: a parameter, or the value of a `let`.
    names: BTreeMap<String, Expr>,
    /// The largest number of the one type that the function works in.
    most: Option<u128>,
    params: &'a [(String, Type)],
}

fn call(name: &'static str, args: Vec<Expr>) -> Expr {
    Expr::Call(name, args)
}

fn bin(op: Op, a: Expr, b: Expr) -> Expr {
    Expr::Bin(op, Box::new(a), Box::new(b))
}

impl Body<'_> {
    fn peek(&self) -> &str {
        self.tokens.get(self.at).map_or("", String::as_str)
    }

    fn eat(&mut self, token: &str) -> bool {
        let is_it = self.peek() == token;
        self.at += usize::from(is_it);
        is_it
    }

    /// `{ let a = ..; b }`, after its first brace.
    fn block(&mut self) -> Option<Expr> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return None;
        }
        let outer = self.names.clone();
        while self.eat("let") {
            let name = self.peek().to_string();
            self.at += 1;
            if !name.starts_with(|c: char| c.is_ascii_lowercase()) || !self.eat("=") {
                return None;
            }
            let value = self.expression()?;
            if !self.eat(";") {
                return None;
            }
            // Each use copies it, so a chain of these could grow without end.
            if value.size() > MAX_SIZE {
                return None;
            }
            self.names.insert(name, value);
        }
        let returns = self.eat("return");
        let value = self.expression()?;
        if returns {
            self.eat(";");
        }
        self.names = outer;
        self.depth -= 1;
        self.eat("}").then_some(value)
    }

    fn expression(&mut self) -> Option<Expr> {
        if self.peek() != "if" {
            return self.binary(0);
        }
        self.at += 1;
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return None;
        }
        let asks = self.binary(0)?;
        if !self.eat("{") {
            return None;
        }
        let yes = self.block()?;
        if !self.eat("else") {
            return None;
        }
        let no = if self.peek() == "if" {
            self.expression()?
        } else if self.eat("{") {
            self.block()?
        } else {
            return None;
        };
        self.depth -= 1;
        Some(call("cond", vec![asks, yes, no]))
    }

    /// Rust's levels, from `||` at 0 to `*` at 7.
    fn binary(&mut self, least: u8) -> Option<Expr> {
        let mut left = self.unary()?;
        loop {
            let op = self.peek().to_string();
            let level = match op.as_str() {
                "||" => 0,
                "&&" => 1,
                "==" | "!=" | "<" | ">" | "<=" | ">=" => 2,
                "|" => 3,
                "^" => 4,
                "&" => 5,
                "+" | "-" => 6,
                "*" | "/" | "%" => 7,
                _ => return Some(left),
            };
            if level < least {
                return Some(left);
            }
            self.at += 1;
            let right = self.binary(level + 1)?;
            left = match op.as_str() {
                "||" => bin(Op::BoolOr, left, right),
                "&&" => bin(Op::BoolAnd, left, right),
                "==" => call("eqb", vec![left, right]),
                "!=" => call("not", vec![call("eqb", vec![left, right])]),
                "<" => call("ltb", vec![left, right]),
                ">" => call("ltb", vec![right, left]),
                "<=" => call("leb", vec![left, right]),
                ">=" => call("leb", vec![right, left]),
                "|" => call("bit_or", vec![left, right]),
                "^" => call("bit_xor", vec![left, right]),
                "&" => call("bit_and", vec![left, right]),
                "+" => bin(Op::Add, left, right),
                "-" => bin(Op::Sub, left, right),
                "*" => bin(Op::Mul, left, right),
                "/" => bin(Op::Div, left, right),
                _ => bin(Op::Rem, left, right),
            };
            // `a < b < c` isn't Rust.
            if level == 2 && matches!(self.peek(), "==" | "!=" | "<" | ">" | "<=" | ">=") {
                return None;
            }
        }
    }

    fn unary(&mut self) -> Option<Expr> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return None;
        }
        let value = if self.eat("!") {
            call("not", vec![self.unary()?])
        } else {
            let mut value = self.primary()?;
            while self.eat(".") {
                let name = self.peek().to_string();
                self.at += 1;
                if !self.eat("(") {
                    return None;
                }
                let other = self.expression()?;
                if !self.eat(")") {
                    return None;
                }
                value = match name.as_str() {
                    "min" => call("min", vec![value, other]),
                    "max" => call("max", vec![value, other]),
                    "saturating_sub" => bin(Op::Sub, value, other),
                    "saturating_add" => {
                        let most = Expr::Is(Value::Num(self.most?));
                        call("min", vec![bin(Op::Add, value, other), most])
                    }
                    "abs_diff" => call(
                        "cond",
                        vec![
                            call("ltb", vec![value.clone(), other.clone()]),
                            bin(Op::Sub, other.clone(), value.clone()),
                            bin(Op::Sub, value, other),
                        ],
                    ),
                    _ => return None,
                };
                if value.size() > MAX_SIZE {
                    return None;
                }
            }
            value
        };
        self.depth -= 1;
        Some(value)
    }

    fn primary(&mut self) -> Option<Expr> {
        let word = self.peek().to_string();
        self.at += 1;
        match word.as_str() {
            "(" => {
                let value = self.expression()?;
                self.eat(")").then_some(value)
            }
            "true" | "false" => Some(Expr::Is(Value::Bool(word == "true"))),
            _ if word.starts_with(|c: char| c.is_ascii_digit()) => {
                let digits = word.replace('_', "");
                let types = ["usize", "u128", "u64", "u32", "u16", "u8"];
                let digits = types.iter().find_map(|t| digits.strip_suffix(t));
                let digits = digits.map_or(word.replace('_', ""), str::to_string);
                let is_plain = digits.bytes().all(|b| b.is_ascii_digit());
                let value = digits.parse().ok().filter(|_| is_plain)?;
                Some(Expr::Is(Value::Num(value)))
            }
            _ => match self.names.get(&word) {
                Some(value) => Some(value.clone()),
                None => {
                    let is_param = self.params.iter().any(|(name, _)| *name == word);
                    is_param.then_some(Expr::Name(word))
                }
            },
        }
    }
}

/// What a function's body returns, if the body is one plain expression.
pub fn returned(
    chars: &[char],
    decl: &FnDecl,
    params: &[(String, Type)],
    ty: Type,
) -> Option<Expr> {
    if chars.get(decl.header_end) != Some(&'{') {
        return None;
    }
    let start = decl.header_end + 1;
    let mut depth = 1;
    let len = chars[start..].iter().take(MAX_BODY).position(|c| {
        depth += match c {
            '{' => 1,
            '}' => -1,
            _ => 0,
        };
        depth == 0
    })?;
    // With one type of number, a method's limit is that type's.
    let numbers: Vec<Type> = params
        .iter()
        .map(|(_, t)| *t)
        .chain([ty])
        .filter(|t| *t != Type::Bool)
        .collect();
    let is_one = numbers.windows(2).all(|w| w[0] == w[1]);
    let mut body = Body {
        tokens: tokens(&chars[start..=start + len])?,
        at: 0,
        depth: 0,
        names: BTreeMap::new(),
        most: numbers.first().and_then(|t| t.most()).filter(|_| is_one),
        params,
    };
    let value = body.block()?;
    (body.at == body.tokens.len() && value.size() <= 60).then(|| tidy(value))
}

/// An example that the user gave, as `larger(1, 2) = 2`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Example {
    name: String,
    inputs: Vec<Value>,
    result: Value,
}

impl Example {
    pub fn read(text: &str) -> Option<Example> {
        let value = |t: &str| match parse(t.trim())? {
            Expr::Is(v @ (Value::Num(_) | Value::Bool(_))) => Some(v),
            _ => None,
        };
        let (call, result) = text.split_once('=')?;
        let (name, inputs) = call.trim().strip_suffix(')')?.split_once('(')?;
        let inputs: Option<Vec<Value>> = match inputs.trim() {
            "" => Some(Vec::new()),
            // `_` is an argument that the contract doesn't speak of.
            inputs => {
                let given = inputs.split(',').filter(|t| t.trim() != "_");
                given.map(value).collect()
            }
        };
        Some(Example {
            name: name.trim().to_string(),
            inputs: inputs?,
            result: value(result.trim_start_matches('='))?,
        })
    }
}

/// Text to put in place of the characters from `start` to `end`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    pub start: usize,
    pub end: usize,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Body,
    Contract,
    Examples,
}

impl Source {
    fn name(self) -> &'static str {
        match self {
            Source::Body => "body",
            Source::Contract => "contract",
            Source::Examples => "examples",
        }
    }
}

/// What to suggest for one function.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found {
    /// These clauses each leave one answer. More than one means that the user
    /// has to pick, and `apart` is a call that tells the first two apart.
    Clauses {
        source: Source,
        clauses: Vec<(String, Edit)>,
        apart: Option<String>,
        /// A call whose answer doesn't fit the type, so the code can't return.
        too_big: Option<String>,
    },
    /// The body returns something that the contract refuses.
    Disagrees { call: String, answer: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suggestion {
    pub name: String,
    pub file: String,
    pub line: usize,
    /// What the contract lets through now, or empty without one.
    pub now: String,
    pub found: Found,
}

/// Claims about `result` that a person might have meant, simplest first, by how
/// far each is from the parameters: `min` and `max`, then sums, then the rest.
fn candidates(
    params: &[(String, Type)],
    constants: &BTreeSet<u128>,
    wide: bool,
) -> Vec<(usize, Expr)> {
    let mut leaves: Vec<(usize, Expr)> = params
        .iter()
        .filter(|(_, t)| *t != Type::Bool)
        .map(|(name, _)| (0, Expr::Name(name.clone())))
        .collect();
    if wide {
        let few = constants.iter().take(6);
        let few: BTreeSet<u128> = few.copied().chain([1, 2]).collect();
        leaves.extend(few.into_iter().map(|n| (1, Expr::Is(Value::Num(n)))));
    }
    let join = |a: &(usize, Expr), b: &(usize, Expr), out: &mut Vec<(usize, Expr)>| {
        for (cost, name) in [(1, "min"), (1, "max")] {
            out.push((a.0 + b.0 + cost, call(name, vec![a.1.clone(), b.1.clone()])));
        }
        if wide {
            for (cost, op) in [
                (2, Op::Add),
                (2, Op::Sub),
                (3, Op::Mul),
                (4, Op::Div),
                (4, Op::Rem),
            ] {
                out.push((a.0 + b.0 + cost, bin(op, a.1.clone(), b.1.clone())));
            }
        }
    };
    let mut pairs = Vec::new();
    for a in &leaves {
        for b in &leaves {
            join(a, b, &mut pairs);
        }
    }
    let mut out = leaves.clone();
    for pair in &pairs {
        for leaf in &leaves {
            join(leaf, pair, &mut out);
        }
    }
    out.extend(pairs);
    out.sort_by_key(|(cost, e)| (*cost, e.size()));
    out
}

fn uses(expr: &Expr, name: &str) -> bool {
    match expr {
        Expr::Name(n) => n == name,
        Expr::Call(_, args) | Expr::Own(_, args) => args.iter().any(|a| uses(a, name)),
        Expr::Bin(_, a, b) => uses(a, name) || uses(b, name),
        Expr::Cases(_, _, _, args) | Expr::Again(_, args) => args.iter().any(|a| uses(a, name)),
        Expr::Elim(of, cases) => uses(of, name) || cases.iter().any(|(_, e)| uses(e, name)),
        Expr::Is(_) => false,
    }
}

/// Whether each number matters: for each, two inputs that differ only there have
/// different answers. `max high (min value low)` is only ever `high`.
fn depends_on_all(params: &[(String, Type)], inputs: &[Vec<Value>], answers: &[u128]) -> bool {
    (0..params.len())
        .filter(|k| params[*k].1 != Type::Bool)
        .all(|k| {
            let mut first: BTreeMap<Vec<Value>, u128> = BTreeMap::new();
            inputs.iter().zip(answers).any(|(input, answer)| {
                let mut others = input.clone();
                others.remove(k);
                first.entry(others).or_insert(*answer) != answer
            })
        })
}

/// The most candidates to show. With more, an example has to decide.
const MAX_SHOWN: usize = 3;

struct Guesses {
    terms: Vec<Expr>,
    apart: Option<String>,
}

/// The simplest claims that fit the contract, and each example, on every input.
fn guess(contract: &Contract, examples: &[&Example]) -> Option<Guesses> {
    let constants = contract.constants();
    let mut inputs = contract.inputs(&constants);
    inputs.truncate(150);
    for e in examples {
        if e.inputs.len() != contract.params.len() || !contract.accepts(&e.inputs) {
            return None;
        }
        inputs.retain(|i| *i != e.inputs);
        inputs.insert(0, e.inputs.clone());
    }
    let numbers = contract
        .params
        .iter()
        .filter(|(_, t)| *t != Type::Bool)
        .count();
    if contract.result == Type::Bool || inputs.is_empty() {
        return None;
    }
    if examples.is_empty() {
        // The contract has to say something of the answer, or any guess fits.
        let refuses = |i: &Vec<Value>| {
            let all = contract.results(i, &constants);
            all.iter().any(|r| contract.allows(i, *r) == Some(false))
        };
        if numbers < 2 || !inputs.iter().any(refuses) {
            return None;
        }
    }
    let most = contract.result.most_tried();
    let mut best: Option<usize> = None;
    let mut seen: Vec<(Vec<u128>, Expr)> = Vec::new();
    for (cost, term) in candidates(&contract.params, &constants, !examples.is_empty()) {
        if best.is_some_and(|b| cost > b) || seen.len() > MAX_SHOWN {
            break;
        }
        if !contract
            .params
            .iter()
            .all(|(n, t)| *t == Type::Bool || uses(&term, n))
        {
            continue;
        }
        let answers: Option<Vec<u128>> = inputs
            .iter()
            .map(|i| match eval(&term, &contract.scope(i))? {
                Value::Num(n) if n <= most => {
                    (contract.allows(i, Value::Num(n)) == Some(true)).then_some(n)
                }
                _ => None,
            })
            .collect();
        let Some(answers) = answers else { continue };
        let fits = examples
            .iter()
            .rev()
            .zip(&answers)
            .all(|(e, n)| e.result == Value::Num(*n));
        if fits
            && depends_on_all(&contract.params, &inputs, &answers)
            && !seen.iter().any(|(known, _)| *known == answers)
        {
            best = Some(cost);
            seen.push((answers, term));
        }
    }
    if seen.is_empty() || seen.len() > MAX_SHOWN {
        return None;
    }
    let apart = seen.get(1).and_then(|(other, _)| {
        let at = seen[0].0.iter().zip(other).position(|(a, b)| a != b)?;
        Some(contract.call(&inputs[at]))
    });
    Some(Guesses {
        terms: seen.into_iter().map(|(_, term)| term).collect(),
        apart,
    })
}

/// Where the clause goes: over the first `ensures`, or before the body.
fn place(chars: &[char], decl: &FnDecl, clause: &str) -> Edit {
    if let Some(first) = decl
        .clauses
        .iter()
        .find(|c| c.keyword == "ensures" && !c.io)
    {
        let open = chars[first.offset..].iter().position(|c| *c == '{');
        let start = first.offset + open.unwrap_or(0);
        let mut depth = 0;
        let len = chars[start..].iter().position(|c| {
            depth += match c {
                '{' => 1,
                '}' => -1,
                _ => 0,
            };
            depth == 0
        });
        return Edit {
            start,
            end: start + len.unwrap_or(0) + 1,
            text: format!("{{ {clause} }}"),
        };
    }
    let line = chars[..decl.offset].iter().rposition(|c| *c == '\n');
    let line = line.map_or(0, |at| at + 1);
    let indent: String = chars[line..]
        .iter()
        .take_while(|c| matches!(c, ' ' | '\t'))
        .collect();
    let end = decl.header_end;
    let blank = chars[..end]
        .iter()
        .rev()
        .take_while(|c| c.is_whitespace())
        .count();
    Edit {
        start: end - blank,
        end,
        text: format!("\n{indent}    ensures {{ {clause} }}\n{indent}"),
    }
}

fn suggest(chars: &[char], f: &passes::Function, examples: &[Example]) -> Option<(String, Found)> {
    let params = parameters(&f.decl)?;
    // What it does may hang on something that this can't try.
    let all = split_top_level_commas(&f.decl.params);
    if all.iter().filter(|p| !p.trim().is_empty()).count() != params.len() {
        return None;
    }
    let result = Type::read(f.decl.return_type.as_deref()?)?;
    // It suggests numbers and booleans only.
    let is_plain = |(name, ty): &(String, Type)| ty.is_plain() && !name.contains('.');
    if !params.iter().all(is_plain) || !result.is_plain() {
        return None;
    }
    let has_promise = f.decl.has("ensures") || f.decl.has("spec");
    let contract = match &f.contract {
        Some(contract) => contract.clone(),
        // Clauses that this can't read may say something else.
        None if has_promise || f.decl.has("requires") => return None,
        None => Contract::blank(&f.decl.name, f.line, params.clone(), result),
    };
    let now = match judge(&contract) {
        _ if !has_promise => String::new(),
        Verdict::Several {
            call,
            answers,
            tried_all,
            ..
        } => {
            let tried = if tried_all {
                ""
            } else {
                ", of the answers tried"
            };
            format!("{call} may return {answers}{tried}")
        }
        _ => return None,
    };
    let clause = |term: &Expr| {
        let text = format!("result ≡ {}", show(term));
        // What is suggested has to read back as the same claim.
        let same = bin(Op::Same, Expr::Name("result".into()), term.clone());
        (parse(&text)? == same).then(|| {
            let edit = place(chars, &f.decl, &text);
            (text, edit)
        })
    };
    if let Some(term) = returned(chars, &f.decl, &params, result) {
        let is_bool = result == Type::Bool;
        let most = result.most().unwrap_or(0);
        let (mut count, mut too_big) = (0, None);
        for i in contract.inputs(&contract.constants()) {
            let answer = eval(&term, &contract.scope(&i));
            match answer {
                Some(Value::Num(n)) if !is_bool && n > most => {
                    too_big.get_or_insert_with(|| contract.call(&i));
                    continue;
                }
                Some(Value::Num(_)) if !is_bool => {}
                Some(Value::Bool(_)) if is_bool => {}
                _ => return None,
            }
            let answer = answer?;
            let allowed = contract.allows(&i, answer);
            // A number got too big on the way, so this input says nothing.
            if allowed.is_none() {
                continue;
            }
            if allowed == Some(false) {
                // `x - y` stops at 0 here, and in the code it panics.
                if has_sub(&term) {
                    return None;
                }
                let call = contract.call(&i);
                let answer = passes::show(answer);
                return Some((now, Found::Disagrees { call, answer }));
            }
            count += 1;
        }
        if count == 0 {
            return None;
        }
        let found = Found::Clauses {
            source: Source::Body,
            clauses: vec![clause(&term)?],
            apart: None,
            too_big,
        };
        return Some((now, found));
    }
    let own: Vec<&Example> = examples.iter().filter(|e| e.name == f.decl.name).collect();
    let guesses = guess(&contract, &own)?;
    let clauses: Option<Vec<_>> = guesses.terms.iter().map(clause).collect();
    let found = Found::Clauses {
        source: if own.is_empty() {
            Source::Contract
        } else {
            Source::Examples
        },
        clauses: clauses?,
        apart: guesses.apart,
        too_big: None,
    };
    Some((now, found))
}

fn has_sub(expr: &Expr) -> bool {
    match expr {
        Expr::Bin(op, a, b) => *op == Op::Sub || has_sub(a) || has_sub(b),
        Expr::Call(_, args) | Expr::Own(_, args) | Expr::Cases(_, _, _, args) => {
            args.iter().any(has_sub)
        }
        _ => false,
    }
}

/// Stronger contracts for the public functions of a file.
pub fn check_file(file: &str, raw: &str, specs: &Specs, examples: &[Example]) -> Vec<Suggestion> {
    let clean = clean_rt(raw);
    if passes::renames_prelude(&clean) {
        return Vec::new();
    }
    let chars: Vec<char> = clean.chars().collect();
    // An edit needs a place in the text.
    passes::public(passes::functions_in(raw, specs))
        .iter()
        .filter_map(|f| {
            let (now, found) = suggest(&chars, f, examples)?;
            Some(Suggestion {
                name: f.decl.name.clone(),
                file: file.to_string(),
                line: f.line,
                now,
                found,
            })
        })
        .collect()
}

/// A change that an editor can make, for a line that a finding is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fix {
    /// The rules whose findings it answers, or none for a function's own line.
    pub rules: &'static [&'static str],
    /// The first and last line that it is offered on.
    pub lines: (usize, usize),
    pub title: String,
    pub edit: Edit,
}

/// Where an edit goes, as lines and columns from 1. A column counts characters, and the end is
/// the first one that stays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub from: (usize, usize),
    pub to: (usize, usize),
}

impl Span {
    pub fn of(raw: &str, edit: &Edit) -> Span {
        let lines = LineIndex::new(&raw.chars().collect::<Vec<_>>());
        Span {
            from: lines.locate(edit.start),
            to: lines.locate(edit.end),
        }
    }

    pub fn json(&self, text: &str) -> String {
        format!(
            "{{\"start_line\":{},\"start_column\":{},\"end_line\":{},\"end_column\":{},\"text\":\"{}\"}}",
            self.from.0,
            self.from.1,
            self.to.0,
            self.to.1,
            escape_json(text)
        )
    }
}

/// The changes to offer for what a report says, by file.
pub fn all_fixes(
    target: &Path,
    opts: &ScanOptions,
    findings: &[Finding],
) -> io::Result<BTreeMap<String, Vec<(Fix, Span)>>> {
    let context = passes::context(target, opts)?;
    let none = Specs::default();
    let mut out = BTreeMap::new();
    for f in findings {
        let Some(raw) = context
            .files
            .get(&f.file)
            .filter(|_| f.file.ends_with(".rt"))
        else {
            continue;
        };
        out.entry(f.file.clone()).or_insert_with(|| {
            let specs = specs_of(&context.specs, &f.file).unwrap_or(&none);
            let all = fixes(&f.file, raw, specs).into_iter();
            all.map(|fix| (fix.clone(), Span::of(raw, &fix.edit)))
                .collect()
        });
    }
    Ok(out)
}

impl Fix {
    /// Whether it is an answer to this finding.
    pub fn is_for(&self, f: &Finding) -> bool {
        self.rules.contains(&f.rule_id) && (self.lines.0..=self.lines.1).contains(&f.line)
    }
}

const ANSWERED: [&str; 4] = ["RG001", "RG009", "RG014", "RG016"];

/// How many letters differ, up to what counts as a slip.
fn is_slip(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let same = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let tail = |a: &[char], b: &[char]| {
        a.iter()
            .rev()
            .zip(b.iter().rev())
            .take_while(|(x, y)| x == y)
            .count()
    };
    let end = tail(&a[same..], &b[same..]);
    a.len().max(b.len()) - same - end <= 2 && a.len().abs_diff(b.len()) <= 1
}

/// The changes to offer in a file.
pub fn fixes(file: &str, raw: &str, specs: &Specs) -> Vec<Fix> {
    let clean = clean_rt(raw);
    let chars: Vec<char> = clean.chars().collect();
    let raw_chars: Vec<char> = raw.chars().collect();
    let lines = LineIndex::new(&chars);
    let decls = parse_fns(&chars);
    let mut out = Vec::new();
    for s in check_file(file, raw, specs, &[]) {
        let Found::Clauses {
            source, clauses, ..
        } = s.found
        else {
            continue;
        };
        let decl = decls.iter().find(|d| lines.locate(d.offset).0 == s.line);
        let last = decl.map_or(s.line, |d| lines.locate(d.header_end).0);
        for (clause, edit) in clauses {
            let why = match source {
                Source::Body => "as the body does",
                _ => "if that is what you meant",
            };
            out.push(Fix {
                rules: &ANSWERED,
                lines: (s.line, last),
                title: format!("Say `ensures {{ {clause} }}`, {why}"),
                edit,
            });
        }
    }
    for decl in decls.iter().filter(|d| d.is_pub) {
        let Some(clause) = always::both_ways(decl) else {
            continue;
        };
        let edit = place(&chars, decl, &clause);
        // A comment in there would be gone.
        if !raw_chars[edit.start..edit.end].eq(&chars[edit.start..edit.end]) {
            continue;
        }
        let shown = clause.split_whitespace().collect::<Vec<_>>().join(" ");
        out.push(Fix {
            rules: &["RG057"],
            lines: (lines.locate(decl.offset).0, lines.locate(decl.header_end).0),
            title: format!("Say it both ways: `{shown}`"),
            edit,
        });
    }
    for clause in find_clauses(&chars) {
        let Some((wrong, missing)) = wrong_constructor(&clause.body) else {
            continue;
        };
        let Some(right) = missing.iter().find(|k| is_slip(&wrong, k)) else {
            continue;
        };
        let word: Vec<char> = wrong.chars().collect();
        let found = (clause.offset..chars.len().saturating_sub(word.len())).find(|&at| {
            chars[at..].starts_with(&word)
                && !is_ident_char(chars[at - 1])
                && !chars
                    .get(at + word.len())
                    .is_some_and(|c| is_ident_char(*c))
        });
        let Some(start) = found else { continue };
        let line = lines.locate(clause.offset).0;
        out.push(Fix {
            rules: &["RG021"],
            lines: (line, lines.locate(start).0),
            title: format!("Change `{wrong}` to `{right}`"),
            edit: Edit {
                start,
                end: start + word.len(),
                text: right.to_string(),
            },
        });
    }
    out
}

pub fn run(target: &Path, opts: &ScanOptions, examples: &[Example]) -> io::Result<Vec<Suggestion>> {
    let context = passes::context(target, opts)?;
    let none = Specs::default();
    let is_wanted = |rel: &str| {
        rel.ends_with(".rt") && opts.only_files.as_ref().is_none_or(|f| f.contains(rel))
    };
    let files: Vec<_> = context.files.iter().filter(|(r, _)| is_wanted(r)).collect();
    let found = in_parallel(&files, |(rel, raw)| {
        let specs = specs_of(&context.specs, rel).unwrap_or(&none);
        check_file(rel, raw, specs, examples)
    });
    Ok(found.into_iter().flatten().collect())
}

pub fn text(all: &[Suggestion], target: &str) -> String {
    let mut out = format!("Stronger contracts for {}\n", visible(target));
    if all.is_empty() {
        out.push_str(
            "\nNothing to suggest. This reads functions of whole numbers and booleans, whose contract\n\
             leaves several answers. If one of yours does, give an example of a right answer:\n\n\
             \x20   rattle-guard suggest . --example \"larger(1, 2) = 2\"\n",
        );
        return out;
    }
    let mut from_body = false;
    for s in all {
        let _ = write!(
            out,
            "\n  {}  {}:{}\n",
            visible(&s.name),
            visible(&s.file),
            s.line
        );
        match (&s.found, s.now.as_str()) {
            (_, "") => out.push_str("    now:    no `ensures`\n"),
            (_, now) => {
                let _ = writeln!(out, "    now:    {}", visible(now));
            }
        }
        match &s.found {
            Found::Disagrees { call, answer } => {
                let _ = writeln!(
                    out,
                    "    The body gives {answer} for {}, and the contract refuses that. One of them is wrong.",
                    visible(call)
                );
            }
            Found::Clauses {
                source,
                clauses,
                apart,
                too_big,
            } => {
                from_body |= *source == Source::Body;
                let word = match (source, clauses.len()) {
                    (Source::Body, _) => "try",
                    (_, 1) => "try",
                    _ => "one of",
                };
                for (i, (clause, _)) in clauses.iter().enumerate() {
                    let word = if i == 0 {
                        format!("{word}:")
                    } else {
                        String::new()
                    };
                    let _ = writeln!(out, "    {word:<8}ensures {{ {} }}", visible(clause));
                }
                if let Some(call) = apart {
                    let _ = writeln!(
                        out,
                        "    To pick, give --example with the right answer for {}.",
                        visible(call)
                    );
                }
                if let Some(call) = too_big {
                    let _ = writeln!(
                        out,
                        "    The answer for {} doesn't fit the type, so the code can't return there. Say so in a `requires`.",
                        visible(call)
                    );
                }
            }
        }
    }
    out.push_str("\nEach one leaves one answer for every input tried.");
    if from_body {
        out.push_str(
            " One that comes from the body says what the code\ndoes, right or wrong, so check that it is what you want.",
        );
    }
    out.push('\n');
    out
}

pub fn json(all: &[Suggestion]) -> String {
    let quoted = |s: &str| format!("\"{}\"", escape_json(s));
    let or_null = |s: &Option<String>| s.as_deref().map_or("null".to_string(), quoted);
    let entries: Vec<String> = all
        .iter()
        .map(|s| {
            let found = match &s.found {
                Found::Disagrees { call, answer } => format!(
                    "\"source\": \"body\", \"clauses\": [], \"disagrees\": {{\"call\": {}, \"answer\": {}}}",
                    quoted(call),
                    quoted(answer)
                ),
                Found::Clauses { source, clauses, apart, too_big } => {
                    let clauses: Vec<String> = clauses.iter().map(|(c, _)| quoted(c)).collect();
                    format!(
                        "\"source\": \"{}\", \"clauses\": [{}], \"apart\": {}, \"too_big\": {}",
                        source.name(),
                        clauses.join(", "),
                        or_null(apart),
                        or_null(too_big)
                    )
                }
            };
            format!(
                "    {{\"name\": {}, \"file\": {}, \"line\": {}, \"now\": {}, {found}}}",
                quoted(&s.name),
                quoted(&s.file),
                s.line,
                if s.now.is_empty() { "null".to_string() } else { quoted(&s.now) }
            )
        })
        .collect();
    format!(
        "{{\n  \"suggestions\": [\n{}\n  ]\n}}\n",
        entries.join(",\n")
    )
}
