//! `rattle-guard refuse`: writes down wrong answers that a contract refuses today, in
//! `rattle-guard.refused`. A scan then says when a contract lets one of them through again.
//! A proof can't tell: it stays green when a contract gets looser.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::io;
use std::path::Path;

use crate::allows::{judge, Asked, Verdict};
use crate::eval::{is_plain_name, Value};
use crate::model::{Finding, Severity};
use crate::output::text::visible;
use crate::own_file;
use crate::passes::{full, least, pairs, show, some, Contract, Pair};
use crate::scanner::{push_finding, ScanOptions};
use crate::signoff::folder;

pub const FILE: &str = "rattle-guard.refused";

const HEADER: &str =
    "# Wrong answers that these contracts have to refuse. `rattle-guard refuse` adds some, and you can write more.\n\
     # A scan says when a contract lets one of them through.\n";
/// How many to write for one function.
const EACH: usize = 3;

#[derive(Debug)]
struct Entry {
    line: usize,
    file: String,
    asked: Asked,
}

#[derive(Debug, Default)]
pub struct Refused {
    /// The file as it is, so that a person's own notes in it stay.
    text: String,
    all: Vec<Entry>,
}

impl Refused {
    fn parse(text: &str) -> Result<Refused, String> {
        let mut all = Vec::new();
        for (i, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let at = |e: &str| format!("line {}: {e}", i + 1);
            let (file, asked) = line
                .split_once(": ")
                .ok_or_else(|| at("expected `src/lib.rt: larger(1, 2) = 1`"))?;
            all.push(Entry {
                line: i + 1,
                file: file.trim().to_string(),
                asked: Asked::read(asked).map_err(|e| at(&e))?,
            });
        }
        Ok(Refused {
            text: text.to_string(),
            all,
        })
    }

    /// Where a scan of `target` finds it.
    pub fn load(target: &Path) -> Result<Option<Refused>, String> {
        let Some(text) = own_file::read(&folder(target), FILE)? else {
            return Ok(None);
        };
        Refused::parse(&text)
            .map(Some)
            .map_err(|e| format!("{FILE}, {e}"))
    }
}

/// The one function that an entry is about, or how many others share its name.
fn find<'a>(all: &'a [Pair], entry: &Entry) -> Result<&'a Pair, usize> {
    let mut same = all
        .iter()
        .filter(|p| p.file == entry.file && p.name == entry.asked.name);
    match (same.next(), same.count()) {
        (Some(pair), 0) => Ok(pair),
        (None, _) => Err(0),
        (_, others) => Err(others + 1),
    }
}

/// What each entry says of the contracts as they are now.
pub fn check(target: &Path, opts: &ScanOptions, refused: &Refused) -> io::Result<Vec<Finding>> {
    let mut out = Vec::new();
    if refused.all.is_empty() {
        return Ok(out);
    }
    // A change below a contract changes what it says, so each one is looked at.
    let everything = ScanOptions {
        only_files: None,
        diff_base: None,
        ..opts.clone()
    };
    let pairs = pairs(target, &everything)?;
    for entry in &refused.all {
        let text = &entry.asked.text;
        let name = &entry.asked.name;
        let mut say = |file: &str, line: usize, severity: Severity, message: String| {
            push_finding(&mut out, "RG067", file, line, 1, text, message);
            if let Some(f) = out.last_mut() {
                f.severity = severity;
            }
        };
        let pair = match find(&pairs, entry) {
            Ok(pair) => pair,
            Err(0) => {
                say(FILE, entry.line, Severity::Medium, format!("`{}` has no public function `{name}` with a contract, so nothing refuses `{text}` any more.", entry.file));
                continue;
            }
            // Which one it was for, nobody can say. So none of them may let it through.
            Err(n)
                if pairs.iter().any(|p| {
                    p.file == entry.file
                        && p.name == *name
                        && p.now
                            .as_ref()
                            .is_some_and(|c| matches!(judge(c, &entry.asked), Ok(Verdict::Yes)))
                }) =>
            {
                say(FILE, entry.line, Severity::High, format!("`{}` has {n} functions named `{name}` now, and one of them lets `{text}` through. Give them different names, so that this says which one has to refuse it.", entry.file));
                continue;
            }
            Err(n) => {
                say(FILE, entry.line, Severity::Low, format!("`{}` has {n} functions named `{name}`, so this can't tell which one has to refuse `{text}`.", entry.file));
                continue;
            }
        };
        let said = pair.now.as_ref().map(|c| judge(c, &entry.asked));
        match said {
            Some(Ok(Verdict::No)) => {}
            Some(Ok(Verdict::Yes)) => say(
                &pair.file,
                pair.line,
                Severity::High,
                format!("The contract of `{name}` lets `{text}` through, and `{FILE}` says that it has to refuse this."),
            ),
            Some(Ok(Verdict::NotAsked)) => say(
                &pair.file,
                pair.line,
                Severity::Low,
                format!("The contract of `{name}` doesn't take the call in `{text}` any more, so it promises nothing about it."),
            ),
            Some(Ok(Verdict::Unknown)) | None => say(
                &pair.file,
                pair.line,
                Severity::Medium,
                format!("This can't work out any more if the contract of `{name}` refuses `{text}`, as `{FILE}` says it has to."),
            ),
            Some(Err(_)) => say(
                &pair.file,
                pair.line,
                Severity::Medium,
                format!("`{text}` in `{FILE}` doesn't fit the types of `{name}` any more, so nothing checks it."),
            ),
        }
    }
    Ok(out)
}

/// The laziest wrong answers for a call: nothing, everything, or one of the inputs.
fn lazy(contract: &Contract, inputs: &[Value]) -> Vec<Value> {
    let ty = contract.result;
    let mut out = vec![least(ty), full(ty)];
    let held = ty.inner().unwrap_or(ty);
    let hold = |v: Value| {
        if ty.inner().is_some() {
            some(v)
        } else {
            v
        }
    };
    if held.is_plain() {
        out.push(hold(match held.most() {
            Some(_) => Value::Num(held.most_tried()),
            None => Value::Bool(true),
        }));
    }
    let of_params = contract.params.iter().zip(inputs);
    out.extend(
        of_params
            .filter(|((_, t), _)| *t == held)
            .map(|(_, v)| hold(*v)),
    );
    let mut seen = Vec::new();
    out.retain(|v| {
        let is_new = !seen.contains(v);
        seen.push(*v);
        is_new
    });
    out
}

/// Calls with a wrong answer. With an older contract, only what that one let through.
pub fn wrong(pair: &Pair, contract: &Contract) -> Vec<String> {
    let constants: BTreeSet<u128> = pair
        .before
        .iter()
        .flat_map(Contract::constants)
        .chain(contract.constants())
        .collect();
    let old = pair.before.as_ref().filter(|b| b.has_types_of(contract));
    if pair.before.is_some() && old.is_none() {
        return Vec::new();
    }
    let mut out: Vec<String> = Vec::new();
    let mut used: BTreeSet<Option<usize>> = BTreeSet::new();
    let mut calls = BTreeMap::new();
    for inputs in contract.inputs(&constants) {
        if !contract.accepts(&inputs) || old.is_some_and(|o| !o.accepts(&inputs)) {
            continue;
        }
        let mut answers = lazy(contract, &inputs);
        let kinds = answers.len();
        if let Some(old) = old {
            answers.extend(old.results(&inputs, &constants));
        }
        for (kind, answer) in answers.into_iter().enumerate() {
            // One of each kind says more than three of one.
            let kind = Some(kind).filter(|k| *k < kinds);
            let is_open = old.is_none_or(|o| o.allows(&inputs, answer) == Some(true));
            if used.contains(&kind)
                || !is_open
                || contract.allows(&inputs, answer) != Some(false)
                || calls.get(&answer) == Some(&inputs)
            {
                continue;
            }
            used.insert(kind);
            calls.insert(answer, inputs.clone());
            out.push(format!("{} = {}", contract.call(&inputs), show(answer)));
            if out.len() == EACH {
                return out;
            }
        }
    }
    out
}

/// Adds what the contracts refuse now, or only shows it.
pub fn write(
    target: &Path,
    opts: &ScanOptions,
    function: Option<&str>,
    answers: &[String],
    is_dry: bool,
) -> Result<String, String> {
    if !target.is_dir() {
        return Err(format!("give the folder that has, or will have, `{FILE}`"));
    }
    let refused = Refused::load(target)?.unwrap_or_default();
    let mut all = pairs(target, opts).map_err(|e| visible(&e.to_string()))?;
    let mut count: BTreeMap<(String, String), usize> = BTreeMap::new();
    for p in &all {
        *count.entry((p.file.clone(), p.name.clone())).or_default() += 1;
    }
    all.retain(|p| {
        function.is_none_or(|f| f == p.name)
            && is_plain_name(&p.name)
            && count[&(p.file.clone(), p.name.clone())] == 1
    });
    let known: BTreeSet<(&str, &str)> = refused
        .all
        .iter()
        .map(|e| (e.file.as_str(), e.asked.text.as_str()))
        .collect();
    let mut rows: Vec<(String, String)> = Vec::new();
    let mut unread = 0;
    if answers.is_empty() {
        for pair in &all {
            let Some(contract) = &pair.now else {
                unread += 1;
                continue;
            };
            rows.extend(
                wrong(pair, contract)
                    .into_iter()
                    .map(|w| (pair.file.clone(), w)),
            );
        }
    }
    // What a person says is wrong has to be refused now, or the list would start out red.
    for text in answers {
        let asked = Asked::read(text)?;
        let mut same = all.iter().filter(|p| p.name == asked.name);
        let (Some(pair), None) = (same.next(), same.next()) else {
            return Err(format!(
                "there isn't exactly one public function `{}` with a contract",
                visible(&asked.name)
            ));
        };
        let said = pair.now.as_ref().map(|c| judge(c, &asked)).transpose()?;
        match said {
            Some(Verdict::No) => rows.push((pair.file.clone(), asked.text.clone())),
            Some(Verdict::Yes) => {
                return Err(format!("the contract lets `{}` through today. Make it stricter first: `rattle-guard suggest` may help", visible(text)))
            }
            _ => return Err(format!("this can't tell if the contract refuses `{}`", visible(text))),
        }
    }
    rows.retain(|(file, text)| !known.contains(&(file.as_str(), text.as_str())));
    if rows.is_empty() {
        let why = if opts.diff_base.is_some() {
            "No contract that this can work out got stricter here, so there is nothing to add.\n"
        } else {
            "Nothing to add: this can't work out these contracts, they let every simple answer through, or the list has them.\n"
        };
        return Ok(why.to_string());
    }
    let mut text = refused.text.clone();
    if text.is_empty() {
        text.push_str(HEADER);
    } else if !text.ends_with('\n') {
        text.push('\n');
    }
    let mut out = String::new();
    for (file, row) in &rows {
        let _ = writeln!(text, "{file}: {row}");
        let _ = writeln!(out, "  {}: {}", visible(file), visible(row));
    }
    if is_dry {
        let _ = writeln!(
            out,
            "\nThis only shows them. Without --dry-run, they go into {FILE}."
        );
        return Ok(out);
    }
    crate::review::write_file(&target.join(FILE), &text)
        .map_err(|e| format!("can't write {FILE}: {e}"))?;
    let _ = writeln!(
        out,
        "\nAdded {} to {FILE}. Commit it. From now on, `rattle-guard scan` fails if a contract lets one of them through.",
        rows.len()
    );
    if unread > 0 {
        let _ = writeln!(
            out,
            "{unread} contract(s) use something that this can't work out, so they got none."
        );
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_list() {
        let text = "# note\n\nsrc/a b.rt: larger(1, 2) = 1\nsrc/lib.rt: find([1], 2) = Some(0)\n";
        let refused = Refused::parse(text).unwrap();
        assert_eq!(refused.all.len(), 2);
        assert_eq!(
            (refused.all[0].file.as_str(), refused.all[0].line),
            ("src/a b.rt", 3)
        );
        assert!(Refused::parse("larger(1, 2) = 1").is_err());
        assert!(Refused::parse("src/lib.rt: larger = 1").is_err());
    }
}
