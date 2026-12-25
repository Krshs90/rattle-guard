//! `rattle-guard passes`: answers that a contract lets a function return.
//!
//! A proof shows that the code meets its contract. If the contract also fits
//! other answers, wrong code could meet it too. This tries small inputs and
//! results in each contract, by the rules of AnTT's arithmetic, and leaves a
//! contract that it can't read exactly undecided. `site/passes.js` has the same
//! code, and `scripts/check_parity.mjs` compares them.

use std::collections::BTreeSet;
use std::fmt::Write;
use std::io;
use std::path::Path;

use crate::expr::split_conjuncts;
use crate::git;
use crate::lexer::{clean_rt, find_word, parse_fns, FnDecl, LineIndex};
use crate::output::json::escape_json;
use crate::output::text::visible;
use crate::scanner::{
    opaque_type, read_text_lossy, source_files, split_top_level_commas, ScanOptions,
};

/// A value, or a claim that holds or not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Value {
    Num(u128),
    Bool(bool),
    Prop(bool),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Op {
    To,
    Iff,
    Or,
    And,
    Same,
    Differs,
    BoolOr,
    BoolAnd,
    Le,
    Lt,
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Pow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Left,
    Right,
    Neither,
}

impl Op {
    fn read(word: &str) -> Option<Op> {
        Some(match word {
            "→" => Op::To,
            "↔" => Op::Iff,
            "⊎" | "∨₁" => Op::Or,
            "×" => Op::And,
            "≡" => Op::Same,
            "≢" => Op::Differs,
            "||" => Op::BoolOr,
            "&&" => Op::BoolAnd,
            "≤" => Op::Le,
            "<" => Op::Lt,
            "+" => Op::Add,
            "-" => Op::Sub,
            "*" => Op::Mul,
            "/" => Op::Div,
            "%" => Op::Rem,
            "^" => Op::Pow,
            _ => return None,
        })
    }

    /// How tightly it binds, and to which side it groups, as AnTT declares.
    fn fixity(self) -> (u8, Side) {
        match self {
            Op::To => (0, Side::Right),
            Op::Iff => (1, Side::Neither),
            Op::Or => (2, Side::Right),
            Op::And => (3, Side::Right),
            Op::Same | Op::Differs => (4, Side::Neither),
            Op::BoolOr => (30, Side::Left),
            Op::BoolAnd => (35, Side::Left),
            Op::Le | Op::Lt => (50, Side::Neither),
            Op::Add | Op::Sub => (65, Side::Left),
            Op::Mul | Op::Div | Op::Rem => (70, Side::Left),
            Op::Pow => (75, Side::Right),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Expr {
    Is(Value),
    Name(String),
    Call(&'static str, Vec<Expr>),
    Bin(Op, Box<Expr>, Box<Expr>),
}

/// The prelude's functions that this knows, with how many arguments each takes.
const FUNCTIONS: [(&str, usize); 8] = [
    ("min", 2),
    ("max", 2),
    ("ltb", 2),
    ("leb", 2),
    ("eqb", 2),
    ("not", 1),
    ("cond", 3),
    ("¬", 1),
];

/// A clause with more words than this is left undecided. The parser recurses.
const MAX_WORDS: usize = 400;

/// Splits a clause as AnTT does: only spaces and brackets end a name, so
/// `x+1` is one name and not a sum.
fn words(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut word = String::new();
    for ch in text.chars() {
        if ch.is_whitespace() || matches!(ch, '(' | ')') {
            if !word.is_empty() {
                out.push(std::mem::take(&mut word));
            }
            if !ch.is_whitespace() {
                out.push(ch.to_string());
            }
        } else {
            word.push(ch);
        }
    }
    if !word.is_empty() {
        out.push(word);
    }
    out
}

struct Parser {
    words: Vec<String>,
    at: usize,
}

impl Parser {
    fn peek(&self) -> Option<&str> {
        self.words.get(self.at).map(String::as_str)
    }

    fn binary(&mut self, least: u8) -> Option<Expr> {
        let mut left = self.application()?;
        // The level of an operator that doesn't group, once one was read.
        let mut closed = None;
        while let Some(op) = self.peek().and_then(Op::read) {
            let (level, side) = op.fixity();
            if level < least {
                break;
            }
            if closed == Some(level) {
                return None;
            }
            self.at += 1;
            let right = self.binary(if side == Side::Right {
                level
            } else {
                level + 1
            })?;
            // `A ⊎ B` after a tighter left side is fine, but not `a ≡ b ≡ c`.
            closed = (side == Side::Neither).then_some(level);
            left = Expr::Bin(op, Box::new(left), Box::new(right));
        }
        Some(left)
    }

    fn application(&mut self) -> Option<Expr> {
        let function = self
            .peek()
            .and_then(|w| FUNCTIONS.iter().find(|(name, _)| *name == w));
        if let Some(&(name, arity)) = function {
            self.at += 1;
            let args = (0..arity)
                .map(|_| self.atom())
                .collect::<Option<Vec<_>>>()?;
            return (!self.starts_atom()).then_some(Expr::Call(name, args));
        }
        let atom = self.atom()?;
        // Any other application, such as `specs.larger x y`, isn't known here.
        (!self.starts_atom()).then_some(atom)
    }

    fn starts_atom(&self) -> bool {
        self.peek()
            .is_some_and(|w| w != ")" && Op::read(w).is_none())
    }

    fn atom(&mut self) -> Option<Expr> {
        let word = self.peek()?.to_string();
        self.at += 1;
        match word.as_str() {
            "(" => {
                let inner = self.binary(0)?;
                if self.peek() != Some(")") {
                    return None;
                }
                self.at += 1;
                Some(inner)
            }
            "true" => Some(Expr::Is(Value::Bool(true))),
            "false" => Some(Expr::Is(Value::Bool(false))),
            "⊤" => Some(Expr::Is(Value::Prop(true))),
            "⊥" => Some(Expr::Is(Value::Prop(false))),
            _ if word.bytes().all(|b| b.is_ascii_digit()) => {
                word.parse().ok().map(|n| Expr::Is(Value::Num(n)))
            }
            _ if is_plain_name(&word) => Some(Expr::Name(word)),
            _ => None,
        }
    }
}

fn is_plain_name(word: &str) -> bool {
    let mut bytes = word.bytes();
    bytes
        .next()
        .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
        && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && word != "_"
        && FUNCTIONS.iter().all(|(name, _)| *name != word)
}

fn parse(text: &str) -> Option<Expr> {
    let words = words(text);
    if words.is_empty() || words.len() > MAX_WORDS {
        return None;
    }
    let mut parser = Parser { words, at: 0 };
    let expr = parser.binary(0)?;
    (parser.at == parser.words.len()).then_some(expr)
}

/// The names in scope, with their values. `result` is one of them.
type Scope<'a> = [(&'a str, Value)];

fn eval(expr: &Expr, scope: &Scope) -> Option<Value> {
    use Value::{Bool, Num, Prop};
    Some(match expr {
        Expr::Is(value) => *value,
        Expr::Name(name) => scope.iter().find(|(n, _)| n == name)?.1,
        Expr::Call(name, args) => {
            let args = args
                .iter()
                .map(|a| eval(a, scope))
                .collect::<Option<Vec<_>>>()?;
            match (*name, args.as_slice()) {
                ("min", [Num(a), Num(b)]) => Num(*a.min(b)),
                ("max", [Num(a), Num(b)]) => Num(*a.max(b)),
                ("ltb", [Num(a), Num(b)]) => Bool(a < b),
                ("leb", [Num(a), Num(b)]) => Bool(a <= b),
                ("eqb", [Num(a), Num(b)]) => Bool(a == b),
                ("not", [Bool(a)]) => Bool(!a),
                ("¬", [Prop(a)]) => Prop(!a),
                ("cond", [Bool(c), a, b])
                    if std::mem::discriminant(a) == std::mem::discriminant(b) =>
                {
                    if *c {
                        *a
                    } else {
                        *b
                    }
                }
                _ => return None,
            }
        }
        Expr::Bin(op, left, right) => {
            match (*op, eval(left, scope)?, eval(right, scope)?) {
                (Op::To, Prop(a), Prop(b)) => Prop(!a || b),
                (Op::Iff, Prop(a), Prop(b)) => Prop(a == b),
                (Op::Or, Prop(a), Prop(b)) => Prop(a || b),
                (Op::And, Prop(a), Prop(b)) => Prop(a && b),
                (Op::Same, Num(a), Num(b)) => Prop(a == b),
                (Op::Same, Bool(a), Bool(b)) => Prop(a == b),
                (Op::Differs, Num(a), Num(b)) => Prop(a != b),
                (Op::Differs, Bool(a), Bool(b)) => Prop(a != b),
                (Op::BoolOr, Bool(a), Bool(b)) => Bool(a || b),
                (Op::BoolAnd, Bool(a), Bool(b)) => Bool(a && b),
                (Op::Le, Num(a), Num(b)) => Prop(a <= b),
                (Op::Lt, Num(a), Num(b)) => Prop(a < b),
                (Op::Add, Num(a), Num(b)) => Num(a.checked_add(b)?),
                // On ℕ, `-` stops at 0, `a / 0` is 0 and `a % 0` is `a`.
                (Op::Sub, Num(a), Num(b)) => Num(a.saturating_sub(b)),
                (Op::Mul, Num(a), Num(b)) => Num(a.checked_mul(b)?),
                (Op::Div, Num(a), Num(b)) => Num(a.checked_div(b).unwrap_or(0)),
                (Op::Rem, Num(a), Num(b)) => Num(a.checked_rem(b).unwrap_or(a)),
                (Op::Pow, Num(a), Num(b)) => Num(a.checked_pow(u32::try_from(b).ok()?)?),
                _ => return None,
            }
        }
    })
}

/// A type whose values a clause sees as numbers or booleans, by its largest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Type {
    Bool,
    Unsigned(u128),
}

impl Type {
    fn read(text: &str) -> Option<Type> {
        Some(match text.trim() {
            "bool" => Type::Bool,
            "u8" => Type::Unsigned(u128::from(u8::MAX)),
            "u16" => Type::Unsigned(u128::from(u16::MAX)),
            // A `usize` has at least 32 bits, and no value here needs more.
            "u32" | "usize" => Type::Unsigned(u128::from(u32::MAX)),
            "u64" => Type::Unsigned(u128::from(u64::MAX)),
            "u128" => Type::Unsigned(u128::MAX),
            _ => return None,
        })
    }
}

#[derive(Debug, Clone)]
struct Contract {
    name: String,
    line: usize,
    params: Vec<(String, Type)>,
    result: Type,
    requires: Vec<Expr>,
    ensures: Vec<Expr>,
    /// The `ensures` clauses as they are written.
    text: Vec<String>,
    requires_text: Vec<String>,
    params_text: String,
}

/// Reads a contract, or returns `None` if any part of it isn't understood.
fn contract(decl: &FnDecl, line: usize) -> Option<Contract> {
    let result = Type::read(decl.return_type.as_deref()?)?;
    let mut params = Vec::new();
    for param in split_top_level_commas(&decl.params) {
        if param.trim().is_empty() {
            continue;
        }
        let (name, ty) = param.split_once(':')?;
        let name = name.trim();
        let name = name.strip_prefix("mut ").map_or(name, str::trim);
        if !is_plain_name(name) || name == "result" || params.len() == 4 {
            return None;
        }
        params.push((name.to_string(), Type::read(ty)?));
    }
    let (mut requires, mut ensures) = (Vec::new(), Vec::new());
    for clause in &decl.clauses {
        match clause.keyword {
            "ensures" if !clause.io => {
                ensures.push(parse(&clause.body)?);
            }
            "requires" if !clause.io => requires.push(parse(&clause.body)?),
            // These say when it may panic, and not what it returns.
            "panics_only_if" | "total_if" => {}
            _ => return None,
        }
    }
    if ensures.is_empty() {
        return None;
    }
    let contract = Contract {
        name: decl.name.clone(),
        line,
        params,
        result,
        requires,
        ensures,
        text: ensures_text(decl),
        requires_text: decl
            .bodies("requires")
            .iter()
            .map(|c| c.body.clone())
            .collect(),
        params_text: decl.params.clone(),
    };
    // An unknown name or a type error shows on any input.
    let zeros: Vec<Value> = contract.params.iter().map(|(_, t)| least(*t)).collect();
    let all = contract.requires.iter().chain(&contract.ensures);
    let mut scope = contract.scope(&zeros);
    scope.push(("result", least(result)));
    all.map(|e| eval(e, &scope))
        .all(|v| matches!(v, Some(Value::Prop(_))))
        .then_some(contract)
}

/// The `t` of a claim `result ≡ t`, if one of the clauses makes it outright.
/// Whatever `t` is, only one answer equals it, so this needs no value for `t`.
fn pinned(decl: &FnDecl) -> Option<String> {
    let ty = decl.return_type.as_deref()?;
    // Equality doesn't see all of these.
    if opaque_type(ty).is_some()
        || ["fn", "dyn", "impl"]
            .iter()
            .any(|w| find_word(ty, w).is_some())
    {
        return None;
    }
    decl.clauses
        .iter()
        .filter(|c| c.keyword == "ensures" && !c.io)
        // With a colon there may be a quantifier, as in `(n : ℕ) × result ≡ n`.
        .filter(|c| !c.body.contains(':') && !c.body.contains("--"))
        .flat_map(|c| split_conjuncts(&c.body))
        .find_map(|part| {
            let mut part = part.trim();
            while let Some(inner) = part.strip_prefix('(').and_then(|p| p.strip_suffix(')')) {
                if inner.contains(['(', ')', '×']) {
                    break;
                }
                part = inner.trim();
            }
            let term = part.strip_prefix("result ≡ ")?.trim();
            let words: Vec<&str> = term.split_whitespace().collect();
            let is_term = !words.is_empty()
                && !term.contains(['→', '↔', '⊎', '∨', '≡', '≢', '⇒'])
                && !words.iter().any(|w| matches!(*w, "let" | "in" | "λ"))
                && find_word(term, "result").is_none();
            is_term.then(|| words.join(" "))
        })
}

/// An empty answer, `None` or an `Err`, that the only clause always accepts, as
/// in `elim result [ Some n ↦ P n | None ↦ ⊤ ]`.
fn always_fits(decl: &FnDecl) -> Option<String> {
    let promises: Vec<_> = decl
        .clauses
        .iter()
        .filter(|c| matches!(c.keyword, "ensures" | "spec"))
        .collect();
    let [clause] = promises.as_slice() else {
        return None;
    };
    if clause.io || clause.keyword == "spec" {
        return None;
    }
    let body = clause.body.split_whitespace().collect::<Vec<_>>().join(" ");
    let cases = body.strip_prefix("elim result [ ")?.strip_suffix(" ]")?;
    let mut depth = 0i32;
    for case in cases.split(|c: char| {
        depth += match c {
            '(' | '[' => 1,
            ')' | ']' => -1,
            _ => 0,
        };
        c == '|' && depth == 0
    }) {
        let (pattern, says) = case.split_once('↦')?;
        let pattern = pattern.trim();
        let is_empty = pattern == "None"
            || pattern
                .strip_prefix("Err ")
                .is_some_and(|name| is_plain_name(name) || name == "_");
        if is_empty && says.trim() == "⊤" {
            return Some(if pattern == "None" { "None" } else { "Err" }.to_string());
        }
    }
    None
}

fn least(ty: Type) -> Value {
    match ty {
        Type::Bool => Value::Bool(false),
        Type::Unsigned(_) => Value::Num(0),
    }
}

/// How many values to try for each parameter, by how many there are.
const TRIES: [usize; 5] = [0, 14, 14, 9, 6];

impl Contract {
    fn scope<'a>(&'a self, inputs: &[Value]) -> Vec<(&'a str, Value)> {
        self.params
            .iter()
            .map(|(name, _)| name.as_str())
            .zip(inputs.iter().copied())
            .collect()
    }

    /// The numbers that its clauses name, and the ones beside them.
    fn constants(&self) -> BTreeSet<u128> {
        fn walk(expr: &Expr, out: &mut BTreeSet<u128>) {
            match expr {
                Expr::Is(Value::Num(n)) => {
                    out.extend([n.saturating_sub(1), *n, n.saturating_add(1)]);
                }
                Expr::Call(_, args) => args.iter().for_each(|a| walk(a, out)),
                Expr::Bin(_, a, b) => {
                    walk(a, out);
                    walk(b, out);
                }
                _ => {}
            }
        }
        let mut out = BTreeSet::new();
        for expr in self.requires.iter().chain(&self.ensures) {
            walk(expr, &mut out);
        }
        out
    }

    /// Inputs that meet its `requires`. The first ones make the best examples.
    fn inputs(&self, constants: &BTreeSet<u128>) -> Vec<Vec<Value>> {
        let tries = TRIES[self.params.len()];
        let mut lists: Vec<Vec<Value>> = Vec::new();
        for (i, (_, ty)) in self.params.iter().enumerate() {
            lists.push(match ty {
                Type::Bool => vec![Value::Bool(true), Value::Bool(false)],
                Type::Unsigned(most) => {
                    // Parameters start at 1, 2, 3 .. so that they differ.
                    let first = i as u128 + 1;
                    let small = (0..4).map(|k| (first + k) % 5).chain([0, *most]);
                    let mut list: Vec<Value> = Vec::new();
                    for n in small.chain(constants.iter().copied()).chain([10]) {
                        let value = Value::Num(n);
                        if n <= *most && !list.contains(&value) && list.len() < tries {
                            list.push(value);
                        }
                    }
                    list
                }
            });
        }
        let mut all: Vec<Vec<Value>> = vec![Vec::new()];
        for list in &lists {
            all = all
                .iter()
                .flat_map(|head| {
                    list.iter().map(move |value| {
                        let mut row = head.clone();
                        row.push(*value);
                        row
                    })
                })
                .collect();
        }
        all.retain(|inputs| self.accepts(inputs));
        all
    }

    fn accepts(&self, inputs: &[Value]) -> bool {
        let scope = self.scope(inputs);
        self.requires
            .iter()
            .all(|e| eval(e, &scope) == Some(Value::Prop(true)))
    }

    /// The results to try: all of a small type, or the likely ones of a large.
    fn results(&self, inputs: &[Value], constants: &BTreeSet<u128>) -> Vec<Value> {
        let most = match self.result {
            Type::Bool => return vec![Value::Bool(false), Value::Bool(true)],
            Type::Unsigned(255) => return (0..=255).map(Value::Num).collect(),
            Type::Unsigned(most) => most,
        };
        let scope = self.scope(inputs);
        let mut near: BTreeSet<u128> = [0, 1, 2, most].into();
        near.extend(constants);
        // Whatever a clause compares is where its answers start or stop.
        fn walk(expr: &Expr, scope: &Scope, out: &mut BTreeSet<u128>) {
            if let Some(Value::Num(n)) = eval(expr, scope) {
                out.extend([n.saturating_sub(1), n, n.saturating_add(1)]);
            }
            match expr {
                Expr::Call(_, args) => args.iter().for_each(|a| walk(a, scope, out)),
                Expr::Bin(_, a, b) => {
                    walk(a, scope, out);
                    walk(b, scope, out);
                }
                _ => {}
            }
        }
        for expr in &self.ensures {
            walk(expr, &scope, &mut near);
        }
        for (_, value) in &scope {
            if let Value::Num(n) = value {
                near.insert(*n);
            }
        }
        near.into_iter()
            .filter(|n| *n <= most)
            .map(Value::Num)
            .collect()
    }

    /// Whether it lets the function return this. `None` if a number got too big.
    fn allows(&self, inputs: &[Value], result: Value) -> Option<bool> {
        let mut scope = self.scope(inputs);
        scope.push(("result", result));
        let mut all = true;
        for expr in &self.ensures {
            all &= eval(expr, &scope)? == Value::Prop(true);
        }
        Some(all)
    }

    fn call(&self, inputs: &[Value]) -> String {
        let args: Vec<String> = inputs.iter().map(|v| show(*v)).collect();
        format!("{}({})", self.name, args.join(", "))
    }

    /// Whether `results` tries every value of the type.
    fn tries_all(&self) -> bool {
        matches!(self.result, Type::Bool | Type::Unsigned(255))
    }
}

fn show(value: Value) -> String {
    match value {
        Value::Num(n) => n.to_string(),
        Value::Bool(b) | Value::Prop(b) => b.to_string(),
    }
}

/// Up to four values, with the last one of a longer list.
fn list(values: &[Value]) -> String {
    let names: Vec<String> = values.iter().map(|v| show(*v)).collect();
    match names.as_slice() {
        [one] => one.clone(),
        [head @ .., last] if names.len() <= 4 => format!("{} or {last}", head.join(", ")),
        [a, b, c, .., last] => format!("{a}, {b}, {c} … {last}"),
        _ => String::new(),
    }
}

/// What the answers that fit a contract say about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// More than one answer fits, as for this call.
    Several {
        call: String,
        answers: String,
        /// Whether it tried every value of the type.
        tried_all: bool,
    },
    /// One answer fits, for each of this many inputs.
    One { inputs: usize },
    /// The contract says outright what `result` equals.
    Pinned { to: String },
    /// This answer fits any call, whatever the input.
    Always { answer: String },
    /// No answer fits this call, so the function can't return.
    Nothing { call: String },
    /// The contract has something that this doesn't evaluate.
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub file: String,
    pub line: usize,
    pub ensures: Vec<String>,
    pub verdict: Verdict,
}

fn judge(contract: &Contract) -> Verdict {
    let constants = contract.constants();
    let inputs = contract.inputs(&constants);
    let (mut several, mut nothing, mut unsure) = (None, None, inputs.is_empty());
    for input in &inputs {
        let mut fit = Vec::new();
        for result in contract.results(input, &constants) {
            match contract.allows(input, result) {
                Some(true) => fit.push(result),
                Some(false) => {}
                None => return Verdict::Unknown,
            }
        }
        if fit.is_empty() {
            // Of a large type, only some results were tried.
            if !contract.tries_all() {
                unsure = true;
            } else if nothing.is_none() {
                nothing = Some(Verdict::Nothing {
                    call: contract.call(input),
                });
            }
        }
        if fit.len() > 1 && several.is_none() {
            several = Some(Verdict::Several {
                call: contract.call(input),
                answers: list(&fit),
                tried_all: contract.tries_all(),
            });
        }
    }
    match several.or(nothing) {
        Some(verdict) => verdict,
        None if unsure => Verdict::Unknown,
        None => Verdict::One {
            inputs: inputs.len(),
        },
    }
}

/// A public function with an `ensures`.
struct Function {
    decl: FnDecl,
    line: usize,
    contract: Option<Contract>,
    pinned: Option<String>,
}

/// Whether a file may give the prelude's names or operators another meaning.
fn renames_prelude(clean: &str) -> bool {
    ["ghost min", "ghost max"].iter().any(|name| {
        clean
            .match_indices(name)
            .any(|(at, _)| clean[at + name.len()..].starts_with([' ', ':']))
    })
}

fn functions(raw: &str) -> Vec<Function> {
    let clean = clean_rt(raw);
    let odd = renames_prelude(&clean);
    let chars: Vec<char> = clean.chars().collect();
    let lines = LineIndex::new(&chars);
    parse_fns(&chars)
        .into_iter()
        .filter(|d| (d.is_pub || d.name == "main") && d.has("ensures") && !d.never_returns())
        .map(|decl| {
            let line = lines.locate(decl.offset).0;
            Function {
                line,
                contract: if odd { None } else { contract(&decl, line) },
                pinned: pinned(&decl),
                decl,
            }
        })
        .collect()
}

fn ensures_text(decl: &FnDecl) -> Vec<String> {
    decl.clauses
        .iter()
        .filter(|c| c.keyword == "ensures" && !c.io)
        .map(|c| c.body.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect()
}

/// What each public contract in a file lets through.
pub fn check_file(file: &str, raw: &str) -> Vec<Entry> {
    functions(raw)
        .into_iter()
        .map(|f| Entry {
            verdict: match (f.contract.as_ref().map(judge), f.pinned) {
                (Some(verdict), _) if verdict != Verdict::Unknown => verdict,
                (_, Some(to)) => Verdict::Pinned { to },
                _ => always_fits(&f.decl)
                    .map_or(Verdict::Unknown, |answer| Verdict::Always { answer }),
            },
            ensures: ensures_text(&f.decl),
            name: f.decl.name,
            file: file.to_string(),
            line: f.line,
        })
        .collect()
}

/// An answer that a changed contract allows, and that the old one refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opened {
    pub name: String,
    pub file: String,
    pub line: usize,
    pub before: Vec<String>,
    pub after: Vec<String>,
    pub call: String,
    /// What the old contract allowed, or empty if that was one unknown value.
    pub old: String,
    pub new: String,
    /// Whether it tried every value of the type, so that `old` is complete.
    pub tried_all: bool,
}

impl Opened {
    /// "`larger(1, 2)` had to return 2, and may now return 0, 1, 3 … 255."
    pub fn sentence(&self) -> String {
        let old = if self.old.is_empty() {
            "had one right answer".to_string()
        } else if !self.tried_all {
            format!("could return {}", self.old)
        } else if self.old.contains([',', ' ']) {
            format!("could return only {}", self.old)
        } else {
            format!("had to return {}", self.old)
        };
        format!("`{}` {old}, and may now return {}.", self.call, self.new)
    }
}

fn compare(file: &str, old: &Contract, new: &Contract) -> Option<Opened> {
    let types = |c: &Contract| c.params.iter().map(|(_, t)| *t).collect::<Vec<_>>();
    if old.result != new.result || types(old) != types(new) {
        return None;
    }
    let constants: BTreeSet<u128> = &old.constants() | &new.constants();
    for input in new.inputs(&constants) {
        // The old contract said nothing of a call that it didn't accept.
        if !old.accepts(&input) {
            continue;
        }
        let mut results = old.results(&input, &constants);
        results.extend(new.results(&input, &constants));
        results.sort_unstable();
        results.dedup();
        let (mut before, mut opened) = (Vec::<Value>::new(), Vec::new());
        for result in results {
            let (was, is) = (old.allows(&input, result)?, new.allows(&input, result)?);
            if was {
                before.push(result);
            } else if is {
                opened.push(result);
            }
        }
        if !opened.is_empty() && !before.is_empty() {
            return Some(Opened {
                name: new.name.clone(),
                file: file.to_string(),
                line: new.line,
                before: old.text.clone(),
                after: new.text.clone(),
                call: new.call(&input),
                old: list(&before),
                new: list(&opened),
                tried_all: new.tries_all(),
            });
        }
    }
    None
}

/// A contract that said what `result` equals, and now fits several answers.
fn unpinned(file: &str, old: &FnDecl, new: &Contract) -> Option<Opened> {
    // Without the old `requires`, an example call might not have been allowed.
    let requires = |d: &FnDecl| {
        d.bodies("requires")
            .iter()
            .map(|c| c.body.clone())
            .collect::<Vec<_>>()
    };
    if old.params != new.params_text || requires(old) != new.requires_text {
        return None;
    }
    let Verdict::Several { call, answers, .. } = judge(new) else {
        return None;
    };
    Some(Opened {
        name: new.name.clone(),
        file: file.to_string(),
        line: new.line,
        before: ensures_text(old),
        after: new.text.clone(),
        call,
        old: String::new(),
        new: answers,
        tried_all: new.tries_all(),
    })
}

/// What changed contracts in a file now let through.
pub fn compare_files(file: &str, old_raw: &str, new_raw: &str) -> Vec<Opened> {
    let old = functions(old_raw);
    let mut out = Vec::new();
    for new in functions(new_raw) {
        // Functions that share a name can't be told apart for sure.
        let mut same = old.iter().filter(|f| f.decl.name == new.decl.name);
        let (Some(before), None, Some(after)) = (same.next(), same.next(), &new.contract) else {
            continue;
        };
        out.extend(match (&before.contract, &before.pinned, &new.pinned) {
            (Some(contract), _, _) => compare(file, contract, after),
            (None, Some(_), None) => unpinned(file, &before.decl, after),
            _ => None,
        });
    }
    out
}

/// What `passes` found, for one folder or file.
#[derive(Debug, Default)]
pub struct Passes {
    pub entries: Vec<Entry>,
    /// With `--diff`, the answers that a change let in.
    pub opened: Option<Vec<Opened>>,
}

pub fn run(target: &Path, opts: &ScanOptions) -> io::Result<Passes> {
    let mut out = Passes::default();
    let dir = if target.is_dir() {
        target
    } else {
        target
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."))
    };
    let base = opts.diff_base.as_deref().map(|b| git::merge_base(dir, b));
    let mut opened = Vec::new();
    for (path, rel) in source_files(target, opts)? {
        if !rel.ends_with(".rt") {
            continue;
        }
        let raw = read_text_lossy(&path)?;
        out.entries.extend(check_file(&rel, &raw));
        if let Some(commit) = &base {
            if let Some(old) = git::file_at(dir, commit, &rel) {
                opened.extend(compare_files(&rel, &old, &raw));
            }
        }
    }
    out.opened = base.map(|_| opened);
    Ok(out)
}

const NOTE: &str = "This tries small inputs in the contract, and doesn't read the function's body.
\
                    Several answers can be right, as for a function that may pick any match.
";

impl Passes {
    pub fn text(&self, target: &str, all: bool) -> String {
        let mut out = String::new();
        let at = |file: &str, line: usize, name: &str| visible(&format!("{file}:{line}  {name}"));
        if let Some(opened) = &self.opened {
            let _ = writeln!(
                out,
                "What this change lets through in {}\n",
                visible(target)
            );
            for o in opened {
                let _ = writeln!(out, "  {}", at(&o.file, o.line, &o.name));
                for clause in &o.before {
                    let _ = writeln!(out, "    - ensures {{ {} }}", visible(clause));
                }
                for clause in &o.after {
                    let _ = writeln!(out, "    + ensures {{ {} }}", visible(clause));
                }
                let _ = writeln!(out, "    {}\n", o.sentence().replace('`', ""));
            }
            if opened.is_empty() {
                out.push_str("  No new answers found.\n\n");
            }
            out.push_str(NOTE);
            return out;
        }

        let _ = writeln!(
            out,
            "What the contracts let through in {}\n",
            visible(target)
        );
        let (mut one, mut unknown, mut shown, mut hidden) = (0, 0, 0, 0);
        for e in &self.entries {
            let line = match &e.verdict {
                Verdict::Several {
                    call,
                    answers,
                    tried_all,
                } => {
                    let tried = if *tried_all {
                        ""
                    } else {
                        ", of the answers tried"
                    };
                    format!("{call} may return {answers}{tried}")
                }
                Verdict::Always { answer } => {
                    format!("{} may return {answer} for any input", e.name)
                }
                Verdict::Nothing { call } => format!("{call} can't return: no answer fits"),
                Verdict::One { .. } | Verdict::Pinned { .. } => {
                    one += 1;
                    continue;
                }
                Verdict::Unknown => {
                    unknown += 1;
                    continue;
                }
            };
            if shown == 20 && !all {
                hidden += 1;
                continue;
            }
            shown += 1;
            let _ = writeln!(out, "  {}", at(&e.file, e.line, &e.name));
            for clause in &e.ensures {
                let _ = writeln!(out, "    ensures {{ {} }}", visible(clause));
            }
            let _ = writeln!(out, "    {line}\n");
        }
        if hidden > 0 {
            let _ = writeln!(out, "  {hidden} more. Use --all to see them.\n");
        }
        if shown == 0 {
            out.push_str("  None with more than one answer.\n\n");
        }
        let _ = writeln!(out, "{} let several answers through", shown + hidden);
        let _ = writeln!(out, "{one} fit one answer, as far as this tried");
        let _ = writeln!(
            out,
            "{unknown} not decided: this can't evaluate the contract\n"
        );
        out.push_str(NOTE);
        out
    }

    pub fn json(&self) -> String {
        let strings = |list: &[String]| {
            let quoted: Vec<String> = list
                .iter()
                .map(|s| format!("\"{}\"", escape_json(s)))
                .collect();
            format!("[{}]", quoted.join(","))
        };
        let head = |name: &str, file: &str, line: usize| {
            format!(
                "\"name\":\"{}\",\"file\":\"{}\",\"line\":{line}",
                escape_json(name),
                escape_json(file)
            )
        };
        let entries: Vec<String> = self
            .entries
            .iter()
            .map(|e| {
                let verdict = match &e.verdict {
                    Verdict::Several { call, answers, tried_all } => format!(
                        "\"verdict\":\"several\",\"tried_all\":{tried_all},\"call\":\"{}\",\"answers\":\"{}\"",
                        escape_json(call),
                        escape_json(answers)
                    ),
                    Verdict::One { inputs } => {
                        format!("\"verdict\":\"one\",\"inputs_tried\":{inputs}")
                    }
                    Verdict::Pinned { to } => {
                        format!("\"verdict\":\"pinned\",\"to\":\"{}\"", escape_json(to))
                    }
                    Verdict::Always { answer } => {
                        format!("\"verdict\":\"always\",\"answer\":\"{answer}\"")
                    }
                    Verdict::Nothing { call } => {
                        format!("\"verdict\":\"nothing\",\"call\":\"{}\"", escape_json(call))
                    }
                    Verdict::Unknown => "\"verdict\":\"unknown\"".to_string(),
                };
                format!(
                    "{{{},\"ensures\":{},{verdict}}}",
                    head(&e.name, &e.file, e.line),
                    strings(&e.ensures)
                )
            })
            .collect();
        let opened = self.opened.as_ref().map_or(String::new(), |list| {
            let items: Vec<String> = list
                .iter()
                .map(|o| {
                    format!(
                        "{{{},\"before\":{},\"after\":{},\"call\":\"{}\",\"old_answers\":\"{}\",\"new_answers\":\"{}\",\"tried_all\":{}}}",
                        head(&o.name, &o.file, o.line),
                        strings(&o.before),
                        strings(&o.after),
                        escape_json(&o.call),
                        escape_json(&o.old),
                        escape_json(&o.new),
                        o.tried_all
                    )
                })
                .collect();
            format!(",\"opened\":[{}]", items.join(","))
        });
        format!("{{\"functions\":[{}]{opened}}}\n", entries.join(","))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn verdict(header: &str) -> Verdict {
        let found = check_file("a.rt", &format!("pub fn f{header} {{ x }}"));
        assert_eq!(found.len(), 1, "{header}");
        found[0].verdict.clone()
    }

    fn several(call: &str, answers: &str) -> Verdict {
        Verdict::Several {
            call: call.into(),
            answers: answers.into(),
            tried_all: !answers.contains("4294967295"),
        }
    }

    #[test]
    fn finds_other_answers() {
        for (header, call, answers) in [
            (
                "(x: u8, y: u8) -> u8 ensures { result ≤ 255 }",
                "f(1, 2)",
                "0, 1, 2 … 255",
            ),
            ("(x: u8) -> u8 ensures { result ≤ x }", "f(1)", "0 or 1"),
            (
                "(x: u32) -> u32 ensures { x < result }",
                "f(1)",
                "2 or 4294967295",
            ),
            (
                "(x: u8) -> bool ensures { result ≡ true → x < 9 }",
                "f(1)",
                "false or true",
            ),
            (
                "(x: u8, y: u8) -> u8 ensures { result ≡ x ⊎ result ≡ y }",
                "f(1, 2)",
                "1 or 2",
            ),
        ] {
            assert_eq!(verdict(header), several(call, answers), "{header}");
        }
    }

    #[test]
    fn sees_when_one_answer_fits() {
        for header in [
            "(x: u8, y: u8) -> u8 ensures { result ≡ max x y }",
            "(x: u8) -> bool ensures { result ≡ ltb x 9 }",
            "(x: u8) -> bool ensures { result ≡ true ↔ x < 9 }",
            "(x: u64) -> u64 requires { x < 100 } ensures { result ≡ x * 2 + 1 }",
            "(x: u8) -> u8 ensures a { x ≤ result } ensures b { result ≤ x }",
            "(x: u8) -> u8 ensures { result ≡ cond (ltb x 9) x 9 }",
            "() -> u8 ensures { result ≡ 49 }",
        ] {
            assert!(matches!(verdict(header), Verdict::One { .. }), "{header}");
        }
    }

    #[test]
    fn needs_no_value_for_what_result_equals() {
        for (header, to) in [
            ("(x: u8) -> u8 ensures { result ≡ specs.g x }", "specs.g x"),
            (
                "(x: &[u8]) -> Vec<u8> ensures { (result ≡ specs.sorted x) }",
                "specs.sorted x",
            ),
            ("(x: u8) -> u8 ensures { result ≡ f x × P result }", "f x"),
        ] {
            assert_eq!(
                verdict(header),
                Verdict::Pinned { to: to.into() },
                "{header}"
            );
        }
    }

    #[test]
    fn sees_an_empty_answer_that_always_fits() {
        for (clause, answer) in [
            ("elim result [ Some n ↦ n < 9 | None ↦ ⊤ ]", Some("None")),
            (
                "elim result [ Err _ ↦ ⊤ | Ok n ↦ (n ≡ 1) × n < 9 ]",
                Some("Err"),
            ),
            ("elim result [ Some n ↦ ⊤ | None ↦ x ≡ 0 ]", None),
            ("x ≡ 0 → elim result [ None ↦ ⊤ | _ ↦ ⊤ ]", None),
            (
                "elim result [ Some n ↦ elim n [ None ↦ ⊤ | _ ↦ ⊥ ] | None ↦ ⊥ ]",
                None,
            ),
        ] {
            let wanted = answer.map_or(Verdict::Unknown, |a| Verdict::Always { answer: a.into() });
            let header = format!("(x: u8) -> Option<u8> ensures {{ {clause} }}");
            assert_eq!(verdict(&header), wanted, "{clause}");
        }
        let two = "(x: u8) -> Option<u8> ensures { elim result [ None ↦ ⊤ | _ ↦ ⊤ ] } ensures { P result }";
        assert_eq!(verdict(two), Verdict::Unknown);
    }

    #[test]
    fn leaves_the_rest_undecided() {
        for header in [
            "(x: u8) -> u8 ensures { result ≤ specs.g x }",
            "(x: u8) -> u8 ensures { result ≡ specs.g x ⊎ ⊤ }",
            "(x: u8) -> u8 ensures { result ≡ specs.g result }",
            "(x: u8) -> u8 ensures { (n : ℕ) × result ≡ n }",
            "(a: Cell<u8>) -> Cell<u8> ensures { result ≡ a }",
            "(x: u8) -> u8 ensures { result ≡ x ≡ x }",
            "(x: u8) -> u8 ensures { result }",
            "(x: u8) -> u8 ensures { result == x }",
            "(x: &u8) -> u8 ensures { result ≤ x }",
            "(x: i8) -> u8 ensures { result ≤ 9 }",
            "(x: u8) -> Option<u8> ensures { ⊤ }",
            "(max: u8) -> u8 ensures { result ≤ max }",
            "(x: u8) -> u8 ensures { result ≤ 9 } ensures io { ⊤ }",
            "(x: u8) -> u8 requires { specs.p x } ensures { result ≤ 9 }",
            "(x: u8) -> u8 requires { ⊥ } ensures { result ≤ 9 }",
            "(x: u8) -> u8 ensures { result ≤ 2 ^ 2 ^ 99 }",
        ] {
            assert_eq!(verdict(header), Verdict::Unknown, "{header}");
        }
        assert_eq!(
            verdict("(x: u8) -> u8 ensures { result < x × x < result }"),
            Verdict::Nothing {
                call: "f(1)".into()
            }
        );
    }

    #[test]
    fn says_what_a_change_lets_in() {
        let file = |clauses: &str| format!("pub fn larger(x: u8, y: u8) -> u8 {clauses} {{ x }}");
        let sentences = |old: &str, new: &str| -> Vec<String> {
            compare_files("a.rt", &file(old), &file(new))
                .iter()
                .map(Opened::sentence)
                .collect()
        };
        let full = "ensures { result ≡ max x y }";
        assert_eq!(
            sentences(full, "ensures { result ≤ 255 }"),
            ["`larger(1, 2)` had to return 2, and may now return 0, 1, 3 … 255."]
        );
        assert_eq!(
            sentences("ensures { result ≤ 1 }", "ensures { result ≤ 2 }"),
            ["`larger(1, 2)` could return only 0 or 1, and may now return 2."]
        );
        assert_eq!(
            sentences("ensures { result ≡ specs.g x y }", "ensures { result ≤ 1 }"),
            ["`larger(1, 2)` had one right answer, and may now return 0 or 1."]
        );
        // Not every u32 was tried, so this doesn't say "had to".
        let wide = |clause: &str| file(clause).replace("u8", "u32");
        let found = compare_files("a.rt", &wide(full), &wide("ensures { x ≤ result }"));
        assert!(found[0]
            .sentence()
            .starts_with("`larger(1, 2)` could return 2, and may now return 1"));
        // The same promise in other words, and a stronger one.
        assert!(sentences(full, "ensures { result ≡ cond (ltb x y) y x }").is_empty());
        assert!(sentences("ensures { x ≤ result }", full).is_empty());
        // Input that the old contract refused is no loss.
        assert!(sentences(
            "requires { x < 1 } ensures { result ≡ x }",
            "ensures { result ≡ x }"
        )
        .is_empty());
    }

    #[test]
    fn stays_fast_and_whole_on_hostile_clauses() {
        for body in [
            "(".repeat(100_000),
            "¬ (".repeat(300),
            "⊤ → ".repeat(100_000),
            "9 ^ ".repeat(150) + "9",
        ] {
            let header = format!("(x: u8) -> u8 ensures {{ {body} }}");
            let found = check_file("a.rt", &format!("pub fn f{header} {{ x }}"));
            assert!(found.iter().all(|e| e.verdict == Verdict::Unknown));
        }
    }
}
