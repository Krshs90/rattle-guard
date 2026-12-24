//! Read-only git calls, hardened for repositories that nobody has vetted.
//!
//! A checkout's own `.git/config` can name programs to run. These calls turn
//! off every such hook, and never fetch.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn git(dir: &Path) -> Command {
    let mut cmd = Command::new("git");
    cmd.arg("-C")
        .arg(dir)
        .args(["-c", "core.fsmonitor=false"])
        .args(["-c", "core.hooksPath=/dev/null"])
        .args(["-c", "core.quotePath=false"])
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_ALLOW_PROTOCOL", "none")
        .env("GIT_TERMINAL_PROMPT", "0");
    cmd
}

fn output(cmd: &mut Command) -> Option<Vec<u8>> {
    cmd.output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| out.stdout)
}

fn line(cmd: &mut Command) -> Option<String> {
    let text = String::from_utf8_lossy(&output(cmd)?).trim().to_string();
    (!text.is_empty()).then_some(text)
}

fn check_ref(base_ref: &str) -> Result<(), String> {
    // Git would read such a ref as an option.
    if base_ref.is_empty() || base_ref.starts_with('-') || base_ref.contains(char::is_whitespace) {
        return Err(format!("invalid git ref '{}'", base_ref.escape_debug()));
    }
    Ok(())
}

/// Files under `target` that changed since its merge base with `base_ref`, as
/// paths relative to `target`'s folder.
pub fn changed_files(target: &Path, base_ref: &str) -> Result<HashSet<String>, String> {
    check_ref(base_ref)?;
    let dir = if target.is_dir() {
        target
    } else {
        target
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."))
    };

    let range = format!("{base_ref}...HEAD");
    let out = git(dir)
        .args([
            "diff",
            "--no-ext-diff",
            "--no-textconv",
            "--name-only",
            "-z",
        ])
        .args(["--diff-filter=ACMRT", &range, "--"])
        .output()
        .map_err(|e| format!("failed to run git: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!("git diff '{range}' failed: {}", stderr.trim()));
    }

    let root = line(git(dir).args(["rev-parse", "--show-toplevel"]))
        .map_or_else(|| dir.to_path_buf(), PathBuf::from);
    let root = fs::canonicalize(&root).unwrap_or(root);
    let base = fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());

    Ok(out
        .stdout
        .split(|b| *b == 0)
        .filter(|p| !p.is_empty())
        .filter_map(|p| {
            let full = root.join(String::from_utf8_lossy(p).as_ref());
            let rel = full.strip_prefix(&base).ok()?;
            Some(rel.to_string_lossy().replace('\\', "/"))
        })
        .collect())
}

pub fn merge_base(dir: &Path, base_ref: &str) -> String {
    line(git(dir).args(["merge-base", base_ref, "HEAD"])).unwrap_or_else(|| base_ref.to_string())
}

/// A file as it was at `commit`. `rel_path` is relative to `dir`.
pub fn file_at(dir: &Path, commit: &str, rel_path: &str) -> Option<String> {
    // `./` makes the path relative to `dir`, which may be below the repo root.
    // `cat-file` is plumbing: it runs no filter and no text conversion.
    let spec = format!("{commit}:./{rel_path}");
    output(git(dir).args(["cat-file", "blob", &spec]))
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

/// Where `dir` is inside its repository, such as `crates/json/`.
pub fn prefix(dir: &Path) -> String {
    line(git(dir).args(["rev-parse", "--show-prefix"])).unwrap_or_default()
}
