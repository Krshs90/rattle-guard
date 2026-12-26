//! `rattle-guard label`: what a project's files say of its proofs, on one small
//! card, like the label on food. `site/label.js` draws the same one.

use std::io;
use std::path::Path;

use crate::model::{AuditReport, Severity};
use crate::scanner::{read_text_lossy, source_files, ScanOptions};
use crate::supply;

/// What a receipt from `verify` says, for the card.
pub struct Claim {
    pub says: String,
    pub is_open: bool,
}

/// One line of the card. A heading has no value.
struct Row {
    name: &'static str,
    value: String,
    /// Whether this is something that a reader has to take on trust.
    is_open: bool,
}

fn rows(report: &AuditReport, compiler: &str, proved: Option<&Claim>) -> Vec<Row> {
    let m = &report.metrics;
    let of_all = |n: usize| match m.pub_fn_count {
        0 => n.to_string(),
        all => format!("{n} ({}%)", n * 100 / all),
    };
    let row = |name, value: String, is_open| Row {
        name,
        value,
        is_open,
    };
    let trust = |name, n: usize| row(name, n.to_string(), n > 0);
    let weak = report
        .findings
        .iter()
        .filter(|f| f.severity >= Severity::Medium)
        .count();
    let mut out = vec![
        row("Public functions", m.pub_fn_count.to_string(), false),
        row("With a contract", of_all(m.ensures_count), false),
        row("Never panic or loop", of_all(m.total_count), false),
        row("Taken on trust", String::new(), false),
        trust("Axioms", m.axiom_count),
        trust("Foreign functions", m.extern_count),
        trust("Unsafe blocks", m.unsafe_count),
        trust("Unfinished proofs", m.hole_count),
        trust("Targets without proofs", m.unproved_targets),
        row("Checked by", String::new(), false),
        row(
            "Rattle",
            compiler.to_string(),
            !compiler.starts_with("Anthropic's at"),
        ),
        trust("Findings to look at", weak),
    ];
    if let Some(claim) = proved {
        let at = out.len() - 1;
        out.insert(
            at,
            row(
                "Proved, says its receipt",
                claim.says.clone(),
                claim.is_open,
            ),
        );
    }
    out
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// At most this many characters, with a mark where some are missing.
fn short(text: &str, most: usize) -> String {
    let text: String = text.chars().filter(|c| !c.is_control()).collect();
    if text.chars().count() <= most {
        return text;
    }
    let kept: String = text.chars().take(most - 1).collect();
    format!("{kept}…")
}

/// The compiler that the module nearest to the top asks for.
pub fn compiler(target: &Path, opts: &ScanOptions) -> io::Result<String> {
    let mut modules: Vec<_> = source_files(target, opts)?
        .into_iter()
        .filter(|(_, rel)| supply::is_starlark(rel))
        .collect();
    modules.sort_by_key(|(_, rel)| (rel.matches('/').count(), rel.clone()));
    for (path, rel) in modules {
        if let Some(found) = supply::compiler_of(&rel, &read_text_lossy(&path)?) {
            return Ok(found);
        }
    }
    Ok("not said".to_string())
}

/// The card as text, for a terminal.
pub fn text(report: &AuditReport, name: &str, compiler: &str, proved: Option<&Claim>) -> String {
    let mut out = format!("Proof facts: {}\n", short(name, 60));
    for row in rows(report, compiler, proved) {
        if row.value.is_empty() {
            out.push_str(&format!("\n{}\n", row.name));
        } else {
            out.push_str(&format!("  {:<24}{}\n", row.name, short(&row.value, 60)));
        }
    }
    out.push_str("\nCounted from the text. Only Rattle checks the proofs.\n");
    out
}

/// The card as a picture that any README can show.
pub fn svg(report: &AuditReport, name: &str, compiler: &str, proved: Option<&Claim>) -> String {
    const WIDTH: usize = 340;
    const FONT: &str = "Helvetica,Arial,sans-serif";
    let name = escape(&short(name, 34));
    let mut body = String::new();
    let mut y = 103;
    for row in rows(report, compiler, proved) {
        if row.value.is_empty() {
            body.push_str(&format!(
                "  <rect x=\"14\" y=\"{}\" width=\"312\" height=\"5\"/>\n  <text x=\"14\" y=\"{}\" font-size=\"12\" font-weight=\"700\">{}</text>\n",
                y - 9,
                y + 12,
                row.name
            ));
            y += 34;
            continue;
        }
        let weight = if row.is_open { "700" } else { "400" };
        let color = if row.is_open { " fill=\"#b91c1c\"" } else { "" };
        body.push_str(&format!(
            "  <text x=\"14\" y=\"{y}\" font-size=\"14\">{}</text>\n  <text x=\"326\" y=\"{y}\" font-size=\"14\" font-weight=\"{weight}\" text-anchor=\"end\"{color}>{}</text>\n",
            row.name,
            escape(&short(&row.value, 28))
        ));
        body.push_str(&format!(
            "  <rect x=\"14\" y=\"{}\" width=\"312\" height=\"1\" fill=\"#a1a1aa\"/>\n",
            y + 7
        ));
        y += 24;
    }
    let height = y + 38;
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{WIDTH}\" height=\"{height}\" viewBox=\"0 0 {WIDTH} {height}\" role=\"img\" aria-label=\"Proof facts of {name}\" font-family=\"{FONT}\" fill=\"#09090b\">\n  \
         <rect x=\"1\" y=\"1\" width=\"{}\" height=\"{}\" fill=\"#fff\" stroke=\"#09090b\" stroke-width=\"2\"/>\n  \
         <text x=\"14\" y=\"50\" font-size=\"55\" font-weight=\"800\" textLength=\"312\" lengthAdjust=\"spacingAndGlyphs\">Proof Facts</text>\n  \
         <text x=\"14\" y=\"72\" font-size=\"13\">{name}</text>\n  \
         <rect x=\"14\" y=\"80\" width=\"312\" height=\"5\"/>\n{body}  \
         <text x=\"14\" y=\"{}\" font-size=\"10.5\" fill=\"#52525b\">Counted from the text by rattle-guard {}.</text>\n  \
         <text x=\"14\" y=\"{}\" font-size=\"10.5\" fill=\"#52525b\">Only Rattle checks the proofs. A person reads the contracts.</text>\n</svg>\n",
        WIDTH - 2,
        height - 2,
        y + 6,
        report.tool_version,
        y + 21,
    )
}
