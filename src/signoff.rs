//! Which contracts a person has read. `review --approve` writes them down in
//! `rattle-guard.reviewed`, and a scan then says which ones changed since, or
//! were never read.
//!
//! What counts is the whole of what the contract says: its clauses, the types,
//! and each definition and constant that it cites, however deep.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};

use crate::model::Finding;
use crate::output::text::visible;
use crate::own_file;
use crate::review::{contracts, Contract};
use crate::scanner::{push_finding, ScanOptions};

pub const FILE: &str = "rattle-guard.reviewed";

/// What was approved: the hash of each contract, by its file and function. A
/// file can have several functions of one name.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Reviewed {
    known: BTreeMap<(String, String), Vec<String>>,
}

fn sha256(text: &str) -> String {
    crate::hash::sha256(text.as_bytes())
}

fn hash(contract: &Contract) -> String {
    match &contract.scope {
        // Approving one says nothing of another with the same name.
        Some(scope) => sha256(&format!("{}in {scope}\n", contract.says)),
        None => sha256(&contract.says),
    }
}

/// A name with a line break in it would write a line of its own.
fn key(contract: &Contract) -> (String, String) {
    (visible(&contract.file), contract.name.clone())
}

pub fn folder(target: &Path) -> PathBuf {
    if target.is_dir() {
        target.to_path_buf()
    } else {
        target
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
    }
}

impl Reviewed {
    /// `HASH FILE FUNCTION`, with `#` for comments. A name has no spaces, so the
    /// last word is the function.
    pub fn parse(text: &str) -> Result<Reviewed, String> {
        let mut out = Reviewed::default();
        for (i, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let row = line
                .split_once(' ')
                .and_then(|(hash, rest)| Some((hash, rest.rsplit_once(' ')?)));
            let Some((hash, (file, name))) = row else {
                return Err(format!("line {}: expected `HASH FILE FUNCTION`", i + 1));
            };
            if hash.len() != 64 || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err(format!("line {}: that is no SHA-256", i + 1));
            }
            let key = (file.trim().to_string(), name.to_string());
            out.known.entry(key).or_default().push(hash.to_string());
        }
        Ok(out)
    }

    fn render(&self) -> String {
        let mut out = String::from(
            "# Contracts that a person has read and approved. `rattle-guard review --approve` writes this.\n\
             # Let only people change it, for example with CODEOWNERS.\n",
        );
        for ((file, name), hashes) in &self.known {
            for hash in hashes {
                out.push_str(&format!("{hash} {file} {name}\n"));
            }
        }
        out
    }

    /// Where a scan of `target` finds it.
    pub fn load(target: &Path) -> Result<Option<Reviewed>, String> {
        let Some(text) = own_file::read(&folder(target), FILE)? else {
            return Ok(None);
        };
        Reviewed::parse(&text)
            .map(Some)
            .map_err(|e| format!("{FILE}, {e}"))
    }

    fn state(&self, contract: &Contract) -> State {
        match self.known.get(&key(contract)) {
            Some(hashes) if hashes.contains(&hash(contract)) => State::Read,
            Some(_) => State::Changed,
            None => State::New,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Read,
    Changed,
    New,
}

/// The findings about contracts that nobody approved as they are now.
pub fn check(target: &Path, opts: &ScanOptions, reviewed: &Reviewed) -> io::Result<Vec<Finding>> {
    let mut out = Vec::new();
    // A change below a contract changes what it says, so each one is looked at.
    let everything = ScanOptions {
        only_files: None,
        ..opts.clone()
    };
    for contract in contracts(target, &everything)? {
        let what = match reviewed.state(&contract) {
            State::Read => continue,
            State::Changed => "says something else than when someone last approved it",
            State::New if contract.is_foreign => "is taken on trust, and nobody approved it yet",
            State::New => "has a contract that nobody approved yet",
        };
        push_finding(
            &mut out,
            "RG041",
            &contract.file,
            contract.line,
            1,
            &contract.head,
            format!(
                "{} `{}` {what}.",
                if contract.is_foreign {
                    "Foreign function"
                } else {
                    "Public function"
                },
                contract.name
            ),
        );
    }
    Ok(out)
}

/// Approves what is there now, or only one function of it.
pub fn approve(
    target: &Path,
    opts: &ScanOptions,
    function: Option<&str>,
) -> Result<String, String> {
    if !target.is_dir() {
        return Err("give the folder that has, or will have, `rattle-guard.reviewed`".into());
    }
    let mut reviewed = Reviewed::load(target)?.unwrap_or_default();
    let all = contracts(target, opts).map_err(|e| visible(&e.to_string()))?;
    let wanted: Vec<_> = all
        .iter()
        .filter(|c| function.is_none_or(|f| f == c.name))
        .collect();
    if wanted.is_empty() {
        return Err(match function {
            Some(f) => format!("no public function `{}` here has a contract", visible(f)),
            None => "no public function here has a contract".into(),
        });
    }
    let new = wanted
        .iter()
        .filter(|c| reviewed.state(c) != State::Read)
        .count();
    let mut fresh: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    for c in &wanted {
        fresh.entry(key(c)).or_default().push(hash(c));
    }
    reviewed.known.extend(fresh);
    // Forget those that are gone.
    let there: BTreeSet<(String, String)> = all.iter().map(key).collect();
    reviewed.known.retain(|key, _| there.contains(key));
    crate::review::write_file(&target.join(FILE), &reviewed.render())
        .map_err(|e| format!("can't write {FILE}: {e}"))?;
    Ok(format!(
        "Approved {} contract(s), {new} of them new or changed, in {FILE}.\n\
         Commit it. From now on, `rattle-guard scan` says when one of them says something else.\n",
        wanted.len()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_as_sha_256_does() {
        assert_eq!(
            sha256(""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256("abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256(&"a".repeat(1_000)),
            "41edece42d63e8d9bf515a9ba6932e1c20cbc9f5a5d134645adb5db1b9737ea3"
        );
    }

    #[test]
    fn reads_what_it_writes() {
        let hash = sha256("x");
        let text = format!("# note\n{hash} src/a b.rt larger\n{hash} src/lib.rt new\n");
        let reviewed = Reviewed::parse(&text).unwrap();
        assert_eq!(reviewed.known.len(), 2);
        assert_eq!(Reviewed::parse(&reviewed.render()).unwrap(), reviewed);
        assert!(Reviewed::parse("abc src/lib.rt f").is_err());
        assert!(Reviewed::parse("nothing").is_err());
    }
}
