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
            ('≠', _) => {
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
            ('∧', _) => {
                toks.push(Tok::And);
                i += 1;
            }
            ('∨', _) => {
                toks.push(Tok::Or);
                i += 1;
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
            ('<', _) => {
                toks.push(Tok::Lt);
                i += 1;
            }
            ('>', _) => {
                toks.push(Tok::Gt);
                i += 1;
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
            _ if ch.is_alphabetic() || ch == '_' => {
                let start = i;
                while i < chars.len()
                    && (chars[i].is_alphanumeric() || chars[i] == '_' || chars[i] == '.')
                {
                    i += 1;
                }
                let s: String = chars[start..i].iter().collect();
                match s.as_str() {
                    "true" => toks.push(Tok::Bool(true)),
                    "false" => toks.push(Tok::Bool(false)),
                    _ => toks.push(Tok::Ident(s)),
                }
            }
            _ => {
                i += 1;
            }
        }
    }
    toks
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
        let lhs = self.parse_or()?;
        if matches!(self.peek(), Some(Tok::Imp)) {
            self.next();
            let rhs = self.parse_imp()?;
            return Some(Expr::Imp(Box::new(lhs), Box::new(rhs)));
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
        let mut lhs = self.parse_unary()?;
        loop {
            let op = match self.peek() {
                Some(Tok::Star) => ArithOp::Mul,
                Some(Tok::Slash) => ArithOp::Div,
                Some(Tok::Percent) => ArithOp::Rem,
                _ => break,
            };
            self.next();
            let rhs = self.parse_unary()?;
            lhs = Expr::Bin(op, Box::new(lhs), Box::new(rhs));
        }
        Some(lhs)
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

    fn parse_primary(&mut self) -> Option<Expr> {
        match self.next()? {
            Tok::Bool(b) => Some(Expr::Bool(b)),
            Tok::Int(v) => Some(Expr::Int(v)),
            Tok::Ident(name) => {
                if matches!(self.peek(), Some(Tok::LParen)) {
                    let mut atom = name;
                    let mut depth = 0usize;
                    while let Some(tok) = self.next() {
                        match tok {
                            Tok::LParen => {
                                depth += 1;
                                atom.push('(');
                            }
                            Tok::RParen => {
                                depth = depth.saturating_sub(1);
                                atom.push(')');
                                if depth == 0 {
                                    break;
                                }
                            }
                            Tok::Comma => atom.push(','),
                            Tok::Ident(s) => atom.push_str(&s),
                            Tok::Int(v) => atom.push_str(&v.to_string()),
                            Tok::Bool(b) => atom.push_str(if b { "true" } else { "false" }),
                            Tok::Plus => atom.push('+'),
                            Tok::Minus => atom.push('-'),
                            Tok::Star => atom.push('*'),
                            Tok::Slash => atom.push('/'),
                            Tok::Percent => atom.push('%'),
                            Tok::Eq => atom.push_str("=="),
                            Tok::Ne => atom.push_str("!="),
                            Tok::Lt => atom.push('<'),
                            Tok::Le => atom.push_str("<="),
                            Tok::Gt => atom.push('>'),
                            Tok::Ge => atom.push_str(">="),
                            Tok::And => atom.push_str("&&"),
                            Tok::Or => atom.push_str("||"),
                            Tok::Not => atom.push('!'),
                            Tok::Imp => atom.push_str("=>"),
                        }
                    }
                    Some(Expr::Atom(atom))
                } else {
                    Some(Expr::Atom(name))
                }
            }
            Tok::LParen => {
                if matches!(self.peek(), Some(Tok::RParen)) {
                    self.next();
                    return Some(Expr::Atom("()".to_string()));
                }
                let inner = self.parse_imp()?;
                if matches!(self.peek(), Some(Tok::RParen)) {
                    self.next();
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
                ArithOp::Sub => lv.checked_sub(rv),
                ArithOp::Mul => lv.checked_mul(rv),
                ArithOp::Div if rv != 0 => lv.checked_div(rv),
                ArithOp::Rem if rv != 0 => lv.checked_rem(rv),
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
                (ArithOp::Div, x, Expr::Int(1)) => x.clone(),
                _ => Expr::Bin(*op, Box::new(sl), Box::new(sr)),
            }
        }
        _ => expr.clone(),
    }
}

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
        Expr::And(l, r) => {
            let lt = expr_truth_unsigned(l, unsigned_vars);
            let rt = expr_truth_unsigned(r, unsigned_vars);
            if lt == Truth::AlwaysFalse || rt == Truth::AlwaysFalse {
                return Truth::AlwaysFalse;
            }
            if lt == Truth::AlwaysTrue && rt == Truth::AlwaysTrue {
                return Truth::AlwaysTrue;
            }
            let mut conjuncts = Vec::new();
            collect_and(expr, &mut conjuncts);
            if has_contradiction(&conjuncts) {
                return Truth::AlwaysFalse;
            }
            Truth::Unknown
        }
        Expr::Or(l, r) => {
            let lt = expr_truth_unsigned(l, unsigned_vars);
            let rt = expr_truth_unsigned(r, unsigned_vars);
            if lt == Truth::AlwaysTrue || rt == Truth::AlwaysTrue {
                return Truth::AlwaysTrue;
            }
            if lt == Truth::AlwaysFalse && rt == Truth::AlwaysFalse {
                return Truth::AlwaysFalse;
            }
            let mut disjuncts = Vec::new();
            collect_or(expr, &mut disjuncts);
            if has_tautology(&disjuncts) {
                return Truth::AlwaysTrue;
            }
            Truth::Unknown
        }
        Expr::Imp(l, r) => {
            let lt = expr_truth_unsigned(l, unsigned_vars);
            let rt = expr_truth_unsigned(r, unsigned_vars);
            if lt == Truth::AlwaysFalse || rt == Truth::AlwaysTrue {
                return Truth::AlwaysTrue;
            }
            if lt == Truth::AlwaysTrue && rt == Truth::AlwaysFalse {
                return Truth::AlwaysFalse;
            }
            if l == r {
                return Truth::AlwaysTrue;
            }
            let equiv = Expr::Or(Box::new(Expr::Not(l.clone())), r.clone());
            expr_truth_unsigned(&equiv, unsigned_vars)
        }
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
    if toks.is_empty() {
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
    if toks.is_empty() {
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
            '∧' if depth == 0 => {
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
