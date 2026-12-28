//! `locked` in `rattle-guard.toml`: the contracts, definitions and build files that only
//! a person may change. Others may write the code and the proofs.
//!
//! RG015 is for a contract that says less. Here any other wording counts, since that is
//! for a person to judge.

use std::collections::BTreeMap;
use std::path::Path;

use crate::config::{Config, FILE};
use crate::git;
use crate::lexer::{clean_antt, clean_bazel, clean_rt, parse_fns, scopes, LineIndex};
use crate::own::is_in;

/// Something that changed: the line, and what to say.
pub type Change = (usize, String);

fn words(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What each function with a contract promises, by its name: the line and the text. Two of one
/// name are told apart by the impl that they are in.
fn promises(raw: &str) -> BTreeMap<(String, String, usize), (usize, String)> {
    let clean = clean_rt(&crate::macros::text(raw));
    let chars: Vec<char> = clean.chars().collect();
    let lines = LineIndex::new(&chars);
    let mut out = BTreeMap::new();
    let fns = parse_fns(&chars);
    let scopes = scopes(&chars, &fns);
    for (decl, scope) in fns.into_iter().zip(scopes) {
        if decl.clauses.is_empty() && !decl.is_total {
            continue;
        }
        let header: String = chars[decl.offset..decl.header_end].iter().collect();
        let text = format!("{} {}", words(&decl.prefix), words(&header));
        let mut key = (decl.name.clone(), scope, 1);
        while out.contains_key(&key) {
            key.2 += 1;
        }
        out.insert(key, (lines.locate(decl.offset).0, text));
    }
    out
}

/// The first line where two texts differ, in the new one.
fn first_line(old: &str, new: &str) -> usize {
    let same = old.lines().zip(new.lines()).take_while(|(a, b)| a == b);
    (same.count() + 1).min(new.lines().count().max(1))
}

/// What a change to a locked file did to the part that is locked. A proof or a body may change,
/// and something new may come.
pub fn compare(file: &str, old: &str, new: &str) -> Vec<Change> {
    if file.ends_with(".rt") {
        let now = promises(new);
        return promises(old)
            .into_iter()
            .filter_map(|(key, (_, was))| match (&key.0, now.get(&key)) {
                (_, Some((_, is))) if *is == was => None,
                (name, Some((line, _))) => Some((
                    *line,
                    format!("The contract of `{name}` is locked, and this change edits it."),
                )),
                (name, None) => Some((
                    1,
                    format!("The contract of `{name}` is locked, and this change takes it out or gives it another name."),
                )),
            })
            .collect();
    }
    let (old, new) = if file.ends_with(".antt") {
        if !file.split('/').any(|part| part == "specs") {
            return Vec::new();
        }
        (clean_antt(old), clean_antt(new))
    } else {
        (clean_bazel(old, false), clean_bazel(new, false))
    };
    if words(&old) == words(&new) {
        return Vec::new();
    }
    let line = first_line(&old, &new);
    vec![(
        line,
        "This file is locked, and this change edits it.".into(),
    )]
}

/// The locked files that a project's settings name, now and at `base`. A change that takes one
/// off the list can't unlock it for itself.
pub fn of_project(now: &[String], dir: &Path, base: &str) -> Vec<String> {
    let mut out = now.to_vec();
    if let Some(then) = git::file_at(dir, base, FILE).and_then(|t| Config::parse_toml(&t).ok()) {
        out.extend(then.locked);
    }
    out
}

/// What an edit of one file on disk did to what is locked in it, against the last commit.
pub fn edited(file: &Path, old: &str, new: &str) -> Vec<Change> {
    // The settings can be in any folder above. One that is new or gone further down takes no lock off.
    for dir in file.ancestors().skip(1) {
        let now = Config::of_project(dir).ok().flatten().unwrap_or_default();
        let locked = of_project(&now.locked, dir, "HEAD");
        let rel = file.strip_prefix(dir).unwrap_or(file).to_string_lossy();
        let rel = rel.replace('\\', "/");
        if is_in(&locked, &rel) {
            return compare(&rel, old, new);
        }
        if dir.join(".git").exists() {
            break;
        }
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    const OLD: &str = "pub fn f(x: u8) -> u8\n    ensures { result ≡ x }\n{ x }\n";

    #[test]
    fn only_the_contract_is_locked() {
        let is_fine = |new: &str| compare("src/a.rt", OLD, new).is_empty();
        assert!(is_fine("// Why.\npub fn f(x: u8)\n    -> u8 ensures { result ≡ x }\n{ let y = x; y }\npub fn g() {}\n"));
        // Stronger is another contract too.
        for new in [
            OLD.replace("result ≡ x", "result ≡ x × x < 256"),
            OLD.replace("fn f", "fn g"),
            OLD.replace("pub fn", "#[total]\npub fn"),
            OLD.replace("x: u8", "x: u16"),
            String::new(),
        ] {
            assert_eq!(compare("src/a.rt", OLD, &new).len(), 1, "{new}");
        }
    }

    #[test]
    fn definitions_and_builds_are_locked_and_proofs_are_not() {
        let (old, new) = ("a : ℕ := 1\n", "a : ℕ := 2\n");
        assert_eq!(compare("c/specs/A.antt", old, new).len(), 1);
        assert!(compare("c/proofs/A.antt", old, new).is_empty());
        assert!(compare("c/specs/A.antt", old, "-- one\na : ℕ := 1\n").is_empty());
        let build = "rattle_library(name = \"a\", proved = True)\n";
        assert!(compare("BUILD", build, &format!("# hi\n{build}")).is_empty());
        assert_eq!(
            compare("BUILD", build, &build.replace("\"a\"", "\"b\"")).len(),
            1
        );
    }
}
