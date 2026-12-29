//! Whether one claim follows from others, by their shape alone.
//!
//! A change to a contract is harmless if the new contract still says all that
//! the old one did, however it is written. This knows the connectives, `≤` and
//! `<` on numbers, and equality, and treats every other name as unknown. So a
//! "yes" is right, and a "no" only means that it can't tell.

use std::collections::BTreeSet;
use std::sync::Arc;

use crate::lexer::is_ident_char;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Term {
    Number(u128),
    Word(String),
    /// A name with its arguments.
    Call(Vec<Term>),
    Both(Arc<Term>, Arc<Term>),
    Either(Arc<Term>, Arc<Term>),
    If(Arc<Term>, Arc<Term>),
    Same(Arc<Term>, Arc<Term>),
    AtMost(Arc<Term>, Arc<Term>),
    Below(Arc<Term>, Arc<Term>),
    /// Another operator, which means nothing here.
    Other(String, Arc<Term>, Arc<Term>),
    /// `(x : T) → P`, and `(x : T) × P`, with the variable and its type.
    Each((String, String), Arc<Term>),
    Some((String, String), Arc<Term>),
    /// The scrutinee, and each pattern with what holds there.
    Elim(Arc<Term>, Vec<(String, Term)>),
    Tuple(Vec<Term>),
    List(Vec<Term>),
}

use Term::{AtMost, Below, Both, Call, Each, Either, Elim, If, Number, Other, Same, Word};

/// Longer clauses are left alone. The parser and the search recurse.
const MAX_WORDS: usize = 1_500;
const MAX_DEPTH: usize = 60;
const MAX_STEPS: u32 = 20_000;
/// How many claims to look through for a name in all. That takes the most time in a long contract.
const MAX_LOOKS: usize = 200_000;

fn words(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut word = String::new();
    for ch in text.chars() {
        let is_mark = matches!(ch, '(' | ')' | '[' | ']' | '{' | '}' | ',' | ';');
        if (ch.is_whitespace() || is_mark) && !word.is_empty() {
            out.push(std::mem::take(&mut word));
        }
        if is_mark {
            out.push(ch.to_string());
        } else if !ch.is_whitespace() {
            word.push(ch);
        }
    }
    if !word.is_empty() {
        out.push(word);
    }
    out
}

fn is_name(word: &str) -> bool {
    word.chars().any(is_ident_char)
}

/// How tightly an operator binds, and whether it groups to the right, the left
/// or not at all, as AnTT declares.
fn fixity(word: &str) -> Option<(u8, char)> {
    Some(match word {
        "→" => (0, 'r'),
        "↔" => (1, 'n'),
        "⊎" | "∨" => (2, 'r'),
        "×" | "∧" => (3, 'r'),
        "≡" | "≢" => (4, 'n'),
        "||" => (30, 'l'),
        "&&" => (35, 'l'),
        "≤" | "<" => (50, 'n'),
        "+" | "-" | "++" => (65, 'l'),
        "∷" => (67, 'r'),
        "*" | "/" | "%" => (70, 'l'),
        "^" => (75, 'r'),
        // One that isn't known here, such as `≼`, has a claim on each side.
        _ if !is_name(word)
            && !matches!(
                word,
                "(" | ")"
                    | "["
                    | "]"
                    | "{"
                    | "}"
                    | ","
                    | ";"
                    | "|"
                    | "↦"
                    | "="
                    | ":"
                    | "_"
                    | "⊤"
                    | "⊥"
                    | "."
                    | "λ"
                    | "¬"
                    | "∀"
                    | "∃"
                    | "&"
            )
            && !word.contains(['"', '\'']) =>
        {
            (50, 'n')
        }
        _ => return None,
    })
}

fn number(word: &str) -> Option<u128> {
    let digits = word.replace('_', "");
    match digits.strip_prefix("0x").or(digits.strip_prefix("0b")) {
        Some(_) => crate::eval::number(&digits),
        None if digits.starts_with(|c: char| c.is_ascii_digit()) => digits.parse().ok(),
        None => None,
    }
}

struct Parser<'a> {
    words: &'a [String],
    at: usize,
    depth: usize,
    /// Each name in scope, with what it is called here. Two claims that differ
    /// only in the names of their variables are then the same.
    names: Vec<(String, String)>,
}

impl Parser<'_> {
    fn peek(&self) -> Option<&str> {
        self.words.get(self.at).map(String::as_str)
    }

    fn take(&mut self, word: &str) -> Option<()> {
        (self.peek()? == word).then(|| self.at += 1)
    }

    fn renamed(&self, word: &str) -> String {
        let end = word.find('.').unwrap_or(word.len());
        let (head, rest) = word.split_at(end);
        match self.names.iter().rev().find(|(name, _)| name == head) {
            Some((_, to)) => format!("{to}{rest}"),
            None => word.to_string(),
        }
    }

    fn bind(&mut self, name: &str) -> String {
        let to = format!("#{}", self.names.len());
        self.names.push((name.to_string(), to.clone()));
        to
    }

    /// The names in `(a b : T)`, if that is what starts here and `→`, `×` or
    /// another one follows, with where the type starts and ends.
    fn binder(&self, at: usize) -> Option<(Vec<String>, usize, usize)> {
        let mut names = Vec::new();
        let mut i = at;
        if self.words.get(i)? != "(" {
            return None;
        }
        loop {
            i += 1;
            let word = self.words.get(i)?;
            if word == ":" {
                break;
            }
            if !(is_name(word) || word == "_") || word.contains('.') {
                return None;
            }
            names.push(word.clone());
        }
        let start = i + 1;
        let mut depth = 1;
        while depth > 0 {
            i += 1;
            match self.words.get(i)?.as_str() {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => depth -= 1,
                _ => {}
            }
        }
        (!names.is_empty()).then_some((names, start, i))
    }

    fn expr(&mut self, level: u8) -> Option<Term> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return None;
        }
        let known = self.names.len();
        let out = self.with_binders(level);
        self.names.truncate(known);
        self.depth -= 1;
        out
    }

    fn with_binders(&mut self, level: u8) -> Option<Term> {
        let mut groups = Vec::new();
        let mut at = self.at;
        while let Some((names, start, end)) = self.binder(at) {
            groups.push((names, start, end));
            at = end + 1;
        }
        let sign = self.words.get(at).map(String::as_str);
        if groups.is_empty() || !matches!(sign, Some("→" | "×")) {
            return self.operators(level);
        }
        let is_each = sign == Some("→");
        let mut types = Vec::new();
        for (names, start, end) in groups {
            let ty: Vec<String> = self.words[start..end]
                .iter()
                .map(|w| self.renamed(w))
                .collect();
            for name in names {
                let name = self.bind(&name);
                types.push((name, ty.join(" ")));
            }
        }
        self.at = at + 1;
        let body = self.expr(if is_each { 0 } else { 3 })?;
        let mut out = types.into_iter().rev().fold(body, |body, ty| {
            if is_each {
                Each(ty, Arc::new(body))
            } else {
                Term::Some(ty, Arc::new(body))
            }
        });
        // `(x : T) × P → Q`
        while let Some((l, side)) = self.peek().and_then(fixity) {
            if is_each || l < level || l >= 3 {
                break;
            }
            let word = self.words[self.at].clone();
            self.at += 1;
            let right = self.expr(if side == 'r' { l } else { l + 1 })?;
            out = join(&word, out, right);
        }
        Some(out)
    }

    fn operators(&mut self, level: u8) -> Option<Term> {
        let mut left = self.call()?;
        let mut last_level = u8::MAX;
        while let Some(word) = self.peek().map(str::to_string) {
            let Some((l, side)) = fixity(&word) else {
                break;
            };
            if l < level {
                break;
            }
            // `a ≤ b ≤ c` isn't AnTT, so what it means isn't known.
            if side == 'n' && l == last_level {
                return None;
            }
            self.at += 1;
            let right = self.expr(if side == 'r' { l } else { l + 1 })?;
            left = join(&word, left, right);
            last_level = l;
        }
        Some(left)
    }

    fn call(&mut self) -> Option<Term> {
        let mut parts = vec![self.atom()?];
        while let Some(word) = self.peek() {
            let ends = fixity(word).is_some()
                || matches!(
                    word,
                    ")" | "]" | "}" | "," | ";" | "|" | "↦" | "in" | "=" | ":"
                );
            if ends {
                break;
            }
            parts.push(self.atom()?);
        }
        if parts.len() == 1 {
            return parts.pop();
        }
        // `(f a) b` is `f a b`.
        if let Call(first) = &parts[0] {
            let mut all = first.clone();
            all.extend(parts.into_iter().skip(1));
            return Some(Call(all));
        }
        Some(Call(parts))
    }

    fn atom(&mut self) -> Option<Term> {
        let word = self.peek()?.to_string();
        match word.as_str() {
            "(" => {
                self.at += 1;
                let mut parts = vec![self.expr(0)?];
                while self.take(",").is_some() {
                    parts.push(self.expr(0)?);
                }
                self.take(")")?;
                if parts.len() == 1 {
                    parts.pop()
                } else {
                    Some(Term::Tuple(parts))
                }
            }
            "[" => {
                self.at += 1;
                let mut parts = Vec::new();
                while self.peek()? != "]" {
                    parts.push(self.expr(0)?);
                    if self.take(",").is_none() {
                        break;
                    }
                }
                self.take("]")?;
                Some(Term::List(parts))
            }
            "elim" | "match" => self.elim(),
            // These bind names or say more than this can follow.
            "λ" | "let" | "if" | "∀" | "∃" | "record" | "do" | "by" | "{" | "|" | "↦" | "="
            | ":" | "." => None,
            _ if fixity(&word).is_some() => None,
            _ => {
                self.at += 1;
                Some(number(&word).map_or_else(|| Word(self.renamed(&word)), Number))
            }
        }
    }

    fn elim(&mut self) -> Option<Term> {
        self.at += 1;
        let of = self.atom()?;
        // `elim x [ A ↦ .. | B ↦ .. ]`, or `match x { A ↦ ..; B ↦ ..; }`
        let (sign, end) = if self.take("[").is_some() {
            ("|", "]")
        } else {
            self.take("{")?;
            (";", "}")
        };
        let mut arms = Vec::new();
        loop {
            let _ = self.take(sign);
            if self.take(end).is_some() {
                break;
            }
            let known = self.names.len();
            let mut pattern = Vec::new();
            while self.peek()? != "↦" {
                let word = self.peek()?.to_string();
                self.at += 1;
                // A pattern's own name. One in capitals is a constructor.
                let is_own = (word == "_" || word.starts_with(|c: char| c.is_lowercase()))
                    && !word.contains('.')
                    && !matches!(
                        word.as_str(),
                        "true" | "false" | "zero" | "suc" | "inl" | "inr" | "tt" | "refl"
                    );
                pattern.push(if is_own { self.bind(&word) } else { word });
            }
            self.at += 1;
            let holds = self.expr(0)?;
            self.names.truncate(known);
            arms.push((pattern.join(" "), holds));
        }
        (!arms.is_empty()).then(|| Elim(Arc::new(of), arms))
    }
}

/// Puts two terms together, with sums of numbers worked out and the sides of an
/// equality in one order.
fn join(word: &str, a: Term, b: Term) -> Term {
    if let (Number(x), Number(y)) = (&a, &b) {
        let known = match word {
            "+" => x.checked_add(*y),
            // AnTT's subtraction stops at 0.
            "-" => Some(x.saturating_sub(*y)),
            "*" => x.checked_mul(*y),
            "^" => u32::try_from(*y).ok().and_then(|y| x.checked_pow(y)),
            _ => None,
        };
        if let Some(n) = known {
            return Number(n);
        }
    }
    let (left, right) = (Arc::new(a), Arc::new(b));
    match word {
        "→" => If(left, right),
        "↔" => Both(
            Arc::new(If(left.clone(), right.clone())),
            Arc::new(If(right, left)),
        ),
        "⊎" | "∨" => Either(left, right),
        "×" | "∧" => Both(left, right),
        "≡" if left <= right => Same(left, right),
        "≡" => Same(right, left),
        "≤" => AtMost(left, right),
        "<" => match (&*left, &*right) {
            (_, Number(n)) if *n > 0 => AtMost(left, Arc::new(Number(n - 1))),
            (Number(n), _) if *n < u128::MAX => AtMost(Arc::new(Number(n + 1)), right),
            _ => Below(left, right),
        },
        "+" | "*" if left > right => Other(word.to_string(), right, left),
        _ => Other(word.to_string(), left, right),
    }
}

/// Reads a claim. `names` gives each parameter the name that it has in both
/// versions, as in `("bytes", "@0")`.
pub fn read(text: &str, names: &[(String, String)]) -> Option<Term> {
    let words = words(text);
    if words.is_empty() || words.len() > MAX_WORDS {
        return None;
    }
    let mut parser = Parser {
        words: &words,
        at: 0,
        depth: 0,
        names: names.to_vec(),
    };
    let term = parser.expr(0)?;
    (parser.at == words.len()).then(|| claim(term))
}

/// Rust's signs, where a claim is expected: `a && b` claims both.
fn claim(term: Term) -> Term {
    let go = |t: Arc<Term>| Arc::new(claim(Arc::unwrap_or_clone(t)));
    match term {
        Other(sign, a, b) => match sign.as_str() {
            "&&" => Both(go(a), go(b)),
            "||" => Either(go(a), go(b)),
            "==" => join("≡", Arc::unwrap_or_clone(a), Arc::unwrap_or_clone(b)),
            "<=" => join("≤", Arc::unwrap_or_clone(a), Arc::unwrap_or_clone(b)),
            ">=" => join("≤", Arc::unwrap_or_clone(b), Arc::unwrap_or_clone(a)),
            ">" => join("<", Arc::unwrap_or_clone(b), Arc::unwrap_or_clone(a)),
            _ => Other(sign, a, b),
        },
        Both(a, b) => Both(go(a), go(b)),
        Either(a, b) => Either(go(a), go(b)),
        If(a, b) => If(go(a), go(b)),
        Each(ty, body) => Each(ty, go(body)),
        Term::Some(ty, body) => Term::Some(ty, go(body)),
        Elim(of, arms) => Elim(of, arms.into_iter().map(|(p, t)| (p, claim(t))).collect()),
        other => other,
    }
}

fn replace(term: &Term, from: &Term, to: &Term) -> Term {
    if term == from {
        return to.clone();
    }
    let go = |t: &Term| Arc::new(replace(t, from, to));
    let all = |list: &[Term]| list.iter().map(|t| replace(t, from, to)).collect();
    match term {
        Number(_) => term.clone(),
        Word(word) => {
            // `result.now` when it is known what `result` is.
            if let (Word(old), Word(new)) = (from, to) {
                if let Some(rest) = word.strip_prefix(old.as_str()) {
                    if rest.starts_with('.') {
                        return Word(format!("{new}{rest}"));
                    }
                }
            }
            term.clone()
        }
        Call(parts) => Call(all(parts)),
        Term::Tuple(parts) => Term::Tuple(all(parts)),
        Term::List(parts) => Term::List(all(parts)),
        Both(a, b) => Both(go(a), go(b)),
        Either(a, b) => Either(go(a), go(b)),
        If(a, b) => If(go(a), go(b)),
        Same(a, b) => join("≡", replace(a, from, to), replace(b, from, to)),
        AtMost(a, b) => AtMost(go(a), go(b)),
        Below(a, b) => join("<", replace(a, from, to), replace(b, from, to)),
        Other(sign, a, b) => join(sign, replace(a, from, to), replace(b, from, to)),
        Each(ty, body) => Each(ty.clone(), go(body)),
        Term::Some(ty, body) => Term::Some(ty.clone(), go(body)),
        Elim(of, arms) => Elim(
            go(of),
            arms.iter()
                .map(|(p, t)| (p.clone(), replace(t, from, to)))
                .collect(),
        ),
    }
}

fn mentions(term: &Term, word: &str) -> bool {
    match term {
        Number(_) => false,
        Word(w) => w
            .strip_prefix(word)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('.')),
        Call(parts) | Term::Tuple(parts) | Term::List(parts) => {
            parts.iter().any(|t| mentions(t, word))
        }
        Both(a, b)
        | Either(a, b)
        | If(a, b)
        | Same(a, b)
        | AtMost(a, b)
        | Below(a, b)
        | Other(_, a, b) => mentions(a, word) || mentions(b, word),
        Each(_, body) | Term::Some(_, body) => mentions(body, word),
        Elim(of, arms) => mentions(of, word) || arms.iter().any(|(_, t)| mentions(t, word)),
    }
}

struct Search {
    steps: u32,
    looks: usize,
}

impl Search {
    /// Whether `goal` follows from all of `known`.
    fn proves(&mut self, known: &[Arc<Term>], goal: &Term, depth: usize) -> bool {
        self.steps += 1;
        if self.steps > MAX_STEPS || depth > 24 {
            return false;
        }
        if known.iter().any(|k| **k == *goal)
            || is_word(goal, "⊤")
            || known.iter().any(|k| is_word(k, "⊥"))
        {
            return true;
        }
        let by_shape = match goal {
            Both(a, b) => {
                return self.proves(known, a, depth + 1) && self.proves(known, b, depth + 1)
            }
            Either(a, b) => {
                self.proves(known, a, depth + 1) || self.proves(known, b, depth + 1)
            }
            If(a, b) => return self.proves(&with(known, a), b, depth + 1),
            Each(ty, body) => {
                // For the same variable, what holds for each one holds for it.
                let mut more = known.to_vec();
                for k in known {
                    if let Each(other, inner) = &**k {
                        if ty.1 == other.1 || ty.1 == "_" || other.1 == "_" {
                            push(&mut more, inner);
                        }
                    }
                }
                self.proves(&more, body, depth + 1)
            }
            Term::Some(ty, body) => known.iter().any(|k| {
                matches!(&**k, Term::Some(other, inner) if ty == other && self.proves(&with(known, inner), body, depth + 1))
            }),
            Elim(of, arms) => known.iter().any(|k| {
                let Elim(other, had) = &**k else {
                    return false;
                };
                // The first pattern that fits counts. So the order matters, unless each
                // one is about another constructor.
                let apart = |arms: &[(String, Term)]| {
                    let heads: Vec<&str> = arms.iter().filter_map(|a| a.0.split(' ').next()).collect();
                    let once: BTreeSet<&&str> = heads.iter().collect();
                    once.len() == arms.len() && !heads.iter().any(|h| *h == "_" || h.starts_with(['#', '(', '[']))
                };
                let same_order = arms.iter().map(|a| &a.0).eq(had.iter().map(|a| &a.0));
                (of == other)
                    && (same_order || apart(arms) && apart(had))
                    && arms.iter().all(|(pattern, holds)| {
                        is_word(holds, "⊤")
                            || had.iter().any(|(p, t)| {
                                p == pattern && self.proves(&with(known, &Arc::new(t.clone())), holds, depth + 1)
                            })
                    })
            }),
            Same(a, b) => a == b || tested(a, b).is_some_and(|t| self.proves(known, &t, depth + 1)),
            AtMost(a, b) => a == b || at_most(known, a, b),
            Below(a, b) => below(known, a, b),
            Call(parts) if parts.len() == 2 && is_word(&parts[0], "¬") => {
                self.proves(&with(known, &Arc::new(parts[1].clone())), &Word("⊥".to_string()), depth + 1)
            }
            _ => false,
        };
        if by_shape {
            return true;
        }
        // What a known claim gives under a condition that holds.
        for (i, k) in known.iter().enumerate() {
            if let If(condition, then) = &**k {
                // A copy of long claims takes most of the time, so only for one that may help.
                if self.steps > MAX_STEPS || !gives(then, goal) {
                    continue;
                }
                let mut rest = known.to_vec();
                rest.remove(i);
                if self.proves(&rest, condition, depth + 1) {
                    let more = with(&rest, then);
                    if self.proves(&more, goal, depth + 1) {
                        return true;
                    }
                }
            }
        }
        // One of two holds, and the goal follows from each.
        for (i, k) in known.iter().enumerate() {
            if let Either(a, b) = &**k {
                let mut rest = known.to_vec();
                rest.remove(i);
                return self.proves(&with(&rest, a), goal, depth + 1)
                    && self.proves(&with(&rest, b), goal, depth + 1);
            }
        }
        // With `result ≡ e`, what is said of `e` is said of `result`.
        for (i, k) in known.iter().enumerate() {
            let Same(a, b) = &**k else { continue };
            for (name, other) in [(a, b), (b, a)] {
                let Word(word) = &**name else { continue };
                if !(word == "result" || word.starts_with(['@', '#'])) || mentions(other, word) {
                    continue;
                }
                self.looks += known.len();
                if self.looks > MAX_LOOKS {
                    self.steps = MAX_STEPS;
                    return false;
                }
                let used = mentions(goal, word)
                    || known
                        .iter()
                        .enumerate()
                        .any(|(j, t)| i != j && mentions(t, word));
                if used {
                    let mut rest = Vec::new();
                    for (j, t) in known.iter().enumerate() {
                        if i != j {
                            // Most say nothing of it, and long ones take time to copy.
                            if mentions(t, word) {
                                push(&mut rest, &Arc::new(replace(t, name, other)));
                            } else {
                                push(&mut rest, t);
                            }
                        }
                    }
                    return self.proves(&rest, &replace(goal, name, other), depth + 1);
                }
            }
        }
        false
    }
}

fn is_word(term: &Term, word: &str) -> bool {
    matches!(term, Word(w) if w == word)
}

fn push(out: &mut Vec<Arc<Term>>, term: &Arc<Term>) {
    match &**term {
        Both(a, b) => {
            push(out, a);
            push(out, b);
        }
        // `Some a ≡ Some b` says that `a ≡ b`.
        Same(a, b) if inner(a, b).is_some() => {
            let (a, b) = inner(a, b).expect("just checked");
            push(out, &Arc::new(join("≡", a.clone(), b.clone())));
        }
        // `leb a b ≡ true` says that `a ≤ b`.
        Same(a, b) if tested(a, b).is_some() => {
            if !out.contains(term) {
                out.push(term.clone());
            }
            push(out, &Arc::new(tested(a, b).expect("just checked")));
        }
        _ => {
            if !out.contains(term) {
                out.push(term.clone());
            }
        }
    }
}

fn inner<'a>(a: &'a Term, b: &'a Term) -> Option<(&'a Term, &'a Term)> {
    match (a, b) {
        (Call(x), Call(y)) if x.len() == 2 && y.len() == 2 && x[0] == y[0] => {
            let is_one = ["Some", "Ok", "Err", "inl", "inr", "suc"]
                .iter()
                .any(|c| is_word(&x[0], c));
            is_one.then(|| (&x[1], &y[1]))
        }
        _ => None,
    }
}

fn tested(a: &Term, b: &Term) -> Option<Term> {
    let call = match (a, b) {
        (Call(call), other) | (other, Call(call)) if is_word(other, "true") => call,
        _ => return None,
    };
    let [Word(name), x, y] = call.as_slice() else {
        return None;
    };
    let sign = match name.as_str() {
        "eqb" => "≡",
        "leb" => "≤",
        "ltb" => "<",
        _ => return None,
    };
    Some(join(sign, x.clone(), y.clone()))
}

fn with(known: &[Arc<Term>], term: &Arc<Term>) -> Vec<Arc<Term>> {
    let mut out = known.to_vec();
    push(&mut out, term);
    out
}

/// Whether what follows a `→` could help with the goal at all.
fn gives(then: &Term, goal: &Term) -> bool {
    match (then, goal) {
        (Both(a, b), _) => gives(a, goal) || gives(b, goal),
        (If(_, b), _) => gives(b, goal),
        (Same(..), AtMost(..) | Below(..)) => true,
        _ => std::mem::discriminant(then) == std::mem::discriminant(goal) || is_word(then, "⊥"),
    }
}

fn at_most(known: &[Arc<Term>], a: &Term, b: &Term) -> bool {
    if matches!(a, Number(0)) {
        return true;
    }
    if let (Number(x), Number(y)) = (a, b) {
        return x <= y;
    }
    known.iter().any(|k| match (&**k, a, b) {
        (AtMost(x, most), _, Number(limit)) if **x == *a => {
            matches!(**most, Number(n) if n <= *limit)
        }
        (AtMost(least, x), Number(limit), _) if **x == *b => {
            matches!(**least, Number(n) if n >= *limit)
        }
        (Same(x, y), _, _) => {
            let is = |p: &Term, q: &Term| {
                (p == a && q == b)
                    || p == a && matches!((q, b), (Number(n), Number(m)) if n <= m)
                    || p == b && matches!((a, q), (Number(n), Number(m)) if n <= m)
            };
            is(x, y) || is(y, x)
        }
        (Below(x, y), _, _) => **x == *a && **y == *b,
        _ => false,
    })
}

fn below(known: &[Arc<Term>], a: &Term, b: &Term) -> bool {
    // `a + n < b` and `a + n ≤ b` give `a < b`.
    known.iter().any(|k| match &**k {
        Below(x, y) | AtMost(x, y) if **y == *b => match &**x {
            Other(sign, p, q) if sign == "+" => {
                let some = |t: &Term| matches!(t, Number(n) if *n > 0);
                (**p == *a && (some(q) || matches!(**k, Below(..))))
                    || (**q == *a && (some(p) || matches!(**k, Below(..))))
            }
            _ => false,
        },
        _ => false,
    })
}

/// Whether `goal` follows from `known`. A "no" only means that it can't tell.
pub fn follows(known: &[Term], goal: &Term) -> bool {
    let mut flat = Vec::new();
    for term in known {
        push(&mut flat, &Arc::new(term.clone()));
    }
    // Long contracts have many claims, and only those about the same things help.
    let names: BTreeSet<&Term> = flat.iter().map(|t| &**t).collect();
    if names.contains(goal) {
        return true;
    }
    Search { steps: 0, looks: 0 }.proves(&flat, goal, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn yes(known: &[&str], goal: &str) -> bool {
        let read = |t: &str| read(t, &[]).unwrap_or_else(|| panic!("can't read {t}"));
        let known: Vec<Term> = known.iter().map(|t| read(t)).collect();
        follows(&known, &read(goal))
    }

    #[test]
    fn sees_what_follows() {
        for (known, goal) in [
            (vec!["(b ≡ a)"], "a ≡ b"),
            (vec!["result ≡ 64"], "result ≤ 64"),
            (vec!["result < 10"], "result ≤ 12"),
            (vec!["n ≤ 2 ^ 4"], "n ≤ 16"),
            (vec!["n + 1 < m"], "n < m"),
            (vec!["n < m"], "n ≤ m"),
            (vec!["A × B"], "B"),
            (vec!["A"], "A ⊎ B"),
            (vec!["P"], "H → P"),
            (vec!["H → P", "H"], "P"),
            (vec!["G → P"], "G × H → P"),
            (vec!["length (x.now) ≡ 0"], "0 ≡ length x.now"),
            (vec!["(a : _) → f a ≡ 1"], "(b : _) → f b ≡ 1"),
            (
                vec!["elim r [ Some p ↦ p ≤ 3 × q p | None ↦ ⊥ ]"],
                "elim r [ | None ↦ ⊤ | Some x ↦ q x ]",
            ),
            (vec!["result ≡ max x y", "f (max x y) ≡ 1"], "f result ≡ 1"),
            (
                vec!["(result ≡ true) ⊎ (result ≡ false)"],
                "(result ≡ false) ⊎ (result ≡ true)",
            ),
            (vec!["result >= x && result <= 100"], "x ≤ result"),
            (
                vec!["result ≡ Some date"],
                "(b : _) → result ≡ Some b → b ≡ date",
            ),
            (vec!["result ≡ eqb b 63"], "result ≡ true → b ≡ 63"),
            (vec!["result ≡ leb a b"], "a ≤ b → result ≡ true"),
            (
                vec!["elim r [ Ok d ↦ A × q d | Err _ ↦ B ]"],
                "elim r [ Ok _ ↦ A | Err e ↦ B ]",
            ),
            (
                vec!["match r { Some a ↦ q a; None ↦ ⊤; }"],
                "elim r [ Some b ↦ q b | None ↦ ⊤ ]",
            ),
            (vec!["a ≡ true ↔ P"], "P → a ≡ true"),
        ] {
            assert!(yes(&known, goal), "{known:?} ⊢ {goal}");
        }
    }

    #[test]
    fn claims_nothing_that_does_not_follow() {
        for (known, goal) in [
            (vec!["result ≤ 64"], "result ≡ 64"),
            (vec!["result ≤ 12"], "result < 10"),
            (vec!["A ⊎ B"], "A"),
            (vec!["H → P"], "P"),
            (vec!["P"], "Q"),
            (vec!["n < m"], "n + 1 < m"),
            (vec!["n + k < m"], "n + 1 < m"),
            (vec!["n + k ≤ m"], "n < m"),
            (
                vec!["elim r [ Some p ↦ ⊤ | None ↦ ⊥ ]"],
                "elim r [ Some p ↦ q p | None ↦ ⊤ ]",
            ),
            (
                vec!["elim r [ _ ↦ A | None ↦ B ]"],
                "elim r [ None ↦ B | _ ↦ A ]",
            ),
            (vec!["(a b : _) → f a b"], "(a b : _) → f b a"),
            (vec!["a - b ≡ 0"], "b - a ≡ 0"),
            (vec!["(x : A) × P x"], "(x : A) → P x"),
            (
                vec!["(x : A) × q x"],
                "elim r [ Some p ↦ (y : A) × q p | None ↦ ⊤ ]",
            ),
            (
                vec!["elim r [ Some 0 ↦ A | Some n ↦ B ]"],
                "elim r [ Some n ↦ B | Some 0 ↦ A ]",
            ),
        ] {
            assert!(!yes(&known, goal), "{known:?} ⊬ {goal}");
        }
    }

    #[test]
    fn reads_what_it_knows_and_leaves_the_rest() {
        assert!(read("let x = 1 in x ≡ result", &[]).is_none());
        assert!(read("a ≤ b ≤ c", &[]).is_none());
        assert!(read(&"(".repeat(5_000), &[]).is_none());
        assert!(read(&"(".repeat(700), &[]).is_none());
        let named = |name: &str| vec![(name.to_string(), "@0".to_string())];
        assert_eq!(
            read("result ≡ specs.len left.now", &named("left")),
            read("specs.len a.now ≡ result", &named("a"))
        );
    }

    /// What a claim comes to for these numbers, over the numbers up to 4.
    fn holds(term: &Term, scope: &[(String, u128)]) -> bool {
        fn value(term: &Term, scope: &[(String, u128)]) -> u128 {
            match term {
                Number(n) => *n,
                Word(w) if w == "true" => 1,
                Word(w) => scope.iter().rev().find(|(name, _)| name == w).unwrap().1,
                Other(_, a, b) => value(a, scope) + value(b, scope),
                Call(call) => {
                    let (a, b) = (value(&call[1], scope), value(&call[2], scope));
                    u128::from(if is_word(&call[0], "leb") {
                        a <= b
                    } else {
                        a == b
                    })
                }
                other => panic!("no value: {other:?}"),
            }
        }
        let each = |name: &str, body: &Term| -> Vec<bool> {
            (0..5)
                .map(|n| {
                    let mut scope = scope.to_vec();
                    scope.push((name.to_string(), n));
                    holds(body, &scope)
                })
                .collect()
        };
        match term {
            Word(w) => w == "⊤",
            Both(a, b) => holds(a, scope) && holds(b, scope),
            Either(a, b) => holds(a, scope) || holds(b, scope),
            If(a, b) => !holds(a, scope) || holds(b, scope),
            Same(a, b) => value(a, scope) == value(b, scope),
            AtMost(a, b) => value(a, scope) <= value(b, scope),
            Below(a, b) => value(a, scope) < value(b, scope),
            Each(ty, body) => each(&ty.0, body).into_iter().all(|b| b),
            Term::Some(ty, body) => each(&ty.0, body).into_iter().any(|b| b),
            other => panic!("no claim: {other:?}"),
        }
    }

    /// Random claims, so that a "yes" that is wrong for some numbers shows up.
    #[test]
    fn a_yes_holds_for_all_small_numbers() {
        let mut seed = 7_u64;
        let mut pick = |n: u64| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (seed >> 33) % n
        };
        fn number(pick: &mut dyn FnMut(u64) -> u64, vars: &[&str]) -> String {
            match pick(8) {
                0 | 1 => pick(4).to_string(),
                2 => format!("({} + {})", vars[pick(vars.len() as u64) as usize], pick(3)),
                _ => vars[pick(vars.len() as u64) as usize].to_string(),
            }
        }
        fn claim(pick: &mut dyn FnMut(u64) -> u64, vars: &[&str], depth: u32) -> String {
            let kind = if depth == 0 { pick(6) } else { pick(14) };
            let (a, b) = (number(pick, vars), number(pick, vars));
            match kind {
                0 | 1 => format!("({a} ≡ {b})"),
                2 | 3 => format!("({a} ≤ {b})"),
                4 => format!("({a} < {b})"),
                5 => format!("({} {a} {b} ≡ true)", ["eqb", "leb"][pick(2) as usize]),
                12 | 13 if vars.len() < 5 => {
                    let mut more = vars.to_vec();
                    let name = ["x", "y"][usize::from(vars.contains(&"x"))];
                    more.push(name);
                    let body = claim(pick, &more, depth - 1);
                    format!("(({name} : ℕ) {} {body})", ["→", "×"][pick(2) as usize])
                }
                _ => {
                    let sign = ["×", "⊎", "→", "→"][pick(4) as usize];
                    format!(
                        "({} {sign} {})",
                        claim(pick, vars, depth - 1),
                        claim(pick, vars, depth - 1)
                    )
                }
            }
        }
        let vars = ["result", "@0", "@1"];
        let mut yes = 0;
        for _ in 0..60_000 {
            let known: Vec<String> = (0..1 + pick(3))
                .map(|_| claim(&mut pick, &vars, 2))
                .collect();
            let goal = claim(&mut pick, &vars, 2);
            let terms: Vec<Term> = known.iter().map(|t| read(t, &[]).unwrap()).collect();
            let wanted = read(&goal, &[]).unwrap();
            if !follows(&terms, &wanted) {
                continue;
            }
            yes += 1;
            for n in 0..125_u128 {
                let scope: Vec<(String, u128)> = vars
                    .iter()
                    .zip([n % 5, n / 5 % 5, n / 25])
                    .map(|(v, n)| (v.to_string(), n))
                    .collect();
                assert!(
                    !terms.iter().all(|t| holds(t, &scope)) || holds(&wanted, &scope),
                    "{known:?} ⊢ {goal} is wrong for {scope:?}"
                );
            }
        }
        assert!(yes > 3_000, "only {yes}");
    }
}
