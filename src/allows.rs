//! `rattle-guard allows`: whether a contract allows an answer that someone has
//! in mind, as in `larger(1, 2) = 2`. The contract decides, and not the code.

use std::fmt::Write;
use std::path::Path;

use crate::eval::{List, Value};
use crate::output::json::escape_json;
use crate::output::text::visible;
use crate::passes::{pairs, Contract, Type};
use crate::scanner::{split_top_level_commas, ScanOptions};

/// A call with an answer, as it was written.
#[derive(Debug)]
pub struct Asked {
    pub text: String,
    pub name: String,
    inputs: Vec<Value>,
    answer: Value,
}

fn value(text: &str) -> Option<Value> {
    let text = text.trim();
    let number = |t: &str| t.trim().replace('_', "").parse::<u128>().ok();
    if let Some(inner) = text.strip_prefix("Some") {
        let inner = inner.trim().trim_start_matches('(').trim_end_matches(')');
        return match value(inner)? {
            Value::Num(n) => Some(Value::SomeNum(n)),
            Value::Bool(b) => Some(Value::SomeBool(b)),
            _ => None,
        };
    }
    if let Some(items) = text.strip_prefix('[').and_then(|t| t.strip_suffix(']')) {
        let items: Option<Vec<u128>> = items
            .split(',')
            .filter(|t| !t.trim().is_empty())
            .map(number)
            .collect();
        return List::new(&items?).map(Value::List);
    }
    match text {
        "None" => Some(Value::Nothing),
        "true" => Some(Value::Bool(true)),
        "false" => Some(Value::Bool(false)),
        _ => number(text).map(Value::Num),
    }
}

impl Asked {
    pub fn read(text: &str) -> Result<Asked, String> {
        let read = || {
            let (call, answer) = text.split_once('=')?;
            let (name, inputs) = call.trim().strip_suffix(')')?.split_once('(')?;
            let inputs: Option<Vec<Value>> = split_top_level_commas(inputs)
                .into_iter()
                // `_` is an argument that the contract doesn't speak of.
                .filter(|t| !matches!(t.trim(), "" | "_"))
                .map(value)
                .collect();
            Some(Asked {
                text: text.trim().to_string(),
                name: name.trim().to_string(),
                inputs: inputs?,
                answer: value(answer)?,
            })
        };
        read().ok_or_else(|| {
            format!(
                "can't read '{}'; write it as in \"larger(1, 2) = 2\", with numbers, true, false, None, Some 1 or [1, 2]",
                visible(text)
            )
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Yes,
    No,
    /// The contract asks callers not to make this call.
    NotAsked,
    Unknown,
}

impl Verdict {
    fn word(self) -> &'static str {
        match self {
            Verdict::Yes => "allowed",
            Verdict::No => "refused",
            Verdict::NotAsked => "not a call that it takes",
            Verdict::Unknown => "can't tell",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Verdict::Yes => "allowed",
            Verdict::No => "refused",
            Verdict::NotAsked => "not_asked",
            Verdict::Unknown => "unknown",
        }
    }
}

fn fits(value: Value, ty: Type) -> bool {
    match (value, ty) {
        (Value::Bool(_), Type::Bool) => true,
        (Value::Num(n), _) if ty.is_plain() => ty.most().is_some_and(|most| n <= most),
        (Value::SomeBool(_), Type::MaybeBool) => true,
        (Value::SomeNum(n), Type::MaybeUnsigned(_) | Type::MaybeSize) => {
            ty.most().is_some_and(|most| n <= most)
        }
        (Value::Nothing, ty) => ty.inner().is_some(),
        (Value::List(list), Type::List(most)) => list.items().iter().all(|n| *n <= most),
        _ => false,
    }
}

pub fn judge(contract: &Contract, asked: &Asked) -> Result<Verdict, String> {
    let fits_all = contract.params.len() == asked.inputs.len()
        && contract
            .params
            .iter()
            .zip(&asked.inputs)
            .all(|((_, ty), v)| fits(*v, *ty))
        && fits(asked.answer, contract.result);
    if !fits_all {
        return Err(format!(
            "`{}` doesn't fit the types of `{}`",
            visible(&asked.text),
            visible(&contract.name)
        ));
    }
    if !contract.requires.is_empty() && !contract.accepts(&asked.inputs) {
        return Ok(Verdict::NotAsked);
    }
    Ok(match contract.allows(&asked.inputs, asked.answer) {
        Some(true) => Verdict::Yes,
        Some(false) => Verdict::No,
        None => Verdict::Unknown,
    })
}

pub struct Answers {
    rows: Vec<(String, String, Verdict)>,
}

pub fn run(target: &Path, opts: &ScanOptions, asked: &[Asked]) -> Result<Answers, String> {
    let all = pairs(target, opts).map_err(|e| visible(&e.to_string()))?;
    let mut rows = Vec::new();
    for one in asked {
        let mut same = all.iter().filter(|p| p.name == one.name);
        let (found, others) = (same.next(), same.next());
        let Some(pair) = found else {
            return Err(format!(
                "no public function `{}` here has a contract",
                visible(&one.name)
            ));
        };
        if others.is_some() {
            return Err(format!(
                "there are several functions `{}`; name the file of the one that you mean",
                visible(&one.name)
            ));
        }
        let verdict = match &pair.now {
            Some(contract) => judge(contract, one)?,
            None => Verdict::Unknown,
        };
        rows.push((
            one.text.clone(),
            format!("{}:{}", pair.file, pair.line),
            verdict,
        ));
    }
    Ok(Answers { rows })
}

impl Answers {
    pub fn has_refused(&self) -> bool {
        self.rows.iter().any(|r| r.2 == Verdict::No)
    }

    pub fn text(&self) -> String {
        let mut out = String::new();
        for (text, place, verdict) in &self.rows {
            let _ = writeln!(
                out,
                "{}: {}  ({})",
                visible(text),
                verdict.word(),
                visible(place)
            );
        }
        out
    }

    pub fn json(&self) -> String {
        let rows: Vec<String> = self
            .rows
            .iter()
            .map(|(text, place, verdict)| {
                format!(
                    "{{\"asked\":\"{}\",\"where\":\"{}\",\"verdict\":\"{}\"}}",
                    escape_json(text),
                    escape_json(place),
                    verdict.key()
                )
            })
            .collect();
        format!("[{}]\n", rows.join(","))
    }
}
