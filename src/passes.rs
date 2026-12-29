//! `rattle-guard passes`: answers that a contract lets a function return.
//!
//! A proof shows that the code meets its contract. If the contract also fits
//! other answers, wrong code could meet it too. This tries small inputs and
//! results in each contract, by the rules of AnTT's arithmetic, and leaves a
//! contract that it can't read exactly undecided. `site/passes.js` has the same
//! code, and `scripts/check_parity.mjs` compares them.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::io;
use std::path::Path;

use crate::changed::{self, Changed, Out};
use crate::eval::{eval, is_plain_name, parse, Expr, List, Op, Scope, Value};
use crate::expr::split_conjuncts;
use crate::git;
use crate::lexer::{clean_rt, find_word, parse_fns, FnDecl, LineIndex};
use crate::output::json::escape_json;
use crate::output::text::visible;
use crate::scanner::{
    in_parallel, opaque_type, read_text_lossy, source_files, split_top_level_commas, ScanOptions,
};
use crate::specs::{self, cites_own, Specs};

/// A type whose values a clause sees as numbers or booleans, by its largest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Type {
    Bool,
    Unsigned(u128),
    /// `usize`. It has at least 32 bits, and no value that is tried needs more.
    Size,
    /// An `Option` of one of these.
    MaybeBool,
    MaybeUnsigned(u128),
    MaybeSize,
    /// A `Vec` or slice of numbers up to this.
    List(u128),
}

impl Type {
    pub fn read(text: &str) -> Option<Type> {
        let inner = text
            .trim()
            .strip_prefix("Option<")
            .and_then(|t| t.strip_suffix('>'));
        if let Some(inner) = inner {
            return Some(match Type::read(inner)? {
                Type::Bool => Type::MaybeBool,
                Type::Unsigned(most) => Type::MaybeUnsigned(most),
                Type::Size => Type::MaybeSize,
                _ => return None,
            });
        }
        let text = text.trim();
        let items = text
            .strip_prefix("Vec<")
            .and_then(|t| t.strip_suffix('>'))
            .or_else(|| text.strip_prefix('[').and_then(|t| t.strip_suffix(']')));
        if let Some(items) = items {
            return match Type::read(items)? {
                ty @ (Type::Unsigned(_) | Type::Size) => Some(Type::List(ty.most_tried())),
                _ => None,
            };
        }
        Some(match text {
            "bool" => Type::Bool,
            "u8" => Type::Unsigned(u128::from(u8::MAX)),
            "u16" => Type::Unsigned(u128::from(u16::MAX)),
            "usize" => Type::Size,
            "u32" => Type::Unsigned(u128::from(u32::MAX)),
            "u64" => Type::Unsigned(u128::from(u64::MAX)),
            "u128" => Type::Unsigned(u128::MAX),
            _ => return None,
        })
    }

    /// What an `Option` may hold.
    pub fn inner(self) -> Option<Type> {
        match self {
            Type::MaybeBool => Some(Type::Bool),
            Type::MaybeUnsigned(most) => Some(Type::Unsigned(most)),
            Type::MaybeSize => Some(Type::Size),
            _ => None,
        }
    }

    /// Whether it is a number or a boolean.
    pub fn is_plain(self) -> bool {
        matches!(self, Type::Bool | Type::Unsigned(_) | Type::Size)
    }

    /// The largest number of this type. Rattle builds only for 64 bits.
    pub fn most(self) -> Option<u128> {
        match self {
            Type::Bool | Type::MaybeBool | Type::List(_) => None,
            Type::Unsigned(most) | Type::MaybeUnsigned(most) => Some(most),
            Type::Size | Type::MaybeSize => Some(u128::from(u64::MAX)),
        }
    }

    /// The largest to try.
    pub fn most_tried(self) -> u128 {
        match self {
            Type::Size | Type::MaybeSize => u128::from(u32::MAX),
            _ => self.most().unwrap_or(1),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Contract {
    pub name: String,
    pub line: usize,
    pub params: Vec<(String, Type)>,
    pub result: Type,
    pub requires: Vec<Expr>,
    pub ensures: Vec<Expr>,
    /// The `ensures` clauses as they are written.
    text: Vec<String>,
    requires_text: Vec<String>,
    params_text: String,
    /// The places in a call that this can't fill, and that the contract ignores.
    pub hidden: Vec<usize>,
}

/// A parameter, by its name and the type that this tries values of. No type means
/// that no clause speaks of it, so whatever it holds, the contract says the same.
type Param = (String, Option<Type>);

fn every_parameter(decl: &FnDecl) -> Option<Vec<Param>> {
    let mut params: Vec<Param> = Vec::new();
    let speaks_of = |name: &str| {
        let mut clauses = decl.clauses.iter();
        clauses.any(|c| find_word(&c.body, name).is_some())
    };
    for param in split_top_level_commas(&decl.params) {
        if param.trim().is_empty() {
            continue;
        }
        let (name, ty) = match param.split_once(':') {
            Some((name, ty)) => (name.trim(), ty.trim()),
            None => ("self", ""),
        };
        let name = name.strip_prefix("mut ").map_or(name, str::trim);
        let known = params.iter().filter(|p| p.1.is_some());
        if !is_plain_name(name) || name == "result" || known.count() == 4 {
            return None;
        }
        // Two of one name don't compile, and a clause couldn't say which it means.
        if params
            .iter()
            .any(|(k, _)| k.strip_suffix(".now").unwrap_or(k) == name)
        {
            return None;
        }
        // Behind a `&`, a clause sees the value as `x.now`.
        let (seen, ty) = match ty.strip_prefix('&') {
            None => (name.to_string(), ty),
            Some(ty) => {
                let ty = ty.trim_start();
                let ty = match ty.strip_prefix('\'') {
                    Some(life) => life.trim_start_matches(crate::lexer::is_ident_char),
                    None => ty,
                };
                (format!("{name}.now"), ty)
            }
        };
        match Type::read(ty) {
            // One with a `&mut` inside can change what the contract leaves out.
            None if speaks_of(name) || ty.contains("&mut") => return None,
            ty => params.push((seen, ty)),
        }
    }
    Some(params)
}

/// The parameters that this can try, or nothing if a clause needs another.
pub fn parameters(decl: &FnDecl) -> Option<Vec<(String, Type)>> {
    let all = every_parameter(decl)?.into_iter();
    Some(all.filter_map(|(name, ty)| Some((name, ty?))).collect())
}

/// Where a call has an argument that the contract doesn't speak of, without `self`.
pub fn hidden(decl: &FnDecl) -> Vec<usize> {
    let all = every_parameter(decl).unwrap_or_default();
    let all = all
        .iter()
        .filter(|(name, _)| !matches!(name.as_str(), "self" | "self.now"));
    all.enumerate()
        .filter(|(_, (_, ty))| ty.is_none())
        .map(|(i, _)| i)
        .collect()
}

/// `x.now` as the name that it is, for a parameter `x: &T`.
pub fn with_params(expr: Expr, params: &[(String, Type)]) -> Expr {
    let all = |list: Vec<Expr>| list.into_iter().map(|e| with_params(e, params)).collect();
    match expr {
        Expr::Own(name, args) if args.is_empty() && params.iter().any(|(p, _)| *p == name) => {
            Expr::Name(name)
        }
        Expr::Own(name, args) => Expr::Own(name, all(args)),
        Expr::Call(name, args) => Expr::Call(name, all(args)),
        Expr::Bin(op, a, b) => Expr::Bin(
            op,
            Box::new(with_params(*a, params)),
            Box::new(with_params(*b, params)),
        ),
        Expr::Elim(of, cases) => Expr::Elim(
            Box::new(with_params(*of, params)),
            cases
                .into_iter()
                .map(|(p, e)| (p, with_params(e, params)))
                .collect(),
        ),
        other => other,
    }
}

/// Reads a contract, or returns `None` if any part of it isn't understood.
pub fn contract(decl: &FnDecl, line: usize, specs: &Specs) -> Option<Contract> {
    let result = Type::read(decl.return_type.as_deref()?)?;
    let params = parameters(decl)?;
    let read = |text: &str| {
        let mut expr = with_params(parse(text)?, &params);
        // Alone, `true` is a claim.
        if let Expr::Is(Value::Bool(b)) = expr {
            expr = Expr::Is(Value::Prop(b));
        }
        if cites_own(&expr) {
            specs.expand(&expr)
        } else {
            Some(expr)
        }
    };
    let (mut requires, mut ensures) = (Vec::new(), Vec::new());
    for clause in &decl.clauses {
        match clause.keyword {
            "ensures" if !clause.io => {
                ensures.push(read(&clause.body)?);
            }
            "requires" if !clause.io => requires.push(read(&clause.body)?),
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
        hidden: hidden(decl),
    };
    // An unknown name or a type error shows on any input, but for an `Option`,
    // only on one that has a value.
    let is_claim = |of: fn(Type) -> Value| {
        let values: Vec<Value> = contract.params.iter().map(|(_, t)| of(*t)).collect();
        let mut scope = contract.scope(&values);
        scope.push(("result", of(result)));
        let mut all = contract.requires.iter().chain(&contract.ensures);
        all.all(|e| matches!(eval(e, &scope), Some(Value::Prop(_))))
    };
    (is_claim(least) && is_claim(full)).then_some(contract)
}

/// The `t` of a claim `result ≡ t`, if one of the clauses makes it outright.
/// Whatever `t` is, only one answer equals it, so this needs no value for `t`.
fn pinned(decl: &FnDecl) -> Option<String> {
    pinned_to(decl, "result", decl.return_type.as_deref()?)
}

/// The same for `x.new`, with its type.
pub fn pinned_to(decl: &FnDecl, name: &str, ty: &str) -> Option<String> {
    let start = format!("{name} ≡ ");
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
            let term = part.strip_prefix(&start)?.trim();
            let words: Vec<&str> = term.split_whitespace().collect();
            let is_term = !words.is_empty()
                && !term.contains(['→', '↔', '⊎', '∨', '≡', '≢', '⇒'])
                && !words.iter().any(|w| matches!(*w, "let" | "in" | "λ"))
                && find_word(term, "result").is_none()
                && !words.contains(&name);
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

pub fn least(ty: Type) -> Value {
    match ty {
        Type::Bool => Value::Bool(false),
        Type::Unsigned(_) | Type::Size => Value::Num(0),
        Type::List(_) => Value::List(List::default()),
        _ => Value::Nothing,
    }
}

fn triples(of: &[u128]) -> impl Iterator<Item = (&u128, &u128, &u128)> {
    of.iter()
        .flat_map(move |a| of.iter().map(move |b| (a, b)))
        .flat_map(move |(a, b)| of.iter().map(move |c| (a, b, c)))
}

/// The least that holds something.
pub fn full(ty: Type) -> Value {
    match (ty, ty.inner()) {
        (Type::List(_), _) => list(&[0]),
        (_, Some(inner)) => some(least(inner)),
        _ => least(ty),
    }
}

fn list(items: &[u128]) -> Value {
    Value::List(List::new(items).unwrap_or_default())
}

/// `Some` of a value.
pub fn some(value: Value) -> Value {
    match value {
        Value::Num(n) => Value::SomeNum(n),
        Value::Bool(b) => Value::SomeBool(b),
        other => other,
    }
}

/// The most operations to spend on one contract, or nearly.
const MAX_WORK: usize = 3_000_000;

/// How many values to try for each parameter, by how many there are.
const TRIES: [usize; 5] = [0, 14, 14, 9, 6];

impl Contract {
    pub fn has_types_of(&self, other: &Contract) -> bool {
        let types = |c: &Contract| c.params.iter().map(|(_, t)| *t).collect::<Vec<_>>();
        self.result == other.result && types(self) == types(other)
    }

    /// The same contract with only one of its `ensures` clauses.
    pub fn with_only(&self, nth: usize) -> Contract {
        Contract {
            ensures: vec![self.ensures[nth].clone()],
            ..self.clone()
        }
    }

    /// The same claims for something of another type.
    pub fn with_result(&self, result: Type) -> Contract {
        Contract {
            result,
            ..self.clone()
        }
    }

    /// Whether these are the same claims about the same parameters.
    pub fn says_as(&self, other: &Contract) -> bool {
        self.params == other.params
            && self.requires == other.requires
            && self.ensures == other.ensures
    }

    pub fn scope<'a>(&'a self, inputs: &[Value]) -> Vec<(&'a str, Value)> {
        self.params
            .iter()
            .map(|(name, _)| name.as_str())
            .zip(inputs.iter().copied())
            .collect()
    }

    /// The numbers that its clauses name, and the ones beside them.
    pub fn constants(&self) -> BTreeSet<u128> {
        /// The number that a claim divides by, as in `result % 997 ≡ 0`.
        fn divisor(expr: &Expr) -> Option<u128> {
            match expr {
                Expr::Bin(Op::Rem, _, by) => match **by {
                    Expr::Is(Value::Num(n)) => Some(n),
                    _ => None,
                },
                _ => None,
            }
        }
        fn walk(expr: &Expr, out: &mut BTreeSet<u128>) {
            // Every so many numbers there is another that such a claim takes.
            if let Expr::Bin(Op::Same, a, b) = expr {
                for (of, rest) in [(a, b), (b, a)] {
                    if let (Some(n), Expr::Is(Value::Num(rest))) = (divisor(of), &**rest) {
                        out.extend((1..4).map(|k| n.saturating_mul(k).saturating_add(*rest)));
                    }
                }
            }
            match expr {
                Expr::Is(Value::Num(n)) => {
                    out.extend([n.saturating_sub(1), *n, n.saturating_add(1)]);
                }
                Expr::Call(_, args) | Expr::Cases(_, _, _, args) => {
                    args.iter().for_each(|a| walk(a, out));
                }
                Expr::Bin(_, a, b) => {
                    walk(a, out);
                    walk(b, out);
                }
                Expr::Elim(of, cases) => {
                    walk(of, out);
                    cases.iter().for_each(|(_, e)| walk(e, out));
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

    /// A contract of these parameters that says nothing.
    pub fn blank(name: &str, line: usize, params: Vec<(String, Type)>, result: Type) -> Contract {
        Contract {
            name: name.to_string(),
            line,
            params,
            result,
            requires: Vec::new(),
            ensures: vec![Expr::Is(Value::Prop(true))],
            text: Vec::new(),
            requires_text: Vec::new(),
            params_text: String::new(),
            hidden: Vec::new(),
        }
    }

    /// Inputs that meet its `requires`. The first ones make the best examples.
    pub fn inputs(&self, constants: &BTreeSet<u128>) -> Vec<Vec<Value>> {
        let tries = TRIES[self.params.len()];
        let mut lists: Vec<Vec<Value>> = Vec::new();
        for (i, (_, ty)) in self.params.iter().enumerate() {
            lists.push(match ty {
                Type::Bool => vec![Value::Bool(true), Value::Bool(false)],
                Type::MaybeBool => vec![
                    Value::SomeBool(true),
                    Value::Nothing,
                    Value::SomeBool(false),
                ],
                Type::List(_) => {
                    let first = i as u128 + 1;
                    [
                        &[first + 1, first][..],
                        &[first],
                        &[],
                        &[first, first + 1],
                        &[first, first],
                        &[0],
                        &[3, 1, 2],
                        // Only this one shows an answer that keeps each item, but not as often.
                        &[first + 1, first, first],
                    ]
                    .into_iter()
                    .take(tries)
                    .map(list)
                    .collect()
                }
                _ => {
                    let most = ty.most_tried();
                    // Parameters start at 1, 2, 3 .. so that they differ.
                    let first = i as u128 + 1;
                    let small = (0..4).map(|k| (first + k) % 5).chain([0, most]);
                    let mut list: Vec<Value> = Vec::new();
                    for n in small.chain(constants.iter().copied()).chain([10]) {
                        let value = Value::Num(n);
                        if n <= most && !list.contains(&value) && list.len() < tries {
                            list.push(value);
                        }
                    }
                    if ty.inner().is_some() {
                        list = list.into_iter().map(some).collect();
                        list.truncate(tries - 1);
                        list.insert(1, Value::Nothing);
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
        // A long claim gets fewer inputs, so that none takes long.
        let size: usize = self.ensures.iter().map(Expr::size).sum();
        all.truncate((MAX_WORK / (size * 256)).max(8));
        all
    }

    pub fn accepts(&self, inputs: &[Value]) -> bool {
        let scope = self.scope(inputs);
        self.requires
            .iter()
            .all(|e| eval(e, &scope) == Some(Value::Prop(true)))
    }

    /// The results to try: all of a small type, or the likely ones of a large.
    pub fn results(&self, inputs: &[Value], constants: &BTreeSet<u128>) -> Vec<Value> {
        self.some_results(inputs, constants, true)
    }

    /// Only the likely ones, also of a small type.
    pub fn few_results(&self, inputs: &[Value], constants: &BTreeSet<u128>) -> Vec<Value> {
        self.some_results(inputs, constants, false)
    }

    fn some_results(
        &self,
        inputs: &[Value],
        constants: &BTreeSet<u128>,
        is_whole: bool,
    ) -> Vec<Value> {
        match self.result.inner() {
            None if matches!(self.result, Type::List(_)) => self.lists(inputs),
            None => self.results_of(self.result, inputs, constants, is_whole),
            Some(inner) => {
                let held = self.results_of(inner, inputs, constants, is_whole);
                std::iter::once(Value::Nothing)
                    .chain(held.into_iter().map(some))
                    .collect()
            }
        }
    }

    /// Some short lists, and those that a clause makes with what is near them.
    fn lists(&self, inputs: &[Value]) -> Vec<Value> {
        fn walk(expr: &Expr, scope: &Scope, out: &mut BTreeSet<Vec<u128>>) {
            if let Some(Value::List(list)) = eval(expr, scope) {
                let items = list.items();
                out.insert(items.iter().rev().copied().collect());
                out.insert(items.iter().skip(1).copied().collect());
                out.insert(items.iter().copied().chain([0]).collect());
                out.insert(items);
            }
            match expr {
                Expr::Call(_, args) | Expr::Cases(_, _, _, args) => {
                    args.iter().for_each(|a| walk(a, scope, out));
                }
                Expr::Bin(_, a, b) => {
                    walk(a, scope, out);
                    walk(b, scope, out);
                }
                Expr::Elim(of, cases) => {
                    walk(of, scope, out);
                    cases.iter().for_each(|(_, e)| walk(e, scope, out));
                }
                _ => {}
            }
        }
        let scope = self.scope(inputs);
        let mut near: BTreeSet<Vec<u128>> =
            [vec![], vec![0], vec![1], vec![1, 2], vec![2, 1]].into();
        for expr in &self.ensures {
            walk(expr, &scope, &mut near);
        }
        for (name, _) in &scope {
            walk(&Expr::Name((*name).to_string()), &scope, &mut near);
        }
        // Each list of three that has only items of the input.
        for value in inputs {
            if let Value::List(list) = value {
                let items = list.items();
                if items.len() == 3 {
                    for (&a, &b, &c) in triples(&items) {
                        near.insert(vec![a, b, c]);
                    }
                }
            }
        }
        near.iter()
            .filter_map(|items| List::new(items).map(Value::List))
            .collect()
    }

    fn results_of(
        &self,
        ty: Type,
        inputs: &[Value],
        constants: &BTreeSet<u128>,
        is_whole: bool,
    ) -> Vec<Value> {
        let most = match ty {
            Type::Bool => return vec![Value::Bool(false), Value::Bool(true)],
            Type::Unsigned(255) if is_whole => return (0..=255).map(Value::Num).collect(),
            ty => ty.most_tried(),
        };
        let scope = self.scope(inputs);
        let mut near: BTreeSet<u128> = [0, 1, 2, most].into();
        near.extend(constants);
        // Whatever a clause compares is where its answers start or stop.
        fn walk(expr: &Expr, scope: &Scope, out: &mut BTreeSet<u128>) {
            if let Some(Value::Num(n) | Value::SomeNum(n)) = eval(expr, scope) {
                out.extend([n.saturating_sub(1), n, n.saturating_add(1)]);
            }
            match expr {
                Expr::Call(_, args) | Expr::Cases(_, _, _, args) => {
                    args.iter().for_each(|a| walk(a, scope, out));
                }
                Expr::Bin(_, a, b) => {
                    walk(a, scope, out);
                    walk(b, scope, out);
                }
                Expr::Elim(of, cases) => {
                    walk(of, scope, out);
                    cases.iter().for_each(|(_, e)| walk(e, scope, out));
                }
                _ => {}
            }
        }
        for expr in &self.ensures {
            walk(expr, &scope, &mut near);
        }
        let given: Vec<u128> = scope
            .iter()
            .filter_map(|(_, value)| match value {
                Value::Num(n) | Value::SomeNum(n) => Some(*n),
                _ => None,
            })
            .collect();
        near.extend(&given);
        // What is left of one after another, as `left + amount ≡ balance` asks for.
        for a in &given {
            near.extend(given.iter().map(|b| a.saturating_sub(*b)));
        }
        near.into_iter()
            .filter(|n| *n <= most)
            .map(Value::Num)
            .collect()
    }

    /// Whether it lets the function return this. `None` if a number got too big.
    pub fn allows(&self, inputs: &[Value], result: Value) -> Option<bool> {
        let mut scope = self.scope(inputs);
        scope.push(("result", result));
        let mut all = true;
        for expr in &self.ensures {
            all &= eval(expr, &scope)? == Value::Prop(true);
        }
        Some(all)
    }

    pub fn call(&self, inputs: &[Value]) -> String {
        let mut args: Vec<String> = inputs.iter().map(|v| show(*v)).collect();
        for at in &self.hidden {
            args.insert(*at, "_".to_string());
        }
        format!("{}({})", self.name, args.join(", "))
    }

    /// Whether `results` tries every value of the type.
    fn tries_all(&self) -> bool {
        let ty = self.result.inner().unwrap_or(self.result);
        matches!(ty, Type::Bool | Type::Unsigned(255))
    }
}

pub fn show(value: Value) -> String {
    match value {
        Value::Num(n) => n.to_string(),
        Value::Bool(b) | Value::Prop(b) => b.to_string(),
        Value::List(list) => {
            let items: Vec<String> = list.items().iter().map(u128::to_string).collect();
            format!("[{}]", items.join(", "))
        }
        Value::Nothing => "None".to_string(),
        Value::SomeNum(n) => format!("Some({n})"),
        Value::SomeBool(b) => format!("Some({b})"),
    }
}

/// Up to four values, with the last one of a longer list.
pub fn listed(values: &[Value]) -> String {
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
        /// Of 100 wrong answers tried, how many the contract refuses.
        strength: u32,
    },
    /// One answer fits, for each of this many inputs.
    One { inputs: usize },
    /// The contract says outright what `result` equals.
    Pinned { to: String },
    /// This answer fits any call, whatever the input.
    Always { answer: String },
    /// It says nothing about what these `&mut` parameters hold afterwards.
    Open { places: Vec<String> },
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

impl Verdict {
    /// Whether it leaves one answer, as far as this tried.
    pub fn is_exact(&self) -> bool {
        matches!(self, Verdict::One { .. } | Verdict::Pinned { .. })
    }
}

/// How a call and its answers go together. `count = 5` is what it leaves behind.
pub fn may(answers: &str) -> &'static str {
    if answers.contains(" = ") {
        "may end with"
    } else {
        "may return"
    }
}

impl Entry {
    /// What the contract lets the function return, if this could tell.
    pub fn sentence(&self) -> Option<String> {
        Some(match &self.verdict {
            Verdict::Several {
                call,
                answers,
                tried_all: true,
                ..
            } => format!("{call} {} {answers}", may(answers)),
            Verdict::Several { call, answers, .. } => {
                format!("{call} {} {answers}, of the answers tried", may(answers))
            }
            Verdict::Open { places } => format!(
                "{} says nothing about what `{}` holds afterwards",
                self.name,
                places.join("` and `")
            ),
            Verdict::Always { answer } => {
                format!("{} may return {answer} for any input", self.name)
            }
            Verdict::Nothing { call } => format!("{call} can't return: no answer fits"),
            Verdict::One { inputs } => format!("One answer fits each of the {inputs} inputs tried"),
            Verdict::Pinned { to } if to.contains(" ≡ ") => format!("It has to end with {to}"),
            Verdict::Pinned { to } => format!("result has to equal {to}"),
            Verdict::Unknown => return None,
        })
    }
}

pub fn judge(contract: &Contract) -> Verdict {
    let constants = contract.constants();
    let inputs = contract.inputs(&constants);
    let (mut several, mut nothing, mut unsure) = (None, None, false);
    let mut decided = 0;
    // The wrong answers tried, with one right answer to each call, and how many
    // of them the contract refuses.
    let (mut wrong, mut refused) = (0, 0);
    'inputs: for input in &inputs {
        let mut fit = Vec::new();
        let tried = contract.results(input, &constants);
        for &result in &tried {
            match contract.allows(input, result) {
                Some(true) => fit.push(result),
                Some(false) => {}
                // A number got too big, or a definition went on for too long.
                None => continue 'inputs,
            }
        }
        decided += 1;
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
        if !fit.is_empty() {
            wrong += tried.len() - 1;
            refused += tried.len() - fit.len();
        }
        if fit.len() > 1 && several.is_none() {
            several = Some(Verdict::Several {
                call: contract.call(input),
                answers: listed(&fit),
                tried_all: contract.tries_all(),
                strength: 0,
            });
        }
    }
    if let Some(Verdict::Several { strength, .. }) = &mut several {
        *strength = (refused * 100 / wrong.max(1)) as u32;
    }
    match several.or(nothing) {
        Some(verdict) => verdict,
        None if unsure || decided == 0 => Verdict::Unknown,
        None => Verdict::One { inputs: decided },
    }
}

/// A public function with an `ensures`.
pub struct Function {
    pub decl: FnDecl,
    pub line: usize,
    pub contract: Option<Contract>,
    pub pinned: Option<String>,
    /// What it gives, if it changes something in place.
    pub outs: Option<Vec<Out>>,
    pub changed: Option<Changed>,
}

impl Function {
    pub fn verdict(&self) -> Verdict {
        if let Some(answer) = always_fits(&self.decl) {
            return Verdict::Always { answer };
        }
        if let Some(outs) = &self.outs {
            return changed::verdict(&self.decl, outs, self.changed.as_ref());
        }
        match (self.contract.as_ref().map(judge), &self.pinned) {
            (Some(verdict), _) if verdict != Verdict::Unknown => verdict,
            (_, Some(to)) => Verdict::Pinned { to: to.clone() },
            _ => Verdict::Unknown,
        }
    }
}

/// Whether a file may give the prelude's names or operators another meaning.
pub fn renames_prelude(clean: &str) -> bool {
    ["ghost min", "ghost max"].iter().any(|name| {
        clean
            .match_indices(name)
            .any(|(at, _)| clean[at + name.len()..].starts_with([' ', ':']))
    })
}

/// The public functions with an `ensures`.
fn functions(raw: &str, specs: &Specs) -> Vec<Function> {
    let mut all = all_functions(raw, specs);
    all.retain(|f| f.decl.has("ensures"));
    all
}

/// The functions that a caller outside of the crate can see.
pub fn all_functions(raw: &str, specs: &Specs) -> Vec<Function> {
    public(every_function(raw, specs))
}

pub fn public(mut all: Vec<Function>) -> Vec<Function> {
    all.retain(|f| f.decl.is_pub || f.decl.name == "main");
    all
}

/// The private ones too.
pub fn every_function(raw: &str, specs: &Specs) -> Vec<Function> {
    functions_in(&crate::macros::text(raw), specs)
}

/// The ones that the text has, without what a macro writes.
pub fn functions_in(raw: &str, specs: &Specs) -> Vec<Function> {
    functions_if(raw, specs, |_| true)
}

/// Only those that are wanted, since to work out the rest takes time.
fn functions_if(raw: &str, specs: &Specs, wants: impl Fn(&FnDecl) -> bool) -> Vec<Function> {
    let clean = clean_rt(raw);
    let odd = renames_prelude(&clean);
    let chars: Vec<char> = clean.chars().collect();
    let lines = LineIndex::new(&chars);
    parse_fns(&chars)
        .into_iter()
        .filter(|d| !d.never_returns() && wants(d))
        .map(|decl| {
            let line = lines.locate(decl.offset).0;
            let outs = changed::outs(&decl);
            Function {
                changed: outs
                    .as_ref()
                    .filter(|_| !odd)
                    .and_then(|outs| changed::contract(&decl, line, specs, outs)),
                outs,
                line,
                contract: if odd {
                    None
                } else {
                    contract(&decl, line, specs)
                },
                pinned: pinned(&decl),
                decl,
            }
        })
        .collect()
}

pub fn ensures_text(decl: &FnDecl) -> Vec<String> {
    decl.clauses
        .iter()
        .filter(|c| c.keyword == "ensures" && !c.io)
        .map(|c| c.body.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect()
}

/// What each public contract in a file lets through.
pub fn check_file(file: &str, raw: &str, specs: &Specs) -> Vec<Entry> {
    functions(raw, specs)
        .into_iter()
        .map(|f| Entry {
            verdict: f.verdict(),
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
    /// Whether every old answer that was tried still fits. If one doesn't, the
    /// contract says something else, and not only less.
    pub is_weaker: bool,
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
    if !new.has_types_of(old) {
        return None;
    }
    let constants: BTreeSet<u128> = &old.constants() | &new.constants();
    let mut changed = None;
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
        let mut is_weaker = true;
        for result in results {
            let (was, is) = (old.allows(&input, result)?, new.allows(&input, result)?);
            if was {
                before.push(result);
                is_weaker &= is;
            } else if is {
                opened.push(result);
            }
        }
        if !opened.is_empty() && !before.is_empty() {
            let found = Opened {
                name: new.name.clone(),
                file: file.to_string(),
                line: new.line,
                before: old.text.clone(),
                after: new.text.clone(),
                call: new.call(&input),
                old: listed(&before),
                new: listed(&opened),
                tried_all: new.tries_all(),
                is_weaker,
            };
            if is_weaker {
                return Some(found);
            }
            changed.get_or_insert(found);
        }
    }
    changed
}

/// Whether a contract that let several answers through now has one for each input
/// tried, and one that the old contract allowed too.
fn is_tighter(old: &Contract, new: &Contract) -> bool {
    if !new.has_types_of(old)
        || !matches!(judge(old), Verdict::Several { .. } | Verdict::Always { .. })
    {
        return false;
    }
    let constants: BTreeSet<u128> = &old.constants() | &new.constants();
    let mut tried = 0;
    for input in new.inputs(&constants) {
        if !old.accepts(&input) {
            continue;
        }
        // A caller who was let in has to be let in still.
        if !new.accepts(&input) {
            return false;
        }
        let mut fit = 0;
        let mut results = old.results(&input, &constants);
        results.extend(new.results(&input, &constants));
        results.sort_unstable();
        results.dedup();
        for result in results {
            match (old.allows(&input, result), new.allows(&input, result)) {
                (Some(true), Some(true)) => fit += 1,
                (Some(_), Some(false)) => {}
                _ => return false,
            }
        }
        if fit != 1 {
            return false;
        }
        tried += 1;
    }
    tried > 3
}

/// The lines of functions in a file whose contract got tighter.
pub fn tighter_in(
    (old_raw, old_specs): (&str, &Specs),
    (new_raw, new_specs): (&str, &Specs),
) -> Vec<usize> {
    let old = functions(old_raw, old_specs);
    let mut out = Vec::new();
    for new in functions(new_raw, new_specs) {
        let mut same = old.iter().filter(|f| f.decl.name == new.decl.name);
        let (Some(before), None, Some(after)) = (same.next(), same.next(), &new.contract) else {
            continue;
        };
        if before
            .contract
            .as_ref()
            .is_some_and(|b| is_tighter(b, after))
        {
            out.push(after.line);
        }
    }
    out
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
        is_weaker: true,
    })
}

/// What changed contracts in a file now let through.
pub fn compare_files(
    file: &str,
    (old_raw, old_specs): (&str, &Specs),
    (new_raw, new_specs): (&str, &Specs),
) -> Vec<Opened> {
    let old = functions(old_raw, old_specs);
    let mut out = Vec::new();
    for new in functions(new_raw, new_specs) {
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

/// The text of each file of a folder or file, by its path there.
type Files = BTreeMap<String, String>;

fn is_read(path: &str) -> bool {
    path.ends_with(".rt") || path.ends_with(".antt")
}

/// The files of a scan with what their specs define, now and at the base.
#[derive(Default)]
pub struct Context {
    pub files: Files,
    pub old_files: Files,
    pub specs: BTreeMap<String, Specs>,
    pub old_specs: BTreeMap<String, Specs>,
    /// The answers that a change let in. Empty without a base.
    pub opened: Vec<Opened>,
    /// The file and line of each contract that a change made tighter.
    pub tighter: BTreeSet<(String, usize)>,
}

/// The specs of the crate that a file belongs to.
pub fn specs_of<'a>(all: &'a BTreeMap<String, Specs>, file: &str) -> Option<&'a Specs> {
    all.get(specs::crate_of(file))
}

pub fn context(target: &Path, opts: &ScanOptions) -> io::Result<Context> {
    let mut out = Context::default();
    // A definition can be in a file that didn't change.
    let everything = ScanOptions {
        only_files: None,
        ..opts.clone()
    };
    let mut sources = source_files(target, &everything)?;
    sources.retain(|(_, rel)| is_read(rel));
    let texts = in_parallel(&sources, |(path, _)| read_text_lossy(path));
    for ((_, rel), text) in sources.into_iter().zip(texts) {
        out.files.insert(rel, text?);
    }
    out.specs = read_specs(&out.files);
    let Some(base) = &opts.diff_base else {
        return Ok(out);
    };

    // Every contract of a crate with a change can mean something else now.
    let is_changed = |rel: &str| opts.only_files.as_ref().is_none_or(|f| f.contains(rel));
    let changed: BTreeSet<&str> = out
        .files
        .keys()
        .filter(|rel| is_changed(rel))
        .map(|rel| specs::crate_of(rel))
        .collect();
    let paths: Vec<&str> = out
        .files
        .keys()
        .map(String::as_str)
        .filter(|rel| changed.contains(specs::crate_of(rel)))
        .collect();
    let dir = if target.is_dir() {
        target
    } else {
        target
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."))
    };
    let old = git::files_at(dir, &git::merge_base(dir, base), &paths);
    out.old_specs = read_specs(&old);
    let none = Specs::default();
    for rel in paths.iter().filter(|rel| rel.ends_with(".rt")) {
        let Some(before) = old.get(*rel) else {
            continue;
        };
        let was = (
            before.as_str(),
            specs_of(&out.old_specs, rel).unwrap_or(&none),
        );
        let is = (
            out.files[*rel].as_str(),
            specs_of(&out.specs, rel).unwrap_or(&none),
        );
        out.opened.extend(compare_files(rel, was, is));
        if before != &out.files[*rel] {
            let lines = tighter_in(was, is).into_iter();
            out.tighter
                .extend(lines.map(|line| (rel.to_string(), line)));
        }
    }
    out.old_files = old;
    Ok(out)
}

/// A public contract, and with a base, the one that it had there.
pub struct Pair {
    pub name: String,
    pub file: String,
    pub line: usize,
    pub now: Option<Contract>,
    pub before: Option<Contract>,
    pub verdict: Verdict,
    /// Whether a clause says what `result` equals, whatever its type.
    pub is_pinned: bool,
    /// A sentence with an answer that it allows and maybe shouldn't.
    pub example: Option<String>,
}

impl Pair {
    pub fn is_read(&self, is_diff: bool) -> bool {
        self.now.is_some() && (!is_diff || self.before.is_some())
    }
}

/// One function before and after a change to its file, if it is the only one of its name, and
/// none if the change lets in an answer that was refused.
pub fn pair_of(file: &str, old: &str, new: &str, specs: &Specs, name: &str) -> Option<Pair> {
    let only = |raw: &str| {
        let raw = crate::macros::text(raw);
        let is_it = |d: &FnDecl| d.name == name && d.is_pub && d.has("ensures");
        let mut same = functions_if(&raw, specs, is_it).into_iter();
        same.next().filter(|_| same.next().is_none())
    };
    let now = only(new)?;
    let was = only(old);
    let opened = match (&was, &now.contract) {
        (Some(was), Some(after)) => match (&was.contract, &was.pinned, &now.pinned) {
            (Some(before), _, _) => compare(file, before, after),
            (None, Some(_), None) => unpinned(file, &was.decl, after),
            _ => None,
        },
        _ => None,
    };
    if opened.is_some() {
        return None;
    }
    let verdict = now.contract.as_ref().map_or(Verdict::Unknown, judge);
    Some(Pair {
        name: now.decl.name,
        file: file.to_string(),
        line: now.line,
        before: was.and_then(|f| f.contract),
        now: now.contract,
        verdict,
        is_pinned: now.pinned.is_some(),
        example: None,
    })
}

/// The public contracts, or with a base, the ones that say something else now.
pub fn pairs(target: &Path, opts: &ScanOptions) -> io::Result<Vec<Pair>> {
    let context = context(target, opts)?;
    let none = Specs::default();
    let mut out = Vec::new();
    for (rel, raw) in context.files.iter().filter(|(rel, _)| rel.ends_with(".rt")) {
        let old = match (&opts.diff_base, context.old_files.get(rel)) {
            (None, _) => Vec::new(),
            (Some(_), Some(old)) => {
                functions(old, specs_of(&context.old_specs, rel).unwrap_or(&none))
            }
            (Some(_), None) => continue,
        };
        let now = functions(raw, specs_of(&context.specs, rel).unwrap_or(&none));
        let is_only =
            |of: &[Function], name: &str| of.iter().filter(|f| f.decl.name == name).count() == 1;
        let named: Vec<bool> = now.iter().map(|f| is_only(&now, &f.decl.name)).collect();
        for (f, is_named) in now.into_iter().zip(named) {
            let mut before = None;
            if opts.diff_base.is_some() {
                let same = old.iter().find(|o| o.decl.name == f.decl.name);
                let Some(same) = same.filter(|_| is_named && is_only(&old, &f.decl.name)) else {
                    continue;
                };
                before = same.contract.clone();
                let says = |c: &Option<Contract>| {
                    c.as_ref()
                        .map(|c| (c.params.clone(), c.requires.clone(), c.ensures.clone()))
                };
                let text = |f: &Function| {
                    let clauses = f.decl.clauses.iter();
                    clauses
                        .map(|c| (c.keyword, c.body.clone()))
                        .collect::<Vec<_>>()
                };
                // The same words can mean something else, and the other way around.
                if says(&before) == says(&f.contract) && text(same) == text(&f) {
                    continue;
                }
            }
            let opened = context
                .opened
                .iter()
                .find(|o| o.file == *rel && o.line == f.line);
            let verdict = f.contract.as_ref().map_or(Verdict::Unknown, judge);
            let example = match (&verdict, opened) {
                (_, Some(opened)) => Some(opened.sentence().trim_end_matches('.').to_string()),
                (Verdict::Several { call, answers, .. }, None) if opts.diff_base.is_none() => {
                    Some(format!("`{call}` may return {answers}"))
                }
                _ => None,
            };
            out.push(Pair {
                name: f.decl.name,
                file: rel.clone(),
                line: f.line,
                now: f.contract,
                before,
                verdict,
                is_pinned: f.pinned.is_some(),
                example,
            });
        }
    }
    Ok(out)
}

/// What each public contract lets through, and with a base, what is new.
pub fn run(target: &Path, opts: &ScanOptions) -> io::Result<Passes> {
    let context = context(target, opts)?;
    let none = Specs::default();
    let mut out = Passes::default();
    let is_wanted = |rel: &str| {
        rel.ends_with(".rt") && opts.only_files.as_ref().is_none_or(|f| f.contains(rel))
    };
    let files: Vec<_> = context.files.iter().filter(|(r, _)| is_wanted(r)).collect();
    let found = in_parallel(&files, |(rel, raw)| {
        let of_crate = specs_of(&context.specs, rel).unwrap_or(&none);
        check_file(rel, raw, of_crate)
    });
    out.entries = found.into_iter().flatten().collect();
    out.opened = opts.diff_base.as_ref().map(|_| context.opened);
    Ok(out)
}

fn read_specs(files: &Files) -> BTreeMap<String, Specs> {
    specs::read_all(files.iter().map(|(k, v)| (k.as_str(), v.as_str())))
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
                if o.before == o.after {
                    out.push_str("    A definition or constant that it cites changed.\n");
                } else {
                    for clause in &o.before {
                        let _ = writeln!(out, "    - ensures {{ {} }}", visible(clause));
                    }
                }
                for clause in o.after.iter().filter(|_| o.before != o.after) {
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
            let line = match (&e.verdict, e.sentence()) {
                (Verdict::Unknown, _) | (_, None) => {
                    unknown += 1;
                    continue;
                }
                (verdict, _) if verdict.is_exact() => {
                    one += 1;
                    continue;
                }
                (_, Some(line)) => line,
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
                    Verdict::Several { call, answers, tried_all, strength } => format!(
                        "\"verdict\":\"several\",\"strength\":{strength},\"tried_all\":{tried_all},\"call\":\"{}\",\"answers\":\"{}\"",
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
                    Verdict::Open { places } => {
                        format!("\"verdict\":\"open\",\"places\":{}", strings(places))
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
                        "{{{},\"before\":{},\"after\":{},\"call\":\"{}\",\"old_answers\":\"{}\",\"new_answers\":\"{}\",\"tried_all\":{},\"weaker\":{}}}",
                        head(&o.name, &o.file, o.line),
                        strings(&o.before),
                        strings(&o.after),
                        escape_json(&o.call),
                        escape_json(&o.old),
                        escape_json(&o.new),
                        o.tried_all,
                        o.is_weaker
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
        let found = check_file(
            "a.rt",
            &format!("pub fn f{header} {{ x }}"),
            &Specs::default(),
        );
        assert_eq!(found.len(), 1, "{header}");
        let mut verdict = found[0].verdict.clone();
        if let Verdict::Several { strength, .. } = &mut verdict {
            *strength = 0;
        }
        verdict
    }

    /// Of a `u8`, `x ≤ result` refuses `x` of the 255 wrong answers.
    #[test]
    fn counts_what_a_contract_refuses() {
        let strength = |header: &str| {
            let raw = format!("pub fn f{header} {{ x }}");
            match check_file("a.rt", &raw, &Specs::default())[0].verdict {
                Verdict::Several { strength, .. } => Some(strength),
                _ => None,
            }
        };
        assert_eq!(strength("(x: u8) -> u8 ensures { result ≤ 255 }"), Some(0));
        assert_eq!(strength("(x: bool) -> u8 ensures { result ≤ 1 }"), Some(99));
        assert_eq!(
            strength("(x: u8) -> u8 requires { x ≡ 51 } ensures { x ≤ result }"),
            Some(20)
        );
        assert_eq!(strength("(x: u8) -> u8 ensures { result ≡ x }"), None);
    }

    fn several(call: &str, answers: &str) -> Verdict {
        Verdict::Several {
            call: call.into(),
            answers: answers.into(),
            tried_all: !answers.contains("4294967295"),
            strength: 0,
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
            "(x: u8) -> u8 ensures { let half = x / 2 in result ≡ half + 1 }",
            "(x: u8) -> bool ensures { result ≡ true ↔ (n : ℕ) × (n ≤ x) × (x ≡ 2 * n) } requires { x < 48 }",
            "(x: u8) -> bool ensures { result ≡ true ↔ ((i : ℕ) → i < x → i < 3) }",
            "(xs: &[u8]) -> bool ensures { result ≡ true ↔ All (λ x. x < 3) xs.now }",
            "(xs: &[u8]) -> Vec<u8> ensures { result ≡ map (λ x. x / 2) xs.now }",
            "(balance: u32, amount: u32) -> Option<u32> ensures { elim result [ Some left ↦ left + amount ≡ balance | None ↦ balance < amount ] }",
            "(n: &mut u8) requires { n.old < 9 } ensures { n.new ≡ n.old + 1 }",
            "(a: &mut u8, b: &mut u8) ensures { (a.new ≡ b.old) × (b.new ≡ a.old) }",
            "(xs: &mut Vec<u8>, x: u8) ensures { xs.new ≡ xs.old ++ [ x ] }",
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
            let header = format!("(x: u8) -> Option<Text> ensures {{ {clause} }}");
            assert_eq!(verdict(&header), wanted, "{clause}");
        }
        let two = "(x: u8) -> Option<Text> ensures { elim result [ None ↦ ⊤ | _ ↦ ⊤ ] } ensures { P result }";
        assert_eq!(verdict(two), Verdict::Unknown);
    }

    #[test]
    fn follows_options_lists_and_cases() {
        let several = |header: &str| match verdict(header) {
            Verdict::Several { call, answers, .. } => format!("{call}: {answers}"),
            other => format!("{other:?}"),
        };
        for (header, wanted) in [
            (
                "(x: u8) -> Option<u8> ensures { elim result [ Some v ↦ v < 3 | None ↦ x ≡ 0 ] }",
                "f(1): Some(0), Some(1) or Some(2)",
            ),
            (
                "(x: Option<bool>) -> bool ensures { x ≡ Some true → result ≡ true }",
                "f(None): false or true",
            ),
            (
                "(a: &[u8]) -> Vec<u8> ensures { length result ≡ length a.now }",
                "f([2, 1]): [1, 2] or [2, 1]",
            ),
            (
                "(a: &'a Vec<u8>, n: &u8) -> usize ensures { result ≥ length (take n.now a.now) }",
                "f([2, 1], 2): 2, 3 or 4294967295",
            ),
            (
                "(n: u8) -> u8 ensures { elim n [ zero ↦ result ≡ 0 | suc m ↦ result ≤ m ] }",
                "f(2): 0 or 1",
            ),
        ] {
            assert_eq!(several(header), wanted, "{header}");
        }
        for header in [
            "(x: u8) -> Option<u8> ensures { result ≡ cond (ltb x 9) (Some (x + 1)) None }",
            "(a: Vec<u8>, b: Vec<u8>) -> Vec<u8> ensures { result ≡ a ++ b }",
            "(a: &[u8]) -> Option<u8> ensures { elim a.now [ x ∷ _ ↦ result ≡ Some x | [] ↦ result ≡ None ] }",
        ] {
            assert!(matches!(verdict(header), Verdict::One { .. }), "{header}");
        }
    }

    #[test]
    fn sees_a_sort_that_loses_count() {
        let specs = "pub Sorted : List ℕ → Type 0\nSorted [] = ⊤\nSorted (x ∷ []) = ⊤\n\
            Sorted (x ∷ y ∷ rest) = (x ≤ y) × Sorted (y ∷ rest)\n\n\
            pub Has : ℕ → List ℕ → Type 0\nHas n [] = ⊥\nHas n (x ∷ rest) = (n ≡ x) ⊎ Has n rest\n\n\
            pub AllIn : List ℕ → List ℕ → Type 0\nAllIn [] ys = ⊤\n\
            AllIn (x ∷ rest) ys = Has x ys × AllIn rest ys\n";
        let all = crate::specs::read_all([("specs/Lib.antt", specs)].into_iter());
        let specs = specs_of(&all, "src/lib.rt").unwrap();
        let found = check_file(
            "src/lib.rt",
            "mod specs;\npub fn sort(items: &[u8]) -> Vec<u8>\n    ensures { specs.Sorted result }\n    \
             ensures { length result ≡ length items.now }\n    ensures { specs.AllIn result items.now }\n    \
             ensures { specs.AllIn items.now result }\n{ x }",
            specs,
        );
        assert_eq!(
            found[0].sentence().unwrap(),
            "sort([2, 1, 1]) may return [1, 1, 2] or [1, 2, 2], of the answers tried"
        );
    }

    #[test]
    fn sees_what_a_function_changes() {
        let says = |header: &str| {
            let raw = format!("pub fn f{header} {{ x }}");
            let found = check_file("a.rt", &raw, &Specs::default());
            found[0].sentence()
        };
        for (header, said) in [
            ("(n: &mut u8) ensures { n.new ≤ n.old }", "f(1) may end with n = 0 or 1"),
            (
                "(a: &mut u8, b: &mut u8) ensures { a.new ≡ 0 }",
                "f(1, 2) may end with a = 0 and b = 2, or a = 0 and b = 0, or something else, of the answers tried",
            ),
            (
                "(&mut self, x: T) ensures { self.new ≡ self.old ++ [ x ] }",
                "It has to end with self.new ≡ self.old ++ [ x ]",
            ),
            (
                "(&mut self) -> u8 ensures { result ≡ 3 }",
                "f says nothing about what `self` holds afterwards",
            ),
            (
                "(xs: &mut [u8]) ensures { length xs.new ≡ length xs.old }",
                "f([2, 1]) may end with xs = [1, 2] or [2, 1], of the answers tried",
            ),
        ] {
            assert_eq!(says(header).as_deref(), Some(said), "{header}");
        }
        // Where a `&mut` is held by something else, this can't tell.
        for header in [
            "(n: Option<&mut u8>) -> u8 ensures { result ≤ 1 }",
            "(n: &mut u8) -> &mut u8 ensures { n.new ≤ 1 }",
            "(&mut self, n: u8) ensures { self.new.count ≡ n }",
        ] {
            assert_eq!(says(header), None, "{header}");
        }
    }

    #[test]
    fn skips_what_a_contract_does_not_speak_of() {
        let raw =
            "impl M { pub fn f(&self, x: u8, m: &Map<K, V>) -> u8 ensures { x ≤ result } { x } }";
        let found = check_file("a.rt", raw, &Specs::default());
        let said = found[0].sentence().unwrap();
        assert!(said.starts_with("f(1, _) may return 1, 2, 3"), "{said}");
        let raw = "impl M { pub fn f(&self, x: u8) -> u8 ensures { result ≤ self.now.n } { x } }";
        let found = check_file("a.rt", raw, &Specs::default());
        assert_eq!(found[0].sentence(), None);
    }

    #[test]
    fn leaves_the_rest_undecided() {
        for header in [
            "(x: u8) -> u8 ensures { result ≤ specs.g x }",
            "(x: u8) -> u8 ensures { result ≡ specs.g x ⊎ ⊤ }",
            "(x: u8) -> u8 ensures { result ≡ specs.g result }",
            "(x: u8) -> u8 ensures { (n : ℤ) × result ≡ n }",
            "(x: u8) -> u8 ensures { (n : ℕ) → n < result + 99 }",
            "(a: Cell<u8>) -> Cell<u8> ensures { result ≡ a }",
            "(x: u8) -> u8 ensures { result ≡ x ≡ x }",
            "(x: u8) -> u8 ensures { result }",
            "(x: u8) -> u8 ensures { result == x }",
            "(x: &u8) -> u8 ensures { result ≤ x }",
            "(x: i8) -> u8 ensures { result ≤ x }",
            "(x: u8) -> Option<String> ensures { ⊤ }",
            "(x: &u8) -> u8 ensures { result ≤ x.old }",
            "(x: u8) -> Vec<bool> ensures { ⊤ }",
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
            compare_files(
                "a.rt",
                (&file(old), &Specs::default()),
                (&file(new), &Specs::default()),
            )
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
        let found = compare_files(
            "a.rt",
            (&wide(full), &Specs::default()),
            (&wide("ensures { x ≤ result }"), &Specs::default()),
        );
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
            let found = check_file(
                "a.rt",
                &format!("pub fn f{header} {{ x }}"),
                &Specs::default(),
            );
            assert!(found.iter().all(|e| e.verdict == Verdict::Unknown));
        }
    }
}
