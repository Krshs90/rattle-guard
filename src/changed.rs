//! Contracts of functions that change something in place, as `f(x: &mut u8)` does.
//!
//! What such a function gives is what it returns, and what each `&mut` holds
//! afterwards: `x.new`. All of it has to be fixed by the contract. `site/changed.js`
//! has the same code, and `scripts/check_parity.mjs` compares them.

use std::collections::BTreeSet;

use crate::eval::{eval, is_plain_name, parse, Expr, Value};
use crate::lexer::{is_ident_char, FnDecl};
use crate::passes::{ensures_text, pinned_to, show, some, with_params, Contract, Type, Verdict};
use crate::scanner::split_top_level_commas;
use crate::specs::{cites_own, Specs};

/// One thing that a function gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Out {
    /// How a clause calls it: `result` or `x.new`.
    pub name: String,
    /// Its type, as it is written.
    ty: String,
}

impl Out {
    /// The parameter's own name, if it is one.
    pub fn place(&self) -> Option<&str> {
        self.name.strip_suffix(".new")
    }

    /// `[T]` keeps its length.
    fn is_slice(&self) -> bool {
        self.place().is_some() && self.ty.starts_with('[')
    }
}

/// What a `&mut` points to, for a type that is one.
fn behind_mut(ty: &str) -> Option<&str> {
    let ty = ty.trim().strip_prefix('&')?.trim_start();
    let ty = match ty.strip_prefix('\'') {
        Some(life) => life.trim_start_matches(is_ident_char).trim_start(),
        None => ty,
    };
    let rest = ty.strip_prefix("mut")?;
    rest.starts_with(char::is_whitespace).then(|| rest.trim())
}

/// All that a function gives, if one of it is a `&mut`. `None` if there is none,
/// or if one is somewhere that this doesn't follow, as in `Option<&mut T>`.
pub fn outs(decl: &FnDecl) -> Option<Vec<Out>> {
    let has_mut = |ty: &str| ty.contains("&mut ") || ty.contains(" mut ") || ty.contains("*mut");
    let mut out = Vec::new();
    match decl.return_type.as_deref().map(str::trim) {
        None | Some("()") => {}
        Some(ty) if has_mut(ty) => return None,
        Some(ty) => out.push(Out {
            name: "result".to_string(),
            ty: ty.to_string(),
        }),
    }
    let returned = out.len();
    for param in split_top_level_commas(&decl.params) {
        let param = param.trim();
        if param.is_empty() {
            continue;
        }
        let Some((name, ty)) = param.split_once(':') else {
            // `self`, `&self` or `&mut self`.
            if behind_mut(param) == Some("self") {
                out.push(Out {
                    name: "self.new".to_string(),
                    ty: "Self".to_string(),
                });
            } else if !matches!(param, "self" | "mut self") && !param.starts_with('&') {
                return None;
            }
            continue;
        };
        let name = name.trim();
        let name = name.strip_prefix("mut ").map_or(name, str::trim);
        match behind_mut(ty) {
            Some(inner) if !has_mut(inner) && is_plain_name(name) && name != "result" => {
                out.push(Out {
                    name: format!("{name}.new"),
                    ty: inner.to_string(),
                });
            }
            None if !has_mut(ty) => {}
            _ => return None,
        }
    }
    // A proof by hand can say what nothing here reads.
    let is_plain = decl.clauses.iter().all(|c| c.keyword != "spec");
    (out.len() > returned && out.len() <= 4 && is_plain).then_some(out)
}

/// Whether a text has this name, and not only as a part of another.
fn has_name(text: &str, name: &str) -> bool {
    text.match_indices(name).any(|(at, _)| {
        let is_part = |c: char| is_ident_char(c) || matches!(c, '-' | '\'');
        let before = text[..at].chars().next_back();
        let after = text[at + name.len()..].chars().next();
        !before.is_some_and(|c| is_part(c) || c == '.') && !after.is_some_and(is_part)
    })
}

/// What the contract says outright, if it does so for all of them.
pub fn pinned(decl: &FnDecl, outs: &[Out]) -> Option<String> {
    let names: Vec<&str> = outs.iter().map(|o| o.name.as_str()).collect();
    let mut out = Vec::new();
    for one in outs {
        let to = pinned_to(decl, &one.name, &one.ty)?;
        if names.iter().any(|n| has_name(&to, n)) {
            return None;
        }
        out.push(format!("{} ≡ {to}", one.name));
    }
    Some(out.join(" and "))
}

/// The parameters that the contract says nothing about afterwards.
pub fn open(decl: &FnDecl, outs: &[Out]) -> Vec<String> {
    let is_vague = |ty: &str| {
        // A closure or a type argument may have nothing in it to change.
        let is_argument = ty.len() <= 2 && ty.starts_with(|c: char| c.is_ascii_uppercase());
        is_argument || ty.starts_with("impl ") || ty.starts_with("dyn ")
    };
    outs.iter()
        .filter(|o| !is_vague(&o.ty) && !decl.clauses.iter().any(|c| has_name(&c.body, &o.name)))
        .filter_map(|o| o.place().map(str::to_string))
        .collect()
}

/// A contract about values that this can try.
#[derive(Debug, Clone)]
pub struct Changed {
    /// The inputs, with `x.now` for a `&mut` before the call.
    pub base: Contract,
    pub outs: Vec<(Out, Type)>,
    /// The places that the contract never speaks of.
    open: Vec<String>,
}

/// The most answers to try for one call.
const MOST: usize = 4_000;

pub fn contract(decl: &FnDecl, line: usize, specs: &Specs, outs: &[Out]) -> Option<Changed> {
    let types: Vec<Type> = outs
        .iter()
        .map(|o| Type::read(&o.ty))
        .collect::<Option<_>>()?;
    // As if each `&mut` were a `&`, which has `x.now`.
    let mut plain = decl.clone();
    plain.params = split_top_level_commas(&decl.params)
        .iter()
        .map(|p| match p.split_once(':') {
            Some((name, ty)) => match behind_mut(ty) {
                Some(inner) => format!("{name}: &{inner}"),
                None => p.to_string(),
            },
            None => p.to_string(),
        })
        .collect::<Vec<_>>()
        .join(", ");
    let params = crate::passes::parameters(&plain)?;
    let read = |text: &str, is_after: bool| {
        let expr = rename(parse(text)?, outs, is_after)?;
        let expr = with_params(expr, &params);
        if cites_own(&expr) {
            specs.expand(&expr)
        } else {
            Some(expr)
        }
    };
    let mut base = Contract::blank(&decl.name, line, params.clone(), types[0]);
    base.ensures.clear();
    base.hidden = crate::passes::hidden(&plain);
    for clause in &decl.clauses {
        match clause.keyword {
            "ensures" if !clause.io => base.ensures.push(read(&clause.body, true)?),
            "requires" if !clause.io => base.requires.push(read(&clause.body, false)?),
            "panics_only_if" | "total_if" => {}
            _ => return None,
        }
    }
    if base.ensures.is_empty() {
        return None;
    }
    let found = Changed {
        base,
        outs: outs.iter().cloned().zip(types).collect(),
        open: open(decl, outs),
    };
    let is_claim = |of: fn(Type) -> Value| {
        let inputs: Vec<Value> = params.iter().map(|(_, t)| of(*t)).collect();
        let given: Vec<Value> = found.outs.iter().map(|(_, t)| of(*t)).collect();
        let scope = found.scope(&inputs, &given);
        let mut all = found.base.requires.iter().chain(&found.base.ensures);
        all.all(|e| matches!(eval(e, &scope), Some(Value::Prop(_))))
    };
    (is_claim(crate::passes::least) && is_claim(crate::passes::full)).then_some(found)
}

/// `x.new` as a name, and `x.old` as `x.now`. A clause about what comes after has
/// no `x.now`, and one about what was before no `x.new`.
fn rename(expr: Expr, outs: &[Out], is_after: bool) -> Option<Expr> {
    let all = |list: Vec<Expr>| -> Option<Vec<Expr>> {
        list.into_iter()
            .map(|e| rename(e, outs, is_after))
            .collect()
    };
    let one = |e: Box<Expr>| rename(*e, outs, is_after).map(Box::new);
    Some(match expr {
        Expr::Own(name, args) => {
            let place = name
                .split_once('.')
                .filter(|(home, _)| outs.iter().any(|o| o.place() == Some(home)));
            match place {
                Some((_, "new")) if is_after && args.is_empty() => Expr::Name(name),
                Some((home, "old")) if args.is_empty() => {
                    Expr::Own(format!("{home}.now"), Vec::new())
                }
                Some((_, "now")) if !is_after && args.is_empty() => Expr::Own(name, args),
                Some(_) => return None,
                None => Expr::Own(name, all(args)?),
            }
        }
        Expr::Call(name, args) => Expr::Call(name, all(args)?),
        Expr::Bin(op, a, b) => Expr::Bin(op, one(a)?, one(b)?),
        Expr::Elim(of, cases) => Expr::Elim(
            one(of)?,
            cases
                .into_iter()
                .map(|(p, e)| Some((p, rename(e, outs, is_after)?)))
                .collect::<Option<_>>()?,
        ),
        other => other,
    })
}

impl Changed {
    fn scope<'a>(&'a self, inputs: &[Value], given: &[Value]) -> Vec<(&'a str, Value)> {
        let mut scope = self.base.scope(inputs);
        let names = self.outs.iter().map(|(o, _)| o.name.as_str());
        scope.extend(names.zip(given.iter().copied()));
        scope
    }

    pub fn allows(&self, inputs: &[Value], given: &[Value]) -> Option<bool> {
        let scope = self.scope(inputs, given);
        let mut all = true;
        for expr in &self.base.ensures {
            all &= eval(expr, &scope)? == Value::Prop(true);
        }
        Some(all)
    }

    /// What a `&mut` held before.
    fn before(&self, out: &Out, inputs: &[Value]) -> Option<Value> {
        let name = format!("{}.now", out.place()?);
        let at = self.base.params.iter().position(|(n, _)| *n == name)?;
        inputs.get(at).copied()
    }

    /// Whether a value can be there at all.
    fn can_be(&self, out: &Out, value: Value, inputs: &[Value]) -> bool {
        match (out.is_slice(), value, self.before(out, inputs)) {
            (true, Value::List(new), Some(Value::List(old))) => {
                new.items().len() == old.items().len()
            }
            _ => true,
        }
    }

    /// The calls to try.
    pub fn inputs(&self, constants: &BTreeSet<u128>) -> Vec<Vec<Value>> {
        let mut all = self.base.inputs(constants);
        if self.outs.len() > 1 {
            all.truncate(24);
        }
        all
    }

    /// The answers to try, each with one value for each thing that it gives.
    pub fn answers(&self, inputs: &[Value], constants: &BTreeSet<u128>) -> Vec<Vec<Value>> {
        let most = match self.outs.len() {
            1 => usize::MAX,
            2 => 63,
            3 => 15,
            _ => 7,
        };
        debug_assert!(most == usize::MAX || most.pow(self.outs.len() as u32) <= MOST);
        let mut all: Vec<Vec<Value>> = vec![Vec::new()];
        for (out, ty) in &self.outs {
            let one = self.base.with_result(*ty);
            let mut values = if self.outs.len() == 1 {
                one.results(inputs, constants)
            } else {
                one.few_results(inputs, constants)
            };
            // Leaving it as it was is always worth a try.
            if let Some(old) = self.before(out, inputs) {
                values.retain(|v| *v != old);
                values.insert(0, old);
            }
            values.retain(|v| self.can_be(out, *v, inputs));
            values.truncate(most);
            if self.outs.len() == 1 {
                values.sort_unstable();
            }
            all = all
                .iter()
                .flat_map(|head| {
                    values.iter().map(move |v| {
                        let mut row = head.clone();
                        row.push(*v);
                        row
                    })
                })
                .collect();
        }
        all
    }

    fn tries_all(&self) -> bool {
        match self.outs.as_slice() {
            [(_, ty)] => matches!(ty.inner().unwrap_or(*ty), Type::Bool | Type::Unsigned(255)),
            _ => false,
        }
    }

    /// `count = 5`, or `level = 3 and owner = 0`.
    pub fn show(&self, given: &[Value]) -> String {
        let parts = self.outs.iter().zip(given).map(|((out, _), value)| {
            format!("{} = {}", out.place().unwrap_or("result"), show(*value))
        });
        parts.collect::<Vec<_>>().join(" and ")
    }

    /// The first ones that fit, and the last.
    fn listed(&self, fit: &[Vec<Value>]) -> String {
        if let [(out, _)] = self.outs.as_slice() {
            let values: Vec<Value> = fit.iter().map(|row| row[0]).collect();
            let name = out.place().unwrap_or("result");
            return format!("{name} = {}", crate::passes::listed(&values));
        }
        let mut out: Vec<String> = fit.iter().take(2).map(|row| self.show(row)).collect();
        if fit.len() > 2 {
            out.push("something else".to_string());
        }
        out.join(", or ")
    }

    pub fn judge(&self) -> Verdict {
        let constants = self.base.constants();
        let (mut several, mut nothing, mut unsure) = (None, None, false);
        let (mut decided, mut wrong, mut refused) = (0, 0, 0);
        'inputs: for input in self.inputs(&constants) {
            let tried = self.answers(&input, &constants);
            let mut fit = Vec::new();
            for given in &tried {
                match self.allows(&input, given) {
                    Some(true) => fit.push(given.clone()),
                    Some(false) => {}
                    None => continue 'inputs,
                }
            }
            decided += 1;
            if fit.is_empty() {
                if !self.tries_all() {
                    unsure = true;
                } else if nothing.is_none() {
                    nothing = Some(Verdict::Nothing {
                        call: self.base.call(&input),
                    });
                }
                continue;
            }
            wrong += tried.len() - 1;
            refused += tried.len() - fit.len();
            if fit.len() > 1 && several.is_none() {
                several = Some((self.base.call(&input), self.listed(&fit)));
            }
        }
        match (several, nothing) {
            (Some((call, answers)), _) => Verdict::Several {
                call,
                answers,
                tried_all: self.tries_all(),
                strength: (refused * 100 / wrong.max(1)) as u32,
            },
            (None, Some(verdict)) => verdict,
            _ if unsure || decided == 0 => Verdict::Unknown,
            _ => Verdict::One { inputs: decided },
        }
    }
}

/// The laziest thing that such a function could do, with a call where another
/// answer is right too, and how many calls were tried.
pub struct Lazy {
    /// What stands in the body, in order.
    pub code: String,
    pub input: Vec<Value>,
    pub given: Vec<Value>,
    pub inputs: usize,
}

/// Something to leave in a place, or to return.
#[derive(Clone)]
enum Step {
    /// Leave it as it was.
    Keep,
    Give(Expr),
}

impl Changed {
    fn steps(&self, out: &Out, ty: Type) -> Vec<Step> {
        let mut steps = Vec::new();
        // Where nothing asks for that, leaving it alone would be right, so it comes last.
        let is_open = out
            .place()
            .is_some_and(|p| self.open.iter().any(|o| o == p));
        if out.place().is_some() && !is_open {
            steps.push(Step::Keep);
        }
        if out.is_slice() {
            return vec![Step::Keep];
        }
        // Another place may have changed by then, so only what stays as it is.
        let is_changed = |name: &str| {
            self.outs.iter().any(|(o, _)| {
                o.place()
                    .is_some_and(|p| name.strip_suffix(".now") == Some(p))
            })
        };
        let names = |ty: Type| {
            let of_type = self.base.params.iter().filter(move |(_, t)| *t == ty);
            of_type
                .filter(|(n, _)| !is_changed(n))
                .map(|(n, _)| Expr::Name(n.clone()))
                .collect::<Vec<_>>()
        };
        let plain = |ty: Type| -> Vec<Expr> {
            let values = match ty {
                Type::Bool => vec![Value::Bool(false), Value::Bool(true)],
                ty => [0, 1, ty.most_tried()].map(Value::Num).to_vec(),
            };
            values.into_iter().map(Expr::Is).chain(names(ty)).collect()
        };
        let mut give: Vec<Expr> = match (ty, ty.inner()) {
            (Type::List(_), _) => vec![Expr::Is(crate::passes::least(ty))],
            (_, Some(inner)) => {
                let held = plain(inner).into_iter().map(|e| match e {
                    Expr::Is(v) => Expr::Is(some(v)),
                    other => Expr::Call("Some", vec![other]),
                });
                std::iter::once(Expr::Is(Value::Nothing))
                    .chain(held)
                    .collect()
            }
            _ => plain(ty),
        };
        if ty.inner().is_some() || matches!(ty, Type::List(_)) {
            give.extend(names(ty));
        }
        steps.extend(give.into_iter().map(Step::Give));
        steps.truncate(if self.outs.len() == 1 { 40 } else { 8 });
        if is_open {
            steps.push(Step::Keep);
        }
        steps
    }

    /// Finds one that meets the contract for each call.
    pub fn laziest(&self) -> Option<Lazy> {
        let constants = self.base.constants();
        let inputs = self.inputs(&constants);
        let mut all: Vec<Vec<Step>> = vec![Vec::new()];
        for (out, ty) in &self.outs {
            let steps = self.steps(out, *ty);
            all = all
                .iter()
                .flat_map(|head| {
                    steps.iter().map(move |s| {
                        let mut row = head.clone();
                        row.push(s.clone());
                        row
                    })
                })
                .collect();
        }
        for steps in all {
            let (mut tried, mut wrong) = (0, None);
            let fits = inputs.iter().all(|input| {
                let scope = self.base.scope(input);
                let given = steps
                    .iter()
                    .zip(&self.outs)
                    .map(|(step, (out, _))| match step {
                        Step::Keep => self.before(out, input),
                        Step::Give(e) => eval(e, &scope),
                    });
                let Some(given) = given.collect::<Option<Vec<Value>>>() else {
                    return false;
                };
                let Some(allowed) = self.allows(input, &given) else {
                    return true;
                };
                tried += 1;
                if allowed && wrong.is_none() {
                    let is_other = self
                        .answers(input, &constants)
                        .iter()
                        .any(|r| *r != given && self.allows(input, r) == Some(true));
                    if is_other {
                        wrong = Some((input.clone(), given));
                    }
                }
                allowed
            });
            if let (true, Some((input, given))) = (fits && tried > 0, wrong) {
                return Some(Lazy {
                    code: self.code(&steps),
                    input,
                    given,
                    inputs: tried,
                });
            }
        }
        None
    }

    fn code(&self, steps: &[Step]) -> String {
        let (mut out, mut last) = (Vec::new(), None);
        for (step, (place, ty)) in steps.iter().zip(&self.outs) {
            let Step::Give(e) = step else { continue };
            let one = self.base.with_result(*ty);
            let value = crate::cheat::code(e, &one);
            match place.place() {
                Some(name) => out.push(format!("*{name} = {value};")),
                None => last = Some(value),
            }
        }
        out.extend(last);
        out.join(" ")
    }
}

/// The verdict for a function that changes something, whatever its types.
pub fn verdict(decl: &FnDecl, outs: &[Out], changed: Option<&Changed>) -> Verdict {
    let known = changed.map(Changed::judge);
    if let Some(verdict) = known.filter(|v| *v != Verdict::Unknown) {
        return verdict;
    }
    let places = open(decl, outs);
    if !places.is_empty() && !ensures_text(decl).is_empty() {
        return Verdict::Open { places };
    }
    pinned(decl, outs).map_or(Verdict::Unknown, |to| Verdict::Pinned { to })
}
