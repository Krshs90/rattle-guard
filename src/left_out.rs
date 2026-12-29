//! What a change hides from `bazel build //...`. A target that the build skips
//! has no failed proof, since nobody asks for it.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use crate::bazel;
use crate::git;
use crate::lexer::{clean_bazel, clean_rt};
use crate::model::{Finding, Severity};
use crate::scanner::push_finding;

const RULE: &str = "RG050";
const FILE: &str = ".bazelignore";

fn push(findings: &mut Vec<Finding>, file: &str, raw: &str, line: usize, message: String) {
    let shown = raw.lines().nth(line - 1).unwrap_or_default();
    push_finding(findings, RULE, file, line, 1, shown, message);
}

/// A flag with which a build leaves targets out, and what it says of them.
fn left_out_by(word: &str) -> Option<String> {
    let (flag, value) = word.split_once('=').unwrap_or((word, ""));
    let value = value.trim_matches(['"', '\'']);
    match flag {
        "--build_tag_filters" | "--test_tag_filters" => {
            let tags: Vec<&str> = value.split(',').filter(|t| !t.is_empty()).collect();
            (!tags.is_empty())
                .then(|| format!("With `{flag}={value}`, a build skips targets by their tags."))
        }
        "--deleted_packages" => (!value.is_empty())
            .then(|| format!("With `{flag}`, a build acts as if `{value}` weren't there.")),
        "--build_tests_only" if !matches!(value, "false" | "False" | "0" | "no") => Some(format!(
            "With `{flag}`, `bazel test` builds only tests, so the proofs of other targets don't run."
        )),
        _ => None,
    }
}

/// What a change to a build file or a `.bazelrc` hides.
pub fn compare(file: &str, old: &str, new: &str, findings: &mut Vec<Finding>) {
    if file.ends_with(".bazelrc") {
        let before = clean_bazel(old, false);
        let known: HashSet<&str> = before.split_whitespace().collect();
        for (i, line) in clean_bazel(new, false).lines().enumerate() {
            for word in line.split_whitespace().filter(|w| !known.contains(w)) {
                if let Some(message) = left_out_by(word) {
                    push(findings, file, new, i + 1, message);
                }
            }
        }
        return;
    }
    if new.contains("manual") || new.contains("incompatible") {
        for (line, name, why) in bazel::newly_hidden(old, new) {
            let message = format!("This change hides `{name}` from `bazel build //...`: {why}.");
            push(findings, file, new, line, message);
        }
    }
}

/// The folders that a `.bazelignore` names, each with its line.
fn ignored(raw: &str) -> Vec<(usize, &str)> {
    raw.lines()
        .enumerate()
        .map(|(i, l)| (i + 1, l.trim().trim_end_matches('/')))
        .filter(|(_, l)| !l.is_empty() && !l.starts_with('#'))
        .collect()
}

/// How many Rattle files each folder has, at any depth.
fn rattle_files<'a>(files: &[&'a str]) -> HashMap<&'a str, usize> {
    let mut has: HashMap<&str, usize> = HashMap::new();
    for file in files.iter().filter(|f| f.ends_with(".rt")) {
        for (i, _) in file.match_indices('/') {
            *has.entry(&file[..i]).or_default() += 1;
        }
    }
    has
}

/// The project's `.bazelignore`, if it is one that a person could have written.
fn read(dir: &Path) -> Option<String> {
    let path = dir.join(FILE);
    let is_small = path
        .symlink_metadata()
        .is_ok_and(|m| m.is_file() && m.len() < 1 << 20);
    let raw = is_small.then(|| std::fs::read(&path).ok()).flatten()?;
    Some(String::from_utf8_lossy(&raw).into_owned())
}

/// The folders with Rattle code that `.bazelignore` keeps from every build.
pub fn hidden(dir: &Path, files: &[&str], findings: &mut Vec<Finding>) {
    let Some(raw) = read(dir) else { return };
    let has = rattle_files(files);
    for (line, folder) in ignored(&raw) {
        if let Some(count) = has.get(folder.trim_start_matches("./")) {
            let message = format!("Bazel skips `{folder}` without a word, and with it {count} Rattle file(s). Something else has to check their proofs.");
            let shown = raw.lines().nth(line - 1).unwrap_or("");
            push_finding(findings, "RG035", FILE, line, 1, shown, message);
            if let Some(last) = findings.last_mut() {
                last.severity = Severity::Low;
            }
        }
    }
}

/// What a change to `.bazelignore` hides, of the files that the scan has read.
pub fn check(dir: &Path, base: &str, files: &[&str], findings: &mut Vec<Finding>) {
    let Some(new) = read(dir) else { return };
    let old = git::file_at(dir, base, FILE).unwrap_or_default();
    let known: HashSet<&str> = ignored(&old).into_iter().map(|(_, l)| l).collect();
    let has = rattle_files(files);
    for (line, folder) in ignored(&new) {
        let count = has.get(folder.trim_start_matches("./")).copied();
        if let Some(count) = count.filter(|_| !known.contains(folder)) {
            let message = format!("This change hides `{folder}` from Bazel, and with it {count} Rattle file(s) whose proofs no build checks.");
            push(findings, FILE, &new, line, message);
        }
    }
}

/// The test targets that a change takes out of build files that are still there,
/// if what they are about is still there too.
pub fn check_gone(edits: &[(&str, &str, &str)], files: &[&str], findings: &mut Vec<Finding>) {
    // A target may have moved, or have another name now, so each new one stands
    // for an old one at most.
    let mut came: Vec<(String, String)> = Vec::new();
    let mut gone = Vec::new();
    for (file, old, new) in edits {
        let (before, after) = (bazel::checking_targets(old), bazel::checking_targets(new));
        for (rule, name, ..) in &after {
            if before.iter().all(|b| b.1 != *name) {
                came.push((rule.clone(), name.clone()));
            }
        }
        for (rule, name, line, about) in before {
            if !new.is_empty() && after.iter().all(|a| a.1 != name) {
                gone.push((*file, *new, rule, name, line, about));
            }
        }
    }
    for (file, new, rule, name, line, about) in gone {
        if let Some(at) = came.iter().position(|(r, _)| *r == rule) {
            came.swap_remove(at);
            continue;
        }
        let folder = file.rfind('/').map_or("", |i| &file[..=i]);
        let path = format!("{folder}{about}");
        let is_there = about.is_empty()
            || about.contains("//")
            || files.contains(&path.as_str())
            || bazel::has_target(new, &about);
        if is_there {
            let what = if rule == "theorem_test" {
                "that checks a theorem"
            } else {
                "that runs tests"
            };
            let line = line.min(new.lines().count().max(1));
            push(
                findings,
                file,
                new,
                line,
                format!("This change takes out the target `{name}`, {what}."),
            );
        }
    }
}

/// The crates whose proofs no target checks since a change, though their code is still there.
/// Each edit is a build file with its text before and after, and `now` has all of them.
pub fn check_crates(
    edits: &[(&str, &str, &str)],
    now: &[(&str, &str)],
    files: &BTreeMap<String, String>,
    findings: &mut Vec<Finding>,
) {
    let built: HashSet<String> = now
        .iter()
        .flat_map(|(file, text)| bazel::roots(file, text))
        .map(|(root, _)| root)
        .collect();
    for (file, old, new) in edits {
        for (root, name) in bazel::roots(file, old) {
            let Some(text) = files.get(&root) else {
                continue;
            };
            if built.contains(&root) || text.trim().is_empty() {
                continue;
            }
            // It may be a module of another crate now.
            let stem = root.rsplit('/').next().unwrap_or(&root);
            let stem = stem.strip_suffix(".rt").unwrap_or(stem);
            let is_module = files.iter().any(|(path, text)| {
                *path != root
                    && path.ends_with(".rt")
                    && text.contains(&format!("mod {stem};"))
                    && clean_rt(text).contains(&format!("mod {stem};"))
            });
            let is_elsewhere = now
                .iter()
                .any(|(f, t)| bazel::may_build(f, t, &name, &root, f == file));
            if is_module || is_elsewhere {
                continue;
            }
            let line = new
                .lines()
                .position(|l| l.contains(&format!("\"{name}\"")))
                .unwrap_or(0);
            push(
                findings,
                file,
                new,
                line + 1,
                format!("Since this change, no target builds `{root}`, which `{name}` did, so nothing checks its proofs."),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(file: &str, old: &str, new: &str) -> Vec<String> {
        let mut out = Vec::new();
        compare(file, old, new, &mut out);
        out.into_iter()
            .map(|f| format!("{}: {}", f.line, f.message))
            .collect()
    }

    #[test]
    fn finds_hidden_targets() {
        let old = "rattle_library(\n    name = \"pay\",\n    crate_root = \"lib.rt\",\n)\n";
        for hide in [
            "tags = [\"manual\"]",
            "tags = [\"slow\", \"manual\"]",
            "target_compatible_with = [\"@platforms//:incompatible\"]",
        ] {
            let new = old.replace("    crate", &format!("    {hide},\n    crate"));
            let found = said("BUILD.bazel", old, &new);
            assert!(
                found.len() == 1 && found[0].starts_with("3: This change hides `pay`"),
                "{found:?}"
            );
            assert!(said("BUILD.bazel", &new, &new).is_empty());
            assert!(said("BUILD.bazel", &new, old).is_empty());
            // One that is new hides nothing that was checked.
            assert!(said("BUILD.bazel", "", &new).is_empty());
        }
        let slow = old.replace("    crate", "    tags = [\"manually_run\"],\n    crate");
        assert!(said("BUILD.bazel", old, &slow).is_empty());
        let other = "genrule(name = \"docs\")\n";
        let hidden = "genrule(name = \"docs\", tags = [\"manual\"])\n";
        assert!(said("BUILD.bazel", other, hidden).is_empty());
    }

    #[test]
    fn finds_test_targets_that_are_gone() {
        let lib = "rattle_library(name = \"pay\", root = \"lib.rt\")\n";
        let test = "rattle_test(name = \"pay_test\", root = \"tests.rt\")\n";
        let theorem = "theorem_test(name = \"holds\", crate = \":pay\")\n";
        let all = format!("{lib}{test}{theorem}");
        let files = ["a/lib.rt", "a/tests.rt"];
        let said = |new: &str, more: &str, files: &[&str]| {
            let mut out = Vec::new();
            let edits = [
                ("a/BUILD.bazel", all.as_str(), new),
                ("b/BUILD.bazel", "", more),
            ];
            check_gone(&edits, files, &mut out);
            out.into_iter().map(|f| f.message).collect::<Vec<_>>()
        };
        assert!(said(&all, "", &files).is_empty());
        assert!(said(&format!("{lib}{theorem}"), "", &files)[0].contains("`pay_test`, that runs"));
        assert!(said(&format!("{lib}{test}"), "", &files)[0].contains("`holds`, that checks"));
        // It moved, has another name, or went with what it tested.
        assert!(said(&format!("{lib}{theorem}"), test, &files).is_empty());
        assert!(said(&all.replace("pay_test", "tests"), "", &files).is_empty());
        assert!(said(&format!("{lib}{theorem}"), "", &files[..1]).is_empty());
        assert!(said(test, "", &files).is_empty());
        assert!(said("", "", &files).is_empty());
    }

    #[test]
    fn finds_options_that_skip_targets() {
        let old = "build --verbose_failures\n";
        for (line, count) in [
            ("build --build_tag_filters=-proof", 1),
            ("test:ci --test_tag_filters=fast,-slow", 1),
            ("build --deleted_packages=pay", 1),
            ("test --build_tests_only", 1),
            ("test --build_tests_only=false", 0),
            ("build --build_tag_filters=", 0),
            ("# build --deleted_packages=pay", 0),
            ("build --jobs=4", 0),
        ] {
            let new = format!("{old}{line}\n");
            assert_eq!(said(".bazelrc", old, &new).len(), count, "{line}");
            assert!(said(".bazelrc", &new, &format!("{new}\n{line}\n")).is_empty());
        }
    }
}
