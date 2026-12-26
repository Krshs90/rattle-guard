//! What a change does to the checks in CI. An agent that can't get a check to
//! pass can also take it out, or make it pass whatever it finds.
//!
//! This reads settings as lines of text. It looks only at lines that run a proof
//! or rattle-guard, and at what decides if those can fail.

use std::fs;
use std::path::Path;

use crate::git;
use crate::model::{Finding, Severity};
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
const HOLLOW: [&str; 10] = [
    "|| true",
    "|| :",
    "|| exit 0",
    "; true",
    "set +e",
    "--nobuild",
    "--unproved",
    "--output_groups=code",
    "--norun_validations",
    "--define proofs=off",
];

/// Whether a path is for CI, a Makefile or a script, at any depth.
pub fn is_script(path: &str) -> bool {
    let path = path.replace('\\', "/");
    let name = path.rsplit('/').next().unwrap_or_default();
    is_ci_name(&path)
        || matches!(
            name,
            "Makefile" | "GNUmakefile" | "makefile" | "Justfile" | "justfile" | ".justfile"
        )
        || name.ends_with(".mk")
        || name.ends_with(".sh")
}

/// Whether a path ends as the settings of a CI service do.
fn is_ci_name(path: &str) -> bool {
    let mut parts = path.rsplit('/');
    let name = parts.next().unwrap_or_default();
    let (folder, above) = (parts.next(), parts.next());
    let is_yaml = name.ends_with(".yml") || name.ends_with(".yaml");
    is_yaml && folder == Some("workflows") && above == Some(".github")
        || matches!(
            name,
            ".gitlab-ci.yml" | "azure-pipelines.yml" | "bitbucket-pipelines.yml" | "Jenkinsfile"
        )
        || name == "config.yml" && folder == Some(".circleci")
        || name == "pipeline.yml" && folder == Some(".buildkite")
}

/// Flags with which a build proves nothing.
const PROOFS_OFF: [&str; 7] = [
    "--nobuild",
    "--norun_validations",
    "--run_validations=false",
    "--run_validations=0",
    "--run_validations=no",
    "--output_groups=code",
    "--unproved",
];

/// The variables of a script that hold one of these flags, with that flag.
fn named_flags<'a>(lines: &[&'a str]) -> Vec<(&'a str, &'static str)> {
    let mut out = Vec::new();
    for line in lines {
        let line = line.trim().trim_start_matches("export ");
        let end = line
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(line.len());
        let (name, rest) = line.split_at(end);
        let rest = rest.trim_start();
        let Some(value) = rest
            .strip_prefix(':')
            .or_else(|| rest.strip_prefix('='))
            .filter(|_| !name.is_empty())
        else {
            continue;
        };
        let mut words = value
            .split_whitespace()
            .map(|w| w.trim_matches(['"', '\'']));
        if let Some(flag) = words.find_map(|w| PROOFS_OFF.iter().find(|f| **f == w)) {
            out.push((name, *flag));
        }
    }
    out
}

/// Whether a word of a command stands for this variable: `$F`, `${F}` or `${{ env.F }}`.
fn uses(word: &str, name: &str) -> bool {
    let ends = |rest: &str| !rest.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_');
    ["$", "${", "$(", "env."].iter().any(|before| {
        let mark = format!("{before}{name}");
        word.match_indices(&mark)
            .any(|(at, _)| ends(&word[at + mark.len()..]))
    })
}

/// What lets the step of a workflow fail, or keeps it from running, whatever it does.
fn step_setting(lines: &[&str], at: usize) -> Option<&'static str> {
    let indent = |line: &str| line.len() - line.trim_start().len();
    let first = (0..=at).rev().find(|i| {
        let line = lines[*i];
        line.trim_start().starts_with("- ") && indent(line) <= indent(lines[at])
    })?;
    let from = indent(lines[first]);
    let step = lines[first..]
        .iter()
        .enumerate()
        .take_while(|(i, l)| *i == 0 || l.trim().is_empty() || indent(l) > from);
    for (_, line) in step {
        let words: Vec<&str> = line.split_whitespace().filter(|w| *w != "-").collect();
        match words.join(" ").as_str() {
            "continue-on-error: true" => return Some("continue-on-error: true"),
            "if: false" | "if: ${{ false }}" => return Some("if: false"),
            _ => {}
        }
    }
    None
}

/// The builds of a script that prove nothing, or that pass whatever they find, if
/// it has no other that checks the proofs. Each with its line, how serious it is
/// if that isn't the rule's own level, and what to say.
pub fn unproved_builds(file: &str, raw: &str) -> Vec<(usize, Option<Severity>, String)> {
    let mut found = Vec::new();
    let is_ci = is_ci_name(&file.replace('\\', "/"));
    let lines: Vec<&str> = raw.lines().collect();
    let off = named_flags(&lines);
    let mut command = String::new();
    let mut start = 0;
    for (i, line) in raw.lines().enumerate() {
        if command.is_empty() {
            start = i + 1;
        }
        let line = plain(line);
        let line = line.strip_prefix("- ").unwrap_or(&line);
        let line = line.strip_prefix("run: ").unwrap_or(line);
        let line = line.trim_start_matches(['@', ' ']);
        // A command goes on after a backslash.
        if let Some(line) = line.strip_suffix('\\') {
            command.push_str(line);
            command.push(' ');
            continue;
        }
        command.push_str(line);
        let whole = std::mem::take(&mut command);
        let words: Vec<&str> = whole
            .split_whitespace()
            .map(|w| w.trim_matches(['"', '\'', ';', '(', ')', '`']))
            .collect();
        let builds = |tools: &[&str], steps: &[&str]| {
            words.windows(2).any(|w| {
                let tool = w[0].rsplit('/').next().unwrap_or_default();
                tools.contains(&tool) && steps.contains(&w[1])
            })
        };
        // Lean or AnTT by itself checks proofs too.
        let is_prover =
            |w: &&str| ["lake", "lean", "antt"].contains(&w.rsplit('/').next().unwrap_or_default());
        if words.first().is_some_and(is_prover)
            || words
                .windows(2)
                .any(|w| is_prover(&w[1]) && ["&&", "env", "timeout", "exec"].contains(&w[0]))
        {
            return Vec::new();
        }
        let is_named = ["echo", "name:", "printf"].contains(words.first().unwrap_or(&""));
        let is_bazel = builds(
            &["bazel", "bazelisk", "$(BAZEL", "$BAZEL", "${BAZEL}"],
            &["build", "test"],
        );
        if is_named || !(is_bazel || builds(&["rattle"], &["build"])) {
            continue;
        }
        let named = off
            .iter()
            .find(|(name, _)| words.iter().any(|w| uses(w, name)))
            .map(|(_, flag)| flag);
        let flag = PROOFS_OFF.iter().find(|flag| words.contains(*flag));
        if let Some(flag) = flag.or(named) {
            found.push((start, format!("With `{flag}`, this builds without checking a proof, and nothing else in this file checks them.")));
        } else if !is_bazel {
            continue;
        } else if let Some(end) = ["|| true", "|| :", "|| exit 0", "|| echo", "|| printf"]
            .iter()
            .find(|end| whole.contains(*end))
            .filter(|_| is_ci && !whole.contains("exit 1"))
        {
            found.push((start, format!("After `{end}`, this passes even if a proof fails, and nothing else in this file checks them.")));
        } else if let Some(end) = step_setting(&lines, start - 1).filter(|_| is_ci) {
            found.push((start, format!("With `{end}`, no proof that fails here stops anything, and nothing else in this file checks them.")));
        } else {
            // One build with its proofs is enough.
            return Vec::new();
        }
    }
    let level = (!is_ci).then_some(Severity::Low);
    found
        .into_iter()
        .map(|(line, message)| (line, level, message))
        .collect()
}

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
    ["continue-on-error: true", "allow_failure: true", "set +e"]
        .iter()
        .any(|w| line.starts_with(w))
}

/// A setting with which a job or a step doesn't run at all, or not by itself.
fn never_runs(line: &str) -> bool {
    let line = line.trim_start_matches("- ").replace(['"', '\''], "");
    matches!(
        line.as_str(),
        "if: false"
            | "if: ${{ false }}"
            | "if: ${{false}}"
            | "when: never"
            | "when: manual"
            | "condition: false"
            | "enabled: false"
    )
}

/// What a workflow ignores, apart from texts and pictures that no proof reads.
fn ignored_paths(lines: &[String]) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut is_in = false;
    for (i, line) in lines.iter().enumerate() {
        let list = if let Some(rest) = line.strip_prefix("paths-ignore:") {
            is_in = true;
            rest
        } else if is_in && line.starts_with("- ") {
            &line[2..]
        } else {
            is_in &= line.is_empty();
            continue;
        };
        for path in list.split(',') {
            let path = path.trim_matches([' ', '[', ']', '"', '\'']);
            let name = path.rsplit('/').next().unwrap_or(path);
            let is_text = path.starts_with("docs/")
                || path.contains("/docs/")
                || ["LICENSE", "README", "CHANGELOG", ".gitignore"]
                    .iter()
                    .any(|n| name.starts_with(n))
                || [
                    ".md", ".txt", ".png", ".svg", ".gif", ".jpg", ".html", ".css",
                ]
                .iter()
                .any(|e| name.ends_with(e));
            if !path.is_empty() && !is_text {
                out.push((i + 1, path.to_string()));
            }
        }
    }
    out
}

/// Whether a workflow runs on pull requests, or on merge requests.
fn runs_on_pulls(lines: &[String]) -> bool {
    lines.iter().any(|l| {
        let l = l.trim_start_matches("- ");
        l.starts_with("pull_request") || (l.starts_with("on:") && l.contains("pull_request"))
    })
}

/// The targets of a command that end in `/...` or `:all`, and whether each is left out.
fn wide_targets(check: &str) -> Vec<(bool, &str)> {
    check
        .split_whitespace()
        .map(|w| w.trim_matches(['"', '\'', ';', '&', ')']))
        .map(|w| (w.starts_with("-//"), w.trim_start_matches('-')))
        .filter(|(_, w)| w.starts_with("//"))
        .filter(|(out, w)| *out || w.ends_with("/...") || w.ends_with(":all"))
        .collect()
}

fn runs_tests(check: &str) -> bool {
    check.contains("bazel test ") || check.contains("bazelisk test ")
}

/// Whether one target takes in all that another does.
fn takes_in(wide: &str, other: &str) -> bool {
    wide == other
        || wide.strip_suffix("...").is_some_and(|dir| {
            // `//a/...` has `//a:all` too.
            other.starts_with(dir) || other.starts_with(&format!("{}:", dir.trim_end_matches('/')))
        })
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
    let all: Vec<String> = now.clone();
    // `bazel test` builds what it is given too, but `bazel build` runs no test.
    let is_covered = |target: &str, needs_test: bool| {
        all.iter()
            .filter(|c| !needs_test || runs_tests(c))
            .flat_map(|c| wide_targets(c))
            .any(|(out, wide)| !out && takes_in(wide, target))
    };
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
                let line = file
                    .new
                    .iter()
                    .position(|l| check_of(l).as_ref() == Some(&after));
                let (had, has) = (wide_targets(check), wide_targets(&after));
                let less = had
                    .iter()
                    .find(|(out, w)| !out && !is_covered(w, runs_tests(check)))
                    .map(|(_, w)| {
                        format!("This change makes a check in CI cover less than `{w}`.")
                    });
                let left = has
                    .iter()
                    .find(|new| new.0 && !had.contains(new))
                    .map(|(_, w)| format!("This change leaves `{w}` out of a check in CI."));
                if let Some(message) = less.or(left) {
                    out.push((file.path.clone(), line.unwrap_or(0) + 1, message));
                }
                if let Some(how) = HOLLOW
                    .iter()
                    .find(|h| after.contains(**h) && !check.contains(**h))
                {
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
        let known = ignored_paths(&file.old);
        let skipped = ignored_paths(&file.new)
            .into_iter()
            .find(|(_, p)| known.iter().all(|(_, k)| k != p));
        if let (true, Some((line, path))) = (checks && !file.old.is_empty(), skipped) {
            out.push((
                file.path.clone(),
                line,
                format!("Since this change, CI doesn't run for a change to `{path}`, in a file that runs proofs or rattle-guard."),
            ));
        }
        let count = |lines: &[String]| lines.iter().filter(|l| never_runs(l)).count();
        if checks && count(&file.new) > count(&file.old) {
            let line = file.new.iter().rposition(|l| never_runs(l)).unwrap_or(0);
            out.push((
                file.path.clone(),
                line + 1,
                "This change keeps a step from running, in a file that runs proofs or rattle-guard."
                    .to_string(),
            ));
        }
    }
    // A check that moved to another file still runs on them.
    let on_pulls =
        |lines: &[String]| runs_on_pulls(lines) && lines.iter().any(|l| check_of(l).is_some());
    let count = |of: fn(&File) -> &[String]| files.iter().filter(|f| on_pulls(of(f))).count();
    if count(|f| &f.new) < count(|f| &f.old) {
        let lost = files
            .iter()
            .filter(|f| on_pulls(&f.old) && !on_pulls(&f.new));
        for f in lost.filter(|f| f.new.iter().any(|l| check_of(l).is_some())) {
            let line = f.new.iter().position(|l| l.starts_with("on:"));
            out.push((
                f.path.clone(),
                line.unwrap_or(0) + 1,
                "This change stops a check in CI from running on pull requests.".to_string(),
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
    fn finds_builds_that_prove_nothing() {
        let said = |file: &str, text: &str| unproved_builds(file, text);
        let yaml = ".github/workflows/ci.yml";
        for (file, text, wanted) in [
            (
                yaml,
                "steps:\n  - run: bazel build //... --norun_validations\n",
                2,
            ),
            (
                yaml,
                "  - run: |\n      bazelisk test \\\n        --output_groups=code //...\n",
                2,
            ),
            (yaml, "- run: bazel test //... || true\n", 1),
            (
                yaml,
                "- run: rattle build --unproved --crate-name a a=src/main.rt\n",
                1,
            ),
            (
                "Makefile",
                "build:\n\t@bazel build //... --norun_validations\n",
                2,
            ),
            (
                "tools/build.sh",
                "$BAZEL build --output_groups=code //:a",
                1,
            ),
        ] {
            let found = said(file, text);
            assert_eq!(found.len(), 1, "{text}");
            assert_eq!(found[0].0, wanted, "{text}");
            assert_eq!(found[0].1.is_none(), file == yaml, "{text}");
            // One that checks them is enough.
            assert!(said(file, &format!("{text}\n  - run: bazel test //...\n")).is_empty());
        }
        for (file, text) in [
            (yaml, "- run: bazel build //...\n"),
            (yaml, "- run: echo bazel build --norun_validations\n"),
            (yaml, "# bazel build --norun_validations\n"),
            (yaml, "- run: bazel query //... --norun_validations\n"),
            (yaml, "- run: rattle build a=src/main.rt\n"),
            ("Makefile", "\tbazel test //... || true\n"),
        ] {
            assert!(said(file, text).is_empty(), "{text}");
        }
        assert!(is_script("/x/.github/workflows/ci.yaml") && is_script("a/b.sh"));
        assert!(!is_script("workflows/ci.yml") && !is_script("config.yml"));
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
            ("//...", "//...; true", "; true"),
            ("bazel build", "bazel build --nobuild", "--nobuild"),
            ("//...", "//a //b", "cover less than `//...`"),
            (
                "//...",
                "//... -//crates/pay/...",
                "leaves `//crates/pay/...` out",
            ),
            ("    with:", "    if: false\n    with:", "from running"),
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
            ("//...", "--config=ci //..."),
            ("    with:", "    if: always()\n    with:"),
            ("steps:", "steps: # all"),
            ("fail-on: high", "fail-on: medium"),
        ] {
            assert!(said(step, &step.replace(from, to)).is_empty(), "{to}");
        }
    }

    #[test]
    fn sees_checks_that_run_less_often() {
        let on = "on:\n  push:\n  pull_request:\nsteps:\n  - run: bazel test //crates/...\n";
        let less = on.replace("  pull_request:\n", "");
        assert!(said(on, &less)[0].contains("on pull requests"));
        assert!(said(&less, on).is_empty());
        assert!(said(on, &on.replace("//crates/...", "//...")).is_empty());
        assert!(said(
            on,
            &on.replace("on:\n  push:\n  pull_request:", "on: [pull_request]")
        )
        .is_empty());
        for (paths, count) in [
            ("[\"crates/pay/**\"]", 1),
            ("[\"**.md\", \"docs/**\"]", 0),
            ("\n      - '**/*.md'\n      - 'crates/**'", 1),
        ] {
            let new = on.replace(
                "pull_request:",
                &format!("pull_request:\n    paths-ignore: {paths}"),
            );
            assert_eq!(said(on, &new).len(), count, "{paths}");
            assert!(said(&new, &new).is_empty());
        }
        // The tests still build all of it, but a build runs no tests.
        let both = "- run: bazel build //...\n- run: bazel test //...\n";
        assert!(said(both, &both.replace("build //...", "build //a")).is_empty());
        assert_eq!(said(both, &both.replace("test //...", "test //a")).len(), 1);
        // With no check in it, a workflow can run when it likes.
        assert!(said("on: [pull_request]\n", "on: push\n").is_empty());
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
