//! `rattle-guard comment`: what a change does to the contracts, as one comment
//! for its pull request.

use std::fmt::Write;

use crate::model::{AuditReport, Finding, Severity};
use crate::output::text::{markdown, markdown_code, uri_path, visible};
use crate::passes::Opened;
use crate::rules::url;
use crate::verify::{Checked, Place};

/// Finds the comment again, to edit it on the next push.
const MARK: &str = "<!-- rattle-guard -->";
/// Tells the Action that a first comment would have nothing to say.
const CLEAR: &str = "<!-- rattle-guard: clear -->";

/// GitHub refuses a comment over 65,536 characters.
const MAX_OPENED: usize = 10;
const MAX_FINDINGS: usize = 40;
const MAX_PLACES: usize = 15;
const MAX_CLAUSE: usize = 300;
const MAX_MESSAGE: usize = 600;

fn cut(s: &str, max: usize) -> String {
    match s.char_indices().nth(max) {
        Some((at, _)) => format!("{}…", &s[..at]),
        None => s.to_string(),
    }
}

/// What Rattle said of the proofs, if it was asked.
pub enum Proofs {
    NotAsked,
    /// It gave no answer at all.
    Failed,
    Checked(Checked),
}

fn proofs_text(proofs: &Proofs, place: &dyn Fn(&str, usize) -> String) -> String {
    let checked = match proofs {
        Proofs::NotAsked => return String::new(),
        Proofs::Failed => {
            return "\n**The proofs weren't checked.** Rattle's build gave no answer, and the log of this run says why.\n".to_string()
        }
        Proofs::Checked(checked) if !checked.is_for_these() => {
            return "\n**The proofs weren't checked.** The receipt is about other files than these.\n".to_string()
        }
        Proofs::Checked(checked) => checked,
    };
    let list = |out: &mut String, all: &[Place]| {
        for p in all.iter().take(MAX_PLACES) {
            let at = p.at.as_ref();
            let at = at.map_or(String::new(), |(file, line)| {
                format!("{}: ", place(file, *line))
            });
            let why = if p.why.is_empty() {
                String::new()
            } else {
                format!(". {}", markdown(&cut(&p.why, MAX_CLAUSE)))
            };
            let _ = writeln!(out, "- {at}{}{why}", markdown_code(&cut(&p.name, 200)));
        }
        if all.len() > MAX_PLACES {
            let _ = writeln!(out, "- and {} more", all.len() - MAX_PLACES);
        }
    };
    let mut out = format!(
        "\n**Rattle checked the proofs: {}.**\n",
        markdown(checked.summary())
    );
    if !checked.unproved.is_empty() {
        out.push_str("\nWithout a proof:\n\n");
        list(&mut out, &checked.unproved);
    }
    if !checked.weak.is_empty() {
        let _ = writeln!(
            out,
            "\n<details><summary>{} proved, with a contract that lets other answers through</summary>\n",
            checked.weak.len()
        );
        list(&mut out, &checked.weak);
        out.push_str("\n</details>\n");
    }
    out
}

/// `links` is where the files are, as `https://github.com/me/repo/blob/COMMIT`.
pub fn render(
    report: &AuditReport,
    opened: &[Opened],
    proofs: &Proofs,
    reach: &str,
    links: Option<&str>,
) -> String {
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
    let is_asked = !matches!(proofs, Proofs::NotAsked);
    if opened.is_empty() && findings.is_empty() && reach.is_empty() {
        if !is_asked {
            let _ = writeln!(out, "{CLEAR}");
        }
        out.push_str("### rattle-guard: nothing new in this change\n\n");
        out.push_str("No contract that lets through new answers, and no new findings.\n");
    } else {
        let count = (opened.len() + findings.len()).max(1);
        let things = if count == 1 { "thing" } else { "things" };
        let _ = writeln!(
            out,
            "### rattle-guard: {count} {things} to check in this change"
        );
    }

    out.push_str(&proofs_text(proofs, &place));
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
                "| [{}]({}) {}, {} | {} | {} |",
                f.rule_id,
                url(f.rule_id),
                f.severity.as_str(),
                f.sure().as_str(),
                place(&f.file, f.line),
                markdown(&cut(&f.says(), MAX_MESSAGE))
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
    if !reach.is_empty() {
        let _ = writeln!(
            out,
            "\n**What other crates now rest on, without a proof**\n\n{reach}"
        );
    }
    for note in &report.notes {
        let _ = writeln!(out, "\n> {}", markdown(&cut(note, MAX_MESSAGE)));
    }
    out.push_str(if is_asked {
        "\n<sub>Rattle and AnTT checked the proofs. What the contracts are worth comes from reading \
         them and trying small inputs, which can be wrong either way.</sub>\n"
    } else {
        "\n<sub>This reads contracts and build files, tries small inputs, and doesn't run the proofs. \
         It can be wrong either way.</sub>\n"
    });
    out
}
