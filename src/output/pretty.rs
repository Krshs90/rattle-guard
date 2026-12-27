use std::collections::HashMap;
use std::fmt::Write;

use crate::digest;
use crate::model::{AuditReport, Severity, TcbStatus};
use crate::output::text::{visible, wrap};

/// How many findings of one rule to print before only counting the rest.
const MAX_PER_RULE: usize = 10;

/// Findings first and the verdict last, where a terminal leaves it in view.
/// The longest line of a message, in characters.
const WIDTH: usize = 98;

pub fn render(report: &AuditReport, use_color: bool, show_all: bool) -> String {
    let c = Palette::new(use_color);
    let mut out = String::new();
    for (i, line) in report.unread_lines().iter().enumerate() {
        let (color, indent) = if i == 0 { (c.red, "\n") } else { ("", "  ") };
        let _ = writeln!(out, "{indent}{color}{}{}", visible(line), c.reset);
    }
    let _ = writeln!(
        out,
        "\n{}rattle-guard{} {} {}{}{}\n",
        c.bold,
        c.reset,
        report.tool_version,
        c.dim,
        visible(&report.target),
        c.reset
    );

    let mut totals: HashMap<&str, usize> = HashMap::new();
    for f in &report.findings {
        *totals.entry(f.rule_id).or_default() += 1;
    }
    let mut shown: HashMap<&str, usize> = HashMap::new();
    let mut hidden = 0usize;
    for f in &report.findings {
        let nth = shown.entry(f.rule_id).or_default();
        *nth += 1;
        if !show_all && *nth > MAX_PER_RULE {
            hidden += 1;
            if *nth == totals[f.rule_id] {
                let _ = writeln!(
                    out,
                    "  {}… and {} more of {}{}\n",
                    c.dim,
                    *nth - MAX_PER_RULE,
                    f.rule_id,
                    c.reset
                );
            }
            continue;
        }
        let color = match f.severity {
            Severity::Critical => c.red,
            Severity::High => c.magenta,
            Severity::Medium => c.yellow,
            Severity::Low => c.cyan,
            Severity::Info => c.dim,
        };
        let _ = writeln!(
            out,
            "  {color}{:<8}{} {}{}{} {}  {}{}:{}:{}  {}{}",
            f.severity.upper_str(),
            c.reset,
            c.bold,
            f.rule_id,
            c.reset,
            f.title,
            c.dim,
            visible(&f.file),
            f.line,
            f.column,
            f.sure().as_str(),
            c.reset
        );
        if !f.snippet.is_empty() {
            let _ = writeln!(out, "  {color}│{} {}", c.reset, visible(&f.snippet));
        }
        let _ = writeln!(out, "  {}", wrap(&visible(&f.message), WIDTH, "  "));
        if let Some(proof) = f.proof() {
            let _ = writeln!(out, "  {}{proof}{}", c.green, c.reset);
        }
        if let Some(why) = &f.allowed {
            let said = format!("Allowed by a comment in the code: {}", visible(why));
            let _ = writeln!(out, "  {}", wrap(&said, WIDTH, "  "));
            let _ = writeln!(out);
            continue;
        }
        let fix = wrap(&format!("Fix: {}", f.remediation), WIDTH, "  ");
        let _ = writeln!(out, "  {}{fix}{}\n", c.dim, c.reset);
    }

    let first = digest::first(&report.findings);
    if report.findings.len() > 3 && !first.is_empty() {
        let _ = writeln!(out, "{}Read first{}", c.bold, c.reset);
        for (i, (f, why)) in first.iter().enumerate() {
            let _ = writeln!(
                out,
                "  {}. {}:{}  {}{}{}\n     {why}",
                i + 1,
                visible(&f.file),
                f.line,
                c.dim,
                f.rule_id,
                c.reset
            );
        }
        let _ = writeln!(out);
    }

    let status_color = match report.tcb_status {
        TcbStatus::NoFindings | TcbStatus::MinorFindings => c.green,
        TcbStatus::NotEnoughData => c.dim,
        TcbStatus::ReviewRequired => c.yellow,
        TcbStatus::UnverifiedOrCompromised | TcbStatus::NotParsed => c.red,
    };
    let _ = writeln!(out, "{}{}{}", c.dim, "─".repeat(72), c.reset);
    let _ = writeln!(
        out,
        "{status_color}{}{}  {}  {status_color}{}{}",
        report.score_text(),
        c.reset,
        score_bar(report.trust_score, 24),
        report.tcb_status,
        c.reset
    );
    let n = &report.counts;
    let _ = writeln!(
        out,
        "{} critical, {} high, {} medium, {} low, {} info",
        n.critical, n.high, n.medium, n.low, n.info
    );
    let m = &report.metrics;
    let _ = writeln!(
        out,
        "{} file(s). {} of {} public functions have a contract{}, and {} are total.",
        m.total_files(),
        m.ensures_count,
        m.pub_fn_count,
        m.covered()
            .map_or(String::new(), |covered| format!(" ({covered}% covered)")),
        m.total_count
    );
    if hidden > 0 {
        let _ = writeln!(
            out,
            "{hidden} repeated finding(s) not shown. Use --all to see them."
        );
    }
    for note in &report.notes {
        let _ = writeln!(out, "{}Note: {}{}", c.yellow, visible(note), c.reset);
    }
    if let Some(why) = report.not_scored() {
        let _ = writeln!(out, "{why}");
    } else if report.findings.is_empty() {
        let _ = writeln!(
            out,
            "No findings. This is a text scan, so still review the contracts and run the proofs."
        );
    }
    let _ = writeln!(out);
    out
}

fn score_bar(score: u32, width: usize) -> String {
    let filled = ((score as usize) * width) / 100;
    let empty = width.saturating_sub(filled);
    format!("[{}{}]", "█".repeat(filled), "░".repeat(empty))
}

struct Palette {
    reset: &'static str,
    bold: &'static str,
    dim: &'static str,
    red: &'static str,
    green: &'static str,
    yellow: &'static str,
    magenta: &'static str,
    cyan: &'static str,
}

impl Palette {
    fn new(enabled: bool) -> Self {
        if enabled {
            Self {
                reset: "\x1b[0m",
                bold: "\x1b[1m",
                dim: "\x1b[2m",
                red: "\x1b[31;1m",
                green: "\x1b[32;1m",
                yellow: "\x1b[33;1m",
                magenta: "\x1b[35;1m",
                cyan: "\x1b[36m",
            }
        } else {
            Self {
                reset: "",
                bold: "",
                dim: "",
                red: "",
                green: "",
                yellow: "",
                magenta: "",
                cyan: "",
            }
        }
    }
}
