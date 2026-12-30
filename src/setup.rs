//! `rattle-guard init`: looks at a project and sets up its checks in one go.
//! It writes a workflow for GitHub, a list of what it found today, and with
//! `--badge`, a badge that GitHub keeps up to date.

use std::fmt::Write;
use std::fs;
use std::path::PathBuf;

use crate::baseline::Baseline;
use crate::digest;
use crate::git;
use crate::model::Severity;
use crate::output::text::visible;
use crate::review::write_file;
use crate::scanner::{scan_path_with_options, ScanOptions, TOOL_VERSION};

const WORKFLOW: &str = ".github/workflows/rattle-guard.yml";
const KNOWN: &str = "rattle-guard.baseline";

#[derive(Debug, Default)]
pub struct Settings {
    pub target: PathBuf,
    pub force: bool,
    pub badge: bool,
    pub dry_run: bool,
}

/// What a file here would hold, and what to say about it.
struct Planned {
    path: PathBuf,
    text: String,
    about: String,
}

/// A name that is safe to put in YAML and Markdown as it is.
fn is_safe(text: &str) -> bool {
    !text.is_empty()
        && !text.starts_with('-')
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '/'))
}

/// `me/repo`, from an `origin` on GitHub.
fn slug(url: &str) -> Option<String> {
    let rest = url.split_once("github.com").map(|(_, rest)| rest)?;
    let rest = rest.strip_prefix([':', '/'])?.trim_end_matches('/');
    let rest = rest.strip_suffix(".git").unwrap_or(rest);
    (rest.matches('/').count() == 1 && is_safe(rest)).then(|| rest.to_string())
}

/// Where a reader of a badge can check the repository, or the site itself.
pub fn audit_link(target: &std::path::Path) -> String {
    let site = "https://proofgap.github.io/rattle-guard/";
    match git::origin(target).as_deref().and_then(slug) {
        Some(slug) => format!("{site}?repo={slug}"),
        None => site.to_string(),
    }
}

fn workflow(branch: &str, path: &str, has_known: bool) -> String {
    let known = if has_known {
        format!("          baseline: \"{KNOWN}\"\n")
    } else {
        String::new()
    };
    format!(
        r#"# Written by `rattle-guard init`. https://github.com/ProofGap/rattle-guard
name: rattle-guard

on:
  push:
    branches: ["{branch}"]
  pull_request:

permissions:
  contents: read
  pull-requests: write
  security-events: write

jobs:
  audit:
    runs-on: ubuntu-latest
    steps:
      - name: Checkout repository
        uses: actions/checkout@v7
        with:
          fetch-depth: 0

      # On a pull request, this looks only at what the change adds or weakens.
      - name: Run rattle-guard
        uses: ProofGap/rattle-guard@v{TOOL_VERSION}
        with:
          path: "{path}"
          fail-on: "high"
          min-score: "0"
          comment: "true"
          sarif-file: "rattle-guard.sarif"
{known}
      - name: Upload SARIF to GitHub Code Scanning
        if: always()
        uses: github/codeql-action/upload-sarif@v4
        with:
          sarif_file: rattle-guard.sarif
"#
    )
}

/// The README with a badge under its first heading, unless it has one.
fn with_badge(readme: &str, badge: &str) -> Option<String> {
    if readme.contains("workflows/rattle-guard.yml/badge.svg") {
        return None;
    }
    let mut at = 0;
    for line in readme.split_inclusive('\n') {
        at += line.len();
        if line.starts_with("# ") {
            let end = if line.ends_with('\n') { "" } else { "\n" };
            return Some(format!(
                "{}{end}\n{badge}\n{}",
                &readme[..at],
                &readme[at..]
            ));
        }
    }
    Some(format!("{badge}\n\n{readme}"))
}

pub fn run(settings: &Settings) -> Result<String, String> {
    let target = &settings.target;
    if !target.is_dir() {
        return Err(format!(
            "'{}' is not a folder",
            visible(&target.display().to_string())
        ));
    }
    let failed = |e: std::io::Error| visible(&e.to_string());
    // GitHub reads workflows only from the top of a repository.
    let prefix = git::prefix(target);
    let mut root = target.clone();
    for _ in prefix.split('/').filter(|p| !p.is_empty()) {
        root.push("..");
    }
    let path = prefix.trim_end_matches('/');
    let path = if path.is_empty() { "." } else { path };
    if path != "." && !is_safe(path) {
        return Err(
            "this folder's name has characters that a workflow can't hold safely".to_string(),
        );
    }
    let workflow_file = root.join(WORKFLOW);
    if workflow_file.exists() && !settings.force {
        return Err(format!(
            "'{WORKFLOW}' already exists (pass --force to overwrite)"
        ));
    }

    let mut report = scan_path_with_options(target, &ScanOptions::default()).map_err(failed)?;
    let mut out = String::new();
    let mut plan = Vec::new();

    let has_code = report.metrics.total_files() > 0;
    let serious = report
        .findings
        .iter()
        .filter(|f| f.severity >= Severity::High)
        .count();
    // Someone may have picked what is in the one that is there.
    let keeps_known = root.join(KNOWN).exists() && !settings.force;
    let has_known = serious > 0 || keeps_known;
    if serious > 0 && !keeps_known {
        let known = Baseline::from_findings(&report.findings);
        plan.push(Planned {
            path: root.join(KNOWN),
            about: "what is here today, so that only new findings fail".to_string(),
            text: known.render(),
        });
    }
    let branch = git::default_branch(target)
        .filter(|b| is_safe(b))
        .unwrap_or_else(|| "main".to_string());
    plan.push(Planned {
        path: workflow_file,
        about: format!("checks `{branch}` and every pull request"),
        text: workflow(&branch, path, has_known),
    });

    let badge = git::origin(target).as_deref().and_then(slug).map(|slug| {
        let page = format!("https://github.com/{slug}/actions/workflows/rattle-guard.yml");
        format!("[![rattle-guard]({page}/badge.svg)]({page})")
    });
    let mut badge_note = None;
    match (&badge, settings.badge) {
        (Some(badge), true) => {
            let readme = root.join("README.md");
            match fs::read_to_string(&readme) {
                Ok(text) => match with_badge(&text, badge) {
                    Some(text) => plan.push(Planned {
                        path: readme,
                        about: "a badge under the title".to_string(),
                        text,
                    }),
                    None => badge_note = Some("README.md has the badge already.".to_string()),
                },
                Err(_) => {
                    badge_note = Some(format!(
                        "There is no README.md to put the badge in: {badge}"
                    ))
                }
            }
        }
        (Some(badge), false) => {
            badge_note = Some(format!(
                "For a badge, run it with --badge, or paste this:\n  {badge}"
            ));
        }
        (None, true) => {
            badge_note = Some("No badge: this folder has no `origin` on GitHub.".to_string());
        }
        (None, false) => {}
    }

    // Nothing is written if a link leads out of the project.
    for file in &plan {
        let inside = file.path.strip_prefix(&root).unwrap_or(&file.path);
        let mut at = root.clone();
        for part in inside.components() {
            at.push(part);
            if fs::symlink_metadata(&at).is_ok_and(|m| m.file_type().is_symlink()) {
                return Err(format!(
                    "'{}' is a symbolic link, and this doesn't write through one",
                    visible(&at.display().to_string())
                ));
            }
        }
    }

    let _ = writeln!(
        out,
        "{}",
        if settings.dry_run {
            "Would write:"
        } else {
            "Wrote:"
        }
    );
    for file in &plan {
        if !settings.dry_run {
            if let Some(folder) = file.path.parent() {
                fs::create_dir_all(folder).map_err(failed)?;
            }
            write_file(&file.path, &file.text).map_err(failed)?;
        }
        let shown = file.path.strip_prefix(&root).unwrap_or(&file.path);
        let _ = writeln!(
            out,
            "  {}: {}",
            visible(&shown.display().to_string()),
            file.about
        );
    }

    digest::group(&mut report);
    if !has_code {
        out.push_str("\nThere is no Rattle code here yet.\n");
    } else {
        let _ = writeln!(
            out,
            "\nRead {} file(s): {}, {} finding(s).",
            report.metrics.total_files(),
            report.full_text(),
            report.counts.total()
        );
        for (i, (f, why)) in digest::first(&report.findings).iter().enumerate() {
            if i == 0 {
                out.push_str("Read first:\n");
            }
            let _ = writeln!(
                out,
                "  {}. {}:{}, since {why}",
                i + 1,
                visible(&f.file),
                f.line
            );
        }
    }
    if keeps_known {
        let _ = writeln!(out, "\nKept `{KNOWN}` as it was. --force writes it again.");
    }
    if let Some(note) = badge_note {
        let _ = writeln!(out, "\n{note}");
    }
    if !settings.dry_run {
        out.push_str("\nCommit these files, and the next push runs the checks.\n");
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_only_plain_github_addresses() {
        for url in [
            "https://github.com/me/my.repo.git",
            "git@github.com:me/my.repo.git",
            "ssh://git@github.com/me/my.repo/",
        ] {
            assert_eq!(slug(url).as_deref(), Some("me/my.repo"), "{url}");
        }
        for url in [
            "https://gitlab.com/me/repo",
            "https://github.com/me",
            "https://github.com/me/a)](x",
            "https://github.com/me/re po",
        ] {
            assert_eq!(slug(url), None, "{url}");
        }
    }

    #[test]
    fn a_badge_goes_under_the_title_once() {
        let badge =
            "[![x](https://github.com/a/b/actions/workflows/rattle-guard.yml/badge.svg)](y)";
        let text = with_badge("# Title\n\nWords\n", badge).unwrap();
        assert_eq!(text, format!("# Title\n\n{badge}\n\nWords\n"));
        assert_eq!(with_badge(&text, badge), None);
        assert_eq!(
            with_badge("# T", badge).unwrap(),
            format!("# T\n\n{badge}\n")
        );
        assert!(with_badge("Words\n", badge).unwrap().starts_with(badge));
    }
}
