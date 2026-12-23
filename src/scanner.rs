use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::expr::{eval_truth, is_redundant_unsigned_bound, split_conjuncts, Truth};
use crate::model::{AuditReport, CrateMetrics, Finding, SeverityCounts};
use crate::rules::rule_by_id;
use crate::scoring::compute_score;

pub const TOOL_VERSION: &str = env!("CARGO_PKG_VERSION");

const SKIP_DIRS: &[&str] = &[".git", "target", "node_modules", ".cargo", "__pycache__"];
const MAX_DEPTH: usize = 64;
const MAX_FILE_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Debug, Clone, Default)]
pub struct ScanOptions {
    pub ignore_prefixes: Vec<String>,
    pub disable_rules: Vec<String>,
    pub only_files: Option<HashSet<String>>,
    pub diff_base: Option<String>,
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
            if let Some(ref base_ref) = opts.diff_base {
                if let Some(old_content) = git_show_file(&base_dir, base_ref, &rel) {
                    check_contract_regressions(&rel, &old_content, &content, &mut findings);
                }
            }
        } else if ext == "antt" {
            let content = read_text_lossy(path)?;
            analyze_antt(&rel, &content, &mut metrics, &mut findings);
        } else if file_name == "BUILD.bazel"
            || file_name == "BUILD"
            || ext == "bzl"
            || file_name.ends_with(".bazelrc")
        {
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

fn unsigned_type_max(ty: &str) -> Option<Option<u128>> {
    match ty.trim() {
        "u8" => Some(Some(u8::MAX as u128)),
        "u16" => Some(Some(u16::MAX as u128)),
        "u32" => Some(Some(u32::MAX as u128)),
        "u64" => Some(Some(u64::MAX as u128)),
        "u128" => Some(Some(u128::MAX)),
        "usize" => Some(None),
        _ => None,
    }
}

struct FnSig {
    name: String,
    has_mut_param: bool,
    unsigned_params: Vec<(String, Option<u128>)>,
    return_type: Option<String>,
    requires_bodies: Vec<String>,
    ensures_bodies: Vec<(usize, String)>,
}

fn split_top_level_commas(s: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0usize;
    let mut depth = 0i32;
    for (i, ch) in s.char_indices() {
        match ch {
            '(' | '[' | '{' | '<' => depth += 1,
            ')' | ']' | '}' | '>' => depth = (depth - 1).max(0),
            ',' if depth == 0 => {
                parts.push(&s[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&s[start..]);
    parts
}

fn parse_fn_header_sig(clean_lines: &[&str], fn_line: usize) -> FnSig {
    let name = extract_fn_name(clean_lines[fn_line]).unwrap_or_else(|| "<unnamed>".to_string());
    let mut header = String::new();
    let mut paren_depth = 0i32;
    let mut saw_open_paren = false;
    let mut after_params = String::new();
    let mut params_str = String::new();
    let mut capturing_params = false;
    let mut params_done = false;

    let mut requires_bodies = Vec::new();
    let mut ensures_bodies = Vec::new();

    for (offset, line) in clean_lines[fn_line..].iter().take(24).enumerate() {
        let abs_line = fn_line + offset;
        if offset > 0 && (is_pub_fn_line(line) || find_word(line, "fn").is_some()) {
            break;
        }
        if let Some(body) = extract_clause_body(clean_lines, abs_line, "requires") {
            requires_bodies.push(body);
        }
        if let Some(body) = extract_clause_body(clean_lines, abs_line, "ensures") {
            ensures_bodies.push((abs_line, body));
        }

        if offset > 0 {
            header.push(' ');
        }
        header.push_str(line);

        let mut hit_body = false;
        for ch in line.chars() {
            if !params_done {
                if ch == '(' {
                    if !saw_open_paren {
                        saw_open_paren = true;
                        capturing_params = true;
                    } else {
                        params_str.push(ch);
                    }
                    paren_depth += 1;
                } else if ch == ')' && saw_open_paren {
                    paren_depth = (paren_depth - 1).max(0);
                    if paren_depth == 0 {
                        capturing_params = false;
                        params_done = true;
                    } else {
                        params_str.push(ch);
                    }
                } else if capturing_params {
                    params_str.push(ch);
                }
            } else if ch == '{' {
                let before_brace = line.split('{').next().unwrap_or("");
                if find_word(before_brace, "requires").is_none()
                    && find_word(before_brace, "ensures").is_none()
                    && find_word(before_brace, "panics_only_if").is_none()
                {
                    hit_body = true;
                    break;
                }
            } else if ch == ';' && offset > 0 {
                hit_body = true;
                break;
            } else {
                after_params.push(ch);
            }
        }
        if hit_body {
            break;
        }
    }

    let mut has_mut_param = false;
    let mut unsigned_params = Vec::new();
    for raw_param in split_top_level_commas(&params_str) {
        let p = raw_param.trim();
        if p.is_empty() {
            continue;
        }
        if p.contains("&mut") {
            has_mut_param = true;
        }
        if let Some((lhs, rhs)) = p.split_once(':') {
            let pname = lhs.trim().trim_start_matches("mut ").trim().to_string();
            let pty = rhs.trim().trim_start_matches('&').trim();
            if let Some(max_opt) = unsigned_type_max(pty) {
                if !pname.is_empty() {
                    unsigned_params.push((pname, max_opt));
                }
            }
        }
    }

    let return_type = after_params.find("->").map(|idx| {
        let rest = &after_params[idx + 2..];
        let trimmed = rest.trim();
        let cut = trimmed.find(['{', ';', '\n']).unwrap_or(trimmed.len());
        let mut r = trimmed[..cut].trim();
        for kw in ["where", "requires", "ensures", "panics_only_if"] {
            if let Some(kidx) = find_word(r, kw) {
                r = r[..kidx].trim();
            }
        }
        r.to_string()
    });

    FnSig {
        name,
        has_mut_param,
        unsigned_params,
        return_type,
        requires_bodies,
        ensures_bodies,
    }
}

fn git_show_file(target_dir: &Path, base_ref: &str, rel_path: &str) -> Option<String> {
    let dir = if target_dir.is_dir() {
        target_dir
    } else {
        target_dir.parent().unwrap_or_else(|| Path::new("."))
    };
    let spec = format!("{base_ref}:{rel_path}");
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["show", &spec])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

struct FnContract {
    name: String,
    line: usize,
    has_total: bool,
    reqs: Vec<String>,
    enss: Vec<String>,
}

fn collect_pub_fn_contracts(raw: &str) -> Vec<FnContract> {
    let clean = strip_c_style_comments_and_strings(raw);
    let clean_lines: Vec<&str> = clean.lines().collect();
    let file_is_total = clean_lines.iter().any(|l| {
        let t = l.trim();
        t == "#![total]" || t.starts_with("#![total]")
    });
    let mut out = Vec::new();
    for (i, line) in clean_lines.iter().enumerate() {
        if !is_pub_fn_line(line) {
            continue;
        }
        let sig = parse_fn_header_sig(&clean_lines, i);
        let has_total =
            file_is_total || (i.saturating_sub(4)..=i).any(|k| clean_lines[k].contains("#[total]"));
        let reqs: Vec<String> = sig
            .requires_bodies
            .into_iter()
            .flat_map(|b| split_conjuncts(&b))
            .collect();
        let enss: Vec<String> = sig
            .ensures_bodies
            .into_iter()
            .flat_map(|(_, b)| split_conjuncts(&b))
            .collect();
        out.push(FnContract {
            name: sig.name,
            line: i + 1,
            has_total,
            reqs,
            enss,
        });
    }
    out
}

fn check_contract_regressions(
    file: &str,
    old_raw: &str,
    new_raw: &str,
    findings: &mut Vec<Finding>,
) {
    let old_fns = collect_pub_fn_contracts(old_raw);
    let new_fns = collect_pub_fn_contracts(new_raw);
    let new_lines: Vec<&str> = new_raw.lines().collect();

    for old_fn in old_fns {
        let Some(new_fn) = new_fns.iter().find(|n| n.name == old_fn.name) else {
            continue;
        };
        let name = &old_fn.name;
        let new_line = new_fn.line;
        let snippet = new_lines
            .get(new_line.saturating_sub(1))
            .copied()
            .unwrap_or("");

        if old_fn.has_total && !new_fn.has_total {
            push_finding(
                findings,
                "RG015",
                file,
                new_line,
                1,
                snippet,
                format!("Public function `{name}` removed `#[total]` compared to diff base."),
            );
        }

        if !old_fn.enss.is_empty() && new_fn.enss.is_empty() {
            push_finding(
                findings,
                "RG015",
                file,
                new_line,
                1,
                snippet,
                format!("Public function `{name}` removed its `ensures` postcondition compared to diff base."),
            );
        } else if old_fn.enss.len() > new_fn.enss.len() {
            let dropped: Vec<&str> = old_fn
                .enss
                .iter()
                .filter(|c| !new_fn.enss.contains(c))
                .map(String::as_str)
                .collect();
            if !dropped.is_empty() {
                push_finding(
                    findings,
                    "RG015",
                    file,
                    new_line,
                    1,
                    snippet,
                    format!(
                        "Public function `{name}` dropped `ensures` conjunct(s) compared to diff base: `{}`.",
                        dropped.join(" && ")
                    ),
                );
            }
        }

        let added_reqs: Vec<&str> = new_fn
            .reqs
            .iter()
            .filter(|c| !old_fn.reqs.contains(c))
            .map(String::as_str)
            .collect();
        if !added_reqs.is_empty() {
            push_finding(
                findings,
                "RG015",
                file,
                new_line,
                1,
                snippet,
                format!(
                    "Public function `{name}` strengthened precondition (`requires`) compared to diff base: `{}`.",
                    added_reqs.join(" && ")
                ),
            );
        }
    }
}

fn is_vacuous_ensures(body: &str, unsigned_vars: &[(String, Option<u128>)]) -> bool {
    eval_truth(body, unsigned_vars) == Truth::AlwaysTrue
}

fn is_contradictory_requires(body: &str, unsigned_vars: &[(String, Option<u128>)]) -> bool {
    eval_truth(body, unsigned_vars) == Truth::AlwaysFalse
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

    let file_is_total = clean_lines.iter().any(|l| {
        let t = l.trim();
        t == "#![total]" || t.starts_with("#![total]")
    });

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

    let mut current_unsigned_vars: Vec<(String, Option<u128>)> = Vec::new();
    let mut fn_sig_end = 0usize;

    for (i, line) in clean_lines.iter().enumerate() {
        let line_no = i + 1;
        let raw_line = raw_lines.get(i).copied().unwrap_or("");

        if i > fn_sig_end {
            current_unsigned_vars.clear();
        }
        if is_pub_fn_line(line) || find_word(line, "fn").is_some() {
            let sig = parse_fn_header_sig(&clean_lines, i);
            current_unsigned_vars = sig.unsigned_params;
            if let Some(ref rt) = sig.return_type {
                if let Some(max_opt) = unsigned_type_max(rt) {
                    current_unsigned_vars.push(("result".to_string(), max_opt));
                }
            }
            fn_sig_end = i + 16;
        }

        if let Some(body) = extract_clause_body(&clean_lines, i, "panics_only_if") {
            if is_vacuous_ensures(&body, &current_unsigned_vars) {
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

        if let Some(body) = extract_clause_body(&clean_lines, i, "ensures") {
            if is_vacuous_ensures(&body, &current_unsigned_vars) {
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

        if let Some(body) = extract_clause_body(&clean_lines, i, "requires") {
            if is_contradictory_requires(&body, &current_unsigned_vars) {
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
                let sig = parse_fn_header_sig(&clean_lines, i);
                let mut fn_unsigned = sig.unsigned_params.clone();
                let ret_unsigned = sig.return_type.as_deref().and_then(unsigned_type_max);
                if let Some(max_opt) = ret_unsigned {
                    fn_unsigned.push(("result".to_string(), max_opt));
                }
                let non_vacuous_bodies: Vec<(usize, String)> = sig
                    .ensures_bodies
                    .iter()
                    .filter(|(_, b)| !is_vacuous_ensures(b, &fn_unsigned))
                    .cloned()
                    .collect();
                if !non_vacuous_bodies.is_empty() {
                    if let Some(ref rt) = sig.return_type {
                        if !rt.is_empty() && rt != "()" && !sig.has_mut_param {
                            let mentions_result = non_vacuous_bodies
                                .iter()
                                .any(|(_, b)| find_word(b, "result").is_some());
                            if !mentions_result {
                                let (eline, _) = non_vacuous_bodies[0];
                                push_finding(
                                    findings,
                                    "RG014",
                                    file,
                                    eline + 1,
                                    1,
                                    raw_lines.get(eline).copied().unwrap_or(raw_line),
                                    format!("Pure public function `{fn_name}` returns `{rt}`, but its `ensures` contract never references `result`."),
                                );
                            }
                        }
                    }
                    if let Some(max_opt) = ret_unsigned {
                        for (eline, body) in &non_vacuous_bodies {
                            if is_redundant_unsigned_bound(body, "result", max_opt) {
                                push_finding(
                                    findings,
                                    "RG016",
                                    file,
                                    eline + 1,
                                    1,
                                    raw_lines.get(*eline).copied().unwrap_or(raw_line),
                                    format!("Postcondition `ensures {{ {body} }}` only states bounds already guaranteed by unsigned return type."),
                                );
                            }
                        }
                    }
                }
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

        for ch in line.chars() {
            match ch {
                '(' => paren_depth += 1,
                ')' => paren_depth = (paren_depth - 1).max(0),
                '{' if paren_depth == 0 => {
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

        let code = strip_python_comment(line);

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
