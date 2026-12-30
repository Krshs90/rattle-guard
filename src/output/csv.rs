use std::fmt::Write;

use crate::model::AuditReport;
use crate::output::text::visible;

const HEADER: &str = "rule_id,severity,category,file,line,column,message,snippet";

/// Escapes a single CSV field according to RFC 4180 and neutralizes formula
/// prefixes that Excel or Sheets could execute.
fn escape_csv(value: &str) -> String {
    let formula = value.starts_with(['=', '+', '-', '@', '\t']);
    let needs_quote = value.contains([',', '"', '\r', '\n']);
    if !formula && !needs_quote {
        return value.to_string();
    }
    let mut out = String::with_capacity(value.len() + usize::from(formula) + 2);
    if needs_quote {
        out.push('"');
    }
    if formula {
        out.push('\'');
    }
    for ch in value.chars() {
        if needs_quote && ch == '"' {
            out.push('"');
        }
        out.push(ch);
    }
    if needs_quote {
        out.push('"');
    }
    out
}

/// Makes scanned text safe for display and CSV cells.
fn safe_cell(value: &str) -> String {
    let shown = visible(value);
    if value.starts_with('\t') {
        escape_csv(&format!("'{shown}"))
    } else {
        escape_csv(&shown)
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
            safe_cell(&file),
            f.line,
            f.column,
            safe_cell(&f.says()),
            safe_cell(&f.snippet),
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

    #[test]
    fn neutralizes_formula_prefixes_and_hidden_text() {
        assert_eq!(escape_csv("=1+2.rt"), "'=1+2.rt");
        assert_eq!(escape_csv("+1"), "'+1");
        assert_eq!(escape_csv("-1"), "'-1");
        assert_eq!(escape_csv("@SUM(A1)"), "'@SUM(A1)");
        assert_eq!(escape_csv("\tcmd"), "'\tcmd");
        assert_eq!(escape_csv("=a,\"b\""), "\"'=a,\"\"b\"\"\"");
        assert_eq!(safe_cell("a\u{202E}b"), "a\\u{202e}b");
        assert_eq!(safe_cell("\t=1+2"), "' =1+2");
    }
}
