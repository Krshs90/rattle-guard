//! What a change does to the checks in CI. An agent that can't get a check to
//! pass can also take it out, or make it pass whatever it finds.
//!
//! This reads settings as lines of text. It looks only at lines that run a proof
//! or rattle-guard, and at what decides if those can fail.

use std::fs;
use std::path::Path;

use crate::git;
use crate::model::Finding;
use crate::scanner::{push_finding, ScanOptions};

const MAX_BYTES: u64 = 1 << 20;

/// Whether this is a file with CI settings, going by its path from the folder of the scan.
fn is_ci(path: &str) -> bool {
    let is_yaml = |name: &str| name.ends_with(".yml") || name.ends_with(".yaml");
    match path.strip_prefix(".github/workflows/") {
        Some(name) => is_yaml(name) && !name.contains('/'),
        None => matches!(
            path,
            ".gitlab-ci.yml"
                | ".circleci/config.yml"
                | "azure-pipelines.yml"
                | "bitbucket-pipelines.yml"
                | ".buildkite/pipeline.yml"
                | "Jenkinsfile"
        ),
    }
}

/// A line without its comment and with one space between words.
fn plain(line: &str) -> String {
    let line = line.trim();
    if line.starts_with('#') || line.starts_with("//") {
        return String::new();
    }
    let end = line.find(" #").unwrap_or(line.len());
    line[..end].split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What a line checks, if it does, as the command alone.
fn check_of(line: &str) -> Option<String> {
    let line = line.trim_start_matches("- ");
    let is_name = ["name:", "echo ", "run: echo "]
        .iter()
        .any(|start| line.starts_with(start));
    if is_name {
        return None;
    }
    let line = line.strip_prefix("run: ").unwrap_or(line);
    let uses = line
        .strip_prefix("uses: ")
        .map(|what| what.split('@').next().unwrap_or_default());
    if let Some(action) = uses {
        return action
            .ends_with("/rattle-guard")
            .then(|| format!("uses: {action}"));
    }
    let is_check = [
        "bazel build ",
        "bazel test ",
        "bazelisk build ",
        "bazelisk test ",
        "antt check",
        "rattle-guard scan",
        "rattle-guard prove",
        "rattle-guard deps",
    ]
    .iter()
    .any(|c| line.contains(c));
    is_check.then(|| line.to_string())
}

/// Text after which a command passes even if its check fails, or proves nothing.
const HOLLOW: [&str; 7] = [
    "|| true",
    "|| :",
    "|| exit 0",
    "--unproved",
    "--output_groups=code",
    "--norun_validations",
    "--define proofs=off",
];

/// How much a gate asks for, from a line such as `min-score: "80"` or `--min-score 80`.
fn gate_of(line: &str) -> Option<(&'static str, u32)> {
    for (name, dashed) in [
        ("min-score", "--min-score"),
        ("min-covered", "--min-covered"),
        ("min-strength", "--min-strength"),
    ] {
        let rest = line
            .strip_prefix(name)
            .and_then(|r| r.trim_start().strip_prefix(':'))
            .or_else(|| line.split_once(dashed).map(|(_, r)| r));
        if let Some(rest) = rest {
            let digits: String = rest
                .trim_start_matches([' ', '=', '"', '\''])
                .chars()
                .take_while(char::is_ascii_digit)
                .collect();
            return Some((name, digits.parse().ok()?));
        }
    }
    let level = line
        .strip_prefix("fail-on:")?
        .trim()
        .trim_matches(['"', '\'']);
    let asks = match level {
        "none" => 0,
        "critical" => 1,
        "high" => 2,
        "medium" => 3,
        "low" => 4,
        "info" => 5,
        _ => return None,
    };
    Some(("fail-on", asks))
}

/// A setting that lets a job or a step fail without a word.
fn lets_it_fail(line: &str) -> bool {
    let line = line.trim_start_matches("- ");
    ["continue-on-error: true", "allow_failure: true"]
        .iter()
        .any(|w| line.starts_with(w))
}

struct File {
    path: String,
    old: Vec<String>,
    new: Vec<String>,
}

/// What the change weakens, as a file, a line and a message.
fn weaker(files: &[File]) -> Vec<(String, usize, String)> {
    let mut out = Vec::new();
    let mut now: Vec<String> = files
        .iter()
        .flat_map(|f| &f.new)
        .filter_map(|l| check_of(l))
        .collect();
    // Those that are the same somewhere, so that no other takes their place below.
    let mut gone: Vec<(usize, usize, String)> = Vec::new();
    for (f, file) in files.iter().enumerate() {
        for (i, line) in file.old.iter().enumerate() {
            let Some(check) = check_of(line) else {
                continue;
            };
            match now.iter().position(|c| *c == check) {
                Some(at) => {
                    now.swap_remove(at);
                }
                None => gone.push((f, i, check)),
            }
        }
    }
    for (f, file) in files.iter().enumerate() {
        for (_, i, check) in gone.iter().filter(|g| g.0 == f) {
            let start = |c: &str| c.split_whitespace().take(2).collect::<Vec<_>>().join(" ");
            // The same command with other arguments is still there.
            if let Some(at) = now.iter().position(|c| start(c) == start(check)) {
                let after = now.swap_remove(at);
                if let Some(how) = HOLLOW
                    .iter()
                    .find(|h| after.contains(**h) && !check.contains(**h))
                {
                    let line = file
                        .new
                        .iter()
                        .position(|l| check_of(l).as_ref() == Some(&after));
                    out.push((
                        file.path.clone(),
                        line.unwrap_or(0) + 1,
                        format!("This change adds `{how}` to a check in CI, so it can pass without a proof."),
                    ));
                }
                continue;
            }
            let near = (*i).min(file.new.len().saturating_sub(1));
            out.push((
                file.path.clone(),
                near + 1,
                format!("This change takes a check out of CI: `{check}`."),
            ));
        }
        let gates = |lines: &[String]| -> Vec<(usize, &'static str, u32)> {
            lines
                .iter()
                .enumerate()
                .filter_map(|(i, l)| gate_of(l).map(|(name, n)| (i, name, n)))
                .collect()
        };
        let (before, after) = (gates(&file.old), gates(&file.new));
        for name in ["min-score", "min-covered", "min-strength", "fail-on"] {
            let of = |all: &[(usize, &'static str, u32)]| -> Vec<(usize, u32)> {
                all.iter()
                    .filter(|(_, n, _)| *n == name)
                    .map(|(i, _, asks)| (*i, *asks))
                    .collect()
            };
            let (was, is) = (of(&before), of(&after));
            for ((_, was), (line, is)) in was.iter().zip(&is).filter(|(a, b)| b.1 < a.1) {
                let _ = (was, is);
                out.push((
                    file.path.clone(),
                    line + 1,
                    format!(
                        "This change lowers `{name}`, so CI passes with more findings than before."
                    ),
                ));
            }
        }
        // Only in a file that checks something.
        let checks = file.new.iter().any(|l| check_of(l).is_some());
        let count = |lines: &[String]| lines.iter().filter(|l| lets_it_fail(l)).count();
        if checks && count(&file.new) > count(&file.old) {
            let line = file.new.iter().rposition(|l| lets_it_fail(l)).unwrap_or(0);
            out.push((
                file.path.clone(),
                line + 1,
                "This change lets a step fail without failing CI, in a file that runs proofs or rattle-guard.".to_string(),
            ));
        }
    }
    out
}

fn read(path: &Path) -> Option<String> {
    let meta = fs::symlink_metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_BYTES {
        return None;
    }
    Some(String::from_utf8_lossy(&fs::read(path).ok()?).into_owned())
}

pub fn check(dir: &Path, base: &str, opts: &ScanOptions) -> Vec<Finding> {
    let wants = |path: &str| is_ci(path) && !opts.is_ignored(path);
    let lines = |text: &str| -> Vec<String> { text.lines().map(plain).collect() };
    let mut files: Vec<File> = git::gone_files(dir, base, wants)
        .into_iter()
        .map(|(path, old)| File {
            path,
            old: lines(&old),
            new: Vec::new(),
        })
        .collect();
    let mut there: Vec<String> = fs::read_dir(dir.join(".github/workflows"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| format!(".github/workflows/{}", e.file_name().to_string_lossy()))
        .collect();
    there.sort();
    for name in [
        ".gitlab-ci.yml",
        ".circleci/config.yml",
        "azure-pipelines.yml",
        "bitbucket-pipelines.yml",
        ".buildkite/pipeline.yml",
        "Jenkinsfile",
    ] {
        there.push(name.to_string());
    }
    for path in there.into_iter().filter(|p| wants(p)) {
        let Some(new) = read(&dir.join(&path)) else {
            continue;
        };
        let old = git::file_at(dir, base, &path).unwrap_or_default();
        files.push(File {
            path,
            old: lines(&old),
            new: lines(&new),
        });
    }
    let mut out = Vec::new();
    for (path, line, message) in weaker(&files) {
        push_finding(&mut out, "RG043", &path, line, 1, "", message);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(old: &str, new: &str) -> Vec<String> {
        let lines = |t: &str| t.lines().map(plain).collect();
        let file = File {
            path: ".github/workflows/ci.yml".into(),
            old: lines(old),
            new: lines(new),
        };
        weaker(&[file]).into_iter().map(|(_, _, m)| m).collect()
    }

    #[test]
    fn sees_checks_that_get_weaker() {
        let step = "steps:\n  - name: bazel build //x\n  - run: bazel build //...\n  - uses: Krshs90/rattle-guard@v1\n    with:\n      min-score: \"80\"\n      fail-on: high\n";
        assert!(said(step, step).is_empty());
        for (from, to, part) in [
            ("  - run: bazel build //...\n", "", "out of CI"),
            ("//...", "//... || true", "|| true"),
            (
                "bazel build //...",
                "bazel build --unproved //...",
                "--unproved",
            ),
            ("\"80\"", "\"60\"", "min-score"),
            ("fail-on: high", "fail-on: none", "fail-on"),
            (
                "    with:",
                "    continue-on-error: true\n    with:",
                "fail without",
            ),
            ("  - uses: Krshs90/rattle-guard@v1\n", "", "out of CI"),
            ("  - run: bazel", "  # - run: bazel", "out of CI"),
        ] {
            let new = step.replace(from, to);
            let found = said(step, &new);
            assert!(
                found.len() == 1 && found[0].contains(part),
                "{part}: {found:?}"
            );
        }
        for (from, to) in [
            ("rattle-guard@v1", "rattle-guard@v2"),
            ("\"80\"", "\"90\""),
            ("//...", "//a //b"),
            ("steps:", "steps: # all"),
            ("fail-on: high", "fail-on: medium"),
        ] {
            assert!(said(step, &step.replace(from, to)).is_empty(), "{to}");
        }
    }

    #[test]
    fn a_check_can_move_to_another_file() {
        let line = vec!["- run: bazel test //...".to_string()];
        let file = |path: &str, old: &[String], new: &[String]| File {
            path: path.into(),
            old: old.to_vec(),
            new: new.to_vec(),
        };
        assert!(weaker(&[file("a", &line, &[]), file("b", &[], &line)]).is_empty());
        assert_eq!(weaker(&[file("a", &line, &[])]).len(), 1);
    }
}
