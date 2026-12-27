use std::fmt::Write;

use crate::digest;
use crate::model::AuditReport;
use crate::output::text::{markdown, markdown_code};

/// GitHub drops a job summary over 1 MB, so a long table stops early.
const MAX_ROWS: usize = 1000;

pub fn badge_url(report: &AuditReport) -> String {
    let label = "rattle--guard";
    let message = report
        .full_text()
        .replace('%', "%25")
        .replace(' ', "%20")
        .replace('+', "%2B")
        .replace('/', "%2F");
    let color = report.badge_color();
    format!("https://img.shields.io/badge/{label}-{message}-{color}")
}

/// The same with the day, for a badge that nothing keeps up to date.
pub fn dated_badge_url(report: &AuditReport) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let day = day_of(now.map_or(0, |d| d.as_secs()) / 86_400);
    let color = report.badge_color();
    let url = badge_url(report);
    let is_partial = report.notes.iter().any(|n| n.starts_with("The settings "));
    let less = if is_partial {
        ",%20some%20left%20out"
    } else {
        ""
    };
    let url = url.strip_suffix(&format!("-{color}")).unwrap_or(&url);
    format!("{url}{less}%20on%20{}-{color}", day.replace('-', "--"))
}

/// The date that is this many days after 1970-01-01.
pub fn day_of(days: u64) -> String {
    // Counted in eras of 400 years, from a March, so that leap days come last.
    let days = days + 719_468;
    let era = days / 146_097;
    let of_era = days % 146_097;
    let year = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let shifted = (5 * of_year + 2) / 153;
    let day = of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 {
        shifted + 3
    } else {
        shifted - 9
    };
    let year = year + era * 400 + u64::from(month <= 2);
    format!("{year}-{month:02}-{day:02}")
}

pub fn render(report: &AuditReport) -> String {
    let mut out = String::new();
    let m = &report.metrics;
    let c = &report.counts;

    let _ = writeln!(out, "## rattle-guard Audit Report");
    let _ = writeln!(out);
    let unread = report.unread_lines();
    if let Some((what, files)) = unread.split_first() {
        let _ = writeln!(out, "**{what}**\n");
        for file in files {
            let _ = writeln!(out, "- {}", markdown_code(file));
        }
        let _ = writeln!(out);
    }
    let _ = writeln!(out, "![rattle-guard score]({})", badge_url(report));
    let _ = writeln!(out);
    let _ = writeln!(out, "- **Target:** {}", markdown_code(&report.target));
    let _ = writeln!(out, "- **Score:** **{}**", report.full_text());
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

    for note in &report.notes {
        let _ = writeln!(out, "> {}\n", markdown(note));
    }

    if let Some(why) = report.not_scored() {
        let _ = writeln!(out, "{why}\n");
    } else if report.findings.is_empty() {
        let _ = writeln!(
            out,
            "No findings. This is a text scan, so still review the contracts and run the proofs."
        );
        return out;
    }

    if report.findings.is_empty() {
        return out;
    }
    // With a handful, the table is short enough to read.
    if report.findings.len() > 3 {
        let first = digest::first(&report.findings);
        for (i, (f, why)) in first.iter().enumerate() {
            if i == 0 {
                let _ = writeln!(out, "**Read first**\n");
            }
            let place = markdown_code(&format!("{}:{}", f.file, f.line));
            let _ = writeln!(out, "{}. {place} `{}`: {why}.", i + 1, f.rule_id);
        }
        let _ = writeln!(out);
    }
    let _ = writeln!(out, "| Severity | Rule | Location | Message |");
    let _ = writeln!(out, "| :--- | :--- | :--- | :--- |");
    for f in report.findings.iter().take(MAX_ROWS) {
        let _ = writeln!(
            out,
            "| **{}**, {} | `{}` | {} | {} |",
            f.severity.upper_str(),
            f.sure().as_str(),
            f.rule_id,
            markdown_code(&format!("{}:{}", f.file, f.line)),
            markdown(&f.says())
        );
    }
    if report.findings.len() > MAX_ROWS {
        let _ = writeln!(
            out,
            "\nThis shows the first {MAX_ROWS} of {} findings, the most severe first.",
            report.findings.len()
        );
    }

    out
}

pub fn render_svg_badge(report: &AuditReport) -> String {
    let label = "rattle-guard";
    let value = report.full_text();
    let hex_color = report.hex_color();
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="264" height="20" role="img" aria-label="{label}: {value}">
  <linearGradient id="s" x2="0" y2="100%">
    <stop offset="0" stop-color="#bbb" stop-opacity=".1"/>
    <stop offset="1" stop-opacity=".1"/>
  </linearGradient>
  <clipPath id="r"><rect width="264" height="20" rx="3" fill="#fff"/></clipPath>
  <g clip-path="url(#r)">
    <rect width="92" height="20" fill="#1e293b"/>
    <rect x="92" width="172" height="20" fill="{hex_color}"/>
    <rect width="264" height="20" fill="url(#s)"/>
  </g>
  <g fill="#fff" text-anchor="middle" font-family="Verdana,Geneva,DejaVu Sans,sans-serif" font-size="11">
    <text x="46" y="14">{label}</text>
    <text x="178" y="14">{value}</text>
  </g>
</svg>"##
    )
}

#[cfg(test)]
mod tests {
    use super::day_of;

    #[test]
    fn knows_the_day() {
        for (days, date) in [
            (0, "1970-01-01"),
            (11_016, "2000-02-29"),
            (20_812, "2026-12-25"),
            (21_244, "2028-03-01"),
            (47_541, "2100-03-01"),
        ] {
            assert_eq!(day_of(days), date);
        }
    }
}
