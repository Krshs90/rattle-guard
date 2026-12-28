//! Ways to get a proof of nothing that Rattle takes without a word. We tried each on its
//! compiler, with code that is wrong, and it proved them: `docs/attacks.md` has the list.
//! `site/tricks.js` has the same code, and `scripts/check_parity.mjs` compares them.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use crate::expr::{eval_truth, split_conjuncts, Truth};
use crate::fields::{close, first_name, heads, starts, subject};
use crate::lexer::{find_word, is_ident_char, FnDecl};
use crate::model::Severity;
use crate::scanner::{split_top_level_commas, unsigned_type_max};

/// What is wrong, at an offset of the file in characters. The severity is that of the
/// rule, if none is given.
pub struct Trick {
    pub rule: &'static str,
    pub at: usize,
    pub severity: Option<Severity>,
    pub message: String,
}

/// `struct Name { .. }` and the like: what stands before the brace, and where the body is.
struct Block {
    head: String,
    open: usize,
    end: usize,
}

fn blocks(chars: &[char], heads: &[usize], word: &str) -> Vec<Block> {
    starts(chars, heads, word)
        .into_iter()
        .filter_map(|at| {
            let len = chars[at..]
                .iter()
                .position(|c| matches!(c, '{' | ';' | '('))?;
            // `impl Fn(u8) for S {` has a bracket of its own.
            let len = match (chars[at + len], word) {
                ('(', "impl") => chars[at..].iter().position(|c| matches!(c, '{' | ';'))?,
                _ => len,
            };
            let open = at + len;
            let end = (chars[open] == '{').then(|| close(chars, open))??;
            let head = chars[at..open].iter().collect();
            Some(Block { head, open, end })
        })
        .collect()
}

/// One item of a type's or a trait's body.
struct Member {
    at: usize,
    is_ghost: bool,
    is_pub: bool,
    name: String,
    /// The type, or what a ghost claims, without its braces.
    says: String,
}

/// The parts between commas, or between the `;` of a trait, outside of brackets.
fn members(chars: &[char], block: &Block, sign: char) -> Vec<Member> {
    let mut out = Vec::new();
    let (mut depth, mut angle, mut from) = (0i32, 0i32, block.open + 1);
    for i in block.open + 1..=block.end {
        let c = chars[i];
        let is_last = i == block.end;
        if !is_last {
            match c {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth -= 1,
                '<' if depth == 0 => angle += 1,
                '>' if depth == 0 && !matches!(chars[i - 1], '-' | '=') => angle -= 1,
                _ => {}
            }
        }
        if !is_last && !(c == sign && depth == 0 && angle <= 0) {
            continue;
        }
        out.extend(member(&chars[from..i], from));
        from = i + 1;
        angle = 0;
    }
    out
}

fn member(text: &[char], from: usize) -> Option<Member> {
    let mut at = 0;
    // Attributes come first, such as `#[a(b)]`.
    loop {
        at += text[at..].iter().take_while(|c| c.is_whitespace()).count();
        if text.get(at) != Some(&'#') {
            break;
        }
        let mut depth = 0i32;
        at += text[at..].iter().position(|c| {
            depth += i32::from(*c == '[') - i32::from(*c == ']');
            *c == ']' && depth == 0
        })? + 1;
    }
    let rest: String = text[at..].iter().collect();
    let (before, says) = rest.split_once(':')?;
    let mut words = before.split_whitespace().rev();
    let name = words.next()?.to_string();
    if !name.chars().all(is_ident_char) {
        return None;
    }
    let words: Vec<&str> = words.collect();
    let is_ghost = words.contains(&"ghost");
    let is_pub = words.iter().any(|w| w.starts_with("pub"));
    let says = says.trim();
    let says = match says.strip_prefix('{').and_then(|s| s.strip_suffix('}')) {
        Some(inner) if is_ghost => inner.trim(),
        _ => says,
    };
    let says = says.to_string();
    let at = from + at;
    Some(Member {
        at,
        is_ghost,
        is_pub,
        name,
        says,
    })
}

type Vars = Vec<(String, Option<u128>)>;

/// Whether no numbers of these types can make a claim true, or all of them do.
fn truth(claim: &str, vars: &Vars) -> Truth {
    match eval_truth(claim, vars) {
        Truth::Unknown if split_conjuncts(claim).iter().any(|c| is_beyond(c, vars)) => {
            Truth::AlwaysFalse
        }
        known => known,
    }
}

/// `256 ≤ n`, `n ≡ 300` or `255 < n` for a `u8`.
fn is_beyond(claim: &str, vars: &Vars) -> bool {
    let number = |t: &str| t.parse::<u128>().ok();
    let most = |t: &str| vars.iter().find(|(n, _)| n == t).and_then(|(_, max)| *max);
    ["≡", "≤", "<"].iter().any(|sign| {
        let Some((left, right)) = claim.split_once(sign) else {
            return false;
        };
        let (left, right) = (left.trim(), right.trim());
        match (number(left), most(right), most(left), number(right)) {
            (Some(n), Some(max), ..) => n > max || *sign == "<" && n == max,
            (_, _, Some(max), Some(n)) => *sign == "≡" && n > max,
            _ => false,
        }
    })
}

fn squeezed(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Everything of this kind in one file.
pub fn check(chars: &[char], decls: &[FnDecl], all_total: bool) -> Vec<Trick> {
    let mut out = Vec::new();
    let heads = heads(chars);
    let structs = blocks(chars, &heads, "struct");
    let traits = blocks(chars, &heads, "trait");
    let impls = blocks(chars, &heads, "impl");
    let empty: HashSet<String> = blocks(chars, &heads, "enum")
        .iter()
        .filter(|b| chars[b.open + 1..b.end].iter().all(|c| c.is_whitespace()))
        .map(|b| first_name(&b.head))
        .collect();
    types(chars, &structs, &empty, &mut out);
    laws(chars, &traits, &mut out);
    headers(chars, decls, &empty, &mut out);
    never_answers(chars, decls, &impls, &traits, all_total, &mut out);
    models(chars, &impls, &structs, &traits, &mut out);
    swapped(chars, decls, &impls, &traits, all_total, &mut out);
    other_words(chars, &heads, decls, &structs, &mut out);
    other_types(chars, &heads, &mut out);
    left_open(chars, decls, &structs, &mut out);
    never_below(decls, &mut out);
    early_out(chars, decls, &mut out);
    at_the_edge(decls, &mut out);
    out
}

/// `result ≡ balance - amount` and `result ≡ sum / n`, where no clause says that the first
/// is the larger, or that `n` isn't 0. A contract has an answer there, and it is 0.
fn at_the_edge(decls: &[FnDecl], out: &mut Vec<Trick>) {
    for decl in decls.iter().filter(|d| d.is_pub) {
        let numbers: Vec<String> = params(decl)
            .into_iter()
            .filter(|(_, of)| unsigned_type_max(of).is_some())
            .map(|(n, _)| n)
            .collect();
        for clause in decl.bodies("ensures") {
            let body = squeezed(&clause.body);
            let Some(says) = body.strip_prefix("result ≡ ") else {
                continue;
            };
            let words: Vec<&str> = says.split(' ').collect();
            let [a, sign @ ("-" | "/" | "%"), b] = words[..] else {
                continue;
            };
            let has = |n: &str| numbers.iter().any(|m| m == n);
            if !has(b) || sign == "-" && !has(a) {
                continue;
            }
            // Any other clause about it may settle this.
            let is_settled = decl
                .clauses
                .iter()
                .any(|c| c.offset != clause.offset && find_word(&c.body, b).is_some());
            if is_settled {
                continue;
            }
            let (when, then) = match sign {
                "-" => (format!("`{a}` is less than `{b}`"), "0".to_string()),
                "/" => (format!("`{b}` is 0"), "0".to_string()),
                _ => (format!("`{b}` is 0"), format!("`{a}`")),
            };
            out.push(Trick {
                rule: "RG061",
                at: clause.offset,
                severity: Some(Severity::Low),
                message: format!("If {when}, `{says}` is {then} in a contract, with no word of it. Say that this can't be, in a `requires`, or what the answer is then."),
            });
        }
    }
}

/// What nobody outside should learn a piece of.
const SECRETS: [&str; 14] = [
    "mac",
    "hmac",
    "secret",
    "password",
    "passphrase",
    "api_key",
    "auth_tag",
    "auth_token",
    "access_token",
    "session_token",
    "csrf_token",
    "expected_mac",
    "expected_hmac",
    "secret_key",
];

/// `given.as_slice() == mac.as_slice()`: it stops at the first byte that differs.
fn early_out(chars: &[char], decls: &[FnDecl], out: &mut Vec<Trick>) {
    let is_path = |c: char| is_ident_char(c) || ".()[]&*".contains(c);
    for (i, pair) in chars.windows(2).enumerate() {
        if !(matches!(pair[0], '=' | '!') && pair[1] == '=')
            || i > 0 && matches!(chars[i - 1], '=' | '<' | '>')
            || chars.get(i + 2) == Some(&'=')
        {
            continue;
        }
        // The operands, as far as a path goes: `*self.mac.as_slice()`.
        let left: String = {
            let end = chars[..i]
                .iter()
                .rposition(|c| *c != ' ')
                .map_or(0, |n| n + 1);
            let from = chars[..end]
                .iter()
                .rposition(|c| !is_path(*c))
                .map_or(0, |n| n + 1);
            chars[from..end].iter().collect()
        };
        let right: String = chars[i + 2..]
            .iter()
            .skip_while(|c| **c == ' ')
            .take_while(|c| is_path(**c))
            .collect();
        let bare = |side: &str| -> (String, bool) {
            let mut text = side.trim_matches(|c| "&*(".contains(c));
            let mut is_bytes = false;
            for end in [".as_slice()", ".as_bytes()", "[..]"] {
                if let Some((before, _)) = text.split_once(end) {
                    text = before;
                    is_bytes = true;
                }
            }
            // What a call is given isn't what is compared.
            let name = text.rsplit('.').next().unwrap_or("");
            let name = if text.contains(['(', ')']) { "" } else { name };
            (name.to_string(), is_bytes)
        };
        // `(a == b)` leaves one of its brackets here.
        let mut right_end = right.as_str();
        while right_end.matches(')').count() > right_end.matches('(').count() {
            right_end = &right_end[..right_end.rfind(')').unwrap_or(0)];
        }
        let ((a, a_bytes), (b, b_bytes)) = (bare(&left), bare(right_end));
        let Some(name) = [&a, &b].into_iter().find(|n| SECRETS.contains(&n.as_str())) else {
            continue;
        };
        let other = if *name == a { &b } else { &a };
        // Against a number or a text that stands in the code, there is nothing to learn, and
        // whoever types a password twice knows it.
        let is_answer = other.is_empty() && a_bytes && b_bytes;
        let is_name = (is_answer || other.starts_with(|c: char| c.is_alphabetic() || c == '_'))
            && !["confirm", "repeat", "again"]
                .iter()
                .any(|w| other.contains(w));
        // A `mac` is an address, a machine or a flag as often.
        let is_meant = a_bytes || b_bytes || !name.ends_with("mac");
        let is_flag = ["is_empty", "len()", "is_some", "is_none", "None", "Some"]
            .iter()
            .any(|w| left.contains(w) || right.contains(w));
        // Whether passwords are shown is no secret.
        let is_switch = |all: &str| {
            [&a, &b]
                .iter()
                .any(|n| !n.is_empty() && all.contains(&format!("{n}: bool")))
        };
        // Not in a contract.
        let is_code = decls
            .iter()
            .rev()
            .find(|d| d.offset < i)
            .is_some_and(|d| d.header_end < i);
        if is_name
            && is_meant
            && !is_flag
            && is_code
            && !is_switch(&chars.iter().collect::<String>())
        {
            out.push(Trick {
                rule: "RG065",
                at: i,
                severity: None,
                message: format!("This stops at the first byte of `{name}` that differs, so the time that it takes tells how much of a guess was right. No proof speaks of time."),
            });
        }
    }
}

/// What of an answer no clause describes: `result.0` alone of a pair, or `Some i ↦ ⊤`.
fn left_open(chars: &[char], decls: &[FnDecl], structs: &[Block], out: &mut Vec<Trick>) {
    for decl in decls.iter().filter(|d| d.is_pub) {
        let clauses: Vec<&str> = decl
            .bodies("ensures")
            .iter()
            .map(|c| c.body.as_str())
            .collect();
        let of = squeezed(decl.return_type.as_deref().unwrap_or(""));
        let missing = fields_left(chars, structs, &of, &clauses).map(|(said, left)| {
            let more = if left.len() > 4 {
                format!(" and {} more", left.len() - 4)
            } else {
                String::new()
            };
            format!("The contract of `{}` says what `{said}` is, and nothing of `{}`{more}. Any value there keeps the promise.", decl.name, left[..left.len().min(4)].join("`, `"))
        });
        let missing = missing.or_else(|| {
            value_left(&of, &clauses).map(|kind| {
                format!("The contract of `{}` says when it answers with `{kind}`, and nothing of the value in it. Any value there keeps the promise.", decl.name)
            })
        });
        if let Some(message) = missing {
            out.push(Trick {
                rule: "RG044",
                at: decl.offset,
                severity: None,
                message,
            });
        }
    }
}

/// What stands behind each `result` of these clauses.
fn after_result<'a>(clauses: &[&'a str]) -> Vec<&'a str> {
    let mut out = Vec::new();
    for body in clauses {
        let mut from = 0;
        while let Some(at) = find_word(&body[from..], "result") {
            let start = from + at;
            from = start + "result".len();
            if !body[..start].ends_with('.') {
                out.push(&body[from..]);
            }
        }
    }
    out
}

/// The parts of a tuple or a struct that no clause names, if the clauses name others and
/// never the whole, with one that they do name.
fn fields_left(
    chars: &[char],
    structs: &[Block],
    of: &str,
    clauses: &[&str],
) -> Option<(String, Vec<String>)> {
    // Whether a caller can read it, and its name.
    let parts: Vec<(bool, String)> = match of.strip_prefix('(').and_then(|t| t.strip_suffix(')')) {
        Some(inner) => split_top_level_commas(inner)
            .iter()
            .map(|p| p.trim())
            .filter(|p| !p.is_empty())
            .enumerate()
            .filter(|(_, p)| *p != "()")
            .map(|(i, _)| (true, i.to_string()))
            .collect(),
        None => {
            let name = of.split('<').next().unwrap_or("").trim();
            let block = structs.iter().find(|s| first_name(&s.head) == name)?;
            members(chars, block, ',')
                .into_iter()
                .filter(|m| !m.is_ghost && !m.says.starts_with("PhantomData"))
                .map(|m| (m.is_pub, m.name))
                .collect()
        }
    };
    let mut named = Vec::new();
    for rest in after_result(clauses) {
        // `result` by itself stands for all of it.
        named.push(first_name(rest.strip_prefix('.')?));
    }
    // A model or a ghost can stand for any of the fields.
    let is_part = |n: &String| parts.iter().any(|(_, p)| p == n);
    // In the order of the struct, so that the same is said however the clauses are laid out.
    let said = parts
        .iter()
        .map(|(_, p)| p)
        .find(|p| named.contains(p))
        .filter(|_| named.iter().all(is_part))?;
    let left: Vec<String> = parts
        .iter()
        .filter(|(is_pub, p)| *is_pub && !named.contains(p))
        .map(|(_, p)| format!("result.{p}"))
        .collect();
    (!left.is_empty()).then(|| (format!("result.{said}"), left))
}

/// `Some` or `Ok`, if clauses say when an answer is one, and nothing of what is in it.
fn value_left(of: &str, clauses: &[&str]) -> Option<&'static str> {
    let (kind, inner) = if let Some(rest) = of.strip_prefix("Option<") {
        ("Some", rest)
    } else {
        ("Ok", of.strip_prefix("Result<")?)
    };
    let inner = split_top_level_commas(inner.strip_suffix('>')?);
    if matches!(
        inner.first().map(|t| t.trim()),
        None | Some("()" | "!" | "bool")
    ) {
        return None;
    }
    let mut says_when = false;
    for body in clauses {
        let body = squeezed(body);
        let mut rest = body.as_str();
        while let Some(at) = find_word(rest, "result") {
            let before = &rest[..at];
            let after = &rest[at + "result".len()..];
            rest = after;
            if before.ends_with('.') {
                return None;
            }
            if after.starts_with(" ≡ Err ") || after.starts_with(" ≡ None") {
                says_when |= body.contains('↔');
                continue;
            }
            // `elim result [ Some i ↦ ⊤ | None ↦ .. ]`, with nothing around it.
            let list = after
                .strip_prefix(" [ ")
                .and_then(|l| l.strip_suffix(" ]"))?;
            if before != "elim " {
                return None;
            }
            let mut is_open = false;
            for arm in arms(list) {
                let (pattern, claim) = arm.split_once('↦')?;
                if first_name(pattern) == kind {
                    if claim.trim() != "⊤" {
                        return None;
                    }
                    is_open = true;
                } else if claim.trim() != "⊤" {
                    says_when = true;
                }
            }
            if !is_open {
                return None;
            }
            rest = "";
        }
    }
    says_when.then_some(kind)
}

/// The parts of a list between `|`, outside of brackets.
fn arms(list: &str) -> Vec<&str> {
    let (mut depth, mut from) = (0i32, 0);
    let mut out = Vec::new();
    for (i, c) in list.char_indices() {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            '|' if depth == 0 => {
                out.push(&list[from..i]);
                from = i + 1;
            }
            _ => {}
        }
    }
    out.push(&list[from..]);
    out
}

/// `0 ≤ have - cost`: numbers in a contract stop at 0, so this holds for any two of them.
fn never_below(decls: &[FnDecl], out: &mut Vec<Trick>) {
    for decl in decls {
        let types = format!(
            "{} {}",
            decl.params,
            decl.return_type.as_deref().unwrap_or("")
        );
        let is_signed = ["i8", "i16", "i32", "i64", "i128", "isize", "f32", "f64"]
            .iter()
            .any(|t| find_word(&types, t).is_some());
        if is_signed {
            continue;
        }
        for clause in &decl.clauses {
            let body = squeezed(&clause.body);
            let found = body.match_indices("0 ≤ ").find_map(|(at, mark)| {
                if body[..at].ends_with(|c: char| is_ident_char(c) || ".+-*/ℤℚ".contains(c)) {
                    return None;
                }
                let rest = &body[at + mark.len()..];
                let end = rest
                    .find(|c: char| !(is_ident_char(c) || " .-+*".contains(c)))
                    .unwrap_or(rest.len());
                let claim = rest[..end].trim();
                claim.contains(" - ").then(|| claim.to_string())
            });
            if let Some(claim) = found {
                out.push(Trick {
                    rule: "RG061",
                    at: clause.offset,
                    severity: None,
                    message: format!("`0 ≤ {claim}` always holds: a number in a contract stops at 0, so a larger one taken from a smaller one leaves 0. Compare the two, as in `b ≤ a`."),
                });
            }
        }
    }
}

/// `type u32 = u8;`: a name that every reader takes for another type.
fn other_types(chars: &[char], heads: &[usize], out: &mut Vec<Trick>) {
    const KNOWN: [&str; 17] = [
        "u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64", "i128", "isize",
        "bool", "char", "str", "f32", "f64",
    ];
    for word in ["type", "struct", "enum"] {
        for at in starts(chars, heads, word) {
            let end = (at + 60).min(chars.len());
            let name = first_name(&chars[at..end].iter().collect::<String>());
            if KNOWN.contains(&name.as_str()) {
                out.push(Trick {
                    rule: "RG061",
                    at,
                    severity: Some(Severity::High),
                    message: format!("This makes `{name}` another type than the language's, for all that comes after it here. Each contract with a `{name}` says something else than it seems to."),
                });
            }
        }
    }
}

/// Whether a clause holds for whatever it is about, once `(i : ℕ) →` and lengths are read.
fn always_holds(body: &str, decl: &FnDecl) -> bool {
    // That a slice keeps its length is known, but said in so many honest contracts (RG016).
    if body.contains(".new") && body.contains(".old") {
        return false;
    }
    let mut vars: Vars = Vec::new();
    let mut counts: Vec<(String, String)> = Vec::new();
    let answer = decl.return_type.as_deref().unwrap_or("").trim();
    let answer = answer
        .starts_with('[')
        .then(|| ("result".to_string(), answer.to_string()));
    for (name, of) in params(decl).into_iter().chain(answer) {
        let bare = of.trim_start_matches('&').trim_start();
        let bare = bare.strip_prefix("mut ").unwrap_or(bare).trim();
        if unsigned_type_max(bare).is_some() && bare == of {
            vars.push((name.clone(), None));
        }
        let size = bare
            .strip_prefix('[')
            .and_then(|t| t.strip_suffix(']'))
            .and_then(|t| t.rsplit_once(';'))
            .map(|(_, n)| n.trim().to_string());
        let size =
            size.filter(|n| !n.is_empty() && n.len() < 30 && n.bytes().all(|b| b.is_ascii_digit()));
        for part in ["", ".now", ".old", ".new"] {
            // A slice keeps its length, and an array has it in its type.
            let stands = size.clone().unwrap_or_else(|| {
                let which = if bare.starts_with('[') {
                    ""
                } else {
                    part.trim_start_matches('.')
                };
                format!("size_of_{name}_{which}")
            });
            counts.push((format!("{name}{part}"), stands));
        }
    }
    let mut rest = squeezed(body);
    // The longest name first, so that `x.now` isn't taken for `x`.
    counts.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then(a.0.cmp(&b.0)));
    for (what, stands) in &counts {
        let mark = format!("length {what}");
        let mut out = String::new();
        let mut text = rest.as_str();
        while let Some(at) = text.find(&mark) {
            let after = &text[at + mark.len()..];
            let is_whole = !after.starts_with(|c: char| is_ident_char(c) || c == '.')
                && !text[..at].ends_with(|c: char| is_ident_char(c) || c == '.');
            out.push_str(&text[..at]);
            out.push_str(if is_whole { stands } else { &mark });
            text = after;
        }
        out.push_str(text);
        rest = out;
        if stands.starts_with("size_of_") {
            vars.push((stands.clone(), None));
        }
    }
    let mut rest = rest.as_str();
    let mut bound: Vec<&str> = Vec::new();
    while let Some(inner) = rest.strip_prefix('(') {
        let Some((names, after)) = inner.split_once(" : ℕ) ") else {
            break;
        };
        if !names.chars().all(|c| is_ident_char(c) || c == ' ') {
            break;
        }
        bound.extend(names.split_whitespace());
        if let Some(claim) = after.strip_prefix("× ") {
            // There is always a larger number.
            let name = names.split_whitespace().next_back().unwrap_or("");
            return ["<", "≤"].iter().any(|sign| {
                claim.split_once(sign).is_some_and(|(small, large)| {
                    let is_plain = small
                        .trim()
                        .chars()
                        .all(|c| is_ident_char(c) || " .+*".contains(c));
                    large.trim() == name && is_plain && find_word(small, name).is_none()
                })
            });
        }
        let Some(after) = after.strip_prefix("→ ") else {
            return false;
        };
        rest = after;
    }
    if bound.is_empty() && !body.contains("length ") {
        return false;
    }
    vars.extend(bound.iter().map(|n| ((*n).to_string(), None)));
    eval_truth(rest, &vars) == Truth::AlwaysTrue
}

/// Types that no value can have, and invariants that say nothing.
fn types(chars: &[char], structs: &[Block], empty: &HashSet<String>, out: &mut Vec<Trick>) {
    for block in structs {
        let name = first_name(&block.head);
        let all = members(chars, block, ',');
        let vars: Vars = all
            .iter()
            .filter(|m| !m.is_ghost)
            .filter_map(|m| Some((m.name.clone(), unsigned_type_max(&m.says)?)))
            .collect();
        let ghosts: Vec<&Member> = all.iter().filter(|m| m.is_ghost).collect();
        let mut is_none = false;
        for g in &ghosts {
            match truth(&g.says, &vars) {
                Truth::AlwaysFalse => {
                    is_none = true;
                    out.push(Trick {
                        rule: "RG058",
                        at: g.at,
                        severity: None,
                        message: format!("No value meets the invariant `{}` of `{name}`, so there is no `{name}`. A function that takes one can promise anything, and Rattle proves it.", squeezed(&g.says)),
                    });
                }
                Truth::AlwaysTrue => out.push(Trick {
                    rule: "RG020",
                    at: g.at,
                    severity: None,
                    message: format!("The invariant `{}` of `{name}` always holds, so it says nothing of a value.", g.name),
                }),
                Truth::Unknown => {}
            }
        }
        // Each may be possible, and all of them together not.
        if !is_none && ghosts.len() > 1 {
            let whole: Vec<String> = ghosts.iter().map(|g| format!("({})", g.says)).collect();
            if truth(&whole.join(" × "), &vars) == Truth::AlwaysFalse {
                out.push(Trick {
                    rule: "RG058",
                    at: ghosts[0].at,
                    severity: None,
                    message: format!("No value meets all the invariants of `{name}` at once, so there is no `{name}`. A function that takes one can promise anything, and Rattle proves it."),
                });
            }
        }
        if let Some(m) = all
            .iter()
            .find(|m| !m.is_ghost && empty.contains(m.says.trim_start_matches('&').trim()))
        {
            out.push(Trick {
                rule: "RG058",
                at: m.at,
                severity: None,
                message: format!("`{}` has a field of type `{}`, which has no values, so there is no `{0}`. A function that takes one can promise anything, and Rattle proves it.", name, m.says),
            });
        }
    }
}

/// `ghost law: { ⊥ }` in a trait, which no type can have.
fn laws(chars: &[char], traits: &[Block], out: &mut Vec<Trick>) {
    for block in traits {
        let name = first_name(&block.head);
        for m in members(chars, block, ';') {
            if m.is_ghost && truth(&m.says, &Vec::new()) == Truth::AlwaysFalse {
                out.push(Trick {
                    rule: "RG058",
                    at: m.at,
                    severity: None,
                    message: format!("No type can have the `{}` that `{name}` asks for, so nothing can implement it. A function for `T: {name}` can promise anything, and Rattle proves it.", m.name),
                });
            }
        }
    }
}

/// The parameters as (name, type), without `mut`.
fn params(decl: &FnDecl) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let (mut depth, mut from) = (0i32, 0);
    let text = &decl.params;
    let mut before = ' ';
    for (i, c) in text.char_indices().chain([(text.len(), ',')]) {
        match c {
            '(' | '[' | '{' | '<' => depth += 1,
            '>' if before == '-' => {}
            ')' | ']' | '}' | '>' => depth -= 1,
            ',' if depth <= 0 || i == text.len() => {
                if let Some((name, of)) = text[from..i].split_once(':') {
                    let name = name.trim();
                    let name = name.strip_prefix("mut ").unwrap_or(name).trim();
                    out.push((name.to_string(), of.trim().to_string()));
                }
                from = i + 1;
            }
            _ => {}
        }
        before = c;
    }
    out
}

/// What a function asks of its callers that nobody can give.
fn headers(chars: &[char], decls: &[FnDecl], empty: &HashSet<String>, out: &mut Vec<Trick>) {
    for decl in decls
        .iter()
        .filter(|d| d.has("ensures") && !d.never_returns())
    {
        let head: String = chars[decl.offset..decl.header_end].iter().collect();
        let mut rest = head.as_str();
        while let Some(at) = find_word(rest, "ghost") {
            rest = &rest[at + "ghost".len()..];
            let Some((name, of)) = rest.split_once(':') else {
                break;
            };
            let name = name.trim();
            let Some(inner) = of.trim_start().strip_prefix('{') else {
                continue;
            };
            let claim = inner.split('}').next().unwrap_or("");
            if name.chars().all(is_ident_char) && truth(claim, &Vec::new()) == Truth::AlwaysFalse {
                out.push(Trick {
                    rule: "RG058",
                    at: decl.offset,
                    severity: None,
                    message: format!("No caller can give the ghost `{name}` that `{}` asks for, so it can promise anything, and Rattle proves it.", decl.name),
                });
            }
        }
        let all = params(decl);
        for (name, of) in &all {
            let bare = of.trim_start_matches('&').trim();
            if empty.contains(bare) {
                out.push(Trick {
                    rule: "RG058",
                    at: decl.offset,
                    severity: Some(Severity::Medium),
                    message: format!("`{name}` is a `{bare}`, which has no values, so nobody can call `{}`. It can promise anything, and Rattle proves it.", decl.name),
                });
            }
            // `[T; 4]` has 4, whatever a clause asks.
            let count = bare
                .strip_prefix('[')
                .and_then(|t| t.strip_suffix(']'))
                .and_then(|t| t.rsplit_once(';'))
                .and_then(|(_, n)| n.trim().parse::<u128>().ok());
            let Some(count) = count else { continue };
            let is_other = |c: &String| {
                let Some((what, n)) = c.split_once('≡') else {
                    return false;
                };
                let what = what.trim();
                let is_it =
                    what == format!("length {name}") || what == format!("length {name}.now");
                is_it && n.trim().parse::<u128>().is_ok_and(|n| n != count)
            };
            for clause in decl.bodies("requires") {
                if split_conjuncts(&clause.body).iter().any(is_other) {
                    out.push(Trick {
                        rule: "RG002",
                        at: clause.offset,
                        severity: None,
                        message: format!("Contradictory precondition `requires {{ {} }}`: `{name}` has {count} items, whatever it is given. Any contract holds then.", squeezed(&clause.body)),
                    });
                }
            }
        }
        // A `&mut [T]` can't change its length.
        let ensures = decl.bodies("ensures");
        let slices: Vec<&String> = all
            .iter()
            .filter(|(_, of)| {
                let of = of.trim_start_matches('&').trim_start();
                of.strip_prefix("mut")
                    .is_some_and(|t| t.trim_start().starts_with('['))
            })
            .map(|(name, _)| name)
            .collect();
        let is_length = |c: &String| {
            slices.iter().any(|x| {
                let (new, old) = (format!("length {x}.new"), format!("length {x}.old"));
                *c == format!("{new} ≡ {old}") || *c == format!("{old} ≡ {new}")
            })
        };
        let parts: Vec<String> = ensures
            .iter()
            .flat_map(|c| split_conjuncts(&c.body))
            .collect();
        if !parts.is_empty() && parts.iter().all(is_length) && ensures.iter().all(|c| !c.io) {
            out.push(Trick {
                rule: "RG016",
                at: ensures[0].offset,
                severity: None,
                message: format!("`{}` says only that a slice keeps its length, which every `&mut [T]` does. What is in it can be anything.", decl.name),
            });
        }
    }
}

/// Where a word starts that is outside of all braces of a body, and what is before it.
fn at_top(body: &str, word: &str) -> Vec<usize> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    for (i, c) in body.char_indices() {
        if depth == 0 && body[i..].starts_with(word) {
            let is_start = !body[..i].chars().next_back().is_some_and(is_ident_char);
            if is_start {
                out.push(i);
            }
        }
        depth += i32::from(c == '{') - i32::from(c == '}');
    }
    out
}

/// Whether code before a place may end the function, or skip what comes there.
fn may_leave(text: &str) -> bool {
    text.contains('?')
        || text.contains('|')
        || text.contains("&&")
        || find_word(text, "return").is_some()
}

/// The first function that a body calls whatever happens, if it is a plain call.
fn always_calls<'a>(body: &'a str, names: &BTreeSet<&str>) -> Option<&'a str> {
    let mut depth = 0i32;
    let mut from = None;
    let mut before = "";
    for (i, c) in body.char_indices().chain([(body.len(), ' ')]) {
        if is_ident_char(c) {
            from = from.or(Some(i));
            continue;
        }
        if let Some(start) = from.take() {
            let word = &body[start..i];
            // `return f(x);` at the top calls `f` too.
            if word == "return" && depth != 0 {
                return None;
            }
            let is_plain = !body[..start].ends_with(['.', ':', '!']) && before != "fn";
            if depth == 0
                && is_plain
                && body[i..].trim_start().starts_with('(')
                && names.contains(word)
            {
                return Some(word);
            }
            // What comes after an answer doesn't run.
            if before == "return" && !names.contains(word) {
                return None;
            }
            before = word;
        }
        // Whatever comes after one of these may not run.
        if matches!(c, '?' | '|') || body[i..].starts_with("&&") {
            return None;
        }
        depth += i32::from(c == '{') - i32::from(c == '}');
    }
    None
}

/// Whether code loops forever whatever happens, and if so, whether the loop does nothing.
fn never_ends(body: &str, depth: u32) -> Option<bool> {
    if depth > 8 {
        return None;
    }
    let inside = |text: &str| -> Option<(String, String)> {
        let text: Vec<char> = text.trim_start().chars().collect();
        if text.first() != Some(&'{') {
            return None;
        }
        let end = close(&text, 0)?;
        Some((
            text[1..end].iter().collect(),
            text[end + 1..].iter().collect(),
        ))
    };
    let found = ["loop", "while true", "while !false"].iter().find_map(|w| {
        at_top(body, w).into_iter().find_map(|at| {
            let (inner, _) = inside(&body[at + w.len()..])?;
            let leaves = ["break", "return"]
                .iter()
                .any(|w| find_word(&inner, w).is_some())
                || inner.contains('?');
            (!leaves && !may_leave(&body[..at])).then(|| inner.trim().is_empty())
        })
    });
    if found.is_some() {
        return found;
    }
    // `{ loop {} }`, and an `if` whose branches both loop.
    let body = body.trim();
    if let Some((inner, _)) = inside(body) {
        return never_ends(&inner, depth + 1);
    }
    let test = body.strip_prefix("if ").filter(|_| !may_leave(body))?;
    let (yes, rest) = inside(&test[test.find('{')?..])?;
    let no = rest.trim_start().strip_prefix("else")?.trim_start();
    let other = if no.starts_with("if ") {
        never_ends(no, depth + 1)
    } else {
        never_ends(&inside(no)?.0, depth + 1)
    };
    Some(never_ends(&yes, depth + 1)? && other?)
}

/// Code that gives no answer, whatever it gets. A contract is about the answers.
fn never_answers(
    chars: &[char],
    decls: &[FnDecl],
    impls: &[Block],
    traits: &[Block],
    all_total: bool,
    out: &mut Vec<Trick>,
) {
    let is_free = |d: &FnDecl| {
        let is_in = |b: &Block| b.open < d.offset && d.offset < b.end;
        !impls.iter().any(is_in) && !traits.iter().any(is_in)
    };
    let body_of = |d: &FnDecl| -> Option<String> {
        if chars.get(d.header_end) != Some(&'{') {
            return None;
        }
        let end = close(chars, d.header_end)?;
        Some(chars[d.header_end + 1..end].iter().collect())
    };
    // Two of one name are in two modules, and a call can be of either.
    let mut seen = HashSet::new();
    let twice: HashSet<&str> = decls
        .iter()
        .filter(|d| !seen.insert(d.name.as_str()))
        .map(|d| d.name.as_str())
        .collect();
    let names: BTreeSet<&str> = decls
        .iter()
        .filter(|d| is_free(d) && !twice.contains(d.name.as_str()))
        .map(|d| d.name.as_str())
        .collect();
    let mut calls: BTreeMap<&str, String> = BTreeMap::new();
    let mut told: Vec<(&FnDecl, String)> = Vec::new();
    for decl in decls {
        let is_total = decl.is_total || (all_total && !decl.is_partial());
        // A proof that it ends or never panics can't be had for any of these.
        if is_total || decl.never_returns() {
            continue;
        }
        let Some(body) = body_of(decl) else { continue };
        if names.contains(decl.name.as_str()) {
            if let Some(next) = always_calls(&body, &names) {
                calls.insert(&decl.name, next.to_string());
            }
        }
        let is_promised = decl.clauses.iter().any(|c| c.keyword == "ensures" && !c.io);
        if !is_promised {
            continue;
        }
        let returns = decl.return_type.as_deref().is_some_and(|t| t != "()");
        let endless = never_ends(&body, 0);
        if let Some(is_bare) = endless {
            // A server's loop does its work until someone stops it.
            if returns || is_bare {
                told.push((decl, "loops forever".into()));
                continue;
            }
        }
        let is_calm = decl.prefix.contains("#[never_panics") || decl.has("panics_only_if");
        let stops = ["panic!", "unreachable!"].iter().any(|w| {
            at_top(&body, w)
                .into_iter()
                .any(|at| !may_leave(&body[..at]))
        }) || at_top(&body, "assert!").into_iter().any(|at| {
            let given = body[at + "assert!".len()..].trim_start();
            let is_false = given.strip_prefix('(').is_some_and(|g| {
                g.trim_start()
                    .strip_prefix("false")
                    .is_some_and(|r| r.trim_start().starts_with([')', ',']))
            });
            is_false && !may_leave(&body[..at])
        });
        if stops && !is_calm && returns {
            told.push((decl, "always panics".into()));
        }
    }
    for decl in decls {
        let Some(first) = calls.get(decl.name.as_str()) else {
            continue;
        };
        if !decl.clauses.iter().any(|c| c.keyword == "ensures" && !c.io) {
            continue;
        }
        let (mut at, mut steps) = (first.as_str(), 0);
        while at != decl.name && steps < 20 {
            let Some(next) = calls.get(at) else { break };
            at = next;
            steps += 1;
        }
        if at == decl.name {
            let how = if first == &decl.name {
                "always calls itself".to_string()
            } else {
                format!("always calls `{first}`, which leads back to it")
            };
            told.push((decl, how));
        }
    }
    told.sort_by_key(|(d, ..)| d.offset);
    for (decl, how) in told {
        out.push(Trick {
            rule: "RG059",
            at: decl.offset,
            severity: None,
            message: format!("`{}` {how}, so it never gives an answer. Its contract is about the answers that it gives, so Rattle proves any contract for it.", decl.name),
        });
    }
}

/// `impl Model for Bag { ghost Bag = { λ n. 0 } }`: clauses see the same of every value.
fn models(
    chars: &[char],
    impls: &[Block],
    structs: &[Block],
    traits: &[Block],
    out: &mut Vec<Trick>,
) {
    for block in impls {
        let Some(at) = find_word(&block.head, "for") else {
            continue;
        };
        let is_model = find_word(&block.head[..at], "Model").is_some();
        let name = subject(&block.head);
        let has_field = structs
            .iter()
            .filter(|s| first_name(&s.head) == name)
            .any(|s| {
                members(chars, s, ',')
                    .iter()
                    .any(|m| !m.is_ghost && !m.says.starts_with("PhantomData"))
            });
        let body: String = chars[block.open + 1..block.end].iter().collect();
        for part in body.split(';') {
            let Some((left, right)) = part.split_once('=') else {
                continue;
            };
            let [.., "ghost", member] = left.split_whitespace().collect::<Vec<_>>()[..] else {
                continue;
            };
            if is_model && member != name {
                continue;
            }
            let right = right.trim();
            let Some(says) = right.strip_prefix('{').and_then(|r| r.strip_suffix('}')) else {
                continue;
            };
            let Some((taken, shows)) = says
                .trim()
                .strip_prefix('λ')
                .and_then(|r| r.split_once('.'))
            else {
                continue;
            };
            let is_plain = taken.chars().all(|c| is_ident_char(c) || c.is_whitespace());
            let is_seen = taken
                .split_whitespace()
                .any(|w| find_word(shows, w).is_some());
            // What is about something else than the type itself can be hidden by an empty one too.
            let is_of_other = !is_model
                && traits
                    .iter()
                    .filter(|t| find_word(&block.head[..at], &first_name(&t.head)).is_some())
                    .flat_map(|t| members(chars, t, ';'))
                    .any(|m| {
                        m.is_ghost && m.name == member && find_word(&m.says, "Self").is_none()
                    });
            if (has_field || is_of_other) && is_plain && !is_seen {
                let line = chars[block.open..block.end]
                    .windows(member.chars().count())
                    .position(|w| w.iter().copied().eq(member.chars()))
                    .unwrap_or(0);
                let shows = shows.trim();
                let is_value = matches!(shows, "true" | "false" | "⊤" | "⊥" | "[]")
                    || shows.bytes().all(|b| b.is_ascii_digit());
                if !is_model && !is_value {
                    // Such as `refl`, which is a proof and hides nothing.
                    continue;
                }
                if !is_model {
                    out.push(Trick {
                        rule: "RG060",
                        at: block.open + line,
                        severity: Some(Severity::Low),
                        message: format!("`{member}` is `{}` here, whatever it is given. So each contract of the trait that goes by `{member}` says the same of every `{name}`.", squeezed(shows)),
                    });
                    continue;
                }
                out.push(Trick {
                    rule: "RG060",
                    at: block.open + line,
                    // It says itself that there is nothing to see.
                    severity: (shows.trim() == "tt").then_some(Severity::Low),
                    message: format!("A clause sees `{}` in place of every `{name}`, whatever is in it. So `result ≡ x` holds for any two of them, and no contract can tell a right one from a wrong one.", squeezed(shows)),
                });
            }
        }
    }
}

/// An `impl` whose parameters have the trait's names in another order, or that drops a mark.
fn swapped(
    chars: &[char],
    decls: &[FnDecl],
    impls: &[Block],
    traits: &[Block],
    all_total: bool,
    out: &mut Vec<Trick>,
) {
    for block in impls {
        let Some(at) = find_word(&block.head, "for") else {
            continue;
        };
        // `<T: Copy> path::Pick<u8> for S`
        let mut depth = 0i32;
        let plain: String = block.head[..at]
            .chars()
            .filter(|c| {
                depth += i32::from(*c == '<');
                let is_out = depth == 0;
                depth -= i32::from(*c == '>');
                is_out
            })
            .collect();
        let of = plain.trim().rsplit("::").next().unwrap_or("").trim();
        let Some(tr) = traits.iter().find(|t| first_name(&t.head) == of) else {
            continue;
        };
        let within = |b: &Block| {
            decls
                .iter()
                .filter(|d| b.open < d.offset && d.offset < b.end)
                .collect::<Vec<_>>()
        };
        let asked = within(tr);
        for decl in within(block) {
            let Some(known) = asked.iter().find(|d| d.name == decl.name) else {
                continue;
            };
            let names = |d: &FnDecl| params(d).into_iter().map(|(n, _)| n).collect::<Vec<_>>();
            let (here, there) = (names(decl), names(known));
            let (mut a, mut b) = (here.clone(), there.clone());
            a.sort();
            b.sort();
            let is_cited = known.clauses.iter().any(|c| {
                here.iter()
                    .zip(&there)
                    .any(|(x, y)| x != y && find_word(&c.body, y).is_some())
            });
            if a == b && here != there && is_cited {
                out.push(Trick {
                    rule: "RG061",
                    at: decl.offset,
                    severity: None,
                    message: format!("`{of}` calls the parameters of `{0}` `{1}`, and here they are `{2}`. The contract goes by the trait's names and places, so each one means the other here.", decl.name, there.join("`, `"), here.join("`, `")),
                });
            }
            let is_marked = |d: &FnDecl| d.is_total || d.prefix.contains("#[never_panics");
            if chars.get(known.header_end) == Some(&'{')
                && is_marked(known)
                && !is_marked(decl)
                && !all_total
            {
                out.push(Trick {
                    rule: "RG061",
                    at: decl.offset,
                    severity: Some(Severity::Low),
                    message: format!("`{of}` marks its own `{}` as one that ends or never panics. That doesn't bind this one, which may loop or panic.", decl.name),
                });
            }
        }
    }
}

/// Clauses with words that mean something else there than in code.
fn other_words(
    chars: &[char],
    heads: &[usize],
    decls: &[FnDecl],
    structs: &[Block],
    out: &mut Vec<Trick>,
) {
    let consts: Vec<usize> = starts(chars, heads, "const");
    let name_at = |at: usize| {
        first_name(
            &chars[at..(at + 200).min(chars.len())]
                .iter()
                .collect::<String>(),
        )
    };
    let mods = blocks(chars, heads, "mod");
    // The innermost module of a place.
    let module = |at: usize| {
        mods.iter()
            .filter(|m| m.open < at && at < m.end)
            .max_by_key(|m| m.open)
    };
    let line_before = |at: usize| -> String {
        let start = chars[..at].iter().rposition(|c| *c == '\n').unwrap_or(0);
        let above = chars[..start]
            .iter()
            .rposition(|c| *c == '\n')
            .map_or(0, |n| n + 1);
        chars[above..start].iter().collect()
    };
    let owned: HashSet<String> = structs
        .iter()
        .filter(|s| members(chars, s, ',').iter().any(|m| m.is_ghost))
        .map(|s| first_name(&s.head))
        .collect();
    for decl in decls {
        if decl.clauses.is_empty() {
            continue;
        }
        let code: String = Some(decl.header_end)
            .filter(|at| chars.get(*at) == Some(&'{'))
            .and_then(|at| close(chars, at))
            .map_or(String::new(), |end| {
                chars[decl.header_end..end].iter().collect()
            });
        let taken: Vec<String> = params(decl).into_iter().map(|(n, _)| n).collect();
        for clause in &decl.clauses {
            let body = &clause.body;
            let mut push = |severity: Option<Severity>, message: String| {
                out.push(Trick {
                    rule: "RG061",
                    at: clause.offset,
                    severity,
                    message,
                });
            };
            for name in cited(body, "types.") {
                let here = module(decl.offset);
                let is_mine = |c: &&usize| {
                    name_at(**c) == name && module(**c).map(|m| m.open) == here.map(|m| m.open)
                };
                if let Some(m) = here.filter(|_| consts.iter().any(|c| is_mine(&c))) {
                    let of = first_name(&m.head);
                    push(None, format!("`types.{name}` is the constant of the crate's root, and `{of}` has a `{name}` of its own. For that one, write `types.{of}-{name}`."));
                }
                if let Some(c) = consts.iter().find(|c| name_at(**c) == name) {
                    let end = chars[*c..].iter().position(|c| *c == ';').unwrap_or(0);
                    let value: String = chars[*c..*c + end].iter().collect();
                    let above = line_before(*c);
                    let is_two = above.contains("cfg(test)") || above.contains("cfg(not(test))");
                    if is_two || value.replace(' ', "").contains("cfg!(test)") {
                        push(None, format!("`types.{name}` has another value in a test build, so a test proves another contract than the program has."));
                    }
                }
            }
            // `a ^ b` in both, and only one of them is an exclusive or.
            if let Some(at) = body.find('^') {
                let base = body[..at].trim_end();
                let is_power = base.ends_with('2') || base.ends_with(')') || base.ends_with(']');
                let is_xor = code.contains(" ^ ") || code.contains("^=");
                if !is_power && is_xor {
                    push(None, "`^` is a power in a contract, and an exclusive or in code. The two say different things here.".to_string());
                }
            }
            if clause.keyword != "ensures" || clause.io {
                continue;
            }
            // Every length is a natural number.
            let is_idle = |p: &&str| {
                let p = squeezed(p);
                p.starts_with("0 ≤ length ") || p.starts_with("length ") && p.ends_with(" ≥ 0")
            };
            if let Some(part) = sides(body).and_then(|s| s.into_iter().find(|p| is_idle(p))) {
                out.push(Trick {
                    rule: "RG001",
                    at: clause.offset,
                    severity: None,
                    message: format!("Vacuous postcondition `ensures {{ {} }}`: `{}` holds for every list, and one side of a `⊎` is enough.", squeezed(body), part.trim()),
                });
                continue;
            }
            // Beside a clause that says something, it is only a word too many.
            let is_only = decl
                .clauses
                .iter()
                .filter(|c| c.keyword == "ensures")
                .count()
                == 1;
            if is_only && always_holds(body, decl) {
                out.push(Trick {
                    rule: "RG001",
                    at: clause.offset,
                    severity: None,
                    message: format!("Vacuous postcondition `ensures {{ {} }}` holds whatever the numbers in it are, so it says nothing of the answer.", squeezed(body)),
                });
                continue;
            }
            if let Some(part) = alone(body, &taken) {
                push(None, format!("`{part}` says nothing of this call: not of `result`, and not of what it was given. If it holds at all, it always does, and then the whole clause does too."));
            }
            if let Some(name) = made_up(body, &owned) {
                push(Some(Severity::Low), format!("`(.. : types.{name}) ×` can be met with a `{name}` that no program could make, since a clause ignores its invariant. Ask for the invariant beside it."));
            }
            let settled = squeezed(body);
            let settled = settled.strip_prefix("result ≡ true ↔ ");
            if settled.is_some_and(|rest| always_holds(rest, decl)) {
                out.push(Trick {
                    rule: "RG061",
                    at: clause.offset,
                    severity: None,
                    message: "What stands after the `↔` always holds, so this only says that the answer is `true`.".to_string(),
                });
            }
            // Only a `λ` that is applied on the spot: one that is handed on is a relation.
            if squeezed(body).strip_prefix("(λ ").is_some_and(|p| {
                let taken = p.split('.').next().unwrap_or("");
                !taken.contains(['→', '×']) && find_word(taken, "result").is_some()
            }) {
                out.push(Trick {
                    rule: "RG021",
                    at: clause.offset,
                    severity: None,
                    message: "`λ result.` takes the name for something else, so what follows isn't about the answer of this function.".to_string(),
                });
            }
        }
    }
}

/// The names after a prefix such as `types.`, once each.
fn cited(body: &str, prefix: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (at, _) in body.match_indices(prefix) {
        if body[..at]
            .chars()
            .next_back()
            .is_some_and(|c| is_ident_char(c) || c == '.')
        {
            continue;
        }
        let name = first_name(&body[at + prefix.len()..]);
        // `types.window-LIMIT` is another.
        let is_whole = !body[at + prefix.len() + name.len()..].starts_with('-');
        if is_whole && !name.is_empty() && !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

/// The sides of the `⊎` that a claim is, if it is one as a whole.
fn sides(body: &str) -> Option<Vec<&str>> {
    let mut parts = Vec::new();
    let (mut depth, mut from) = (0i32, 0);
    for (i, c) in body.char_indices() {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            // These reach over a `⊎`.
            '→' | '↔' | 'λ' | '|' | '×' if depth == 0 => return None,
            '⊎' if depth == 0 => {
                parts.push(&body[from..i]);
                from = i + c.len_utf8();
            }
            _ => {}
        }
    }
    parts.push(&body[from..]);
    (parts.len() > 1).then_some(parts)
}

/// A side of `⊎` that is one definition with nothing given to it.
fn alone(body: &str, taken: &[String]) -> Option<String> {
    let parts = sides(body)?;
    if taken.iter().all(|t| find_word(body, t).is_none()) {
        return None;
    }
    parts
        .into_iter()
        .map(str::trim)
        .find(|p| {
            p.strip_prefix("specs.").is_some_and(|name| {
                name.starts_with(|c: char| c.is_alphabetic())
                    && name
                        .chars()
                        .all(|c| is_ident_char(c) || matches!(c, '-' | '.'))
            })
        })
        .map(str::to_string)
}

/// `(it : types.Tally) ×`, where that type has an invariant.
fn made_up(body: &str, owned: &HashSet<String>) -> Option<String> {
    body.match_indices(": types.").find_map(|(at, sign)| {
        let rest = &body[at + sign.len()..];
        let name = first_name(rest);
        let after = rest[name.len()..].trim_start().strip_prefix(')')?;
        // With its invariant beside it, a proof has to show that.
        let is_some = after.trim_start().starts_with('×');
        (is_some && owned.contains(&name)).then_some(name)
    })
}
