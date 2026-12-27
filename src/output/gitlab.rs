use crate::baseline::fingerprint;
use crate::model::{AuditReport, Severity};
use crate::output::json::escape_json;
use std::collections::HashMap;

/// GitLab's Code Quality report, which it shows on a merge request's changes.
pub fn render(report: &AuditReport) -> String {
    let mut seen: HashMap<String, usize> = HashMap::new();
    let items: Vec<String> = report
        .findings
        .iter()
        .map(|f| {
            let severity = match f.severity {
                _ if f.allowed.is_some() => "info",
                Severity::Critical => "blocker",
                Severity::High => "critical",
                Severity::Medium => "major",
                Severity::Low => "minor",
                Severity::Info => "info",
            };
            // GitLab drops all but one of those that share a fingerprint.
            let print = fingerprint(f);
            let nth = seen.entry(print.clone()).or_default();
            *nth += 1;
            format!(
                "  {{\"description\": \"{}\", \"check_name\": \"{}\", \"fingerprint\": \"{}\", \"severity\": \"{severity}\", \
                 \"location\": {{\"path\": \"{}\", \"lines\": {{\"begin\": {}}}}}}}",
                escape_json(&format!("{}: {}", f.title, f.says())),
                f.rule_id,
                escape_json(&format!("{print} {nth}")),
                escape_json(&format!("{}{}", report.repo_prefix, f.file)),
                f.line
            )
        })
        .collect();
    format!("[\n{}\n]\n", items.join(",\n"))
}
