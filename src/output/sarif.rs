use std::collections::HashMap;
use std::fmt::Write;

use crate::baseline::fingerprint;
use crate::model::AuditReport;
use crate::output::json::escape_json;
use crate::output::text::uri_path;
use crate::rules::{RULES, RULES_URL};

pub fn render(report: &AuditReport) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "{{");
    let _ = writeln!(
        out,
        "  \"$schema\": \"https://raw.githubusercontent.com/oasis-tcs/sarif-spec/master/Schemata/sarif-schema-2.1.0.json\","
    );
    let _ = writeln!(out, "  \"version\": \"2.1.0\",");
    let _ = writeln!(out, "  \"runs\": [");
    let _ = writeln!(out, "    {{");
    let _ = writeln!(out, "      \"tool\": {{");
    let _ = writeln!(out, "        \"driver\": {{");
    let _ = writeln!(out, "          \"name\": \"rattle-guard\",");
    let _ = writeln!(
        out,
        "          \"version\": \"{}\",",
        escape_json(report.tool_version)
    );
    let _ = writeln!(
        out,
        "          \"informationUri\": \"https://github.com/ProofGap/rattle-guard\","
    );
    let _ = writeln!(out, "          \"rules\": [");

    for (idx, r) in RULES.iter().enumerate() {
        let comma = if idx + 1 < RULES.len() { "," } else { "" };
        let _ = writeln!(out, "            {{");
        let _ = writeln!(out, "              \"id\": \"{}\",", r.id);
        let _ = writeln!(out, "              \"name\": \"{}\",", escape_json(r.title));
        let _ = writeln!(
            out,
            "              \"shortDescription\": {{ \"text\": \"{}\" }},",
            escape_json(r.title)
        );
        let _ = writeln!(
            out,
            "              \"fullDescription\": {{ \"text\": \"{}\" }},",
            escape_json(r.summary)
        );
        let _ = writeln!(
            out,
            "              \"defaultConfiguration\": {{ \"level\": \"{}\" }},",
            r.severity.sarif_level()
        );
        let _ = writeln!(
            out,
            "              \"helpUri\": \"{RULES_URL}{}/\",",
            r.id.to_lowercase()
        );
        let _ = writeln!(
            out,
            "              \"properties\": {{ \"precision\": \"{}\" }},",
            crate::sure::of(r.id).precision()
        );
        let _ = writeln!(
            out,
            "              \"help\": {{ \"text\": \"{} ({})\" }}",
            escape_json(r.remediation),
            escape_json(r.threat_model_ref)
        );
        let _ = writeln!(out, "            }}{}", comma);
    }

    let _ = writeln!(out, "          ]");
    let _ = writeln!(out, "        }}");
    let _ = writeln!(out, "      }},");
    let _ = writeln!(out, "      \"columnKind\": \"unicodeCodePoints\",");
    let _ = writeln!(out, "      \"results\": [");

    let mut seen: HashMap<String, usize> = HashMap::new();

    for (idx, f) in report.findings.iter().enumerate() {
        let comma = if idx + 1 < report.findings.len() {
            ","
        } else {
            ""
        };
        let _ = writeln!(out, "        {{");
        let _ = writeln!(out, "          \"ruleId\": \"{}\",", f.rule_id);
        let _ = writeln!(
            out,
            "          \"level\": \"{}\",",
            f.severity.sarif_level()
        );
        let _ = writeln!(
            out,
            "          \"message\": {{ \"text\": \"{}\" }},",
            escape_json(&f.says())
        );
        // Lets GitHub follow an alert when lines above it move.
        let print = fingerprint(f);
        let nth = seen.entry(print.clone()).or_default();
        *nth += 1;
        let hash = print.split(' ').nth(1).unwrap_or_default();
        let _ = writeln!(
            out,
            "          \"partialFingerprints\": {{ \"rattleGuard/v1\": \"{hash}:{nth}\" }},"
        );
        if let Some(why) = &f.allowed {
            let _ = writeln!(
                out,
                "          \"suppressions\": [{{ \"kind\": \"inSource\", \"justification\": \"{}\" }}],",
                escape_json(why)
            );
        }
        let _ = writeln!(out, "          \"locations\": [");
        let _ = writeln!(out, "            {{");
        let _ = writeln!(out, "              \"physicalLocation\": {{");
        let _ = writeln!(
            out,
            "                \"artifactLocation\": {{ \"uri\": \"{}\" }},",
            uri_path(&format!("{}{}", report.repo_prefix, f.file))
        );
        let _ = writeln!(
            out,
            "                \"region\": {{ \"startLine\": {}, \"startColumn\": {} }}",
            f.line, f.column
        );
        let _ = writeln!(out, "              }}");
        let _ = writeln!(out, "            }}");
        let fixes: Vec<String> = report
            .fixes_for(f)
            .map(|(fix, span)| {
                format!(
                    "{{ \"description\": {{ \"text\": \"{}\" }}, \"artifactChanges\": [{{ \"artifactLocation\": {{ \"uri\": \"{}\" }}, \"replacements\": [{{ \"deletedRegion\": {{ \"startLine\": {}, \"startColumn\": {}, \"endLine\": {}, \"endColumn\": {} }}, \"insertedContent\": {{ \"text\": \"{}\" }} }}] }}] }}",
                    escape_json(&fix.title),
                    uri_path(&format!("{}{}", report.repo_prefix, f.file)),
                    span.from.0,
                    span.from.1,
                    span.to.0,
                    span.to.1,
                    escape_json(&fix.edit.text)
                )
            })
            .collect();
        if fixes.is_empty() {
            let _ = writeln!(out, "          ]");
        } else {
            let _ = writeln!(out, "          ],");
            let _ = writeln!(out, "          \"fixes\": [{}]", fixes.join(", "));
        }
        let _ = writeln!(out, "        }}{}", comma);
    }

    let _ = writeln!(out, "      ]");
    let _ = writeln!(out, "    }}");
    let _ = writeln!(out, "  ]");
    let _ = writeln!(out, "}}");

    out
}
