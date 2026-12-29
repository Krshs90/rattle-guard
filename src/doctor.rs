//! `rattle-guard doctor`: what is set up in a project and what is missing. It reads, looks
//! for programs by name, and runs nothing.

use std::fmt::Write;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::model::{Severity, TcbStatus};
use crate::output::text::visible;
use crate::prove::Prover;
use crate::scanner::{scan_path_with_options, ScanOptions, TOOL_VERSION};
use crate::verify::Bazel;
use crate::{git, owners, signoff};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum How {
    Good,
    /// It works without, and is better with it.
    Todo,
    Broken,
}

struct Line {
    how: How,
    says: String,
    /// What to do about it.
    then: Option<String>,
}

pub struct Report(Vec<Line>);

impl Report {
    fn add(&mut self, how: How, says: impl Into<String>, then: Option<&str>) {
        self.0.push(Line {
            how,
            says: says.into(),
            then: then.map(str::to_string),
        });
    }

    pub fn is_broken(&self) -> bool {
        self.0.iter().any(|l| l.how == How::Broken)
    }

    pub fn text(&self) -> String {
        let mut out = format!("\nrattle-guard {TOOL_VERSION} doctor\n\n");
        for l in &self.0 {
            let sign = match l.how {
                How::Good => "ok  ",
                How::Todo => "todo",
                How::Broken => "BAD ",
            };
            let _ = writeln!(out, "  {sign}  {}", l.says);
            if let Some(then) = &l.then {
                let _ = writeln!(out, "        -> {then}");
            }
        }
        let count = |how| self.0.iter().filter(|l| l.how == how).count();
        let (broken, todo) = (count(How::Broken), count(How::Todo));
        let _ = writeln!(
            out,
            "\n{}\n",
            match (broken, todo) {
                (0, 0) => "All of it is set up.".to_string(),
                (0, n) => format!("Nothing is broken, and {n} thing(s) could be better."),
                (n, _) => format!("{n} thing(s) to fix first."),
            }
        );
        out
    }
}

/// The text of a project's own file, if it is a plain one.
fn text_of(path: &Path) -> Option<String> {
    let meta = fs::symlink_metadata(path).ok()?;
    let is_fine = meta.is_file() && meta.len() < 1 << 20;
    is_fine.then(|| fs::read_to_string(path).ok()).flatten()
}

/// The top of the repository that this folder is in.
fn top_of(target: &Path) -> PathBuf {
    let mut top = target.to_path_buf();
    for _ in git::prefix(target).split('/').filter(|p| !p.is_empty()) {
        top.push("..");
    }
    top
}

/// Whether any file that CI reads here speaks of this tool.
fn is_in_ci(top: &Path) -> bool {
    let mut files = vec![
        top.join(".gitlab-ci.yml"),
        top.join(".pre-commit-config.yaml"),
        top.join("Jenkinsfile"),
        top.join("azure-pipelines.yml"),
        top.join(".circleci/config.yml"),
    ];
    if let Ok(list) = fs::read_dir(top.join(".github/workflows")) {
        files.extend(list.flatten().map(|e| e.path()).take(200));
    }
    files
        .iter()
        .any(|f| text_of(f).is_some_and(|t| t.contains("rattle-guard")))
}

pub fn run(target: &Path, opts: Result<ScanOptions, String>) -> io::Result<Report> {
    if !target.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "doctor looks at a folder, and this is none",
        ));
    }
    let mut out = Report(Vec::new());
    let opts = match opts {
        Ok(opts) => {
            if target.join(crate::config::FILE).is_file() {
                out.add(How::Good, "rattle-guard.toml can be read", None);
            }
            opts
        }
        Err(e) => {
            out.add(
                How::Broken,
                format!("The settings can't be read: {}", visible(&e)),
                Some("Fix that line. Every other command stops at it too"),
            );
            ScanOptions::default()
        }
    };

    let report = scan_path_with_options(target, &opts)?;
    let m = &report.metrics;
    if m.rt_files == 0 {
        out.add(
            How::Broken,
            "There is no Rattle code in this folder",
            Some("Run it where the `.rt` files are"),
        );
        return Ok(out);
    }
    out.add(
        How::Good,
        format!(
            "{} Rattle file(s), and {} of {} public functions have a contract",
            m.rt_files, m.ensures_count, m.pub_fn_count
        ),
        None,
    );
    let serious = report
        .findings
        .iter()
        .filter(|f| f.severity >= Severity::High && f.allowed.is_none())
        .count();
    match (report.tcb_status, serious) {
        (TcbStatus::NotParsed, _) => out.add(
            How::Broken,
            "A file couldn't be read to its end",
            Some("`rattle-guard scan .` says which one, and where"),
        ),
        (_, 0) => out.add(How::Good, "No finding of high or worse", None),
        (_, n) => out.add(
            How::Todo,
            format!("{n} finding(s) of high or worse"),
            Some("`rattle-guard scan .`, which ends with what to read first"),
        ),
    }

    let has_module = ["MODULE.bazel", "WORKSPACE", "WORKSPACE.bazel"]
        .iter()
        .any(|f| target.join(f).is_file());
    if !has_module {
        out.add(
            How::Todo,
            "There is no MODULE.bazel here, so `verify` can't build this folder",
            Some("Run `verify` from the folder that has it"),
        );
    }
    // Bazel is looked up as `verify` does it, so this can't say more than that finds.
    let here = fs::canonicalize(target)?;
    match Bazel::find(None, &here) {
        Ok(_) => out.add(How::Good, "Bazel is installed, for `verify`", None),
        Err(_) => out.add(
            How::Todo,
            "Bazel isn't installed, so nothing here can check the proofs",
            Some("Rattle's README says how to set both up"),
        ),
    }
    match Prover::find(None) {
        Ok(_) => out.add(How::Good, "AnTT is installed, for `prove`", None),
        Err(_) => out.add(
            How::Todo,
            "AnTT isn't on the PATH, so `prove` can't run. The rest doesn't need it",
            Some("Set ANTT to the program in a Rattle checkout"),
        ),
    }

    let top = top_of(target);
    if is_in_ci(&top) {
        out.add(How::Good, "CI runs rattle-guard", None);
    } else {
        out.add(
            How::Todo,
            "CI doesn't run rattle-guard, so a change can weaken a contract unseen",
            Some("`rattle-guard init .` writes the workflow, and --dry-run shows it first"),
        );
    }
    if target.join(signoff::FILE).is_file() {
        out.add(
            How::Good,
            "Somebody has approved the contracts, and a scan says which ones changed since",
            None,
        );
    } else {
        out.add(
            How::Todo,
            "Nobody has written down that they read the contracts",
            Some("`rattle-guard review .`, and with --approve once you agree"),
        );
    }
    // The files that decide what is checked, by their place in the repository.
    let prefix = git::prefix(target);
    let mut risky: Vec<String> = [crate::config::FILE, signoff::FILE, crate::refused::FILE]
        .iter()
        .filter(|f| target.join(f).is_file())
        .map(|f| format!("{prefix}{f}"))
        .collect();
    if let Ok(list) = fs::read_dir(top.join(".github/workflows")) {
        let mut names: Vec<_> = list.flatten().map(|e| e.file_name()).take(200).collect();
        names.sort();
        let names = names.iter().map(|n| n.to_string_lossy());
        risky.extend(names.map(|n| format!(".github/workflows/{n}")));
    }
    match owners::without(&top, &risky) {
        _ if risky.is_empty() => {}
        Some(free) if free.is_empty() => out.add(
            How::Good,
            "CODEOWNERS names who has to review the settings and the workflows",
            None,
        ),
        Some(free) => out.add(
            How::Todo,
            format!(
                "CODEOWNERS names nobody for {}{}, so anyone's review is enough to change what gets checked",
                visible(&free[0]),
                match free.len() {
                    1 => String::new(),
                    n => format!(" and {} more", n - 1),
                }
            ),
            Some("Add a line for each, and have the branch rules require a review from code owners"),
        ),
        // One person's own project needs none. One that locks its contracts means it.
        None if !opts.locked.is_empty() => out.add(
            How::Todo,
            "Contracts are locked here, and no CODEOWNERS says whose review a change to them needs",
            Some("Name a person for the locked files and for rattle-guard.toml in .github/CODEOWNERS"),
        ),
        None => {}
    }
    // A lock that names nothing keeps nobody out.
    let files: Vec<String> = crate::scanner::source_files(target, &opts)
        .map(|all| all.into_iter().map(|f| f.1).collect())
        .unwrap_or_default();
    let empty = opts.locked.iter().find(|l| {
        let one = std::slice::from_ref(*l);
        !files.iter().any(|f| crate::own::is_in(one, f))
    });
    if let Some(l) = empty {
        out.add(
            How::Todo,
            format!("`locked` names `{}`, and no file here fits that, so it locks nothing", visible(l)),
            Some("Write the path from the folder of rattle-guard.toml, such as `contracts/` or `contracts/*.rt`"),
        );
    }
    let is_guarded = [".claude/settings.json", ".claude/settings.local.json"]
        .iter()
        .any(|f| text_of(&top.join(f)).is_some_and(|t| t.contains("rattle-guard")));
    let has_agent = top.join(".claude").is_dir() || top.join("CLAUDE.md").is_file();
    if is_guarded {
        out.add(
            How::Good,
            "An agent is stopped when it weakens a contract",
            None,
        );
    } else if has_agent {
        out.add(
            How::Todo,
            "An agent works here, and nothing here stops it from weakening a contract",
            Some("The guide's part \"Stop an agent that weakens a contract\" has the settings, unless you use the plugin"),
        );
    }
    Ok(out)
}
