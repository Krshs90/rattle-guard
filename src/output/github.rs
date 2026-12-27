use std::fmt::Write;

use crate::model::{AuditReport, Severity};
use crate::output::text::{workflow_data, workflow_property};

/// Workflow commands, which GitHub shows as annotations on the changed lines.
pub fn render(report: &AuditReport) -> String {
    let mut out = String::new();
    for f in &report.findings {
        let level = match f.severity {
            _ if f.allowed.is_some() => "notice",
            Severity::Critical | Severity::High => "error",
            Severity::Medium => "warning",
            Severity::Low | Severity::Info => "notice",
        };
        let _ = writeln!(
            out,
            "::{level} file={},line={},title={}::{} Fix: {}",
            workflow_property(&format!("{}{}", report.repo_prefix, f.file)),
            f.line,
            workflow_property(&format!("{} {}", f.rule_id, f.title)),
            workflow_data(&f.says()),
            workflow_data(f.remediation)
        );
    }
    for note in &report.notes {
        let _ = writeln!(out, "::notice title=rattle-guard::{}", workflow_data(note));
    }
    let _ = writeln!(
        out,
        "rattle-guard: {}, {}, {} finding(s)",
        report.full_text(),
        report.tcb_status,
        report.counts.total()
    );
    out
}
