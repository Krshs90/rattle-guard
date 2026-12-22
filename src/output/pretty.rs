use std::fmt::Write;

use crate::model::{AuditReport, Severity, TcbStatus};

pub fn render(report: &AuditReport, use_color: bool) -> String {
    let c = Palette::new(use_color);
    let mut out = String::new();

    let bar = score_bar(report.trust_score, 24);
    let status_color = match report.tcb_status {
        TcbStatus::VerifiedClean => c.green,
        TcbStatus::ReviewRequired => c.yellow,
        TcbStatus::UnverifiedOrCompromised => c.red,
    };

    let _ = writeln!(
        out,
        "{}╭──────────────────────────────────────────────────────────────╮{}",
        c.dim, c.reset
    );
    let _ = writeln!(
        out,
        "{}│{}  {}rattle-guard{} v{} — Rattle Formal Verification Auditor    {}│{}",
        c.dim, c.reset, c.bold, c.reset, report.tool_version, c.dim, c.reset
    );
    let _ = writeln!(
        out,
        "{}╰──────────────────────────────────────────────────────────────╯{}",
        c.dim, c.reset
    );
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "  {}Target:{}       {}",
        c.bold, c.reset, report.target
    );
    let _ = writeln!(
        out,
        "  {}Trust Score:{}  {}{}/100 ({}){}  {}",
        c.bold, c.reset, status_color, report.trust_score, report.grade, c.reset, bar
    );
    let _ = writeln!(
        out,
        "  {}TCB Verdict:{}  {}{}{}",
        c.bold, c.reset, status_color, report.tcb_status, c.reset
    );
    let _ = writeln!(out);

    // Telemetry Table
    let m = &report.metrics;
    let _ = writeln!(out, "  {}Crate Telemetry{}", c.bold, c.reset);
    let _ = writeln!(
        out,
        "  {}──────────────────────────────────────────────────────────────{}",
        c.dim, c.reset
    );
    let _ = writeln!(
        out,
        "  Files scanned     : {:<6} (.rt: {}, specs: {}, proofs: {}, bazel: {}, verdicts: {})",
        m.total_files(),
        m.rt_files,
        m.antt_spec_files,
        m.antt_proof_files,
        m.bazel_files,
        m.verdict_axiom_files
    );
    let _ = writeln!(
        out,
        "  Lines of code     : {:<6} (.rt: {}, specs: {}, proofs: {})",
        m.rt_lines + m.antt_spec_lines + m.antt_proof_lines,
        m.rt_lines,
        m.antt_spec_lines,
        m.antt_proof_lines
    );
    let _ = writeln!(
        out,
        "  Contract coverage : {:.1}% ({}/{} pub fn with `ensures`)",
        m.contract_coverage_pct(),
        m.ensures_count,
        m.pub_fn_count
    );
    let _ = writeln!(
        out,
        "  #[total] coverage : {:.1}% ({}/{} pub fn annotated `#[total]`)",
        m.total_coverage_pct(),
        m.total_count,
        m.pub_fn_count
    );
    let _ = writeln!(
        out,
        "  Risk surface      : unsafe={}, extern={}, axioms={}, holes={}, unproved={}",
        m.unsafe_count, m.extern_count, m.axiom_count, m.hole_count, m.unproved_targets
    );
    let _ = writeln!(out);

    // Severity summary
    let _ = writeln!(
        out,
        "  {}Findings ({} total):{}  {}CRIT: {}{}  {}HIGH: {}{}  {}MED: {}{}  {}LOW: {}{}  {}INFO: {}{}",
        c.bold,
        report.counts.total(),
        c.reset,
        c.red,
        report.counts.critical,
        c.reset,
        c.magenta,
        report.counts.high,
        c.reset,
        c.yellow,
        report.counts.medium,
        c.reset,
        c.cyan,
        report.counts.low,
        c.reset,
        c.dim,
        report.counts.info,
        c.reset
    );
    let _ = writeln!(
        out,
        "  {}──────────────────────────────────────────────────────────────{}",
        c.dim, c.reset
    );

    if report.findings.is_empty() {
        let _ = writeln!(
            out,
            "\n  {}✓ No TCB gaps, vacuous specs, axioms, or unproved targets found.{}",
            c.green, c.reset
        );
        return out;
    }

    let _ = writeln!(out);
    for f in &report.findings {
        let sev_color = match f.severity {
            Severity::Critical => c.red,
            Severity::High => c.magenta,
            Severity::Medium => c.yellow,
            Severity::Low => c.cyan,
            Severity::Info => c.dim,
        };
        let _ = writeln!(
            out,
            "  {}[{}]{} {}{}{} {} — {}:{}:{}",
            sev_color,
            f.severity.upper_str(),
            c.reset,
            c.bold,
            f.rule_id,
            c.reset,
            f.title,
            f.file,
            f.line,
            f.column
        );
        let _ = writeln!(out, "      {}", f.message);
        if !f.snippet.is_empty() {
            let _ = writeln!(out, "      {}│{} {}", c.dim, c.reset, f.snippet);
        }
        let _ = writeln!(out, "      {}fix:{} {}", c.dim, c.reset, f.remediation);
        let _ = writeln!(out);
    }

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
