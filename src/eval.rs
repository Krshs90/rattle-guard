//! Reads and evaluates claims about whole numbers and booleans, by the rules of
//! AnTT's operators and arithmetic. `scripts/check_with_antt.py` checks it.
//! What it can't read exactly gives `None`. `site/eval.js` has the same code.

use std::cell::Cell;
use std::sync::Arc;

/// A value, or a claim that holds or not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Value {
    /// `None`, of any type.
    Nothing,
    Num(u128),
    Bool(bool),
    Prop(bool),
    SomeNum(u128),
    SomeBool(bool),
    List(List),
}

/// A short list of numbers. A longer one leaves a claim undecided.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct List {
    items: [u64; List::MOST],
    len: usize,
}

impl List {
    pub const MOST: usize = 4;

    pub fn new(items: &[u128]) -> Option<List> {
        let mut out = List::default();
        for (place, item) in out.items.iter_mut().zip(items) {
            *place = u64::try_from(*item).ok()?;
        }
        out.len = items.len();
        (items.len() <= List::MOST).then_some(out)
    }

    pub fn items(&self) -> Vec<u128> {
        self.items[..self.len]
            .iter()
            .map(|n| u128::from(*n))
            .collect()
    }
}

impl Value {
    pub fn is_option(self) -> bool {
        matches!(
            self,
            Value::Nothing | Value::SomeNum(_) | Value::SomeBool(_)
        )
    }
}

/// What an equation or a case takes apart, such as `suc n`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pattern {
    /// `_`
    Any,
    Name(String),
    Is(Value),
    Suc(Box<Pattern>),
    Some(Box<Pattern>),
    /// `x ∷ xs`
    Cons(Box<Pattern>, Box<Pattern>),
}

impl Pattern {
    pub fn binds(&self, name: &str) -> bool {
        match self {
            Pattern::Name(n) => n == name,
            Pattern::Suc(inner) | Pattern::Some(inner) => inner.binds(name),
            Pattern::Cons(a, b) => a.binds(name) || b.binds(name),
            Pattern::Any | Pattern::Is(_) => false,
        }
    }

    /// Whether a value fits, with the names that it gives to its parts. `None`
    /// if the two are of different types.
    fn fits<'a>(&'a self, value: Value, scope: &mut Vec<(&'a str, Value)>) -> Option<bool> {
        Some(match (self, value) {
            (Pattern::Any, _) => true,
            (Pattern::Name(name), _) => {
                scope.push((name, value));
                true
            }
            (Pattern::Is(Value::Nothing), Value::SomeNum(_) | Value::SomeBool(_)) => false,
            (Pattern::Is(known), _)
                if std::mem::discriminant(known) == std::mem::discriminant(&value) =>
            {
                *known == value
            }
            (Pattern::Suc(inner), Value::Num(n)) => match n.checked_sub(1) {
                Some(n) => inner.fits(Value::Num(n), scope)?,
                None => false,
            },
            (Pattern::Some(_), Value::Nothing) => false,
            (Pattern::Cons(first, rest), Value::List(list)) => match list.items().split_first() {
                Some((n, more)) => {
                    first.fits(Value::Num(*n), scope)?
                        && rest.fits(Value::List(List::new(more)?), scope)?
                }
                None => false,
            },
            (Pattern::Some(inner), Value::SomeNum(n)) => inner.fits(Value::Num(n), scope)?,
            (Pattern::Some(inner), Value::SomeBool(b)) => inner.fits(Value::Bool(b), scope)?,
            _ => return None,
        })
    }
}

/// Definitions with cases, which can call each other and themselves.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Rules {
    /// Each one's equations, in order.
    pub all: Vec<Vec<(Vec<Pattern>, Expr)>>,
}

/// How many equations to use for one claim, and how deep. A definition can go
/// on for as long as its argument is large.
const MAX_STEPS: u32 = 4_000;
/// How many numbers to try for all the `(x : ℕ)` of one claim. One in another multiplies them.
const MAX_NUMBERS: u32 = 3_500;
const MOST_SIZE: usize = 1_000_000;
const MAX_CALLS: u32 = 300;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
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
    Append,
    Cons,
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
            "++" => Op::Append,
            "∷" => Op::Cons,
            _ => return None,
        })
    }

    pub fn sign(self) -> &'static str {
        match self {
            Op::To => "→",
            Op::Iff => "↔",
            Op::Or => "⊎",
            Op::And => "×",
            Op::Same => "≡",
            Op::Differs => "≢",
            Op::BoolOr => "||",
            Op::BoolAnd => "&&",
            Op::Le => "≤",
            Op::Lt => "<",
            Op::Add => "+",
            Op::Sub => "-",
            Op::Mul => "*",
            Op::Div => "/",
            Op::Rem => "%",
            Op::Pow => "^",
            Op::Append => "++",
            Op::Cons => "∷",
        }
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
            Op::Add | Op::Sub | Op::Append => (65, Side::Left),
            Op::Cons => (67, Side::Right),
            Op::Mul | Op::Div | Op::Rem => (70, Side::Left),
            Op::Pow => (75, Side::Right),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    Is(Value),
    Name(String),
    /// A function of the crate's own, such as `specs.larger x y`, or its constant.
    Own(String, Vec<Expr>),
    Call(&'static str, Vec<Expr>),
    Bin(Op, Box<Expr>, Box<Expr>),
    /// `elim x [ A ↦ .. | B ↦ .. ]`
    Elim(Box<Expr>, Vec<(Pattern, Expr)>),
    /// A call of a definition with cases: its name, the rules, its place there.
    Cases(String, Arc<Rules>, usize, Vec<Expr>),
    /// The same inside of a rule, where the rules are known.
    Again(usize, Vec<Expr>),
}

// What binds a name is kept as an `elim` with one case, so that whatever writes
// out definitions treats the name right. These stand for what it takes apart.
const FOR_ALL: &str = "∀ℕ";
const FOR_SOME: &str = "∃ℕ";

/// For `(x : ℕ) → ..`, `(x : ℕ) × ..`, `map (λ x. ..) xs` and `All (λ x. ..) xs`: which
/// one it is, and the list.
fn binder(of: &Expr) -> Option<(&'static str, Option<&Expr>)> {
    match of {
        Expr::Call(kind @ (FOR_ALL | FOR_SOME), _) => Some((kind, None)),
        Expr::Call(kind @ ("map" | "All"), args) => Some((kind, args.first())),
        _ => None,
    }
}

/// Writes a claim as AnTT reads it, with only the brackets that it needs.
pub fn show(expr: &Expr) -> String {
    fn atom(expr: &Expr) -> String {
        match expr {
            Expr::Is(_) | Expr::Name(_) => show(expr),
            Expr::Own(_, args) if args.is_empty() => show(expr),
            _ => format!("({})", show(expr)),
        }
    }
    let call = |name: &str, args: &[Expr]| {
        args.iter()
            .fold(name.to_string(), |text, a| format!("{text} {}", atom(a)))
    };
    match expr {
        Expr::Elim(of, cases) if binder(of).is_some() => {
            let (kind, list) = binder(of).unwrap_or(("", None));
            let (name, body) = (show_pattern(&cases[0].0), show(&cases[0].1));
            match (kind, list) {
                (FOR_ALL, _) => format!("({name} : ℕ) → {body}"),
                (FOR_SOME, _) => format!("({name} : ℕ) × {body}"),
                (_, Some(list)) => format!("{kind} (λ {name}. {body}) {}", atom(list)),
                _ => String::new(),
            }
        }
        Expr::Is(Value::Num(n)) => n.to_string(),
        Expr::Is(Value::Bool(b)) => b.to_string(),
        Expr::Is(Value::Nothing) => "None".to_string(),
        Expr::Is(Value::List(list)) => {
            let mut out: String = list.items().iter().map(|n| format!("{n} ∷ ")).collect();
            out.push_str("[]");
            out
        }
        Expr::Is(Value::SomeNum(n)) => format!("Some {n}"),
        Expr::Is(Value::SomeBool(b)) => format!("Some {b}"),
        Expr::Is(Value::Prop(b)) => if *b { "⊤" } else { "⊥" }.to_string(),
        Expr::Name(name) => name.clone(),
        Expr::Own(name, args) | Expr::Cases(name, _, _, args) => call(name, args),
        Expr::Again(_, args) => call("…", args),
        Expr::Elim(of, cases) => {
            let cases: Vec<String> = cases
                .iter()
                .map(|(pattern, e)| format!("{} ↦ {}", show_pattern(pattern), show(e)))
                .collect();
            format!("elim {} [ {} ]", atom(of), cases.join(" | "))
        }
        Expr::Call(name, args) => call(name, args),
        Expr::Bin(op, a, b) => {
            let (level, side) = op.fixity();
            let part = |e: &Expr, here: Side| match e {
                // These reach as far to the right as they can.
                Expr::Elim(of, _) if binder(of).is_some() => atom(e),
                Expr::Bin(inner, ..)
                    if inner.fixity().0 < level || (inner.fixity().0 == level && side != here) =>
                {
                    atom(e)
                }
                _ => show(e),
            };
            format!(
                "{} {} {}",
                part(a, Side::Left),
                op.sign(),
                part(b, Side::Right)
            )
        }
    }
}

fn show_pattern(pattern: &Pattern) -> String {
    let inner = |p: &Pattern| match p {
        Pattern::Suc(_) | Pattern::Some(_) | Pattern::Cons(..) => {
            format!("({})", show_pattern(p))
        }
        _ => show_pattern(p),
    };
    match pattern {
        Pattern::Any => "_".to_string(),
        Pattern::Name(name) => name.clone(),
        Pattern::Is(value) => show(&Expr::Is(*value)),
        Pattern::Suc(p) => format!("suc {}", inner(p)),
        Pattern::Some(p) => format!("Some {}", inner(p)),
        Pattern::Cons(a, b) => format!("{} ∷ {}", inner(a), show_pattern(b)),
    }
}

/// The prelude's functions that this knows, with how many arguments each takes.
pub const FUNCTIONS: [(&str, usize); 16] = [
    ("Some", 1),
    ("length", 1),
    ("take", 2),
    ("drop", 2),
    ("min", 2),
    ("max", 2),
    ("ltb", 2),
    ("leb", 2),
    ("eqb", 2),
    ("not", 1),
    ("suc", 1),
    ("bit_and", 2),
    ("bit_or", 2),
    ("bit_xor", 2),
    ("cond", 3),
    ("¬", 1),
];

/// A clause with more words than this is left undecided. The parser recurses.
const MAX_WORDS: usize = 400;

/// Splits a clause as AnTT does: only spaces and brackets end a name, so
/// `x+1` is one name and not a sum.
pub fn words(text: &str) -> Vec<String> {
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

    /// `(x y : ℕ) → ..` or `(x : ℕ) × ..`, if that is next.
    fn quantifier(&mut self, least: u8) -> Option<Option<Expr>> {
        if self.peek() != Some("(") {
            return None;
        }
        let rest = &self.words[self.at + 1..];
        let names: Vec<String> = rest
            .iter()
            .take_while(|w| is_plain_name(w))
            .cloned()
            .collect();
        let after: Vec<&str> = rest[names.len()..]
            .iter()
            .take(4)
            .map(String::as_str)
            .collect();
        let (kind, op) = match after.as_slice() {
            [":", "ℕ", ")", "→"] => (FOR_ALL, Op::To),
            [":", "ℕ", ")", "×"] => (FOR_SOME, Op::And),
            _ => return None,
        };
        let level = op.fixity().0;
        if names.is_empty() || level < least {
            return Some(None);
        }
        self.at += names.len() + 5;
        let body = self.binary(level);
        Some(body.map(|body| {
            names.into_iter().rev().fold(body, |body, name| {
                Expr::Elim(
                    Box::new(Expr::Call(kind, Vec::new())),
                    vec![(Pattern::Name(name), body)],
                )
            })
        }))
    }

    fn binary(&mut self, least: u8) -> Option<Expr> {
        let mut left = match self.quantifier(least) {
            Some(found) => found?,
            None => self.application()?,
        };
        // The level of an operator that doesn't group, once one was read.
        let mut closed = None;
        loop {
            // `a > b` is `b < a`, by the prelude's own definition.
            let (word, is_turned) = match self.peek() {
                Some(">") => ("<", true),
                Some("≥") => ("≤", true),
                Some(word) => (word, false),
                None => break,
            };
            let Some(op) = Op::read(word) else {
                break;
            };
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
            left = if is_turned {
                Expr::Bin(op, Box::new(right), Box::new(left))
            } else {
                Expr::Bin(op, Box::new(left), Box::new(right))
            };
        }
        Some(left)
    }

    fn takes(&mut self, word: &str) -> bool {
        let is_next = self.peek() == Some(word);
        self.at += usize::from(is_next);
        is_next
    }

    /// The cases of an `elim`, after what it takes apart.
    fn cases(&mut self) -> Option<Vec<(Pattern, Expr)>> {
        if !self.takes("[") {
            return None;
        }
        let mut out = Vec::new();
        loop {
            let pattern = self.pattern(true)?;
            if !self.takes("↦") {
                return None;
            }
            out.push((pattern, self.binary(0)?));
            if self.takes("]") {
                return Some(out);
            }
            if !self.takes("|") {
                return None;
            }
        }
    }

    /// One pattern. Only an outer one can have an argument without brackets.
    fn pattern(&mut self, is_outer: bool) -> Option<Pattern> {
        let first = self.simple_pattern(is_outer)?;
        if !is_outer || !self.takes("∷") {
            return Some(first);
        }
        let rest = self.pattern(true)?;
        Some(Pattern::Cons(Box::new(first), Box::new(rest)))
    }

    fn simple_pattern(&mut self, is_outer: bool) -> Option<Pattern> {
        let word = self.peek()?.to_string();
        self.at += 1;
        Some(match word.as_str() {
            "(" => {
                let inner = self.pattern(true)?;
                if !self.takes(")") {
                    return None;
                }
                inner
            }
            "suc" if is_outer => Pattern::Suc(Box::new(self.pattern(false)?)),
            "Some" | "some" if is_outer => Pattern::Some(Box::new(self.pattern(false)?)),
            "_" => Pattern::Any,
            "zero" => Pattern::Is(Value::Num(0)),
            "None" | "none" => Pattern::Is(Value::Nothing),
            "[]" => Pattern::Is(Value::List(List::default())),
            "true" | "false" => Pattern::Is(Value::Bool(word == "true")),
            _ if word.starts_with(|c: char| c.is_ascii_digit()) => {
                Pattern::Is(Value::Num(number(&word)?))
            }
            // Uppercase, it may be the constructor of another type.
            _ if is_plain_name(&word) && !word.starts_with(|c: char| c.is_ascii_uppercase()) => {
                Pattern::Name(word)
            }
            _ => return None,
        })
    }

    fn application(&mut self) -> Option<Expr> {
        if self.takes("elim") {
            let of = self.atom()?;
            let cases = self.cases()?;
            return (!self.starts_atom()).then(|| Expr::Elim(Box::new(of), cases));
        }
        if self.peek() == Some("let") {
            // `let x = a in b`, which reaches as far as it can.
            let name = self.words.get(self.at + 1)?.clone();
            if !is_plain_name(&name) || self.words.get(self.at + 2)? != "=" {
                return None;
            }
            self.at += 3;
            let value = self.binary(0)?;
            if !self.takes("in") {
                return None;
            }
            let body = self.binary(0)?;
            return Some(Expr::Elim(
                Box::new(value),
                vec![(Pattern::Name(name), body)],
            ));
        }
        let is_each = |w: &&str| matches!(*w, "map" | "All");
        if let (Some(word), Some("("), Some("λ")) = (
            self.peek().filter(is_each),
            self.words.get(self.at + 1).map(String::as_str),
            self.words.get(self.at + 2).map(String::as_str),
        ) {
            let kind = if word == "map" { "map" } else { "All" };
            let name = self.words.get(self.at + 3)?.strip_suffix('.')?.to_string();
            let pattern = match name.as_str() {
                "_" => Pattern::Any,
                _ if is_plain_name(&name) => Pattern::Name(name),
                _ => return None,
            };
            self.at += 4;
            let body = self.binary(0)?;
            if !self.takes(")") {
                return None;
            }
            let list = self.atom()?;
            return (!self.starts_atom()).then(|| {
                Expr::Elim(
                    Box::new(Expr::Call(kind, vec![list])),
                    vec![(pattern, body)],
                )
            });
        }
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
        if !self.starts_atom() {
            return Some(atom);
        }
        let name = match atom {
            Expr::Name(name) => name,
            Expr::Own(name, args) if args.is_empty() => name,
            _ => return None,
        };
        let mut args = Vec::new();
        while self.starts_atom() {
            args.push(self.atom()?);
        }
        Some(Expr::Own(name, args))
    }

    fn starts_atom(&self) -> bool {
        self.peek().is_some_and(|w| {
            !matches!(w, ")" | "[" | "]" | "|" | "," | "↦" | ">" | "≥" | "in")
                && Op::read(w).is_none()
        })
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
            "None" => Some(Expr::Is(Value::Nothing)),
            "elim" => None,
            "[]" => Some(Expr::Is(Value::List(List::default()))),
            // `[ a , b ]` is `a ∷ b ∷ []`.
            "[" => {
                let mut items = vec![self.binary(0)?];
                while self.takes(",") {
                    items.push(self.binary(0)?);
                }
                if !self.takes("]") {
                    return None;
                }
                let end = Expr::Is(Value::List(List::default()));
                Some(items.into_iter().rev().fold(end, |rest, item| {
                    Expr::Bin(Op::Cons, Box::new(item), Box::new(rest))
                }))
            }
            "⊤" => Some(Expr::Is(Value::Prop(true))),
            "⊥" => Some(Expr::Is(Value::Prop(false))),
            _ if word.starts_with(|c: char| c.is_ascii_digit()) => {
                number(&word).map(|n| Expr::Is(Value::Num(n)))
            }
            _ if is_plain_name(&word) => Some(Expr::Name(word)),
            _ if is_own_name(&word) => Some(Expr::Own(word, Vec::new())),
            _ => None,
        }
    }
}

/// A name with dots, dashes or primes, such as `specs.larger` or `x.now`.
pub fn is_own_name(word: &str) -> bool {
    word.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-' | '\''))
        && word != "_"
        && FUNCTIONS.iter().all(|(name, _)| *name != word)
}

pub fn is_plain_name(word: &str) -> bool {
    let mut bytes = word.bytes();
    bytes
        .next()
        .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
        && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && word != "_"
        && !matches!(word, "let" | "in")
        && FUNCTIONS.iter().all(|(name, _)| *name != word)
}

/// `12`, `0xff` or `0b11`.
pub fn number(word: &str) -> Option<u128> {
    let ends_well = !word.ends_with('_');
    for (start, base) in [("0x", 16), ("0b", 2)] {
        if let Some(digits) = word.strip_prefix(start) {
            let digits = digits.replace('_', "");
            // `from_str_radix` takes a sign too.
            let is_plain = ends_well && digits.bytes().all(|b| b.is_ascii_hexdigit());
            return is_plain
                .then(|| u128::from_str_radix(&digits, base).ok())
                .flatten();
        }
    }
    word.bytes()
        .all(|b| b.is_ascii_digit())
        .then(|| word.parse().ok())
        .flatten()
}

pub fn parse(text: &str) -> Option<Expr> {
    parse_words(words(text))
}

pub fn parse_words(words: Vec<String>) -> Option<Expr> {
    if words.is_empty() || words.len() > MAX_WORDS {
        return None;
    }
    let mut parser = Parser { words, at: 0 };
    let expr = parser.binary(0)?;
    (parser.at == parser.words.len()).then_some(expr)
}

/// The patterns at the left of an equation, as in `P zero (suc n) = ..`.
pub fn parse_patterns(words: &[String]) -> Option<Vec<Pattern>> {
    let mut parser = Parser {
        words: words.to_vec(),
        at: 0,
    };
    let mut out = Vec::new();
    while parser.at < parser.words.len() {
        out.push(parser.pattern(false)?);
    }
    Some(out)
}

/// How many numbers to try for `(x : ℕ)`. Below a limit that the claim names, that is all of them.
const MOST_EACH: u128 = 48;

/// The least number that the claim says nothing about from there on, going by a guard such
/// as `x < n → ..` or `(x < n) × ..`. The other is the only number that counts, as in `x ≡ n`.
fn limits(
    is_all: bool,
    name: &str,
    body: &Expr,
    eval: &mut dyn FnMut(&Expr) -> Option<Value>,
) -> (Option<u128>, Option<u128>) {
    let mut parts = vec![body];
    let mut guards = Vec::new();
    let mut hidden = vec![name];
    while let Some(part) = parts.pop() {
        match part {
            Expr::Bin(Op::And, a, b) if !is_all => parts.extend([&**a, &**b]),
            Expr::Bin(Op::To, a, b) if is_all => {
                parts.push(b);
                let mut all = vec![&**a];
                while let Some(one) = all.pop() {
                    match one {
                        Expr::Bin(Op::And, a, b) => all.extend([&**a, &**b]),
                        other => guards.push(other),
                    }
                }
            }
            // `(x y : ℕ) → x < n → ..` has its guards further in.
            Expr::Elim(of, cases)
                if binder(of).is_some_and(|(k, _)| {
                    (k == FOR_ALL) == is_all && matches!(k, FOR_ALL | FOR_SOME)
                }) =>
            {
                if let [(Pattern::Name(inner), body)] = cases.as_slice() {
                    if inner != name {
                        hidden.push(inner);
                        parts.push(body);
                    }
                }
            }
            other if !is_all => guards.push(other),
            _ => {}
        }
    }
    let is_other = |e: &Expr| !hidden.iter().any(|n| uses(e, n));
    let (mut most, mut only) = (None::<u128>, None);
    for guard in guards {
        let Expr::Bin(op, a, b) = guard else { continue };
        let is_name = |e: &Expr| matches!(e, Expr::Name(n) if n == name);
        let mut value = |e: &Expr| match eval(e) {
            Some(Value::Num(n)) => Some(n),
            _ => None,
        };
        match op {
            Op::Lt | Op::Le if is_name(a) && is_other(b) => {
                if let Some(n) = value(b) {
                    let end = n.saturating_add(u128::from(*op == Op::Le));
                    most = Some(most.map_or(end, |m| m.min(end)));
                }
            }
            Op::Same if is_name(a) && is_other(b) => only = value(b).or(only),
            Op::Same if is_name(b) && is_other(a) => only = value(a).or(only),
            _ => {}
        }
    }
    (most, only)
}

/// Whether a claim uses a name. One that is hidden by another of its name counts too.
fn uses(expr: &Expr, name: &str) -> bool {
    match expr {
        Expr::Is(_) => false,
        Expr::Name(n) => n == name,
        Expr::Own(_, args)
        | Expr::Call(_, args)
        | Expr::Cases(_, _, _, args)
        | Expr::Again(_, args) => args.iter().any(|a| uses(a, name)),
        Expr::Bin(_, a, b) => uses(a, name) || uses(b, name),
        Expr::Elim(of, cases) => uses(of, name) || cases.iter().any(|(_, e)| uses(e, name)),
    }
}

/// The names in scope, with their values. `result` is one of them.
pub type Scope<'a> = [(&'a str, Value)];

pub fn eval(expr: &Expr, scope: &Scope) -> Option<Value> {
    let left = Left {
        steps: Cell::new(MAX_STEPS),
        numbers: Cell::new(MAX_NUMBERS),
    };
    eval_in(expr, scope, None, &left, 0)
}

/// What there is left to spend on one claim.
struct Left {
    steps: Cell<u32>,
    numbers: Cell<u32>,
}

/// One less of it, or `None` if there is none left.
fn spend(left: &Cell<u32>) -> Option<()> {
    left.set(left.get().checked_sub(1)?);
    Some(())
}

/// The rules at hand, if any, with what is left to spend and how deep it is.
fn eval_in(
    expr: &Expr,
    scope: &Scope,
    rules: Option<&Rules>,
    left: &Left,
    depth: u32,
) -> Option<Value> {
    use Value::{Bool, Nothing, Num, Prop, SomeBool, SomeNum};
    let mut eval = |e: &Expr, scope: &Scope| eval_in(e, scope, rules, left, depth);
    Some(match expr {
        Expr::Is(value) => *value,
        Expr::Own(..) => return None,
        Expr::Elim(of, cases) if binder(of).is_some() => {
            let (kind, list) = binder(of)?;
            let (pattern, body) = cases.first()?;
            let mut inner: Vec<(&str, Value)> = scope.to_vec();
            let known = inner.len();
            let mut at = |n: u128, eval: &mut dyn FnMut(&Expr, &Scope) -> Option<Value>| {
                inner.truncate(known);
                pattern.fits(Num(n), &mut inner)?.then_some(())?;
                eval(body, &inner)
            };
            if let Some(list) = list {
                let Value::List(list) = eval(list, scope)? else {
                    return None;
                };
                let mut out = Vec::new();
                let mut holds = true;
                for n in list.items() {
                    match (kind, at(n, &mut eval)?) {
                        ("map", Num(n)) => out.push(n),
                        ("All", Prop(b)) => holds &= b,
                        _ => return None,
                    }
                }
                if kind == "map" {
                    Value::List(List::new(&out)?)
                } else {
                    Prop(holds)
                }
            } else {
                let Pattern::Name(name) = pattern else {
                    return None;
                };
                let is_all = kind == FOR_ALL;
                let (most, only) = limits(is_all, name, body, &mut |e| eval(e, scope));
                let is_whole = only.is_some() || most.is_some_and(|m| m <= MOST_EACH);
                let (from, to) = match only {
                    Some(n) => (n, n.checked_add(1)?),
                    None => (0, most.unwrap_or(MOST_EACH).min(MOST_EACH)),
                };
                let mut is_sure = is_whole;
                // With no end to them, the numbers at hand are the likely ones.
                let near = scope.iter().filter_map(|(_, value)| match value {
                    Num(n) | SomeNum(n) if !is_whole => Some(*n),
                    _ => None,
                });
                let near: Vec<u128> = near.flat_map(|n| [n, n.saturating_add(1)]).collect();
                for n in (from..to).chain(near) {
                    spend(&left.numbers)?;
                    match at(n, &mut eval) {
                        // One that breaks it settles `for all`, and one that fits `for some`.
                        Some(Prop(b)) if b != is_all => return Some(Prop(b)),
                        Some(Prop(_)) => {}
                        Some(_) => return None,
                        None => is_sure = false,
                    }
                }
                is_sure.then_some(Prop(is_all))?
            }
        }
        Expr::Elim(of, cases) => {
            let value = eval(of, scope)?;
            let mut scope: Vec<(&str, Value)> = scope.to_vec();
            let known = scope.len();
            for (pattern, body) in cases {
                scope.truncate(known);
                if pattern.fits(value, &mut scope)? {
                    return eval(body, &scope);
                }
            }
            return None;
        }
        Expr::Cases(_, _, at, args) | Expr::Again(at, args) => {
            let args = args
                .iter()
                .map(|a| eval(a, scope))
                .collect::<Option<Vec<_>>>()?;
            let rules = match expr {
                Expr::Cases(_, rules, ..) => rules,
                _ => rules?,
            };
            spend(&left.steps)?;
            if depth == MAX_CALLS {
                return None;
            }
            for (patterns, body) in rules.all.get(*at)? {
                let mut scope = Vec::new();
                let mut fits = patterns.len() == args.len();
                for (pattern, value) in patterns.iter().zip(&args) {
                    fits = fits && pattern.fits(*value, &mut scope)?;
                }
                if fits {
                    return eval_in(body, &scope, Some(rules), left, depth + 1);
                }
            }
            return None;
        }
        // The last one of a name is the one in scope.
        Expr::Name(name) => scope.iter().rev().find(|(n, _)| n == name)?.1,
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
                ("suc", [Num(a)]) => Num(a.checked_add(1)?),
                ("bit_and", [Num(a), Num(b)]) => Num(a & b),
                ("bit_or", [Num(a), Num(b)]) => Num(a | b),
                ("bit_xor", [Num(a), Num(b)]) => Num(a ^ b),
                ("length", [Value::List(list)]) => Num(list.len as u128),
                ("take", [Num(n), Value::List(list)]) => {
                    let n = usize::try_from(*n).unwrap_or(usize::MAX).min(list.len);
                    Value::List(List::new(&list.items()[..n])?)
                }
                ("drop", [Num(n), Value::List(list)]) => {
                    let n = usize::try_from(*n).unwrap_or(usize::MAX).min(list.len);
                    Value::List(List::new(&list.items()[n..])?)
                }
                ("Some", [Num(a)]) => SomeNum(*a),
                ("Some", [Bool(a)]) => SomeBool(*a),
                ("not", [Bool(a)]) => Bool(!a),
                ("¬", [Prop(a)]) => Prop(!a),
                ("cond", [Bool(c), a, b])
                    if std::mem::discriminant(a) == std::mem::discriminant(b)
                        || (a.is_option() && b.is_option()) =>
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
                (Op::Same, Value::List(a), Value::List(b)) => Prop(a == b),
                (Op::Differs, Value::List(a), Value::List(b)) => Prop(a != b),
                (Op::Append, Value::List(a), Value::List(b)) => {
                    Value::List(List::new(&[a.items(), b.items()].concat())?)
                }
                (Op::Cons, Num(a), Value::List(b)) => {
                    Value::List(List::new(&[vec![a], b.items()].concat())?)
                }
                (
                    Op::Same | Op::Differs,
                    a @ (Nothing | SomeNum(_) | SomeBool(_)),
                    b @ (Nothing | SomeNum(_) | SomeBool(_)),
                ) => Prop((a == b) == (*op == Op::Same)),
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

impl Expr {
    /// Whether it takes a value apart, here or in a definition.
    pub fn has_cases(&self) -> bool {
        match self {
            Expr::Elim(..) | Expr::Cases(..) | Expr::Again(..) => true,
            Expr::Is(_) | Expr::Name(_) => false,
            Expr::Own(_, args) | Expr::Call(_, args) => args.iter().any(Expr::has_cases),
            Expr::Bin(_, a, b) => a.has_cases() || b.has_cases(),
        }
    }

    /// How many operations, names and values it has. At most `MOST_SIZE`, since numbers in
    /// numbers multiply it.
    pub fn size(&self) -> usize {
        let of = |args: &[Expr]| args.iter().map(Expr::size).sum::<usize>();
        let inner = match self {
            Expr::Is(_) | Expr::Name(_) => 0,
            Expr::Own(_, args) | Expr::Call(_, args) => of(args),
            // Each use of a rule is work too.
            Expr::Cases(_, _, _, args) | Expr::Again(_, args) => 20 + of(args),
            // Each number that it tries is work.
            Expr::Elim(of, cases) if binder(of).is_some() => 12 * cases[0].1.size(),
            Expr::Elim(of, cases) => of.size() + cases.iter().map(|(_, e)| e.size()).sum::<usize>(),
            Expr::Bin(_, a, b) => a.size() + b.size(),
        };
        (1 + inner).min(MOST_SIZE)
    }
}
