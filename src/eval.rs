//! Reads and evaluates claims about whole numbers and booleans, by the rules of
//! AnTT's operators and arithmetic. `scripts/check_with_antt.py` checks it.
//! What it can't read exactly gives `None`. `site/eval.js` has the same code.

/// A value, or a claim that holds or not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Value {
    Num(u128),
    Bool(bool),
    Prop(bool),
}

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
            Op::Add | Op::Sub => (65, Side::Left),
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
        Expr::Is(Value::Num(n)) => n.to_string(),
        Expr::Is(Value::Bool(b)) => b.to_string(),
        Expr::Is(Value::Prop(b)) => if *b { "⊤" } else { "⊥" }.to_string(),
        Expr::Name(name) => name.clone(),
        Expr::Own(name, args) => call(name, args),
        Expr::Call(name, args) => call(name, args),
        Expr::Bin(op, a, b) => {
            let (level, side) = op.fixity();
            let part = |e: &Expr, here: Side| match e {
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

/// The prelude's functions that this knows, with how many arguments each takes.
pub const FUNCTIONS: [(&str, usize); 12] = [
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
        && FUNCTIONS.iter().all(|(name, _)| *name != word)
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

/// The names in scope, with their values. `result` is one of them.
pub type Scope<'a> = [(&'a str, Value)];

pub fn eval(expr: &Expr, scope: &Scope) -> Option<Value> {
    use Value::{Bool, Num, Prop};
    Some(match expr {
        Expr::Is(value) => *value,
        Expr::Own(..) => return None,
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
                ("suc", [Num(a)]) => Num(a.checked_add(1)?),
                ("bit_and", [Num(a), Num(b)]) => Num(a & b),
                ("bit_or", [Num(a), Num(b)]) => Num(a | b),
                ("bit_xor", [Num(a), Num(b)]) => Num(a ^ b),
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

impl Expr {
    /// How many operations, names and values it has.
    pub fn size(&self) -> usize {
        1 + match self {
            Expr::Is(_) | Expr::Name(_) => 0,
            Expr::Own(_, args) | Expr::Call(_, args) => args.iter().map(Expr::size).sum(),
            Expr::Bin(_, a, b) => a.size() + b.size(),
        }
    }
}
