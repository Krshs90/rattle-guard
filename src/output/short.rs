use crate::model::AuditReport;
use crate::output::text::visible;
use std::fmt::Write;

/// A line for each finding, as compilers print them, so that editors can jump
/// to each one.
pub fn render(report: &AuditReport) -> String {
    let mut out = String::new();
    for f in &report.findings {
        let _ = writeln!(
            out,
            "{}:{}:{}: {}: {}: {}",
            visible(&f.file),
            f.line,
            f.column,
            f.severity.as_str(),
            f.rule_id,
            visible(&f.says())
        );
    }
    out
}
