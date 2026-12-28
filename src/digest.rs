//! Makes a long report short: one finding for the same thing said of many
//! functions in a file, and the few findings to read first. `site/digest.js`
//! has the same code, and `scripts/check_parity.mjs` compares them.

use std::collections::HashMap;

use crate::model::{AuditReport, Finding, Severity, SeverityCounts};

/// Rules that say one thing of each function, so that a file can have hundreds.
const GROUPED: [(&str, &str); 9] = [
    (
        "RG008",
        "This file has {n} uses of `unsafe` that no `SAFETY:` comment explains, on lines {list}.",
    ),
    (
        "RG009",
        "{n} public functions here have no `ensures`: {list}.",
    ),
    (
        "RG010",
        "{n} public functions here omit `#[total]`, so they may loop or panic: {list}.",
    ),
    (
        "RG044",
        "{n} contracts here say what some parts of an answer or a `&mut` are, and nothing of the rest: {list}.",
    ),
    (
        "RG057",
        "{n} contracts here are met by one fixed answer, whatever the input: {list}.",
    ),
    (
        "RG031",
        "{n} contracts here describe `result` without a word about the input: {list}.",
    ),
    (
        "RG025",
        "{n} public functions here can change something that no `ensures` speaks of: {list}.",
    ),
    (
        "RG042",
        "{n} functions here run under other rules, such as `asm fn`, and only the contract ties what runs to the body: {list}.",
    ),
    (
        "RG036",
        "{n} foreign functions here say too little about what Rattle has to assume: {list}.",
    ),
];

/// How many names or lines a group shows.
const SHOWN: usize = 5;

/// The function that a finding is about, or its line.
fn subject(f: &Finding) -> Option<String> {
    if f.rule_id == "RG008" {
        return Some(f.line.to_string());
    }
    // `main` has a message of its own.
    let is_named = f.message.starts_with("Public function `")
        || matches!(f.rule_id, "RG031" | "RG036" | "RG044" | "RG057")
        || f.rule_id == "RG042" && f.message.starts_with('`');
    let name = f.message.split('`').nth(1)?;
    is_named.then(|| format!("`{name}`"))
}

/// Leaves out what only tests have, and joins findings of one rule in one file,
/// where that rule repeats itself. The
/// score is about each function, so it stays as it was.
pub fn group(report: &mut AuditReport) {
    let all = report.findings.len();
    report.findings.retain(|f| !f.is_test_only());
    if report.findings.len() < all {
        report.notes.push(format!(
            "{} finding(s) in tests, or in folders named as wrong on purpose, count for nothing. --all shows them.",
            all - report.findings.len()
        ));
    }
    let mut out: Vec<Finding> = Vec::new();
    let mut subjects: Vec<Vec<String>> = Vec::new();
    let mut groups: HashMap<(&str, Severity, String), usize> = HashMap::new();
    for f in report.findings.drain(..) {
        let subject = GROUPED
            .iter()
            .any(|(rule, _)| *rule == f.rule_id && f.allowed.is_none())
            .then(|| subject(&f))
            .flatten();
        let key = (f.rule_id, f.severity, f.file.clone());
        let known = subject.as_ref().and_then(|_| groups.get(&key).copied());
        match (known, subject) {
            (Some(at), Some(subject)) => subjects[at].push(subject),
            (_, subject) => {
                if subject.is_some() {
                    groups.insert(key, out.len());
                }
                subjects.push(subject.into_iter().collect());
                out.push(f);
            }
        }
    }
    for (f, all) in out.iter_mut().zip(&subjects) {
        let Some((_, text)) = GROUPED.iter().find(|(rule, _)| *rule == f.rule_id) else {
            continue;
        };
        if all.len() < 2 {
            continue;
        }
        let mut list = all[..all.len().min(SHOWN)].join(", ");
        if all.len() > SHOWN {
            list.push_str(&format!(" and {} more", all.len() - SHOWN));
        }
        f.count = all.len();
        // The ones with a reason are a group of their own.
        let text = if f.message.contains("with a reason in a comment") {
            "This file has {n} uses of `unsafe` with a reason in a comment, on lines {list}."
        } else {
            text
        };
        f.message = text
            .replace("{n}", &all.len().to_string())
            .replace("{list}", &list);
    }
    report.counts = SeverityCounts::from_findings(&out);
    report.findings = out;
}

/// What to read first, and why it comes before the rest. A build that skips its
/// proofs makes every contract below it only a claim, so that is first.
const ORDER: [(&str, &str); 55] = [
    ("RG038", "nobody knows what the rest of this file holds"),
    ("RG029", "this change edits what the audit looks at"),
    ("RG068", "only a person may change this"),
    ("RG067", "a wrong answer that was fixed once passes again"),
    ("RG066", "this text is written to steer who reads it"),
    ("RG015", "this change lets the function do more than before"),
    ("RG041", "nobody has approved this contract as it is now"),
    ("RG043", "this change lets CI pass without the check"),
    ("RG003", "nothing that this target builds is proved"),
    ("RG056", "the two sides of this call don't agree"),
    ("RG052", "every proof that uses it rests on this"),
    ("RG053", "an input can stop this program, proved or not"),
    ("RG055", "the proof may be of something that nobody meant"),
    ("RG054", "this runs as something else than it says"),
    ("RG051", "a broken proof here would go unnoticed"),
    ("RG050", "no build asks for this proof any more"),
    ("RG045", "a verdict is worth what its compiler is worth"),
    ("RG064", "someone else can change what checks these proofs"),
    (
        "RG019",
        "these modules aren't proved, so their contracts are only claims",
    ),
    ("RG006", "a proof or a body isn't finished"),
    ("RG032", "it never returns, so any contract holds"),
    ("RG001", "this contract is met by any code"),
    ("RG059", "it gives no answer, so any contract holds"),
    ("RG002", "no call can meet this, so the proof says nothing"),
    ("RG058", "nobody can call this, so the proof says nothing"),
    ("RG040", "no right answer meets this contract"),
    ("RG021", "this contract doesn't test what it seems to test"),
    ("RG061", "this clause says something else than it seems to"),
    ("RG060", "contracts can't tell one value from another here"),
    (
        "RG030",
        "this asks callers for something that they can't promise",
    ),
    ("RG020", "contracts that cite this say nothing"),
    ("RG024", "this text isn't what it looks like"),
    ("RG014", "this contract says nothing about the answer"),
    ("RG013", "this lets the function panic at any time"),
    (
        "RG036",
        "Rattle takes this on trust, and it says very little",
    ),
    ("RG005", "an axiom that is false would undo every proof"),
    ("RG047", "this change lets the function reach further"),
    ("RG037", "nothing checks this code"),
    ("RG035", "these proofs may never run"),
    ("RG063", "nobody has read what is proved here"),
    ("RG046", "a proof here may never have been checked"),
    ("RG062", "this can be something else tomorrow"),
    (
        "RG028",
        "contracts mean something else now, with no edit to them",
    ),
    ("RG027", "two different values count as equal here"),
    ("RG039", "this limit on `main` limits nothing"),
    ("RG016", "this contract only repeats the type"),
    ("RG057", "code that does nothing keeps this promise too"),
    ("RG044", "code that meets this can put anything there"),
    (
        "RG025",
        "the function can change this and nobody would know",
    ),
    ("RG065", "the time that this takes tells what it shouldn't"),
    (
        "RG004",
        "one false contract on foreign code would undo every proof",
    ),
    ("RG007", "the verdict rests on these axioms"),
    (
        "RG022",
        "this contract was rewritten, so check it says as much",
    ),
    ("RG049", "a test says less than it did"),
    ("RG048", "no proof covers what this change adds"),
];

/// Up to three findings to read first, one for each of the top rules.
pub fn first(findings: &[Finding]) -> Vec<(&Finding, &'static str)> {
    ORDER
        .iter()
        .filter_map(|(rule, why)| {
            // An example or a test can be wrong on purpose.
            let is_test = |f: &&Finding| {
                f.file
                    .split('/')
                    .any(|part| matches!(part, "tests" | "test" | "examples" | "fixtures"))
            };
            let mut of_rule = findings
                .iter()
                .filter(|f| f.rule_id == *rule && f.severity > Severity::Info)
                .filter(|f| f.allowed.is_none());
            let best = of_rule
                .clone()
                .find(|f| !is_test(f))
                .or_else(|| of_rule.next());
            best.map(|f| (f, *why))
        })
        .take(3)
        .collect()
}
