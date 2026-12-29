use crate::lexer::is_ident_char;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Truth {
    AlwaysTrue,
    AlwaysFalse,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Tok {
    Int(i128),
    Bool(bool),
    Ident(String),
    LParen,
    RParen,
    Comma,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Caret,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    Not,
    Imp,
    Iff,
    Other(char),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Expr {
    Bool(bool),
    Int(i128),
    Atom(String),
    Not(Box<Expr>),
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    Imp(Box<Expr>, Box<Expr>),
    Iff(Box<Expr>, Box<Expr>),
    Cmp(CmpOp, Box<Expr>, Box<Expr>),
    Bin(ArithOp, Box<Expr>, Box<Expr>),
    Neg(Box<Expr>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CmpOp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

impl CmpOp {
    fn flip(self) -> Self {
        match self {
            CmpOp::Eq => CmpOp::Eq,
            CmpOp::Ne => CmpOp::Ne,
            CmpOp::Lt => CmpOp::Gt,
            CmpOp::Le => CmpOp::Ge,
            CmpOp::Gt => CmpOp::Lt,
            CmpOp::Ge => CmpOp::Le,
        }
    }

    fn negate(self) -> Self {
        match self {
            CmpOp::Eq => CmpOp::Ne,
            CmpOp::Ne => CmpOp::Eq,
            CmpOp::Lt => CmpOp::Ge,
            CmpOp::Le => CmpOp::Gt,
            CmpOp::Gt => CmpOp::Le,
            CmpOp::Ge => CmpOp::Lt,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ArithOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Pow,
    Min,
    Max,
}

/// The number of `0xff` or `0b11` at the start of this, and how long it is.
fn based_number(chars: &[char]) -> Option<(i128, usize)> {
    let len = chars
        .iter()
        .take(140)
        .take_while(|c| is_ident_char(**c))
        .count();
    let word: String = chars[..len].iter().collect();
    let value = crate::eval::number(&word)?;
    Some((i128::try_from(value).ok()?, len))
}

fn tokenize(input: &str) -> Vec<Tok> {
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    let mut toks = Vec::new();
    while i < chars.len() {
        let ch = chars[i];
        if ch.is_whitespace() {
            i += 1;
            continue;
        }
        let next = chars.get(i + 1).copied();
        match (ch, next) {
            ('=', Some('=')) => {
                toks.push(Tok::Eq);
                i += 2;
            }
            ('=', Some('>')) => {
                toks.push(Tok::Imp);
                i += 2;
            }
            ('-', Some('>')) => {
                toks.push(Tok::Imp);
                i += 2;
            }
            ('!', Some('=')) => {
                toks.push(Tok::Ne);
                i += 2;
            }
            ('<', Some('=')) => {
                toks.push(Tok::Le);
                i += 2;
            }
            ('>', Some('=')) => {
                toks.push(Tok::Ge);
                i += 2;
            }
            ('&', Some('&')) => {
                toks.push(Tok::And);
                i += 2;
            }
            ('|', Some('|')) => {
                toks.push(Tok::Or);
                i += 2;
            }
            ('⊤', _) => {
                toks.push(Tok::Bool(true));
                i += 1;
            }
            ('⊥', _) => {
                toks.push(Tok::Bool(false));
                i += 1;
            }
            ('≡', _) | ('=', _) => {
                toks.push(Tok::Eq);
                i += 1;
            }
            ('≠', _) | ('≢', _) => {
                toks.push(Tok::Ne);
                i += 1;
            }
            ('≤', _) => {
                toks.push(Tok::Le);
                i += 1;
            }
            ('≥', _) => {
                toks.push(Tok::Ge);
                i += 1;
            }
            ('∧', _) | ('×', _) => {
                toks.push(Tok::And);
                i += 1;
            }
            ('∨', _) | ('⊎', _) => {
                toks.push(Tok::Or);
                i += if next == Some('₁') { 2 } else { 1 };
            }
            ('¬', _) | ('!', _) => {
                toks.push(Tok::Not);
                i += 1;
            }
            ('→', _) | ('⇒', _) => {
                toks.push(Tok::Imp);
                i += 1;
            }
            ('(', _) => {
                toks.push(Tok::LParen);
                i += 1;
            }
            (')', _) => {
                toks.push(Tok::RParen);
                i += 1;
            }
            (',', _) => {
                toks.push(Tok::Comma);
                i += 1;
            }
            ('+', _) => {
                toks.push(Tok::Plus);
                i += 1;
            }
            ('-', _) => {
                toks.push(Tok::Minus);
                i += 1;
            }
            ('*', _) => {
                toks.push(Tok::Star);
                i += 1;
            }
            ('/', _) => {
                toks.push(Tok::Slash);
                i += 1;
            }
            ('%', _) => {
                toks.push(Tok::Percent);
                i += 1;
            }
            ('^', _) => {
                toks.push(Tok::Caret);
                i += 1;
            }
            ('↔', _) => {
                toks.push(Tok::Iff);
                i += 1;
            }
            ('<', _) => {
                toks.push(Tok::Lt);
                i += 1;
            }
            ('>', _) => {
                toks.push(Tok::Gt);
                i += 1;
            }
            // What isn't a number of this kind stays a `0` and a name.
            ('0', Some('x' | 'b')) if based_number(&chars[i..]).is_some() => {
                let (value, len) = based_number(&chars[i..]).unwrap_or((0, 1));
                toks.push(Tok::Int(value));
                i += len;
            }
            _ if ch.is_ascii_digit() => {
                let start = i;
                while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '_') {
                    i += 1;
                }
                let raw: String = chars[start..i].iter().filter(|c| **c != '_').collect();
                if let Ok(v) = raw.parse::<i128>() {
                    toks.push(Tok::Int(v));
                } else {
                    toks.push(Tok::Ident(raw));
                }
            }
            _ if is_ident_char(ch) => {
                let start = i;
                // AnTT names may hold primes and inner dashes: `x'`, `T-Trait`.
                while i < chars.len()
                    && (is_ident_char(chars[i])
                        || matches!(chars[i], '.' | '\'')
                        || (chars[i] == '-'
                            && chars
                                .get(i + 1)
                                .is_some_and(|c| is_ident_char(*c) && *c != '_')))
                {
                    i += 1;
                }
                let s: String = chars[start..i].iter().collect();
                match s.as_str() {
                    "true" | "Unit" => toks.push(Tok::Bool(true)),
                    "false" => toks.push(Tok::Bool(false)),
                    _ => toks.push(Tok::Ident(s)),
                }
            }
            _ => {
                toks.push(Tok::Other(ch));
                i += 1;
            }
        }
    }
    toks
}

fn tok_text(tok: &Tok) -> String {
    match tok {
        Tok::Int(v) => v.to_string(),
        Tok::Bool(b) => b.to_string(),
        Tok::Ident(s) => s.clone(),
        Tok::Other(c) => c.to_string(),
        Tok::LParen => "(".into(),
        Tok::RParen => ")".into(),
        Tok::Comma => ",".into(),
        Tok::Plus => "+".into(),
        Tok::Minus => "-".into(),
        Tok::Star => "*".into(),
        Tok::Slash => "/".into(),
        Tok::Percent => "%".into(),
        Tok::Caret => "^".into(),
        Tok::Eq => "==".into(),
        Tok::Ne => "!=".into(),
        Tok::Lt => "<".into(),
        Tok::Le => "<=".into(),
        Tok::Gt => ">".into(),
        Tok::Ge => ">=".into(),
        Tok::And => "&&".into(),
        Tok::Or => "||".into(),
        Tok::Not => "!".into(),
        Tok::Imp => "=>".into(),
        Tok::Iff => "<=>".into(),
    }
}

/// Words that bind or branch. This parser doesn't model them, so a clause that
/// has one is left undecided.
fn is_binder(word: &str) -> bool {
    matches!(
        word,
        "let" | "in" | "elim" | "record" | "do" | "if" | "then" | "else" | "λ" | "Σ" | "Π"
    )
}

/// Whether a clause is too long or too nested to judge. A real one never is,
/// and this parser recurses, so a hostile one could use up the stack.
fn is_too_large(toks: &[Tok]) -> bool {
    let mut depth = 0i32;
    let mut deepest = 0;
    let mut nested = 0;
    for tok in toks {
        match tok {
            Tok::LParen => depth += 1,
            Tok::RParen => depth -= 1,
            Tok::Not | Tok::Imp | Tok::Caret => nested += 1,
            _ => {}
        }
        deepest = deepest.max(depth);
    }
    toks.len() > 4096 || deepest > 64 || nested > 256
}

struct Parser {
    toks: Vec<Tok>,
    pos: usize,
}

impl Parser {
    fn new(toks: Vec<Tok>) -> Self {
        Self { toks, pos: 0 }
    }

    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }

    fn next(&mut self) -> Option<Tok> {
        let t = self.toks.get(self.pos).cloned();
        if t.is_some() {
            self.pos += 1;
        }
        t
    }

    fn parse_imp(&mut self) -> Option<Expr> {
        let lhs = self.parse_iff()?;
        if matches!(self.peek(), Some(Tok::Imp)) {
            self.next();
            let rhs = self.parse_imp()?;
            return Some(Expr::Imp(Box::new(lhs), Box::new(rhs)));
        }
        Some(lhs)
    }

    fn parse_iff(&mut self) -> Option<Expr> {
        let lhs = self.parse_or()?;
        if matches!(self.peek(), Some(Tok::Iff)) {
            self.next();
            let rhs = self.parse_or()?;
            return Some(Expr::Iff(Box::new(lhs), Box::new(rhs)));
        }
        Some(lhs)
    }

    fn parse_or(&mut self) -> Option<Expr> {
        let mut lhs = self.parse_and()?;
        while matches!(self.peek(), Some(Tok::Or)) {
            self.next();
            let rhs = self.parse_and()?;
            lhs = Expr::Or(Box::new(lhs), Box::new(rhs));
        }
        Some(lhs)
    }

    fn parse_and(&mut self) -> Option<Expr> {
        let mut lhs = self.parse_not()?;
        while matches!(self.peek(), Some(Tok::And)) {
            self.next();
            let rhs = self.parse_not()?;
            lhs = Expr::And(Box::new(lhs), Box::new(rhs));
        }
        Some(lhs)
    }

    fn parse_not(&mut self) -> Option<Expr> {
        if matches!(self.peek(), Some(Tok::Not)) {
            self.next();
            let inner = self.parse_not()?;
            return Some(Expr::Not(Box::new(inner)));
        }
        self.parse_cmp()
    }

    fn parse_cmp(&mut self) -> Option<Expr> {
        let lhs = self.parse_add()?;
        let op = match self.peek() {
            Some(Tok::Eq) => CmpOp::Eq,
            Some(Tok::Ne) => CmpOp::Ne,
            Some(Tok::Lt) => CmpOp::Lt,
            Some(Tok::Le) => CmpOp::Le,
            Some(Tok::Gt) => CmpOp::Gt,
            Some(Tok::Ge) => CmpOp::Ge,
            _ => return Some(lhs),
        };
        self.next();
        let rhs = self.parse_add()?;
        Some(Expr::Cmp(op, Box::new(lhs), Box::new(rhs)))
    }

    fn parse_add(&mut self) -> Option<Expr> {
        let mut lhs = self.parse_mul()?;
        loop {
            let op = match self.peek() {
                Some(Tok::Plus) => ArithOp::Add,
                Some(Tok::Minus) => ArithOp::Sub,
                _ => break,
            };
            self.next();
            let rhs = self.parse_mul()?;
            lhs = Expr::Bin(op, Box::new(lhs), Box::new(rhs));
        }
        Some(lhs)
    }

    fn parse_mul(&mut self) -> Option<Expr> {
        let mut lhs = self.parse_power()?;
        loop {
            let op = match self.peek() {
                Some(Tok::Star) => ArithOp::Mul,
                Some(Tok::Slash) => ArithOp::Div,
                Some(Tok::Percent) => ArithOp::Rem,
                _ => break,
            };
            self.next();
            let rhs = self.parse_power()?;
            lhs = Expr::Bin(op, Box::new(lhs), Box::new(rhs));
        }
        Some(lhs)
    }

    fn parse_power(&mut self) -> Option<Expr> {
        let base = self.parse_unary()?;
        if matches!(self.peek(), Some(Tok::Caret)) {
            self.next();
            let exponent = self.parse_power()?;
            return Some(Expr::Bin(ArithOp::Pow, Box::new(base), Box::new(exponent)));
        }
        Some(base)
    }

    fn parse_unary(&mut self) -> Option<Expr> {
        if matches!(self.peek(), Some(Tok::Minus)) {
            self.next();
            let inner = self.parse_unary()?;
            return Some(Expr::Neg(Box::new(inner)));
        }
        if matches!(self.peek(), Some(Tok::Plus)) {
            self.next();
            return self.parse_unary();
        }
        self.parse_primary()
    }

    fn is_at_argument(&self) -> bool {
        matches!(
            self.peek(),
            Some(Tok::Ident(_) | Tok::Int(_) | Tok::Bool(_) | Tok::LParen)
        )
    }

    /// One argument of a function: a name, a number, or something in brackets.
    fn parse_argument(&mut self) -> Option<Expr> {
        match self.next()? {
            Tok::Int(v) => Some(Expr::Int(v)),
            Tok::Ident(name) if !is_binder(&name) => Some(Expr::Atom(name)),
            Tok::LParen => {
                let inner = self.parse_imp()?;
                matches!(self.next(), Some(Tok::RParen)).then_some(inner)
            }
            _ => None,
        }
    }

    fn parse_primary(&mut self) -> Option<Expr> {
        match self.next()? {
            Tok::Bool(b) => Some(Expr::Bool(b)),
            Tok::Int(v) => Some(Expr::Int(v)),
            Tok::Ident(name) if is_binder(&name) => None,
            Tok::Ident(name) => {
                if let Some(op) = match name.as_str() {
                    "min" => Some(ArithOp::Min),
                    "max" => Some(ArithOp::Max),
                    _ => None,
                } {
                    let start = self.pos;
                    if let (Some(a), Some(b)) = (self.parse_argument(), self.parse_argument()) {
                        if !self.is_at_argument() {
                            return Some(Expr::Bin(op, Box::new(a), Box::new(b)));
                        }
                    }
                    self.pos = start;
                }
                // Application, `f x (g y)` or `f(x)`, is one opaque atom.
                let mut atom = name;
                loop {
                    match self.peek() {
                        Some(Tok::Ident(s)) if is_binder(s) => return None,
                        Some(Tok::Ident(_) | Tok::Int(_) | Tok::Bool(_)) => {
                            let tok = self.next()?;
                            atom.push(' ');
                            atom.push_str(&tok_text(&tok));
                        }
                        Some(Tok::LParen) => {
                            atom.push(' ');
                            let mut depth = 0usize;
                            loop {
                                let tok = self.next()?;
                                atom.push_str(&tok_text(&tok));
                                atom.push(' ');
                                match tok {
                                    Tok::LParen => depth += 1,
                                    Tok::RParen => depth -= 1,
                                    _ => {}
                                }
                                if depth == 0 {
                                    break;
                                }
                            }
                        }
                        _ => return Some(Expr::Atom(atom)),
                    }
                }
            }
            Tok::LParen => {
                if matches!(self.peek(), Some(Tok::RParen)) {
                    self.next();
                    return Some(Expr::Atom("()".to_string()));
                }
                let inner = self.parse_imp()?;
                if !matches!(self.next(), Some(Tok::RParen)) {
                    return None;
                }
                Some(inner)
            }
            _ => None,
        }
    }
}

fn eval_const_int(expr: &Expr) -> Option<i128> {
    match expr {
        Expr::Int(v) => Some(*v),
        Expr::Neg(inner) => eval_const_int(inner)?.checked_neg(),
        Expr::Bin(op, l, r) => {
            let lv = eval_const_int(l)?;
            let rv = eval_const_int(r)?;
            match op {
                ArithOp::Add => lv.checked_add(rv),
                // Subtraction on ℕ stops at 0.
                ArithOp::Sub => lv.checked_sub(rv).map(|v| v.max(0)),
                ArithOp::Mul => lv.checked_mul(rv),
                // On ℕ, dividing by 0 gives 0, and the rest is all of it.
                ArithOp::Div if rv == 0 => Some(0),
                ArithOp::Rem if rv == 0 => Some(lv),
                ArithOp::Div => lv.checked_div(rv),
                ArithOp::Rem => lv.checked_rem(rv),
                ArithOp::Min => Some(lv.min(rv)),
                ArithOp::Max => Some(lv.max(rv)),
                ArithOp::Pow if (0..128).contains(&rv) => lv.checked_pow(rv as u32),
                _ => None,
            }
        }
        _ => None,
    }
}

fn simplify_arith(expr: &Expr) -> Expr {
    if let Some(v) = eval_const_int(expr) {
        return Expr::Int(v);
    }
    match expr {
        Expr::Neg(inner) => Expr::Neg(Box::new(simplify_arith(inner))),
        Expr::Bin(op, l, r) => {
            let sl = simplify_arith(l);
            let sr = simplify_arith(r);
            match (*op, &sl, &sr) {
                (ArithOp::Add, x, Expr::Int(0)) | (ArithOp::Add, Expr::Int(0), x) => x.clone(),
                (ArithOp::Sub, x, Expr::Int(0)) => x.clone(),
                (ArithOp::Sub, x, y) if x == y => Expr::Int(0),
                (ArithOp::Mul, _, Expr::Int(0)) | (ArithOp::Mul, Expr::Int(0), _) => Expr::Int(0),
                (ArithOp::Mul, x, Expr::Int(1)) | (ArithOp::Mul, Expr::Int(1), x) => x.clone(),
                (ArithOp::Div | ArithOp::Pow, x, Expr::Int(1)) => x.clone(),
                (ArithOp::Pow, _, Expr::Int(0)) => Expr::Int(1),
                (ArithOp::Div, _, Expr::Int(0))
                | (ArithOp::Div | ArithOp::Rem, Expr::Int(0), _) => Expr::Int(0),
                (ArithOp::Rem, _, Expr::Int(1)) => Expr::Int(0),
                (ArithOp::Rem, x, Expr::Int(0)) => x.clone(),
                (ArithOp::Rem, x, y) if x == y => Expr::Int(0),
                (ArithOp::Min | ArithOp::Max, x, y) if x == y => x.clone(),
                _ => Expr::Bin(*op, Box::new(sl), Box::new(sr)),
            }
        }
        _ => expr.clone(),
    }
}

/// The most parts of an "and" or an "or" to compare pair by pair.
const MAX_PAIRED: usize = 64;

fn expr_truth_unsigned(expr: &Expr, unsigned_vars: &[(String, Option<u128>)]) -> Truth {
    let is_unsigned = |name: &str| unsigned_vars.iter().any(|(v, _)| v == name);
    match expr {
        Expr::Bool(true) => Truth::AlwaysTrue,
        Expr::Bool(false) => Truth::AlwaysFalse,
        Expr::Not(inner) => match expr_truth_unsigned(inner, unsigned_vars) {
            Truth::AlwaysTrue => Truth::AlwaysFalse,
            Truth::AlwaysFalse => Truth::AlwaysTrue,
            Truth::Unknown => Truth::Unknown,
        },
        Expr::Cmp(op, l, r) => {
            let sl = simplify_arith(l);
            let sr = simplify_arith(r);
            if let (Some(lv), Some(rv)) = (eval_const_int(&sl), eval_const_int(&sr)) {
                let b = match op {
                    CmpOp::Eq => lv == rv,
                    CmpOp::Ne => lv != rv,
                    CmpOp::Lt => lv < rv,
                    CmpOp::Le => lv <= rv,
                    CmpOp::Gt => lv > rv,
                    CmpOp::Ge => lv >= rv,
                };
                return if b {
                    Truth::AlwaysTrue
                } else {
                    Truth::AlwaysFalse
                };
            }
            if sl == sr {
                return match op {
                    CmpOp::Eq | CmpOp::Le | CmpOp::Ge => Truth::AlwaysTrue,
                    CmpOp::Ne | CmpOp::Lt | CmpOp::Gt => Truth::AlwaysFalse,
                };
            }
            if let (Some(left), Some(right)) = (range(&sl, &is_unsigned), range(&sr, &is_unsigned))
            {
                return match compare(*op, left, right) {
                    Truth::Unknown => compare_built(*op, &sl, &sr, &is_unsigned),
                    truth => truth,
                };
            }
            match (op, &sl, &sr) {
                (CmpOp::Lt, Expr::Atom(name), Expr::Int(0)) if is_unsigned(name) => {
                    Truth::AlwaysFalse
                }
                (CmpOp::Gt, Expr::Int(0), Expr::Atom(name)) if is_unsigned(name) => {
                    Truth::AlwaysFalse
                }
                (CmpOp::Lt, Expr::Atom(name), Expr::Int(v)) if *v < 0 && is_unsigned(name) => {
                    Truth::AlwaysFalse
                }
                (CmpOp::Le, Expr::Atom(name), Expr::Int(v)) if *v < 0 && is_unsigned(name) => {
                    Truth::AlwaysFalse
                }
                (CmpOp::Eq, Expr::Atom(name), Expr::Int(v)) if *v < 0 && is_unsigned(name) => {
                    Truth::AlwaysFalse
                }
                _ => Truth::Unknown,
            }
        }
        Expr::And(..) => {
            let mut parts = Vec::new();
            collect_and(expr, &mut parts);
            let truths: Vec<_> = parts
                .iter()
                .map(|p| expr_truth_unsigned(p, unsigned_vars))
                .collect();
            if truths.contains(&Truth::AlwaysFalse) {
                Truth::AlwaysFalse
            } else if truths.iter().all(|t| *t == Truth::AlwaysTrue) {
                Truth::AlwaysTrue
            } else if parts.len() <= MAX_PAIRED && has_contradiction(&parts) {
                Truth::AlwaysFalse
            } else {
                Truth::Unknown
            }
        }
        Expr::Or(..) => {
            let mut parts = Vec::new();
            collect_or(expr, &mut parts);
            let truths: Vec<_> = parts
                .iter()
                .map(|p| expr_truth_unsigned(p, unsigned_vars))
                .collect();
            if truths.contains(&Truth::AlwaysTrue) {
                Truth::AlwaysTrue
            } else if truths.iter().all(|t| *t == Truth::AlwaysFalse) {
                Truth::AlwaysFalse
            } else if parts.len() <= MAX_PAIRED && has_tautology(&parts) {
                Truth::AlwaysTrue
            } else {
                Truth::Unknown
            }
        }
        Expr::Imp(l, r) => {
            let lt = expr_truth_unsigned(l, unsigned_vars);
            let rt = expr_truth_unsigned(r, unsigned_vars);
            if lt == Truth::AlwaysFalse || rt == Truth::AlwaysTrue || l == r {
                return Truth::AlwaysTrue;
            }
            if lt == Truth::AlwaysTrue && rt == Truth::AlwaysFalse {
                return Truth::AlwaysFalse;
            }
            // `l → r` is `¬ l ⊎ r`.
            let not_l = Expr::Not(l.clone());
            let mut parts = vec![&not_l];
            collect_or(r, &mut parts);
            if parts.len() <= MAX_PAIRED && has_tautology(&parts) {
                Truth::AlwaysTrue
            } else {
                Truth::Unknown
            }
        }
        Expr::Iff(l, r) => {
            let lt = expr_truth_unsigned(l, unsigned_vars);
            let rt = expr_truth_unsigned(r, unsigned_vars);
            if l == r {
                Truth::AlwaysTrue
            } else if is_negation_of(l, r) {
                Truth::AlwaysFalse
            } else if lt == Truth::Unknown || rt == Truth::Unknown {
                Truth::Unknown
            } else if lt == rt {
                Truth::AlwaysTrue
            } else {
                Truth::AlwaysFalse
            }
        }
        _ => Truth::Unknown,
    }
}

/// The least that a natural number can be, and the most, where that is known.
type Range = (i128, Option<i128>);

/// What values a natural number can take, or `None` if it may be none.
fn range(expr: &Expr, is_unsigned: &dyn Fn(&str) -> bool) -> Option<Range> {
    match expr {
        Expr::Int(v) if *v >= 0 => Some((*v, Some(*v))),
        Expr::Atom(name) if is_unsigned(name) => Some((0, None)),
        Expr::Bin(op, l, r) => {
            let (low, high) = range(l, is_unsigned)?;
            let (by, by_most) = range(r, is_unsigned)?;
            let most =
                |f: fn(i128, i128) -> Option<i128>| high.zip(by_most).and_then(|(a, b)| f(a, b));
            Some(match op {
                ArithOp::Add => (low.saturating_add(by), most(i128::checked_add)),
                ArithOp::Mul => (low.saturating_mul(by), most(i128::checked_mul)),
                // Subtraction on ℕ stops at 0.
                ArithOp::Sub => (
                    by_most.map_or(0, |b| (low - b).max(0)),
                    high.map(|h| (h - by).max(0)),
                ),
                // Dividing by 0 gives 0, and the rest is all of it.
                ArithOp::Div => (
                    by_most.filter(|_| by > 0).map_or(0, |b| low / b),
                    high.map(|h| h / by.max(1)),
                ),
                ArithOp::Rem if by > 0 => (
                    0,
                    match (high, by_most.map(|b| b - 1)) {
                        (Some(a), Some(b)) => Some(a.min(b)),
                        (a, b) => a.or(b),
                    },
                ),
                ArithOp::Rem => (0, high),
                ArithOp::Min => (
                    low.min(by),
                    match (high, by_most) {
                        (Some(a), Some(b)) => Some(a.min(b)),
                        (a, b) => a.or(b),
                    },
                ),
                ArithOp::Max => (low.max(by), high.zip(by_most).map(|(a, b)| a.max(b))),
                ArithOp::Pow => (i128::from(low > 0), None),
            })
        }
        _ => None,
    }
}

/// How deep to look for a reason that one number is no larger than another.
const MAX_REASONS: usize = 4;

/// Whether `l` is never above `r`, by how the two are built. Both are natural.
fn never_above(l: &Expr, r: &Expr, depth: usize) -> bool {
    if l == r {
        return true;
    }
    let Some(depth) = depth.checked_sub(1) else {
        return false;
    };
    let is_below = |a: &Expr, b: &Expr| never_above(a, b, depth);
    if let Expr::Bin(op, a, b) = l {
        let holds = match op {
            ArithOp::Sub | ArithOp::Div | ArithOp::Rem => is_below(a, r),
            ArithOp::Min => is_below(a, r) || is_below(b, r),
            ArithOp::Max => is_below(a, r) && is_below(b, r),
            _ => false,
        };
        if holds {
            return true;
        }
    }
    let Expr::Bin(op, c, d) = r else {
        return false;
    };
    match op {
        ArithOp::Max => is_below(l, c) || is_below(l, d),
        ArithOp::Min => is_below(l, c) && is_below(l, d),
        ArithOp::Add => {
            is_below(l, c)
                || is_below(l, d)
                || matches!(l, Expr::Bin(ArithOp::Add, a, b)
                    if is_below(a, c) && is_below(b, d) || is_below(a, d) && is_below(b, c))
        }
        _ => false,
    }
}

/// Whether `l` is always below `r`, by how the two are built.
fn always_below(l: &Expr, r: &Expr, is_unsigned: &dyn Fn(&str) -> bool) -> bool {
    let adds = |e: &Expr| range(e, is_unsigned).is_some_and(|(low, _)| low > 0);
    matches!(r, Expr::Bin(ArithOp::Add, a, b)
        if adds(b) && never_above(l, a, MAX_REASONS) || adds(a) && never_above(l, b, MAX_REASONS))
}

/// What two natural numbers compare to, by how they are built.
fn compare_built(op: CmpOp, l: &Expr, r: &Expr, is_unsigned: &dyn Fn(&str) -> bool) -> Truth {
    let (below, above) = (
        always_below(l, r, is_unsigned),
        always_below(r, l, is_unsigned),
    );
    let (yes, no) = match op {
        CmpOp::Eq => (false, below || above),
        CmpOp::Ne => (below || above, false),
        CmpOp::Lt => (below, never_above(r, l, MAX_REASONS)),
        CmpOp::Le => (never_above(l, r, MAX_REASONS), above),
        CmpOp::Gt => return compare_built(CmpOp::Lt, r, l, is_unsigned),
        CmpOp::Ge => return compare_built(CmpOp::Le, r, l, is_unsigned),
    };
    match (yes, no) {
        (true, _) => Truth::AlwaysTrue,
        (_, true) => Truth::AlwaysFalse,
        _ => Truth::Unknown,
    }
}

/// What two numbers compare to, if every one that they can be agrees.
fn compare(op: CmpOp, left: Range, right: Range) -> Truth {
    let below = left.1.is_some_and(|most| most < right.0);
    let above = right.1.is_some_and(|most| most < left.0);
    let (yes, no) = match op {
        CmpOp::Eq => (false, below || above),
        CmpOp::Ne => (below || above, false),
        CmpOp::Lt => (below, right.1.is_some_and(|most| most <= left.0)),
        CmpOp::Le => (left.1.is_some_and(|most| most <= right.0), above),
        CmpOp::Gt => return compare(CmpOp::Lt, right, left),
        CmpOp::Ge => return compare(CmpOp::Le, right, left),
    };
    match (yes, no) {
        (true, _) => Truth::AlwaysTrue,
        (_, true) => Truth::AlwaysFalse,
        _ => Truth::Unknown,
    }
}

fn collect_and<'a>(e: &'a Expr, out: &mut Vec<&'a Expr>) {
    if let Expr::And(l, r) = e {
        collect_and(l, out);
        collect_and(r, out);
    } else {
        out.push(e);
    }
}

fn collect_or<'a>(e: &'a Expr, out: &mut Vec<&'a Expr>) {
    if let Expr::Or(l, r) = e {
        collect_or(l, out);
        collect_or(r, out);
    } else {
        out.push(e);
    }
}

fn is_negation_of(a: &Expr, b: &Expr) -> bool {
    if let Expr::Not(inner) = a {
        if inner.as_ref() == b {
            return true;
        }
    }
    if let Expr::Not(inner) = b {
        if inner.as_ref() == a {
            return true;
        }
    }
    if let (Expr::Cmp(op1, l1, r1), Expr::Cmp(op2, l2, r2)) = (a, b) {
        let sl1 = simplify_arith(l1);
        let sr1 = simplify_arith(r1);
        let sl2 = simplify_arith(l2);
        let sr2 = simplify_arith(r2);
        if sl1 == sl2 && sr1 == sr2 && op1.negate() == *op2 {
            return true;
        }
        if sl1 == sr2 && sr1 == sl2 && op1.negate() == op2.flip() {
            return true;
        }
    }
    false
}

fn extract_var_bound(e: &Expr) -> Option<(String, CmpOp, i128)> {
    let Expr::Cmp(op, l, r) = e else {
        return None;
    };
    let sl = simplify_arith(l);
    let sr = simplify_arith(r);
    match (&sl, &sr) {
        (Expr::Atom(name), Expr::Int(v)) => Some((name.clone(), *op, *v)),
        (Expr::Int(v), Expr::Atom(name)) => Some((name.clone(), op.flip(), *v)),
        _ => None,
    }
}

fn bounds_conflict(op1: CmpOp, v1: i128, op2: CmpOp, v2: i128) -> bool {
    let min_v = |op: CmpOp, v: i128| -> Option<(i128, bool)> {
        match op {
            CmpOp::Eq => Some((v, true)),
            CmpOp::Ge => Some((v, true)),
            CmpOp::Gt => Some((v, false)),
            _ => None,
        }
    };
    let max_v = |op: CmpOp, v: i128| -> Option<(i128, bool)> {
        match op {
            CmpOp::Eq => Some((v, true)),
            CmpOp::Le => Some((v, true)),
            CmpOp::Lt => Some((v, false)),
            _ => None,
        }
    };
    if let (Some((lo, lo_inc)), Some((hi, hi_inc))) = (min_v(op1, v1), max_v(op2, v2)) {
        if lo > hi || (lo == hi && !(lo_inc && hi_inc)) {
            return true;
        }
    }
    if let (Some((lo, lo_inc)), Some((hi, hi_inc))) = (min_v(op2, v2), max_v(op1, v1)) {
        if lo > hi || (lo == hi && !(lo_inc && hi_inc)) {
            return true;
        }
    }
    if op1 == CmpOp::Eq && op2 == CmpOp::Ne && v1 == v2 {
        return true;
    }
    if op2 == CmpOp::Eq && op1 == CmpOp::Ne && v1 == v2 {
        return true;
    }
    false
}

fn has_contradiction(conjuncts: &[&Expr]) -> bool {
    for i in 0..conjuncts.len() {
        for j in (i + 1)..conjuncts.len() {
            if is_negation_of(conjuncts[i], conjuncts[j]) {
                return true;
            }
            if let (Some((v1, op1, n1)), Some((v2, op2, n2))) = (
                extract_var_bound(conjuncts[i]),
                extract_var_bound(conjuncts[j]),
            ) {
                if v1 == v2 && bounds_conflict(op1, n1, op2, n2) {
                    return true;
                }
            }
        }
    }
    false
}

fn has_tautology(disjuncts: &[&Expr]) -> bool {
    for i in 0..disjuncts.len() {
        for j in (i + 1)..disjuncts.len() {
            if is_negation_of(disjuncts[i], disjuncts[j]) {
                return true;
            }
        }
    }
    false
}

pub fn eval_truth(body: &str, unsigned_vars: &[(String, Option<u128>)]) -> Truth {
    let norm = body.split_whitespace().collect::<Vec<_>>().join(" ");
    if matches!(norm.as_str(), "true" | "⊤" | "() ≡ ()" | "() == ()" | "()") {
        return Truth::AlwaysTrue;
    }
    if matches!(norm.as_str(), "false" | "⊥" | "0 ≡ 1" | "0 == 1") {
        return Truth::AlwaysFalse;
    }
    let toks = tokenize(body);
    if toks.is_empty() || is_too_large(&toks) {
        return Truth::Unknown;
    }
    let mut parser = Parser::new(toks);
    let Some(expr) = parser.parse_imp() else {
        return Truth::Unknown;
    };
    if parser.pos != parser.toks.len() {
        return Truth::Unknown;
    }
    expr_truth_unsigned(&expr, unsigned_vars)
}

pub fn is_redundant_unsigned_bound(body: &str, var: &str, max_val: Option<u128>) -> bool {
    let toks = tokenize(body);
    if toks.is_empty() || is_too_large(&toks) {
        return false;
    }
    let mut parser = Parser::new(toks);
    let Some(expr) = parser.parse_imp() else {
        return false;
    };
    if parser.pos != parser.toks.len() {
        return false;
    }
    let mut conjuncts = Vec::new();
    collect_and(&expr, &mut conjuncts);
    if conjuncts.is_empty() {
        return false;
    }
    conjuncts.iter().all(|c| {
        let Some((name, op, val)) = extract_var_bound(c) else {
            return false;
        };
        if name != var {
            return false;
        }
        match op {
            CmpOp::Ge => val <= 0,
            CmpOp::Gt => val < 0,
            CmpOp::Le => match max_val {
                Some(m) => val >= 0 && (val as u128) >= m,
                None => false,
            },
            CmpOp::Lt => match max_val {
                Some(m) => val >= 0 && (val as u128) > m,
                None => false,
            },
            _ => false,
        }
    })
}

/// Whether an operator or a binder looser than `×` stands outside of brackets,
/// so that a `×` there doesn't split the whole claim.
fn has_loose_operator(text: &str) -> bool {
    let mut depth = 0i32;
    let mut word = String::new();
    // A binder is `(x : T)` with nothing but `×` or `→` after it.
    let mut has_binder = false;
    for ch in text.chars().chain([' ']) {
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ':' if depth == 1 => has_binder = true,
            _ => {}
        }
        let is_name = is_ident_char(ch) || matches!(ch, '.' | '-' | '\'');
        if depth == 0 && matches!(ch, '→' | '↔' | '⊎' | '∨' | 'λ' | '|' | '↦' | '=') {
            return true;
        }
        if depth == 0 && is_name {
            word.push(ch);
        } else {
            if matches!(word.as_str(), "let" | "in" | "if" | "elim") {
                return true;
            }
            word.clear();
        }
    }
    has_binder
}

/// The text inside brackets that hold all of it, such as `a` of `( (a) )`.
fn unwrapped(text: &str) -> &str {
    let mut text = text.trim();
    while let Some(inner) = text.strip_prefix('(').and_then(|t| t.strip_suffix(')')) {
        let mut depth = 0i32;
        if inner.chars().any(|c| {
            depth += i32::from(c == '(') - i32::from(c == ')');
            depth < 0
        }) {
            break;
        }
        text = inner.trim();
    }
    text
}

/// Splits at a sign outside of brackets.
fn split_outside<'a>(text: &'a str, signs: &[char]) -> Vec<&'a str> {
    let mut depth = 0i32;
    text.split(|c: char| {
        depth += i32::from("([{".contains(c)) - i32::from(")]}".contains(c));
        depth == 0 && signs.contains(&c)
    })
    .collect()
}

/// The parts of a claim, each with a key. Two that say the same get one key,
/// whatever their brackets, spaces and order: `(b ≡ a)` and `a ≡ b`.
pub fn claims(body: &str) -> Vec<(String, String)> {
    let body = unwrapped(body);
    let shown = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let spaced = |text: &str| {
        let mut out = String::new();
        for ch in text.chars() {
            if matches!(ch, '(' | ')' | '[' | ']') {
                out.extend([' ', ch, ' ']);
            } else {
                out.push(ch);
            }
        }
        shown(&out)
    };
    // `a ≡ b && c` is about `b && c`. With no `≡`, `&&` joins two claims.
    let signs: &[char] = if body.contains('≡') {
        &['×', '∧']
    } else {
        &['×', '∧', '&']
    };
    let mut parts = split_outside(body, signs);
    parts.retain(|p| !p.trim().is_empty());
    if has_loose_operator(body) {
        // `P → A × B` promises both only under `P`, so its parts say so.
        let mut under = String::from("…");
        let mut out = Vec::new();
        for part in &parts {
            let mut depth = 0i32;
            let mut cut = 0;
            for (at, c) in part.char_indices() {
                depth += i32::from("([{".contains(c)) - i32::from(")]}".contains(c));
                if depth == 0 && matches!(c, '→' | '↔' | '⊎' | '∨') {
                    cut = at + c.len_utf8();
                }
            }
            let is_other = cut == 0 && has_loose_operator(part);
            let (above, own) = part.split_at(cut);
            under.push_str(&spaced(above));
            out.push((format!("{under} {}", spaced(own)), shown(part)));
            if is_other {
                under.push_str(&spaced(own));
            }
        }
        return out;
    }
    if parts.len() > 1 {
        return parts.iter().flat_map(|p| claims(p)).collect();
    }
    let sides: Vec<&str> = split_outside(body, &['≡']);
    let key = if let [a, b] = sides.as_slice() {
        let (a, b) = (spaced(unwrapped(a)), spaced(unwrapped(b)));
        if a <= b {
            format!("{a} ≡ {b}")
        } else {
            format!("{b} ≡ {a}")
        }
    } else {
        spaced(body)
    };
    vec![(key, shown(body))]
}

pub fn split_conjuncts(body: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    let chars: Vec<char> = body.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        match ch {
            '(' | '[' | '{' => {
                depth += 1;
                cur.push(ch);
                i += 1;
            }
            ')' | ']' | '}' => {
                depth = (depth - 1).max(0);
                cur.push(ch);
                i += 1;
            }
            '&' if depth == 0 && chars.get(i + 1) == Some(&'&') => {
                let s = cur.split_whitespace().collect::<Vec<_>>().join(" ");
                if !s.is_empty() {
                    parts.push(s);
                }
                cur.clear();
                i += 2;
            }
            '∧' | '×' if depth == 0 => {
                let s = cur.split_whitespace().collect::<Vec<_>>().join(" ");
                if !s.is_empty() {
                    parts.push(s);
                }
                cur.clear();
                i += 1;
            }
            _ => {
                cur.push(ch);
                i += 1;
            }
        }
    }
    let s = cur.split_whitespace().collect::<Vec<_>>().join(" ");
    if !s.is_empty() {
        parts.push(s);
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn truth(body: &str) -> Truth {
        eval_truth(body, &[("n".to_string(), None)])
    }

    #[test]
    fn decides_antt_connectives() {
        for body in [
            "⊤ × ⊤",
            "result ≡ x ⊎ ⊤",
            "specs.larger x y ≡ specs.larger x y",
            "f (λ i. i) ≡ f (λ i. i)",
            "result ≡ x ∨₁ ⊤",
            "Unit",
            "n < 0 → ⊥",
            "0 ≢ 1",
            "0 ≤ n",
            "0 ≤ n * n - 3",
            "n + 1 ≢ 0",
            "n % 8 < 8",
            "n ^ 2 ≤ n ^ 2",
            "2 ^ 2 ^ 3 ≡ 256",
            "n ≤ 3 ↔ n ≤ 3",
            "⊤ ↔ 1 ≤ 2",
            "min n 3 ≤ 3",
            "min n (n * 2) ≤ n",
            "max 2 (1 + 0) ≡ 2",
            "2 ≤ max n 2",
            "n - 4 ≤ n",
            "n / 0 ≡ 0",
            "n % 0 ≡ n",
            "n < n + 1",
            "n ≤ m ⊎ n ≤ max n 4",
        ] {
            assert_eq!(truth(body), Truth::AlwaysTrue, "{body}");
        }
        for body in [
            "⊤ × ⊥",
            "n > 5 × n < 3",
            "x < 9 × ⊥",
            "n ≢ n",
            "n + 2 ≤ 1",
            "n % 8 ≡ 9",
            "n ≡ 1 ↔ n ≢ 1",
            "3 < min n 3",
            "n + 1 ≤ n",
            "n + 2 ≡ n",
        ] {
            assert_eq!(truth(body), Truth::AlwaysFalse, "{body}");
        }
        // `m` may be negative, and nothing is known of `f n`.
        for body in [
            "0 ≤ m",
            "0 ≤ m + n",
            "0 ≤ f n",
            "n % n < n",
            "n - 1 < n",
            "1 ≤ n ^ 2",
            "n ≢ 1",
            "min n 3 < 3",
            "n ≤ max m 3",
            "min m 3 ≤ m + 1",
            "m < m + 1",
            "max n ≤ n",
            "min n 3 4 ≤ 3",
            "n * 2 ≤ n",
        ] {
            assert_eq!(truth(body), Truth::Unknown, "{body}");
        }
    }

    #[test]
    fn leaves_what_it_cannot_parse_undecided() {
        for body in [
            "result ≡ specs.larger x y",
            "result ≡ x × x < 9",
            "(k : ℕ) × k ≡ k",
            "x ∷ [] ≡ x ∷ []",
            "let y = x in y ≡ y",
            "elim result [ Some a ↦ ⊤ | None ↦ ⊥ ]",
            "(⊤",
        ] {
            assert_eq!(truth(body), Truth::Unknown, "{body}");
        }
    }

    #[test]
    fn compares_claims_by_what_they_say() {
        let same = |a: &str, b: &str| {
            let sorted = |t: &str| {
                let mut c: Vec<_> = claims(t).into_iter().map(|(key, _)| key).collect();
                c.sort();
                c
            };
            sorted(a) == sorted(b)
        };
        assert!(same("result ≡ max x y", "(max x y) ≡ result"));
        assert!(same("a ≤ b × (c ≡ d × e)", "e × ((d ≡ c)) × a ≤ b"));
        assert!(same("result ≡ (a && b)", "a && b ≡ result"));
        assert!(same("f(a) ≡ b", " b ≡ f ( a )"));
        assert!(same("(P → A × B)", "P → A × B"));
        for (a, b) in [
            ("a ≤ b", "b ≤ a"),
            ("a → b × c", "(a → b) × c"),
            ("a ⊎ b × c", "(a ⊎ b) × c"),
            ("(x : ℕ) × x ≡ y", "x ≡ y × (x : ℕ)"),
            ("a - b ≡ c", "b - a ≡ c"),
            ("let a = b in c × d", "d × let a = b in c"),
            ("(a) + (b) ≡ c", "a) + (b ≡ c"),
        ] {
            assert!(!same(a, b), "{a} / {b}");
        }
    }

    #[test]
    fn splits_products_at_the_top_level() {
        assert_eq!(
            split_conjuncts("a ≡ b × (c × d) ∧ e"),
            ["a ≡ b", "(c × d)", "e"]
        );
    }
}
