//! `rattle-guard cheat`: writes the laziest wrong function that still meets a
//! contract. If one exists, a proof of the contract doesn't tell it from yours.
//! `site/cheat.js` has the same code, and `scripts/check_parity.mjs` compares
//! them.

use std::collections::BTreeSet;
use std::fmt::Write;
use std::io;
use std::path::Path;

use crate::eval::{eval, Expr, List, Op, Value};
use crate::holes::Said;
use crate::lexer::{clean_rt, FnDecl};
use crate::output::json::escape_json;
use crate::output::text::visible;
use crate::passes::{self, judge, show, specs_of, Contract, Type, Verdict};
use crate::prove::Prover;
use crate::scanner::{in_parallel, ScanOptions};
use crate::specs::Specs;
use crate::suggest::returned;

/// A function that is wrong, or that nobody would write, and meets the contract.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cheat {
    pub name: String,
    pub file: String,
    pub line: usize,
    pub ensures: Vec<String>,
    /// The whole function, as code.
    pub code: String,
    /// A call, with what the cheat returns.
    pub call: String,
    pub returns: String,
    /// What the function's own body returns, if this could read it.
    pub yours: Option<String>,
    pub inputs: usize,
    /// Whether AnTT proved that it meets the contract for every input.
    pub is_proved: bool,
    /// That claim, for AnTT.
    claim: Option<String>,
    /// Where the function is, for a copy of it with this code.
    pub place: Place,
    /// Whether there is something that the answer should depend on, as far as this can see.
    pub has_input: bool,
    /// What Rattle says of it, if it was asked.
    pub rattle: Option<Said>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    /// The `fn` keyword and the end of the header, in characters.
    pub start: usize,
    pub header_end: usize,
    /// The wrong code between the braces.
    pub body: String,
}

/// The largest value of a type, as code.
fn most_name(ty: Type) -> &'static str {
    match ty.most() {
        Some(255) => "u8::MAX",
        Some(65_535) => "u16::MAX",
        Some(4_294_967_295) => "u32::MAX",
        Some(u128::MAX) => "u128::MAX",
        _ => "u64::MAX",
    }
}

/// An answer as Rattle code. Each one that `answers` makes can be written.
pub fn code(expr: &Expr, contract: &Contract) -> String {
    let ty = contract.result.inner().unwrap_or(contract.result);
    let part = |e: &Expr| code(e, contract);
    match expr {
        Expr::Is(Value::Num(n)) if ty.most() == Some(*n) && *n > 1 => most_name(ty).to_string(),
        Expr::Is(Value::List(_)) => "Vec::new()".to_string(),
        Expr::Is(value) => show(*value),
        Expr::Name(name) => match name.strip_suffix(".now") {
            Some(name) if matches!(contract.result, Type::List(_)) => format!("{name}.to_vec()"),
            Some(name) => format!("*{name}"),
            None => name.clone(),
        },
        Expr::Call("Some", args) => format!("Some({})", part(&args[0])),
        Expr::Call("not", args) => format!("!{}", part(&args[0])),
        Expr::Call(name @ ("min" | "max"), args) => {
            format!("{}.{name}({})", part(&args[0]), part(&args[1]))
        }
        Expr::Call(name, args) => {
            let sign = match *name {
                "ltb" => "<",
                "leb" => "<=",
                "eqb" => "==",
                _ => "&",
            };
            format!("{} {sign} {}", part(&args[0]), part(&args[1]))
        }
        Expr::Bin(_, a, b) => format!("{}.saturating_sub({})", part(a), part(b)),
        _ => String::new(),
    }
}

/// What a lazy function could return, the laziest first.
fn answers(contract: &Contract) -> Vec<Expr> {
    let of = |ty: Type| -> Vec<Expr> {
        contract
            .params
            .iter()
            .filter(|(_, t)| *t == ty)
            .map(|(name, _)| Expr::Name(name.clone()))
            .collect()
    };
    let constants = |ty: Type| -> Vec<Expr> {
        if ty == Type::Bool {
            return [false, true].map(|b| Expr::Is(Value::Bool(b))).into();
        }
        let named = contract.constants();
        [0, 1, ty.most_tried()]
            .into_iter()
            .chain(named.into_iter().filter(|n| *n > 1 && *n < ty.most_tried()))
            .map(|n| Expr::Is(Value::Num(n)))
            .collect()
    };
    if matches!(contract.result, Type::List(_)) {
        let mut out = vec![Expr::Is(Value::List(List::default()))];
        out.extend(of(contract.result));
        return out;
    }
    if let Some(inner) = contract.result.inner() {
        let held = constants(inner).into_iter().chain(of(inner));
        let mut out = vec![Expr::Is(Value::Nothing)];
        out.extend(held.map(|e| Expr::Call("Some", vec![e])));
        out.extend(of(contract.result));
        return out;
    }
    let mut out = constants(contract.result);
    let own = of(contract.result);
    out.extend(own.clone());
    if contract.result == Type::Bool {
        out.extend(own.iter().map(|e| Expr::Call("not", vec![e.clone()])));
    }
    let of_one_type = |ty: Type| {
        let names = of(ty);
        let mut pairs = Vec::new();
        for (i, a) in names.iter().enumerate() {
            for (j, b) in names.iter().enumerate() {
                if i != j {
                    pairs.push((a.clone(), b.clone(), i < j));
                }
            }
        }
        pairs
    };
    if contract.result == Type::Bool {
        let mut types: Vec<Type> = Vec::new();
        for (_, ty) in &contract.params {
            if ty.is_plain() && *ty != Type::Bool && !types.contains(ty) {
                types.push(*ty);
            }
        }
        for ty in types {
            for (a, b, is_first) in of_one_type(ty) {
                out.push(Expr::Call("ltb", vec![a.clone(), b.clone()]));
                out.push(Expr::Call("leb", vec![a.clone(), b.clone()]));
                if is_first {
                    out.push(Expr::Call("eqb", vec![a, b]));
                }
            }
        }
    } else {
        for (a, b, is_first) in of_one_type(contract.result) {
            if is_first {
                for name in ["min", "max", "bit_and"] {
                    out.push(Expr::Call(name, vec![a.clone(), b.clone()]));
                }
            }
            out.push(Expr::Bin(Op::Sub, Box::new(a), Box::new(b)));
        }
    }
    out
}

/// The first of those that meets the contract for each input, and isn't what
/// the body does already.
fn find(contract: &Contract, body: Option<&Expr>) -> Option<(Expr, Vec<Value>, usize)> {
    let constants: BTreeSet<u128> = contract.constants();
    let inputs = contract.inputs(&constants);
    for answer in answers(contract) {
        let mut tried = 0;
        let mut wrong = None;
        let fits = inputs.iter().all(|input| {
            let scope = contract.scope(input);
            let Some(value) = eval(&answer, &scope) else {
                return false;
            };
            // `None` where the contract itself can't be decided.
            let Some(allowed) = contract.allows(input, value) else {
                return true;
            };
            tried += 1;
            let differs = match body {
                Some(body) => eval(body, &scope).is_some_and(|own| own != value),
                // Without the body, a call that has another right answer.
                None => contract
                    .results(input, &constants)
                    .into_iter()
                    .any(|r| r != value && contract.allows(input, r) == Some(true)),
            };
            if differs && wrong.is_none() {
                wrong = Some(input.clone());
            }
            allowed
        });
        if let (true, Some(input)) = (fits && tried > 0, wrong) {
            return Some((answer, input, tried));
        }
    }
    None
}

/// The cheats for the public contracts of one file.
pub fn check_file(file: &str, raw: &str, specs: &Specs) -> Vec<Cheat> {
    look(file, raw, specs).0
}

/// The same, with how many contracts this could try.
fn place(decl: &FnDecl, body: String) -> Place {
    Place {
        start: decl.offset,
        header_end: decl.header_end,
        body,
    }
}

/// Not `main`, and not a function that takes nothing or only reads itself. What those answer comes
/// from somewhere that this can't see, so a short answer can be right.
fn has_input(decl: &FnDecl) -> bool {
    let first = decl.params.trim().trim_end_matches(',').trim();
    let is_self = first.split(',').count() == 1
        && first
            .trim_start_matches(['&', ' '])
            .split_whitespace()
            .last()
            == Some("self")
        && !first.contains("mut ");
    decl.name != "main" && !first.is_empty() && !is_self
}

fn look(file: &str, raw: &str, specs: &Specs) -> (Vec<Cheat>, usize) {
    let raw = &*crate::macros::text(raw);
    let chars: Vec<char> = clean_rt(raw).chars().collect();
    let mut out = Vec::new();
    let mut tried = 0;
    let words = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    for f in passes::all_functions(raw, specs) {
        if let Some(changed) = &f.changed {
            let verdict = changed.judge();
            tried += usize::from(f.decl.has("ensures") && verdict != Verdict::Unknown);
            let lazy = matches!(verdict, Verdict::Several { .. })
                .then(|| changed.laziest())
                .flatten();
            if let Some(lazy) = lazy {
                let body = format!("{{ {} }}", lazy.code);
                out.push(Cheat {
                    name: f.decl.name.clone(),
                    file: file.to_string(),
                    line: f.line,
                    ensures: passes::ensures_text(&f.decl),
                    code: format!(
                        "fn {}({}){} {}",
                        f.decl.name,
                        words(&f.decl.params).trim_end_matches(','),
                        f.decl
                            .return_type
                            .as_deref()
                            .map_or(String::new(), |t| format!(" -> {t}")),
                        if lazy.code.is_empty() { "{}" } else { &body }
                    ),
                    call: changed.base.call(&lazy.input),
                    returns: changed.show(&lazy.given),
                    yours: None,
                    inputs: lazy.inputs,
                    is_proved: false,
                    claim: None,
                    place: place(&f.decl, lazy.code.clone()),
                    has_input: has_input(&f.decl),
                    rattle: None,
                });
            }
            continue;
        }
        let Some(contract) = &f.contract else {
            continue;
        };
        let verdict = judge(contract);
        tried += usize::from(f.decl.has("ensures") && verdict != Verdict::Unknown);
        if !matches!(verdict, Verdict::Several { .. }) {
            continue;
        }
        let is_plain = contract.result.is_plain()
            && contract
                .params
                .iter()
                .all(|(name, ty)| ty.is_plain() && !name.contains('.'));
        let body = is_plain
            .then(|| returned(&chars, &f.decl, &contract.params, contract.result))
            .flatten();
        let Some((answer, input, inputs)) = find(contract, body.as_ref()) else {
            continue;
        };
        let scope = contract.scope(&input);
        let value = |e: &Expr| eval(e, &scope).map(show);
        let yours = body.as_ref().and_then(value);
        // Where the code itself gives another answer, there is something to compare with.
        let has_input = has_input(&f.decl) || (yours.is_some() && f.decl.name != "main");
        out.push(Cheat {
            name: f.decl.name.clone(),
            file: file.to_string(),
            line: f.line,
            ensures: passes::ensures_text(&f.decl),
            code: format!(
                "fn {}({}) -> {} {{ {} }}",
                f.decl.name,
                words(&f.decl.params).trim_end_matches(','),
                f.decl.return_type.as_deref().unwrap_or_default(),
                code(&answer, contract)
            ),
            call: contract.call(&input),
            returns: value(&answer).unwrap_or_default(),
            yours,
            inputs,
            is_proved: false,
            claim: crate::prove::meets(contract, &answer),
            place: place(&f.decl, code(&answer, contract)),
            has_input,
            rattle: None,
        });
    }
    (out, tried)
}

/// The cheats, and how many contracts could be tried.
pub fn run(
    target: &Path,
    opts: &ScanOptions,
    prover: Option<&Prover>,
) -> Result<(Vec<Cheat>, usize), String> {
    let failed = |e: io::Error| visible(&e.to_string());
    let context = passes::context(target, opts).map_err(failed)?;
    let none = Specs::default();
    let is_wanted = |rel: &str| {
        rel.ends_with(".rt") && opts.only_files.as_ref().is_none_or(|f| f.contains(rel))
    };
    let files: Vec<_> = context.files.iter().filter(|(r, _)| is_wanted(r)).collect();
    let found = in_parallel(&files, |(rel, raw)| {
        look(rel, raw, specs_of(&context.specs, rel).unwrap_or(&none))
    });
    let tried = found.iter().map(|(_, tried)| tried).sum();
    let mut out: Vec<Cheat> = found.into_iter().flat_map(|(cheats, _)| cheats).collect();
    if let Some(prover) = prover {
        let asked: Vec<usize> = (0..out.len()).filter(|i| out[*i].claim.is_some()).collect();
        let claims: Vec<String> = asked.iter().filter_map(|i| out[*i].claim.clone()).collect();
        for i in prover.prove_all(&claims)? {
            out[asked[i]].is_proved = true;
        }
    }
    Ok((out, tried))
}

pub fn text(all: &[Cheat], tried: usize, target: &str, use_color: bool) -> String {
    let count = |n: usize, what: &str| format!("{n} {what}{}", if n == 1 { "" } else { "s" });
    let (red, green, reset) = if use_color {
        ("\x1b[31;1m", "\x1b[32;1m", "\x1b[0m")
    } else {
        ("", "", "")
    };
    let mut out = format!(
        "Wrong code that the contracts in {} would accept\n",
        visible(target)
    );
    if all.is_empty() {
        let _ = writeln!(
            out,
            "\n{green}None found{reset} for the {} that this could try.\n\n\
             It tries short answers, for functions of numbers, booleans, options and lists of\n\
             numbers. A contract can still be weak in a way that needs a longer one.",
            count(tried, "contract")
        );
        return out;
    }
    let (shown, apart): (Vec<&Cheat>, Vec<&Cheat>) = all.iter().partition(|c| c.has_input);
    for c in &shown {
        let _ = writeln!(
            out,
            "\n  {}:{}  {}",
            visible(&c.file),
            c.line,
            visible(&c.name)
        );
        for clause in &c.ensures {
            let _ = writeln!(out, "    ensures {{ {} }}", visible(clause));
        }
        let _ = writeln!(out, "\n    {red}{}{reset}", visible(&c.code));
        let how = if c.rattle == Some(Said::Proved) {
            "Rattle built this, with a proof that it meets the contract.".to_string()
        } else if c.is_proved {
            "AnTT proved that this meets the contract for every input.".to_string()
        } else if c.inputs == 1 {
            "This meets the contract.".to_string()
        } else {
            format!("This meets the contract for all {} inputs tried.", c.inputs)
        };
        let _ = writeln!(out, "\n    {how}");
        let _ = match &c.rattle {
            Some(Said::NoProof) => writeln!(
                out,
                "    Rattle's tactics found no proof of it, so it may need one by hand."
            ),
            Some(Said::Unasked(why)) => {
                writeln!(out, "    Rattle wasn't asked: {}.", visible(why))
            }
            _ => Ok(()),
        };
        let _ = match &c.yours {
            Some(yours) => writeln!(
                out,
                "    {} gives {}. Your code gives {}.",
                visible(&c.call),
                visible(&c.returns),
                visible(yours)
            ),
            None => writeln!(
                out,
                "    {} gives {}.",
                visible(&c.call),
                visible(&c.returns)
            ),
        };
    }
    if !apart.is_empty() {
        let _ = writeln!(
            out,
            "\n  {} without an input that this can see, so a short answer can be right:",
            count(apart.len(), "function")
        );
        for c in &apart {
            let _ = writeln!(
                out,
                "    {}:{}  {}",
                visible(&c.file),
                c.line,
                visible(&c.code)
            );
        }
    }
    if all.iter().any(|c| c.rattle.is_some()) {
        let of = |key: &str| {
            let is_it = |c: &&Cheat| c.rattle.as_ref().is_some_and(|r| r.key() == key);
            all.iter().filter(is_it).count()
        };
        let _ = writeln!(
            out,
            "\nRattle built {} of these with a proof, found no proof for {}, and wasn't asked about {}.",
            of("proved"),
            of("no-proof"),
            of("unasked")
        );
    }
    let _ = writeln!(
        out,
        "\n{} of {} that this could try can't tell this code from yours{}.\n\
         If it would be wrong, say more in the contract. For numbers and booleans, `rattle-guard suggest` may have a clause.",
        all.len(),
        count(tried, "contract"),
        if apart.is_empty() {
            String::new()
        } else {
            format!(", {} of them without an input", apart.len())
        }
    );
    out
}

pub fn json(all: &[Cheat]) -> String {
    let quoted = |s: &str| format!("\"{}\"", escape_json(s));
    let entries: Vec<String> = all
        .iter()
        .map(|c| {
            format!(
                "    {{\"name\": {}, \"file\": {}, \"line\": {}, \"code\": {}, \"call\": {}, \"returns\": {}, \"yours\": {}, \"inputs_tried\": {}, \"has_input\": {}, \"proved\": {}{}}}",
                quoted(&c.name),
                quoted(&c.file),
                c.line,
                quoted(&c.code),
                quoted(&c.call),
                quoted(&c.returns),
                c.yours.as_deref().map_or("null".to_string(), quoted),
                c.inputs,
                c.has_input,
                c.is_proved,
                match &c.rattle {
                    Some(Said::Unasked(why)) =>
                        format!(", \"rattle\": \"unasked\", \"why\": {}", quoted(why)),
                    Some(said) => format!(", \"rattle\": \"{}\"", said.key()),
                    None => String::new(),
                }
            )
        })
        .collect();
    format!("{{\n  \"cheats\": [\n{}\n  ]\n}}\n", entries.join(",\n"))
}
