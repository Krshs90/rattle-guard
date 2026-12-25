//! `rattle-guard comment`: what a change does to the contracts, as one comment
//! for its pull request.

use std::fmt::Write;

use crate::model::{AuditReport, Finding, Severity};
use crate::output::text::{markdown, markdown_code, uri_path, visible};
use crate::passes::Opened;

/// Finds the comment again, to edit it on the next push.
const MARK: &str = "<!-- rattle-guard -->";
/// Tells the Action that a first comment would have nothing to say.
const CLEAR: &str = "<!-- rattle-guard: clear -->";
const RULES_URL: &str = "https://github.com/Krshs90/rattle-guard/blob/main/docs/rules.md";

/// GitHub refuses a comment over 65,536 characters.
const MAX_OPENED: usize = 10;
const MAX_FINDINGS: usize = 40;
const MAX_CLAUSE: usize = 300;
const MAX_MESSAGE: usize = 600;

fn cut(s: &str, max: usize) -> String {
    match s.char_indices().nth(max) {
        Some((at, _)) => format!("{}…", &s[..at]),
        None => s.to_string(),
    }
}

/// `links` is where the files are, as `https://github.com/me/repo/blob/COMMIT`.
pub fn render(report: &AuditReport, opened: &[Opened], links: Option<&str>) -> String {
    let place = |file: &str, line: usize| {
        let shown = markdown_code(&cut(&format!("{file}:{line}"), 200));
        match links {
            Some(base) => {
                let path = uri_path(&format!("{}{file}", report.repo_prefix));
                format!("[{shown}]({}/{path}#L{line})", base.trim_end_matches('/'))
            }
            None => shown,
        }
    };
    // A weaker contract is shown with its example, so not again as a finding.
    let is_shown = |f: &&Finding| {
        f.rule_id != "RG015" || !opened.iter().any(|o| o.file == f.file && o.line == f.line)
    };
    let findings: Vec<&Finding> = report.findings.iter().filter(is_shown).collect();

    let mut out = format!("{MARK}\n");
    if opened.is_empty() && findings.is_empty() {
        let _ = writeln!(
            out,
            "{CLEAR}\n### rattle-guard: nothing new in this change\n"
        );
        out.push_str("No contract that lets through new answers, and no new findings.\n");
    } else {
        let count = opened.len() + findings.len();
        let things = if count == 1 { "thing" } else { "things" };
        let _ = writeln!(
            out,
            "### rattle-guard: {count} {things} to check in this change"
        );
    }

    if !opened.is_empty() {
        out.push_str("\n**Answers that the contracts refused before, and now allow**\n");
    }
    for o in opened.iter().take(MAX_OPENED) {
        let _ = writeln!(
            out,
            "\n{}: {}\n",
            place(&o.file, o.line),
            markdown(&cut(&o.sentence(), MAX_MESSAGE))
        );
        if o.before == o.after {
            out.push_str(
                "The contract is the same. A definition or constant that it cites changed.\n",
            );
            continue;
        }
        // Each line starts with a sign, so none can end the block.
        out.push_str("```diff\n");
        for (sign, clauses, other) in [('-', &o.before, &o.after), ('+', &o.after, &o.before)] {
            for clause in clauses.iter().filter(|c| !other.contains(c)) {
                let clause = visible(&cut(clause, MAX_CLAUSE));
                let _ = writeln!(out, "{sign} ensures {{ {clause} }}");
            }
        }
        out.push_str("```\n");
    }
    if opened.len() > MAX_OPENED {
        let _ = writeln!(out, "\nAnd {} more.", opened.len() - MAX_OPENED);
    }

    let (bad, small): (Vec<&Finding>, Vec<&Finding>) =
        findings.iter().partition(|f| f.severity >= Severity::High);
    let table = |out: &mut String, rows: &[&Finding]| {
        out.push_str("\n| Rule | Where | What |\n| :--- | :--- | :--- |\n");
        for f in rows.iter().take(MAX_FINDINGS) {
            let _ = writeln!(
                out,
                "| [{}]({RULES_URL}#{}) {} | {} | {} |",
                f.rule_id,
                f.rule_id.to_lowercase(),
                f.severity.as_str(),
                place(&f.file, f.line),
                markdown(&cut(&f.message, MAX_MESSAGE))
            );
        }
        if rows.len() > MAX_FINDINGS {
            let _ = writeln!(out, "\nAnd {} more.", rows.len() - MAX_FINDINGS);
        }
    };
    if !bad.is_empty() {
        table(&mut out, &bad);
    }
    if !small.is_empty() {
        let _ = writeln!(
            out,
            "\n<details><summary>{} of medium severity or lower</summary>",
            small.len()
        );
        table(&mut out, &small);
        out.push_str("\n</details>\n");
    }
    for note in &report.notes {
        let _ = writeln!(out, "\n> {}", markdown(&cut(note, MAX_MESSAGE)));
    }
    out.push_str(
        "\n<sub>This reads contracts and build files, tries small inputs, and doesn't run the proofs. \
         It can be wrong either way.</sub>\n",
    );
    out
}
