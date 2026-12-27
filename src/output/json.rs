use std::fmt::Write;

use crate::digest;
use crate::model::AuditReport;
use crate::output::text::acts;

pub fn escape_json(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            // JSON lets most of these through, and a terminal that shows the report acts on them.
            c if acts(c) => {
                for unit in c.encode_utf16(&mut [0; 2]) {
                    let _ = write!(out, "\\u{unit:04x}");
                }
            }
            c => out.push(c),
        }
    }
    out
}

pub fn render(report: &AuditReport) -> String {
    let mut out = String::new();
    let m = &report.metrics;
    let c = &report.counts;

    let _ = writeln!(out, "{{");
    let _ = writeln!(out, "  \"tool\": \"rattle-guard\",");
    let _ = writeln!(
        out,
        "  \"version\": \"{}\",",
        escape_json(report.tool_version)
    );
    let _ = writeln!(out, "  \"target\": \"{}\",", escape_json(&report.target));
    let score = if report.scored {
        report.trust_score.to_string()
    } else {
        "null".to_string()
    };
    let _ = writeln!(out, "  \"trust_score\": {score},");
    let covered = m.covered().map_or("null".to_string(), |c| c.to_string());
    let _ = writeln!(out, "  \"covered_pct\": {covered},");
    let _ = writeln!(out, "  \"grade\": \"{}\",", escape_json(report.grade));
    let _ = writeln!(out, "  \"tcb_status\": \"{}\",", report.tcb_status.as_str());
    let files: Vec<String> = report
        .not_parsed()
        .iter()
        .map(|f| format!("\"{}\"", escape_json(f)))
        .collect();
    let _ = writeln!(out, "  \"not_parsed\": [{}],", files.join(", "));
    let _ = writeln!(
        out,
        "  \"summary\": {{ \"total\": {}, \"critical\": {}, \"high\": {}, \"medium\": {}, \"low\": {}, \"info\": {} }},",
        c.total(),
        c.critical,
        c.high,
        c.medium,
        c.low,
        c.info
    );
    let _ = writeln!(out, "  \"metrics\": {{");
    let _ = writeln!(out, "    \"rt_files\": {},", m.rt_files);
    let _ = writeln!(out, "    \"rt_lines\": {},", m.rt_lines);
    let _ = writeln!(out, "    \"antt_spec_files\": {},", m.antt_spec_files);
    let _ = writeln!(out, "    \"antt_spec_lines\": {},", m.antt_spec_lines);
    let _ = writeln!(out, "    \"antt_proof_files\": {},", m.antt_proof_files);
    let _ = writeln!(out, "    \"antt_proof_lines\": {},", m.antt_proof_lines);
    let _ = writeln!(out, "    \"bazel_files\": {},", m.bazel_files);
    let _ = writeln!(
        out,
        "    \"verdict_axiom_files\": {},",
        m.verdict_axiom_files
    );
    let _ = writeln!(out, "    \"fn_count\": {},", m.fn_count);
    let _ = writeln!(out, "    \"pub_fn_count\": {},", m.pub_fn_count);
    let _ = writeln!(out, "    \"ensures_count\": {},", m.ensures_count);
    let _ = writeln!(out, "    \"total_count\": {},", m.total_count);
    let _ = writeln!(
        out,
        "    \"contract_coverage_pct\": {:.1},",
        m.contract_coverage_pct()
    );
    let _ = writeln!(
        out,
        "    \"total_coverage_pct\": {:.1},",
        m.total_coverage_pct()
    );
    let _ = writeln!(out, "    \"unsafe_count\": {},", m.unsafe_count);
    let _ = writeln!(out, "    \"extern_count\": {},", m.extern_count);
    let _ = writeln!(out, "    \"axiom_count\": {},", m.axiom_count);
    let _ = writeln!(out, "    \"hole_count\": {},", m.hole_count);
    let _ = writeln!(out, "    \"unproved_targets\": {}", m.unproved_targets);
    let _ = writeln!(out, "  }},");
    let notes: Vec<String> = report
        .notes
        .iter()
        .map(|n| format!("\"{}\"", escape_json(n)))
        .collect();
    let _ = writeln!(out, "  \"notes\": [{}],", notes.join(", "));
    let first: Vec<String> = digest::first(&report.findings)
        .iter()
        .map(|(f, why)| {
            format!(
                "{{ \"rule\": \"{}\", \"file\": \"{}\", \"line\": {}, \"why\": \"{}\" }}",
                f.rule_id,
                escape_json(&f.file),
                f.line,
                escape_json(why)
            )
        })
        .collect();
    let _ = writeln!(out, "  \"read_first\": [{}],", first.join(", "));
    let _ = writeln!(out, "  \"findings\": [");
    for (idx, f) in report.findings.iter().enumerate() {
        let comma = if idx + 1 < report.findings.len() {
            ","
        } else {
            ""
        };
        let _ = writeln!(out, "    {{");
        let _ = writeln!(out, "      \"rule_id\": \"{}\",", f.rule_id);
        let _ = writeln!(out, "      \"severity\": \"{}\",", f.severity.as_str());
        let _ = writeln!(out, "      \"confidence\": \"{}\",", f.sure().as_str());
        let _ = writeln!(
            out,
            "      \"category\": \"{}\",",
            escape_json(f.category.as_str())
        );
        let _ = writeln!(out, "      \"title\": \"{}\",", escape_json(f.title));
        let _ = writeln!(out, "      \"file\": \"{}\",", escape_json(&f.file));
        let _ = writeln!(out, "      \"line\": {},", f.line);
        let _ = writeln!(out, "      \"count\": {},", f.count);
        let _ = writeln!(out, "      \"column\": {},", f.column);
        if let Some(proved) = f.proved {
            let _ = writeln!(out, "      \"proved\": {proved},");
        }
        if let Some(why) = &f.allowed {
            let _ = writeln!(out, "      \"allowed\": \"{}\",", escape_json(why));
        }
        let _ = writeln!(out, "      \"snippet\": \"{}\",", escape_json(&f.snippet));
        let _ = writeln!(out, "      \"message\": \"{}\",", escape_json(&f.message));
        let _ = writeln!(
            out,
            "      \"remediation\": \"{}\",",
            escape_json(f.remediation)
        );
        let fixes: Vec<String> = report
            .fixes_for(f)
            .map(|(fix, span)| {
                format!(
                    "{{\"title\":\"{}\",\"edit\":{}}}",
                    escape_json(&fix.title),
                    span.json(&fix.edit.text)
                )
            })
            .collect();
        let _ = writeln!(out, "      \"fixes\": [{}]", fixes.join(", "));
        let _ = writeln!(out, "    }}{}", comma);
    }
    let _ = writeln!(out, "  ]");
    let _ = writeln!(out, "}}");

    out
}
