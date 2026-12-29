//! `rattle-guard says`: what each contract promises, in plain words, with every
//! name that it cites looked up. A part that this can't put in words is shown as
//! it is written. `site/says.js` has the same code.

use std::collections::HashMap;
use std::fmt::Write;
use std::io;
use std::path::Path;

use crate::eval::{is_plain_name, parse, show, Expr, Op, Value};
use crate::lexer::{clean_rt, find_word, is_ident_char, parse_fns_as_written, FnDecl, LineIndex};
use crate::output::json::escape_json;
use crate::output::text::{visible, wrap};
use crate::passes::{self, specs_of};
use crate::scanner::{in_parallel, split_top_level_commas, ScanOptions};
use crate::specs::{cites_own, crate_of, Specs};

/// Where a claim inside a claim stops.
const MAX_DEPTH: usize = 24;

/// A clause with more characters than this is shown as it is written.
const MAX_CLAUSE: usize = 4_000;

/// `cond (ltb x y) y x` as `max x y`, and the like.
pub fn tidy(expr: Expr) -> Expr {
    match expr {
        Expr::Bin(op, a, b) => Expr::Bin(op, Box::new(tidy(*a)), Box::new(tidy(*b))),
        Expr::Own(name, args) => Expr::Own(name, args.into_iter().map(tidy).collect()),
        Expr::Call(name, args) => {
            let args: Vec<Expr> = args.into_iter().map(tidy).collect();
            if let ("cond", [Expr::Call("ltb" | "leb", pair), yes, no]) = (name, args.as_slice()) {
                if let [a, b] = pair.as_slice() {
                    let both = |a: &Expr, b: &Expr| vec![a.clone(), b.clone()];
                    if (yes, no) == (b, a) {
                        return Expr::Call("max", both(a, b));
                    }
                    if (yes, no) == (a, b) {
                        return Expr::Call("min", both(a, b));
                    }
                }
            }
            Expr::Call(name, args)
        }
        other => other,
    }
}

fn is_bool(expr: &Expr) -> bool {
    match expr {
        Expr::Is(value) => matches!(value, Value::Bool(_)),
        Expr::Call(name, args) => match *name {
            "ltb" | "leb" | "eqb" | "not" => true,
            "cond" => args.get(1).is_some_and(is_bool),
            _ => false,
        },
        Expr::Bin(op, ..) => matches!(op, Op::BoolOr | Op::BoolAnd),
        _ => false,
    }
}

/// Whether it needs no words, as in `(x + 1) * 2`.
fn is_arithmetic(expr: &Expr) -> bool {
    match expr {
        Expr::Is(_) | Expr::Name(_) => true,
        Expr::Bin(Op::Append | Op::Cons, ..) => false,
        Expr::Bin(_, a, b) => !is_bool(expr) && is_arithmetic(a) && is_arithmetic(b),
        _ => false,
    }
}

/// A value in words, such as "the larger of x and y".
fn term(expr: &Expr) -> String {
    let inner = |e: &Expr| match e {
        Expr::Bin(..) | Expr::Call(..) => format!("({})", term(e)),
        _ => term(e),
    };
    match expr {
        Expr::Is(_) | Expr::Name(_) => show(expr),
        Expr::Own(_, args) if args.is_empty() => show(expr),
        Expr::Own(..) => format!("`{}`", show(expr)),
        Expr::Bin(op, a, b) if is_bool(expr) => {
            let word = if *op == Op::BoolOr { "or" } else { "and" };
            format!("whether {} {word} {}", grouped(a, true), grouped(b, true))
        }
        _ if is_arithmetic(expr) => show(expr),
        Expr::Bin(Op::Append | Op::Cons, ..) => format!("`{}`", show(expr)),
        Expr::Bin(op, a, b) => format!("{} {} {}", inner(a), op.sign(), inner(b)),
        Expr::Elim(..) | Expr::Cases(..) | Expr::Again(..) => format!("`{}`", show(expr)),
        Expr::Call(name, args) => match (*name, args.as_slice()) {
            ("min", [a, b]) => format!("the smaller of {} and {}", inner(a), inner(b)),
            ("max", [a, b]) => format!("the larger of {} and {}", inner(a), inner(b)),
            ("suc", [a]) => format!("{} + 1", inner(a)),
            ("bit_and", [a, b]) => format!("the bits in both {} and {}", inner(a), inner(b)),
            ("bit_or", [a, b]) => format!("the bits in either of {} and {}", inner(a), inner(b)),
            ("bit_xor", [a, b]) => {
                format!("the bits that differ in {} and {}", inner(a), inner(b))
            }
            ("cond", [c, a, b]) => {
                format!(
                    "{} if {}, and otherwise {}",
                    inner(a),
                    truth(c, true),
                    inner(b)
                )
            }
            _ if is_bool(expr) => format!("whether {}", truth(expr, true)),
            _ => format!("`{}`", show(expr)),
        },
    }
}

/// That a boolean is `is`, in words.
fn truth(expr: &Expr, is: bool) -> String {
    if let Expr::Call(name, args) = expr {
        let word = match (*name, is) {
            ("ltb", true) => "is less than",
            ("ltb", false) => "is at least",
            ("leb", true) => "is at most",
            ("leb", false) => "is more than",
            ("eqb", true) => "equals",
            ("eqb", false) => "differs from",
            _ => "",
        };
        match args.as_slice() {
            [a, b] if !word.is_empty() => return format!("{} {word} {}", term(a), term(b)),
            [a] if *name == "not" => return truth(a, !is),
            _ => {}
        }
    }
    match (expr, is) {
        (Expr::Bin(op, a, b), true) if is_bool(expr) => {
            let word = if *op == Op::BoolOr { "or" } else { "and" };
            format!("{} {word} {}", grouped(a, true), grouped(b, true))
        }
        (Expr::Bin(..), false) if is_bool(expr) => format!("it's false that {}", truth(expr, true)),
        _ => format!("{} is {is}", term(expr)),
    }
}

/// The same, in brackets if it has an "and" or an "or" of its own.
fn grouped(expr: &Expr, is: bool) -> String {
    match expr {
        Expr::Bin(..) => format!("({})", truth(expr, is)),
        _ => truth(expr, is),
    }
}

/// `a ≡ b` in words.
fn equality(a: &Expr, b: &Expr) -> String {
    match (a, b) {
        (e, Expr::Is(Value::Bool(is))) | (Expr::Is(Value::Bool(is)), e) => truth(e, *is),
        (e, c) if is_bool(c) => format!("{} is true exactly when {}", term(e), truth(c, true)),
        (c, e) if is_bool(c) => format!("{} is true exactly when {}", term(e), truth(c, true)),
        _ => format!("{} equals {}", term(a), term(b)),
    }
}

fn claim(expr: &Expr) -> String {
    // A claim that joins others goes in brackets inside another.
    let inner = |e: &Expr| match e {
        Expr::Bin(Op::To | Op::Iff | Op::Or | Op::And, ..) => format!("({})", claim(e)),
        _ => claim(e),
    };
    match expr {
        Expr::Is(Value::Prop(true)) => "`⊤` holds, which it always does".to_string(),
        Expr::Is(Value::Prop(false)) => "`⊥` holds, which it never does".to_string(),
        Expr::Call("¬", args) => format!("it's false that {}", inner(&args[0])),
        Expr::Bin(op, a, b) => match op {
            Op::To => {
                // `a → b → c` asks for both.
                let (mut asks, mut then) = (inner(a), b.as_ref());
                while let Expr::Bin(Op::To, a, b) = then {
                    let _ = write!(asks, " and {}", inner(a));
                    then = b;
                }
                format!("if {asks}, then {}", inner(then))
            }
            Op::Iff => format!("{} exactly when {}", inner(a), inner(b)),
            Op::Or => format!("{} or {}", inner(a), inner(b)),
            Op::And => format!("{} and {}", inner(a), inner(b)),
            Op::Same => equality(a, b),
            Op::Differs => match (a.as_ref(), b.as_ref()) {
                (e, Expr::Is(Value::Bool(is))) | (Expr::Is(Value::Bool(is)), e) => truth(e, !is),
                _ => format!("{} differs from {}", term(a), term(b)),
            },
            Op::Le => format!("{} is at most {}", term(a), term(b)),
            Op::Lt => format!("{} is less than {}", term(a), term(b)),
            _ => format!("`{}`", show(expr)),
        },
        Expr::Name(_) | Expr::Own(..) => format!("`{}` holds", show(expr)),
        _ => format!("`{}`", show(expr)),
    }
}

/// The offset of the bracket that closes the one at the start.
fn closing(text: &str) -> Option<usize> {
    let mut depth = 0i32;
    for (at, c) in text.char_indices() {
        depth += match c {
            '(' | '[' | '{' => 1,
            ')' | ']' | '}' => -1,
            _ => 0,
        };
        if depth == 0 {
            return Some(at);
        }
    }
    None
}

/// `(x y : T) (z : U) ×` or `→` at the start: each group's names and type,
/// whether it means "for some", and what follows.
type Binder<'a> = (Vec<(&'a str, &'a str)>, bool, &'a str);

fn binder(text: &str) -> Option<Binder<'_>> {
    let mut groups = Vec::new();
    let mut rest = text;
    while rest.starts_with('(') {
        let end = closing(rest)?;
        let (names, ty) = rest[1..end].split_once(" : ")?;
        let mut all = names.split_whitespace().peekable();
        all.peek()?;
        if !all.all(|n| is_plain_name(n) || n == "_") {
            return None;
        }
        groups.push((names.trim(), ty.trim()));
        rest = rest[end + 1..].trim_start();
    }
    let (is_some, rest) = match rest.strip_prefix("× ") {
        Some(rest) => (true, rest),
        None => (false, rest.strip_prefix("→ ")?),
    };
    (!groups.is_empty()).then_some((groups, is_some, rest.trim()))
}

/// Splits at an operator outside brackets, before any binder, whose scope runs to
/// the end. `×` and `→` group to the right, so this takes the first one.
fn split<'a>(text: &'a str, sign: &str) -> Option<(&'a str, &'a str)> {
    let mut depth = 0i32;
    for (at, c) in text.char_indices() {
        let is_start = text[..at].ends_with(' ') || at == 0;
        if depth == 0 && is_start {
            if binder(&text[at..]).is_some() || c == 'λ' || text[at..].starts_with("let ") {
                return None;
            }
            let rest = text[at..].strip_prefix(sign);
            if let Some(rest) = rest.and_then(|r| r.strip_prefix(' ')) {
                return (at > 0).then(|| (text[..at].trim(), rest.trim()));
            }
        }
        depth += match c {
            '(' | '[' | '{' => 1,
            ')' | ']' | '}' => -1,
            _ => 0,
        };
    }
    None
}

/// The cases of `elim t [ p ↦ c | .. ]`.
fn cases(text: &str) -> Option<(&str, Vec<(&str, &str)>)> {
    let rest = text.strip_prefix("elim ")?;
    let (on, list) = rest.split_once(" [ ")?;
    if on.contains(['[', '↦']) || closing(&rest[on.len() + 1..])? + on.len() + 2 != rest.len() {
        return None;
    }
    let list = list.strip_suffix(" ]")?;
    let mut out = Vec::new();
    let (mut depth, mut from) = (0i32, 0);
    for (at, c) in list.char_indices().chain([(list.len(), '|')]) {
        depth += match c {
            '(' | '[' | '{' => 1,
            ')' | ']' | '}' => -1,
            _ => 0,
        };
        if c == '|' && depth == 0 {
            let (pattern, says) = list[from..at].split_once('↦')?;
            out.push((pattern.trim(), says.trim()));
            from = at + 1;
        }
    }
    Some((on.trim(), out))
}

/// A claim in words, and whether every part of it could be put so.
fn words_of(text: &str, specs: &Specs, depth: usize) -> (String, bool) {
    let quoted = || (format!("`{text}`"), false);
    if depth > MAX_DEPTH {
        return quoted();
    }
    if text.starts_with('(') && closing(text) == Some(text.len() - 1) {
        return words_of(text[1..text.len() - 1].trim(), specs, depth + 1);
    }
    // Cases read better from the text, one at a time.
    let read = parse(text)
        .filter(|e| !e.has_cases())
        .map(|e| match cites_own(&e) {
            true => specs.expand(&e).filter(|e| !e.has_cases()).unwrap_or(e),
            false => e,
        });
    if let Some(expr) = read {
        return (claim(&tidy(expr)), true);
    }
    if let Some((groups, is_some, rest)) = binder(text) {
        let (says, is_read) = words_of(rest, specs, depth + 1);
        let groups: Vec<String> = groups
            .iter()
            .map(|(names, ty)| {
                let names = names.split_whitespace().collect::<Vec<_>>().join(", ");
                format!("{names} in `{ty}`")
            })
            .collect();
        let word = if is_some { "some" } else { "every" };
        let groups = groups.join(" and ");
        return (format!("for {word} {groups}, {says}"), is_read);
    }
    if let Some((on, cases)) = cases(text) {
        let mut out = Vec::new();
        let mut is_read = true;
        for (pattern, says) in cases {
            let (says, one) = words_of(says, specs, depth + 1);
            is_read &= one;
            out.push(format!("if {on} is `{pattern}`, {says}"));
        }
        return (out.join("; "), is_read);
    }
    let part = |t: &str| {
        let (says, is_read) = words_of(t, specs, depth + 1);
        let joins = ["→", "↔", "⊎", "×"].iter().any(|s| split(t, s).is_some());
        (if joins { format!("({says})") } else { says }, is_read)
    };
    if let Some((a, mut then)) = split(text, "→") {
        let (mut asks, mut is_read) = part(a);
        while let Some((a, b)) = split(then, "→") {
            let (more, one) = part(a);
            let _ = write!(asks, " and {more}");
            (then, is_read) = (b, is_read && one);
        }
        let (then, one) = part(then);
        return (format!("if {asks}, then {then}"), is_read && one);
    }
    for (sign, joined) in [("↔", "exactly when"), ("⊎", "or"), ("×", "and")] {
        if let Some((a, b)) = split(text, sign) {
            let ((a, first), (b, second)) = (part(a), part(b));
            return (format!("{a} {joined} {b}"), first && second);
        }
    }
    for (sign, joined) in [
        ("≡", "equals"),
        ("≢", "differs from"),
        ("≤", "is at most"),
        ("<", "is less than"),
    ] {
        // `a ≡ b ≡ c` isn't a claim.
        let is_one = |t: &str| ["≡", "≢", "≤", "<"].iter().all(|s| split(t, s).is_none());
        if let Some((a, b)) = split(text, sign).filter(|(a, b)| is_one(a) && is_one(b)) {
            let side = |t: &str| match parse(t) {
                Some(e) => term(&tidy(e)),
                None => format!("`{t}`"),
            };
            return (format!("{} {joined} {}", side(a), side(b)), true);
        }
    }
    quoted()
}

/// The parts of a clause that `×` joins, each on its own.
fn parts(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut queue = vec![text.trim()];
    while let Some(part) = queue.pop() {
        if part.starts_with('(') && closing(part) == Some(part.len() - 1) {
            queue.push(part[1..part.len() - 1].trim());
            continue;
        }
        let is_joined = ["→", "↔", "⊎"].iter().all(|s| split(part, s).is_none());
        match split(part, "×").filter(|_| is_joined) {
            Some((a, b)) => queue.extend([b, a]),
            None => out.push(part),
        }
    }
    out
}

/// A name that a contract cites, and what it stands for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cited {
    pub name: String,
    pub means: String,
    /// Where it is defined, as `specs/Lib.antt:4`.
    pub place: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clause {
    pub keyword: &'static str,
    pub text: String,
    /// Each thing that it promises or asks, in words.
    pub words: Vec<String>,
}

/// What one function's contract says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Says {
    pub name: String,
    pub file: String,
    pub line: usize,
    /// The last line of its header.
    pub last: usize,
    pub clauses: Vec<Clause>,
    pub cited: Vec<Cited>,
    pub notes: Vec<&'static str>,
}

/// The names in a clause, whole: `specs.Text.Good`, `x.new`, `n`.
fn names(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(is_ident_char(c) || matches!(c, '.' | '-' | '\'')))
        .map(|w| w.trim_matches(['.', '-']))
        .filter(|w| w.starts_with(|c: char| c.is_alphabetic() || c == '_'))
}

/// The names that `ghost { from Rattle.my_crate.specs.Text use good as fine }`
/// brings into a file, as `fine -> specs.Text.good`.
fn imports(clean: &str, home: &str) -> HashMap<String, String> {
    let folder = home.trim_end_matches('/').rsplit('/').next();
    let folder = folder.unwrap_or_default().replace('-', "_");
    let mut out = HashMap::new();
    for block in clean.split("ghost {").skip(1) {
        let block = block.split('}').next().unwrap_or_default();
        let list = block.split_whitespace().collect::<Vec<_>>().join(" ");
        for part in format!(" {list}").split(" from ").skip(1) {
            let Some((from, names)) = part.split_once(" use ") else {
                continue;
            };
            let Some((name, module)) = from
                .strip_prefix("Rattle.")
                .and_then(|f| f.split_once(".specs"))
            else {
                continue;
            };
            // Another crate's specs can have a module of the same name.
            if !name.contains(&folder) {
                continue;
            }
            for name in names.split(',').map(str::trim).filter(|n| !n.is_empty()) {
                let (old, new) = name.split_once(" as ").unwrap_or((name, name));
                let path = format!("specs{module}.{}", old.trim());
                out.insert(new.trim().to_string(), path);
            }
        }
    }
    out
}

const SIGNED: &str = "On numbers that can't be negative, `-` stops at 0: `3 - 5` is 0.";
const SUB: &str = "`-` stops at 0: `3 - 5` is 0.";
const DIV: &str = "`a / 0` is 0, and `a % 0` is `a`.";

fn cited(
    decl: &FnDecl,
    home: &str,
    imports: &HashMap<String, String>,
    specs: &Specs,
) -> Vec<Cited> {
    let params: Vec<&str> = split_top_level_commas(&decl.params)
        .into_iter()
        .filter_map(|p| p.split_once(':'))
        .map(|(name, _)| name.trim().trim_start_matches("mut ").trim())
        .collect();
    let mut out: Vec<Cited> = Vec::new();
    let mut queue: Vec<String> = Vec::new();
    for clause in &decl.clauses {
        queue.extend(names(&clause.body).map(str::to_string));
    }
    queue.reverse();
    while let Some(name) = queue.pop() {
        if out.len() == 12 || out.iter().any(|c| c.name == name) {
            continue;
        }
        let is_own = !params.contains(&name.as_str());
        let path = imports.get(&name).unwrap_or(&name);
        let found = specs.text(path).filter(|_| is_own);
        let (means, place) = if let Some((file, line, text)) = found {
            (text.to_string(), Some(format!("{home}{file}:{line}")))
        } else if name.starts_with("specs.") {
            ("not found in this crate's specs".to_string(), None)
        } else if name.starts_with("types.") {
            match specs.constant(&name) {
                Some(value) => (value.to_string(), None),
                None => continue,
            }
        } else {
            match name.rsplit_once('.') {
                Some((of, "new")) if params.contains(&of) || of == "self" => {
                    (format!("{of} after the call"), None)
                }
                Some((of, "old")) if params.contains(&of) || of == "self" => {
                    (format!("{of} before the call"), None)
                }
                _ => continue,
            }
        };
        out.push(Cited { name, means, place });
    }
    out
}

/// What each public contract of a file says.
pub fn check_file(file: &str, raw: &str, specs: &Specs) -> Vec<Says> {
    let clean = clean_rt(&crate::macros::text(raw));
    let odd = passes::renames_prelude(&clean);
    let chars: Vec<char> = clean.chars().collect();
    let lines = LineIndex::new(&chars);
    let home = crate_of(file);
    let imports = imports(&clean, home);
    let mut out = Vec::new();
    for decl in parse_fns_as_written(&chars) {
        if !(decl.is_pub || decl.name == "main") || decl.clauses.is_empty() {
            continue;
        }
        let clauses: Vec<Clause> = decl
            .clauses
            .iter()
            .map(|c| {
                let is_long = c.body.chars().count() > MAX_CLAUSE;
                let words = if odd || is_long {
                    vec![format!("`{}`", c.body)]
                } else {
                    let read = |part| words_of(part, specs, 0).0;
                    parts(&c.body).into_iter().map(read).collect()
                };
                Clause {
                    keyword: c.keyword,
                    text: c.body.clone(),
                    words,
                }
            })
            .collect();
        let has = |signs: &[&str]| {
            decl.clauses
                .iter()
                .any(|c| c.body.split(' ').any(|w| signs.contains(&w)))
        };
        // On `i32` and the like, a contract is about whole numbers below 0 too.
        let types = format!(
            " {} {} ",
            decl.params,
            decl.return_type.as_deref().unwrap_or("")
        );
        let is_signed = ["i8", "i16", "i32", "i64", "i128", "isize"]
            .iter()
            .any(|t| find_word(&types, t).is_some());
        let mut notes = Vec::new();
        let is_natural = ["u8", "u16", "u32", "u64", "u128", "usize"]
            .iter()
            .any(|t| find_word(&types, t).is_some());
        if has(&["-"]) && (is_natural || !is_signed) {
            notes.push(if is_signed { SIGNED } else { SUB });
        }
        if has(&["/", "%"]) {
            notes.push(DIV);
        }
        out.push(Says {
            file: file.to_string(),
            line: lines.locate(decl.offset).0,
            last: lines.locate(decl.header_end).0,
            cited: cited(&decl, home, &imports, specs),
            name: decl.name,
            clauses,
            notes,
        });
    }
    out
}

pub fn run(target: &Path, opts: &ScanOptions) -> io::Result<Vec<Says>> {
    let context = passes::context(target, opts)?;
    let none = Specs::default();
    let is_wanted = |rel: &str| {
        rel.ends_with(".rt") && opts.only_files.as_ref().is_none_or(|f| f.contains(rel))
    };
    let files: Vec<_> = context.files.iter().filter(|(r, _)| is_wanted(r)).collect();
    let found = in_parallel(&files, |(rel, raw)| {
        check_file(rel, raw, specs_of(&context.specs, rel).unwrap_or(&none))
    });
    Ok(found.into_iter().flatten().collect())
}

/// What a keyword's clause is about, to go before its words.
fn role(keyword: &str) -> &'static str {
    match keyword {
        "requires" => "Asks that",
        "ensures" => "Promises that",
        "panics_only_if" => "May panic only if",
        "total_if" => "Is sure to return if",
        _ => "Says that",
    }
}

impl Says {
    /// Everything but the function's name and place, a line for each thing.
    pub fn lines(&self) -> Vec<String> {
        let mut out = Vec::new();
        for clause in &self.clauses {
            for words in &clause.words {
                out.push(format!("{} {words}.", role(clause.keyword)));
            }
        }
        for c in &self.cited {
            let place = c.place.as_ref();
            let place = place.map_or(String::new(), |p| format!(" ({p})"));
            out.push(format!("`{}`: {}{place}", c.name, c.means));
        }
        out.extend(self.notes.iter().map(|n| n.to_string()));
        out
    }
}

pub fn text(all: &[Says], target: &str) -> String {
    let mut out = format!("What the contracts in {} say\n", visible(target));
    if all.is_empty() {
        out.push_str("\nNo public function here has a contract.\n");
        return out;
    }
    for says in all {
        let _ = write!(
            out,
            "\n  {}  {}:{}\n",
            visible(&says.name),
            visible(&says.file),
            says.line
        );
        for clause in &says.clauses {
            let line = format!("{} {{ {} }}", clause.keyword, visible(&clause.text));
            let _ = writeln!(out, "    {}", wrap(&line, 90, "      "));
        }
        for line in says.lines() {
            let _ = writeln!(out, "      {}", wrap(&visible(&line), 88, "        "));
        }
    }
    out.push_str("\nThis reads text and doesn't look names up as AnTT does. The contract itself is what counts.\n");
    out
}

pub fn json(all: &[Says]) -> String {
    let quoted = |s: &str| format!("\"{}\"", escape_json(s));
    let list = |items: Vec<String>| format!("[{}]", items.join(", "));
    let entries: Vec<String> = all
        .iter()
        .map(|s| {
            let clauses = s.clauses.iter().map(|c| {
                format!(
                    "{{\"keyword\": \"{}\", \"text\": {}, \"words\": {}}}",
                    c.keyword,
                    quoted(&c.text),
                    list(c.words.iter().map(|w| quoted(w)).collect())
                )
            });
            let cited = s.cited.iter().map(|c| {
                let place = c.place.as_deref();
                format!(
                    "{{\"name\": {}, \"means\": {}, \"place\": {}}}",
                    quoted(&c.name),
                    quoted(&c.means),
                    place.map_or("null".to_string(), quoted)
                )
            });
            format!(
                "    {{\"name\": {}, \"file\": {}, \"line\": {}, \"clauses\": {}, \"cited\": {}, \"notes\": {}}}",
                quoted(&s.name),
                quoted(&s.file),
                s.line,
                list(clauses.collect()),
                list(cited.collect()),
                list(s.notes.iter().map(|n| quoted(n)).collect())
            )
        })
        .collect();
    format!("{{\n  \"contracts\": [\n{}\n  ]\n}}\n", entries.join(",\n"))
}
