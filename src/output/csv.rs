use std::fmt::Write;

use crate::model::AuditReport;

const HEADER: &str = "rule_id,severity,category,file,line,column,message,snippet";

/// Escapes a single CSV field according to RFC 4180.
fn escape_csv(value: &str) -> String {
    if value.contains([',', '"', '\r', '\n']) {
        let mut out = String::with_capacity(value.len() + 2);
        out.push('"');
        for ch in value.chars() {
            if ch == '"' {
                out.push('"');
            }
            out.push(ch);
        }
        out.push('"');
        out
    } else {
        value.to_string()
    }
}

/// Renders findings as RFC 4180 CSV rows for spreadsheets, BI tools, and CI scripts.
pub fn render(report: &AuditReport) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "{HEADER}");
    for f in &report.findings {
        let file = format!("{}{}", report.repo_prefix, f.file);
        let _ = writeln!(
            out,
            "{},{},{},{},{},{},{},{}",
            escape_csv(f.rule_id),
            escape_csv(f.severity.as_str()),
            escape_csv(f.category.as_str()),
            escape_csv(&file),
            f.line,
            f.column,
            escape_csv(&f.says()),
            escape_csv(&f.snippet),
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_rfc4180_special_characters() {
        assert_eq!(escape_csv("plain"), "plain");
        assert_eq!(escape_csv("a, b"), "\"a, b\"");
        assert_eq!(escape_csv("say \"hi\""), "\"say \"\"hi\"\"\"");
        assert_eq!(escape_csv("line1\nline2"), "\"line1\nline2\"");
        assert_eq!(escape_csv("line1\r\nline2"), "\"line1\r\nline2\"");
        assert_eq!(escape_csv("a,\"b\"\nc"), "\"a,\"\"b\"\"\nc\"");
    }
}
