use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::model::{AuditReport, CrateMetrics, Finding, SeverityCounts};
use crate::rules::rule_by_id;
use crate::scoring::compute_score;

pub const TOOL_VERSION: &str = env!("CARGO_PKG_VERSION");

const SKIP_DIRS: &[&str] = &[".git", "target", "node_modules", ".cargo", "__pycache__"];
const MAX_DEPTH: usize = 64;
const MAX_FILE_BYTES: u64 = 16 * 1024 * 1024; // 16 MiB DoS guard

#[derive(Debug, Clone, Default)]
pub struct ScanOptions {
    pub ignore_prefixes: Vec<String>,
    pub disable_rules: Vec<String>,
    pub only_files: Option<HashSet<String>>,
}

#[allow(dead_code)]
pub fn scan_path(target: &Path) -> io::Result<AuditReport> {
    scan_path_with_options(target, &ScanOptions::default())
}

pub fn git_changed_files(target: &Path, base_ref: &str) -> Result<HashSet<String>, String> {
    let dir = if target.is_dir() {
        target
    } else {
        target.parent().unwrap_or_else(|| Path::new("."))
    };

    // Safely invoke git without shell interpolation.
    let range = format!("{base_ref}...HEAD");
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["diff", "--name-only", "--diff-filter=ACMRT", &range])
        .output()
        .map_err(|e| format!("failed to run git: {e}"))?;

    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!("git diff '{range}' failed: {}", stderr.trim()));
    }

    let root_out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .map_err(|e| format!("failed to run git rev-parse: {e}"))?;
    let repo_root = if root_out.status.success() {
        PathBuf::from(String::from_utf8_lossy(&root_out.stdout).trim())
    } else {
        dir.to_path_buf()
    };

    let target_abs = fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    let root_abs = fs::canonicalize(&repo_root).unwrap_or(repo_root);

    let mut set = HashSet::new();
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let p = line.trim();
        if p.is_empty() {
            continue;
        }
        let full = root_abs.join(p);
        let rel = full.strip_prefix(&target_abs).unwrap_or(&full);
        set.insert(rel.to_string_lossy().replace('\\', "/"));
        set.insert(p.replace('\\', "/"));
    }
    Ok(set)
}

pub fn scan_path_with_options(target: &Path, opts: &ScanOptions) -> io::Result<AuditReport> {
    if !target.exists() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("path not found: {}", target.display()),
        ));
    }

    let mut files = Vec::new();
    let base_dir = if target.is_dir() {
        collect_files(target, 0, &mut files)?;
        target.to_path_buf()
    } else {
        let meta = fs::symlink_metadata(target)?;
        if !meta.file_type().is_symlink() && meta.len() <= MAX_FILE_BYTES {
            files.push(target.to_path_buf());
        }
        target
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."))
    };
    files.sort();

    let mut metrics = CrateMetrics::default();
    let mut findings = Vec::new();

    for path in &files {
        let rel = display_relative(&base_dir, path);

        if opts.ignore_prefixes.iter().any(|pref| {
            let norm = pref.trim_end_matches('/').replace('\\', "/");
            !norm.is_empty() && (rel == norm || rel.starts_with(&format!("{norm}/")))
        }) {
            continue;
        }

        if let Some(ref only) = opts.only_files {
            if !only.contains(&rel) {
                continue;
            }
        }

        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or_default();

        if ext == "rt" {
            let content = read_text_lossy(path)?;
            analyze_rt(&rel, &content, &mut metrics, &mut findings);
        } else if ext == "antt" {
            let content = read_text_lossy(path)?;
            analyze_antt(&rel, &content, &mut metrics, &mut findings);
        } else if file_name == "BUILD.bazel" || file_name == "BUILD" || ext == "bzl" {
            let content = read_text_lossy(path)?;
            analyze_bazel(&rel, &content, &mut metrics, &mut findings);
        } else if file_name.ends_with(".verdict.axioms") {
            let content = read_text_lossy(path)?;
            analyze_verdict_axioms(&rel, &content, &mut metrics, &mut findings);
        }
    }

    if !opts.disable_rules.is_empty() {
        findings.retain(|f| {
            !opts
                .disable_rules
                .iter()
                .any(|d| d.eq_ignore_ascii_case(f.rule_id))
        });
    }

    findings.sort_by(|a, b| {
        b.severity
            .cmp(&a.severity)
            .then_with(|| a.file.cmp(&b.file))
            .then_with(|| a.line.cmp(&b.line))
            .then_with(|| a.rule_id.cmp(b.rule_id))
    });

    let counts = SeverityCounts::from_findings(&findings);
    let score = compute_score(&findings, &counts);

    Ok(AuditReport {
        target: target.display().to_string(),
        tool_version: TOOL_VERSION,
        trust_score: score.trust_score,
        grade: score.grade,
        tcb_status: score.tcb_status,
        counts,
        metrics,
        findings,
    })
}

fn read_text_lossy(path: &Path) -> io::Result<String> {
    let bytes = fs::read(path)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn collect_files(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) -> io::Result<()> {
    if depth > MAX_DEPTH {
        return Ok(());
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        if file_type.is_symlink() {
            // Never follow symlinks to prevent traversal outside the target root or symlink loops.
            continue;
        }
        let path = entry.path();
        let file_name = entry.file_name();
        let name = file_name.to_string_lossy();

        if file_type.is_dir() {
            if SKIP_DIRS.contains(&name.as_ref()) || name.starts_with("bazel-") {
                continue;
            }
            collect_files(&path, depth + 1, out)?;
        } else if file_type.is_file() {
            if let Ok(meta) = entry.metadata() {
                if meta.len() > MAX_FILE_BYTES {
                    continue;
                }
            }
            out.push(path);
        }
    }
    Ok(())
}

fn display_relative(base: &Path, full: &Path) -> String {
    let rel = full.strip_prefix(base).unwrap_or(full);
    let s = rel.to_string_lossy().replace('\\', "/");
    if s.is_empty() {
        full.file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| full.to_string_lossy().replace('\\', "/"))
    } else {
        s
    }
}

fn push_finding(
    findings: &mut Vec<Finding>,
    rule_id: &'static str,
    file: &str,
    line: usize,
    column: usize,
    snippet: &str,
    message: String,
) {
    let def = rule_by_id(rule_id);
    findings.push(Finding {
        rule_id: def.id,
        severity: def.severity,
        category: def.category,
        title: def.title,
        file: file.to_string(),
        line,
        column,
        snippet: snippet.trim().to_string(),
        message,
        remediation: def.remediation,
    });
}

/// Strips `//` line comments, `/* */` block comments, and `"..."` string literals
/// while preserving exact newlines so 1-based line numbers remain untouched.
fn strip_c_style_comments_and_strings(src: &str) -> String {
    let bytes = src.as_bytes();
    let mut out = String::with_capacity(src.len());
    let mut i = 0usize;
    let mut in_block = false;
    let mut in_line = false;
    let mut in_string = false;

    while i < bytes.len() {
        let ch = src[i..].chars().next().unwrap();
        let len = ch.len_utf8();

        if in_line {
            if ch == '\n' {
                in_line = false;
                out.push('\n');
            } else {
                out.push(' ');
            }
            i += len;
            continue;
        }

        if in_block {
            if ch == '*' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                out.push(' ');
                out.push(' ');
                in_block = false;
                i += 2;
            } else if ch == '\n' {
                out.push('\n');
                i += len;
            } else {
                out.push(' ');
                i += len;
            }
            continue;
        }

        if in_string {
            if ch == '\\' && i + 1 < bytes.len() {
                let next_ch = src[i + 1..].chars().next().unwrap();
                out.push(' ');
                out.push(if next_ch == '\n' { '\n' } else { ' ' });
                i += 1 + next_ch.len_utf8();
            } else if ch == '"' {
                out.push(' ');
                in_string = false;
                i += 1;
            } else if ch == '\n' {
                out.push('\n');
                i += 1;
            } else {
                out.push(' ');
                i += len;
            }
            continue;
        }

        if ch == '/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            out.push(' ');
            out.push(' ');
            in_line = true;
            i += 2;
        } else if ch == '/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            out.push(' ');
            out.push(' ');
            in_block = true;
            i += 2;
        } else if ch == '"' {
            out.push(' ');
            in_string = true;
            i += 1;
        } else {
            out.push(ch);
            i += len;
        }
    }
    out
}

/// Strips `--` line comments and `{- -}` block comments (AnTT / Lean / Haskell style).
fn strip_antt_comments(src: &str) -> String {
    let bytes = src.as_bytes();
    let mut out = String::with_capacity(src.len());
    let mut i = 0usize;
    let mut block_depth = 0usize;
    let mut in_line = false;

    while i < bytes.len() {
        let ch = src[i..].chars().next().unwrap();
        let len = ch.len_utf8();

        if in_line {
            if ch == '\n' {
                in_line = false;
                out.push('\n');
            } else {
                out.push(' ');
            }
            i += len;
            continue;
        }

        if block_depth > 0 {
            if ch == '{' && i + 1 < bytes.len() && bytes[i + 1] == b'-' {
                block_depth += 1;
                out.push(' ');
                out.push(' ');
                i += 2;
            } else if ch == '-' && i + 1 < bytes.len() && bytes[i + 1] == b'}' {
                block_depth -= 1;
                out.push(' ');
                out.push(' ');
                i += 2;
            } else if ch == '\n' {
                out.push('\n');
                i += len;
            } else {
                out.push(' ');
                i += len;
            }
            continue;
        }

        if ch == '-' && i + 1 < bytes.len() && bytes[i + 1] == b'-' {
            out.push(' ');
            out.push(' ');
            in_line = true;
            i += 2;
        } else if ch == '{' && i + 1 < bytes.len() && bytes[i + 1] == b'-' {
            block_depth = 1;
            out.push(' ');
            out.push(' ');
            i += 2;
        } else {
            out.push(ch);
            i += len;
        }
    }
    out
}

fn is_ident_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn find_word(haystack: &str, word: &str) -> Option<usize> {
    let mut offset = 0usize;
    while let Some(pos) = haystack[offset..].find(word) {
        let abs = offset + pos;
        let before_ok = abs == 0
            || !haystack[..abs]
                .chars()
                .next_back()
                .is_some_and(is_ident_char);
        let after_idx = abs + word.len();
        let after_ok = after_idx >= haystack.len()
            || !haystack[after_idx..]
                .chars()
                .next()
                .is_some_and(is_ident_char);
        if before_ok && after_ok {
            return Some(abs);
        }
        offset = abs + word.len();
    }
    None
}

fn extract_clause_body(lines: &[&str], start_line: usize, keyword: &str) -> Option<String> {
    let line = lines[start_line];
    let kw_pos = find_word(line, keyword)?;
    let mut rest = &line[kw_pos + keyword.len()..];
    let mut buf = String::new();
    let mut started = false;
    let mut skipped_name = false;
    let mut depth = 0i32;

    for (idx, chunk) in std::iter::once(rest)
        .chain(lines[start_line + 1..].iter().copied())
        .enumerate()
    {
        if idx > 0 {
            rest = chunk;
        }
        let mut chars = rest.chars().peekable();
        while let Some(ch) = chars.next() {
            if !started {
                if ch.is_whitespace() {
                    continue;
                }
                if ch == '{' {
                    started = true;
                    depth = 1;
                } else if !skipped_name && is_ident_char(ch) {
                    // Allow optional named clause, e.g. `requires has_size { 0 < size }`
                    while chars.peek().is_some_and(|c| is_ident_char(*c)) {
                        chars.next();
                    }
                    skipped_name = true;
                } else {
                    return None;
                }
            } else if ch == '{' {
                depth += 1;
                buf.push(ch);
            } else if ch == '}' {
                depth -= 1;
                if depth == 0 {
                    return Some(buf.trim().to_string());
                }
                buf.push(ch);
            } else {
                buf.push(ch);
            }
        }
        if started {
            buf.push(' ');
        }
        if idx >= 8 {
            break;
        }
    }
    None
}

fn normalize_ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn is_vacuous_ensures(body: &str) -> bool {
    let norm = normalize_ws(body);
    matches!(norm.as_str(), "true" | "⊤" | "() ≡ ()" | "() == ()" | "()")
}

fn is_contradictory_requires(body: &str) -> bool {
    let norm = normalize_ws(body);
    matches!(norm.as_str(), "false" | "⊥" | "0 ≡ 1" | "0 == 1")
}

fn extract_fn_name(line: &str) -> Option<String> {
    let fn_pos = find_word(line, "fn")?;
    let after = line[fn_pos + 2..].trim_start();
    let name: String = after
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect();
    if name.is_empty() {
        None
    } else {
        Some(name)
    }
}

fn analyze_rt(file: &str, raw: &str, metrics: &mut CrateMetrics, findings: &mut Vec<Finding>) {
    metrics.rt_files += 1;
    let raw_lines: Vec<&str> = raw.lines().collect();
    metrics.rt_lines += raw_lines.len();

    let clean = strip_c_style_comments_and_strings(raw);
    let clean_lines: Vec<&str> = clean.lines().collect();

    // Detect file-level `#![total]` attribute in the module header.
    let file_is_total = clean_lines.iter().any(|l| {
        let t = l.trim();
        t == "#![total]" || t.starts_with("#![total]")
    });

    // Check RG012 on raw lines (commented-out contracts or audit suppressions)
    for (i, raw_line) in raw_lines.iter().enumerate() {
        let trimmed = raw_line.trim();
        if let Some(comment) = trimmed.strip_prefix("//") {
            let c = comment.trim_start();
            if c.starts_with("requires") || c.starts_with("ensures") {
                push_finding(
                    findings,
                    "RG012",
                    file,
                    i + 1,
                    1,
                    raw_line,
                    "Commented-out contract clause found; verify whether a formal specification was disabled.".to_string(),
                );
            }
        }
        if trimmed.contains("rattle-guard:ignore") || trimmed.contains("allow(unverified)") {
            push_finding(
                findings,
                "RG012",
                file,
                i + 1,
                1,
                raw_line,
                "Explicit audit suppression directive detected.".to_string(),
            );
        }
    }

    for (i, line) in clean_lines.iter().enumerate() {
        let line_no = i + 1;
        let raw_line = raw_lines.get(i).copied().unwrap_or("");

        // RG013: Vacuous panics_only_if { true }
        if let Some(body) = extract_clause_body(&clean_lines, i, "panics_only_if") {
            if is_vacuous_ensures(&body) {
                push_finding(
                    findings,
                    "RG013",
                    file,
                    line_no,
                    find_word(line, "panics_only_if").unwrap_or(0) + 1,
                    raw_line,
                    format!(
                        "Vacuous `panics_only_if {{ {body} }}` effectively waives panic freedom."
                    ),
                );
            }
        }

        // RG001: Vacuous ensures { true }
        if let Some(body) = extract_clause_body(&clean_lines, i, "ensures") {
            if is_vacuous_ensures(&body) {
                push_finding(
                    findings,
                    "RG001",
                    file,
                    line_no,
                    find_word(line, "ensures").unwrap_or(0) + 1,
                    raw_line,
                    format!("Vacuous postcondition `ensures {{ {body} }}` guarantees nothing about function behavior."),
                );
            }
        }

        // RG002: Contradictory requires { false }
        if let Some(body) = extract_clause_body(&clean_lines, i, "requires") {
            if is_contradictory_requires(&body) {
                push_finding(
                    findings,
                    "RG002",
                    file,
                    line_no,
                    find_word(line, "requires").unwrap_or(0) + 1,
                    raw_line,
                    format!("Contradictory precondition `requires {{ {body} }}` makes the function vacuously proved."),
                );
            }
        }

        // RG004: Foreign FFI extern declarations
        if let Some(col) = find_word(line, "extern") {
            metrics.extern_count += 1;
            push_finding(
                findings,
                "RG004",
                file,
                line_no,
                col + 1,
                raw_line,
                "Foreign `extern` boundary detected; its contract becomes an unverified axiom and downgrades verification to MIR.".to_string(),
            );
        }

        // RG006: Incomplete stubs todo! / unimplemented!
        if let Some(col) = line.find("todo!").or_else(|| line.find("unimplemented!")) {
            metrics.hole_count += 1;
            push_finding(
                findings,
                "RG006",
                file,
                line_no,
                col + 1,
                raw_line,
                "Unfinished implementation macro (`todo!` / `unimplemented!`) leaves a runtime panic or proof hole.".to_string(),
            );
        }

        // RG008: unsafe blocks or unsafe impl
        if let Some(col) = find_word(line, "unsafe") {
            metrics.unsafe_count += 1;
            push_finding(
                findings,
                "RG008",
                file,
                line_no,
                col + 1,
                raw_line,
                "Uses `unsafe` surface in Rattle source; requires manual verification against memory model invariants.".to_string(),
            );
        }

        // RG009 & RG010: Public functions contract & #[total] coverage
        if is_pub_fn_line(line) {
            metrics.pub_fn_count += 1;
            let fn_name = extract_fn_name(line).unwrap_or_else(|| "<unnamed>".to_string());

            let has_total = file_is_total
                || (i.saturating_sub(4)..=i).any(|k| clean_lines[k].contains("#[total]"));
            if has_total {
                metrics.total_count += 1;
            } else {
                push_finding(
                    findings,
                    "RG010",
                    file,
                    line_no,
                    find_word(line, "fn").unwrap_or(0) + 1,
                    raw_line,
                    format!("Public function `{fn_name}` omits `#[total]`; termination and panic freedom are not guaranteed."),
                );
            }

            let has_ensures = header_has_ensures(&clean_lines, i);
            if has_ensures {
                metrics.ensures_count += 1;
            } else {
                push_finding(
                    findings,
                    "RG009",
                    file,
                    line_no,
                    find_word(line, "fn").unwrap_or(0) + 1,
                    raw_line,
                    format!("Public function `{fn_name}` omits an `ensures {{ ... }}` postcondition contract."),
                );
            }
        }
    }
}

fn is_pub_fn_line(line: &str) -> bool {
    let trimmed = line.trim_start();
    // Only count truly public API functions; ignore restricted visibility like `pub(crate)`, `pub(super)`, `pub(in ...)`.
    let Some(rest) = trimmed.strip_prefix("pub") else {
        return false;
    };
    if rest.starts_with('(') {
        return false;
    }
    if !rest.starts_with(char::is_whitespace) {
        return false;
    }
    for tok in rest.split_whitespace() {
        match tok {
            "unsafe" | "const" | "async" => continue,
            "fn" => return true,
            _ => return false,
        }
    }
    false
}

fn header_has_ensures(lines: &[&str], fn_line: usize) -> bool {
    let mut paren_depth = 0i32;
    let mut saw_body_open = false;

    for (offset, line) in lines[fn_line..].iter().take(16).enumerate() {
        if find_word(line, "ensures").is_some() {
            return true;
        }
        // Track whether we've entered the function body `{` after closing signature parens.
        for ch in line.chars() {
            match ch {
                '(' => paren_depth += 1,
                ')' => paren_depth = (paren_depth - 1).max(0),
                '{' if paren_depth == 0 => {
                    // Check if previous token indicates `requires {` rather than body `{`.
                    let before_brace = line.split('{').next().unwrap_or("");
                    if find_word(before_brace, "requires").is_none()
                        && find_word(before_brace, "ensures").is_none()
                    {
                        saw_body_open = true;
                        break;
                    }
                }
                ';' if paren_depth == 0 && offset > 0 => {
                    return false;
                }
                _ => {}
            }
        }
        if saw_body_open {
            return false;
        }
    }
    false
}

fn analyze_antt(file: &str, raw: &str, metrics: &mut CrateMetrics, findings: &mut Vec<Finding>) {
    let raw_lines: Vec<&str> = raw.lines().collect();
    if file.contains("spec") {
        metrics.antt_spec_files += 1;
        metrics.antt_spec_lines += raw_lines.len();
    } else {
        metrics.antt_proof_files += 1;
        metrics.antt_proof_lines += raw_lines.len();
    }

    let clean = strip_antt_comments(raw);
    for (i, line) in clean.lines().enumerate() {
        let line_no = i + 1;
        let raw_line = raw_lines.get(i).copied().unwrap_or("");

        if let Some(col) = find_word(line, "axiom").or_else(|| find_word(line, "postulate")) {
            metrics.axiom_count += 1;
            push_finding(
                findings,
                "RG005",
                file,
                line_no,
                col + 1,
                raw_line,
                "AnTT file introduces an unproved `axiom` or `postulate` declaration into the TCB."
                    .to_string(),
            );
        }

        if let Some((col, kw)) = find_antt_hole(line) {
            metrics.hole_count += 1;
            push_finding(
                findings,
                "RG006",
                file,
                line_no,
                col + 1,
                raw_line,
                format!("Incomplete AnTT proof hole (`{kw}`) detected."),
            );
        }
    }
}

/// Detects `sorry` or `admit` when used as a standalone proof hole/tactic,
/// avoiding false positives when `admit` is used as a variable or constructor argument name.
fn find_antt_hole(line: &str) -> Option<(usize, &'static str)> {
    let trimmed = line.trim();
    if trimmed == "sorry" {
        return Some((line.find("sorry").unwrap_or(0), "sorry"));
    }
    if trimmed == "admit" {
        return Some((line.find("admit").unwrap_or(0), "admit"));
    }
    for kw in ["sorry", "admit"] {
        if let Some(pos) = find_word(line, kw) {
            let before = line[..pos].trim_end();
            let after = line[pos + kw.len()..].trim_start();
            let preceded_by_proof_sep = before.ends_with(":=")
                || before.ends_with("by")
                || before.ends_with('=')
                || before.ends_with(';');
            let followed_by_end =
                after.is_empty() || after.starts_with(';') || after.starts_with('}');
            if preceded_by_proof_sep && followed_by_end {
                return Some((pos, kw));
            }
        }
    }
    None
}

fn is_test_bazel_path(file: &str) -> bool {
    file.split('/').any(|seg| seg == "tests" || seg == "test")
}

fn analyze_bazel(file: &str, raw: &str, metrics: &mut CrateMetrics, findings: &mut Vec<Finding>) {
    metrics.bazel_files += 1;
    let is_test = is_test_bazel_path(file);
    for (i, line) in raw.lines().enumerate() {
        let line_no = i + 1;
        let trimmed = line.trim();
        if trimmed.starts_with('#') {
            continue;
        }
        // Strip inline `#` comment conservatively (outside quotes)
        let code = strip_python_comment(line);

        // RG003: proved = False, --unproved, --output_groups=code
        // Under tests/, downgrade to RG012 (Info) so test harnesses don't fail production TCB audits.
        let norm = code.replace(' ', "");
        if norm.contains("proved=False")
            || code.contains("--unproved")
            || code.contains("--output_groups=code")
        {
            if is_test {
                push_finding(
                    findings,
                    "RG012",
                    file,
                    line_no,
                    1,
                    line,
                    "Test target disables proof checking (`proved = False`); verify production targets remain proved.".to_string(),
                );
            } else {
                metrics.unproved_targets += 1;
                push_finding(
                    findings,
                    "RG003",
                    file,
                    line_no,
                    1,
                    line,
                    "Bazel target or flag disables formal proof checking (`proved = False` / `--unproved`).".to_string(),
                );
            }
        }

        // RG005: non-empty axioms = [...]
        if let Some(pos) = code.find("axioms") {
            let after = code[pos + 6..].trim_start();
            if let Some(after_eq) = after.strip_prefix('=') {
                let rhs = after_eq.trim_start();
                if rhs.starts_with('[') && !rhs.replace(' ', "").starts_with("[]") {
                    metrics.axiom_count += 1;
                    push_finding(
                        findings,
                        "RG005",
                        file,
                        line_no,
                        pos + 1,
                        line,
                        "Bazel target opts into non-empty proof axioms (`axioms = [...]`)."
                            .to_string(),
                    );
                }
            }
        }

        // RG011: prechecked_proofs
        if let Some(pos) = code.find("prechecked_proofs") {
            push_finding(
                findings,
                "RG011",
                file,
                line_no,
                pos + 1,
                line,
                "Build rule consumes `prechecked_proofs`, trusting external proof generation artifacts.".to_string(),
            );
        }
    }
}

fn strip_python_comment(line: &str) -> String {
    let mut in_single = false;
    let mut in_double = false;
    let mut out = String::with_capacity(line.len());
    for ch in line.chars() {
        match ch {
            '\'' if !in_double => {
                in_single = !in_single;
                out.push(ch);
            }
            '"' if !in_single => {
                in_double = !in_double;
                out.push(ch);
            }
            '#' if !in_single && !in_double => break,
            _ => out.push(ch),
        }
    }
    out
}

fn analyze_verdict_axioms(
    file: &str,
    raw: &str,
    metrics: &mut CrateMetrics,
    findings: &mut Vec<Finding>,
) {
    metrics.verdict_axiom_files += 1;
    for (i, line) in raw.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with("//") {
            continue;
        }
        metrics.axiom_count += 1;
        push_finding(
            findings,
            "RG007",
            file,
            i + 1,
            1,
            line,
            format!("Active axiom recorded in verdict artifact: `{trimmed}`."),
        );
    }
}
