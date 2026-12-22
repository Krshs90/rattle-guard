use std::fmt::Write;

use crate::model::AuditReport;

pub fn badge_url(report: &AuditReport) -> String {
    let label = "rattle--guard";
    let message = format!(
        "{}/100%20({})",
        report.trust_score,
        report.grade.replace('+', "%2B")
    );
    let color = report.tcb_status.badge_color();
    format!("https://img.shields.io/badge/{label}-{message}-{color}")
}

pub fn render(report: &AuditReport) -> String {
    let mut out = String::new();
    let m = &report.metrics;
    let c = &report.counts;

    let _ = writeln!(out, "## rattle-guard Audit Report");
    let _ = writeln!(out);
    let _ = writeln!(out, "![rattle-guard score]({})", badge_url(report));
    let _ = writeln!(out);
    let _ = writeln!(out, "- **Target:** `{}`", report.target);
    let _ = writeln!(
        out,
        "- **Trust Score:** **{}/100 ({})**",
        report.trust_score, report.grade
    );
    let _ = writeln!(out, "- **TCB Verdict:** `{}`", report.tcb_status);
    let _ = writeln!(out);
    let _ = writeln!(out, "### Telemetry");
    let _ = writeln!(out);
    let _ = writeln!(out, "| Metric | Value |");
    let _ = writeln!(out, "| :--- | :--- |");
    let _ = writeln!(out, "| Files Scanned | {} |", m.total_files());
    let _ = writeln!(
        out,
        "| Contract Coverage | {:.1}% ({}/{}) |",
        m.contract_coverage_pct(),
        m.ensures_count,
        m.pub_fn_count
    );
    let _ = writeln!(
        out,
        "| `#[total]` Coverage | {:.1}% ({}/{}) |",
        m.total_coverage_pct(),
        m.total_count,
        m.pub_fn_count
    );
    let _ = writeln!(out, "| `unsafe` Surface | {} |", m.unsafe_count);
    let _ = writeln!(out, "| `extern` FFI Boundaries | {} |", m.extern_count);
    let _ = writeln!(out, "| Axioms / Postulates | {} |", m.axiom_count);
    let _ = writeln!(out, "| Proof Holes / Stubs | {} |", m.hole_count);
    let _ = writeln!(out, "| Unproved Targets | {} |", m.unproved_targets);
    let _ = writeln!(out);

    let _ = writeln!(
        out,
        "### Findings ({} total: {} critical, {} high, {} medium, {} low, {} info)",
        c.total(),
        c.critical,
        c.high,
        c.medium,
        c.low,
        c.info
    );
    let _ = writeln!(out);

    if report.findings.is_empty() {
        let _ = writeln!(
            out,
            "No TCB gaps, vacuous specs, axioms, or unproved targets found."
        );
        return out;
    }

    let _ = writeln!(out, "| Severity | Rule | Location | Message |");
    let _ = writeln!(out, "| :--- | :--- | :--- | :--- |");
    for f in &report.findings {
        let msg = f.message.replace('|', "\\|");
        let _ = writeln!(
            out,
            "| **{}** | `{}` | `{}:{}` | {} |",
            f.severity.upper_str(),
            f.rule_id,
            f.file,
            f.line,
            msg
        );
    }

    out
}

pub fn render_svg_badge(report: &AuditReport) -> String {
    let label = "rattle-guard";
    let value = format!("{}/100 ({})", report.trust_score, report.grade);
    let hex_color = match report.tcb_status {
        crate::model::TcbStatus::VerifiedClean => "#22c55e",
        crate::model::TcbStatus::ReviewRequired => "#eab308",
        crate::model::TcbStatus::UnverifiedOrCompromised => "#ef4444",
    };
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="196" height="20" role="img" aria-label="{label}: {value}">
  <linearGradient id="s" x2="0" y2="100%">
    <stop offset="0" stop-color="#bbb" stop-opacity=".1"/>
    <stop offset="1" stop-opacity=".1"/>
  </linearGradient>
  <clipPath id="r"><rect width="196" height="20" rx="3" fill="#fff"/></clipPath>
  <g clip-path="url(#r)">
    <rect width="92" height="20" fill="#1e293b"/>
    <rect x="92" width="104" height="20" fill="{hex_color}"/>
    <rect width="196" height="20" fill="url(#s)"/>
  </g>
  <g fill="#fff" text-anchor="middle" font-family="Verdana,Geneva,DejaVu Sans,sans-serif" font-size="11">
    <text x="46" y="14">{label}</text>
    <text x="144" y="14">{value}</text>
  </g>
</svg>"##
    )
}
