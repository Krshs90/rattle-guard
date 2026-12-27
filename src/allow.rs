//! `// rattle-guard: allow RG026 -- why`: a finding that a person has looked at and accepts.
//! It stays in the report with its reason, and no longer fails a build. `site/allow.js` has
//! the same code, and `scripts/check_parity.mjs` compares them.

use std::time::{SystemTime, UNIX_EPOCH};

use crate::lexer::{clean_rt, parse_fns, LineIndex};
use crate::macros;
use crate::model::{Finding, Severity};
use crate::rules::RULES;

const MARK: &str = "rattle-guard: allow ";
/// The longest reason that a report shows.
const MOST_REASON: usize = 300;
/// These are about a change, about what a file hides or about the audit, so a comment in the
/// same change is no answer to them.
const NEVER: [&str; 12] = [
    "RG012", "RG015", "RG022", "RG024", "RG028", "RG029", "RG038", "RG041", "RG043", "RG047",
    "RG048", "RG049",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Allow {
    pub line: usize,
    /// The first and last line that it's for.
    lines: (usize, usize),
    pub rules: Vec<String>,
    /// The last day that it holds, as `2027-03-01`.
    until: Option<String>,
    pub reason: String,
    /// What is wrong with it, if it allows nothing.
    fault: Option<String>,
}

impl Allow {
    /// What it says, wherever it stands.
    fn said(&self) -> (&[String], &Option<String>, &str) {
        (&self.rules, &self.until, &self.reason)
    }
}

/// Whether a comment can allow findings of this rule at all.
pub fn can(rule: &str) -> bool {
    !NEVER.contains(&rule)
        && RULES
            .iter()
            .any(|r| r.id == rule && r.severity < Severity::Critical)
}

/// The comment for an editor to put above a line, up to where the reason goes. Without
/// a reason it allows nothing.
pub fn start(file: &str, rule: &str) -> String {
    let sign = if file.ends_with(".rt") {
        "//"
    } else if file.ends_with(".antt") {
        "--"
    } else {
        "#"
    };
    format!("{sign} {MARK}{rule} -- ")
}

/// Every such comment in a file.
pub fn read(file: &str, raw: &str) -> Vec<Allow> {
    if !raw.contains(MARK) {
        return Vec::new();
    }
    let lines: Vec<&str> = raw.lines().collect();
    let is_rt = file.ends_with(".rt");
    let sign = if is_rt {
        "//"
    } else if file.ends_with(".antt") {
        "--"
    } else {
        "#"
    };
    // Each function's first line, and the line where its contract ends.
    let headers: Vec<(usize, usize)> = if is_rt {
        let chars: Vec<char> = clean_rt(&macros::text(raw)).chars().collect();
        let at = LineIndex::new(&chars);
        parse_fns(&chars)
            .iter()
            .map(|d| (at.locate(d.offset).0, at.locate(d.header_end).0))
            .collect()
    } else {
        Vec::new()
    };
    let mark = format!("{sign} {MARK}");
    let mut out = Vec::new();
    for (i, text) in lines.iter().enumerate() {
        let Some(at) = text.find(&mark) else { continue };
        let line = i + 1;
        let is_alone = text[..at].trim().is_empty();
        let mut last = line;
        if is_alone {
            let is_blank = |l: usize| lines.get(l - 1).is_none_or(|t| t.trim().is_empty());
            let is_note = |l: usize| {
                let t = lines[l - 1].trim();
                t.starts_with(sign) || (is_rt && t.starts_with('#'))
            };
            last += 1;
            while !is_blank(last) && is_note(last) {
                last += 1;
            }
            if !is_rt {
                // A build target or a definition, down to the next empty line.
                while !is_blank(last + 1) {
                    last += 1;
                }
            }
            if let Some((_, end)) = headers.iter().find(|(first, _)| *first == last) {
                last = *end;
            }
        }
        out.push(parse(&text[at + mark.len()..], line, last));
    }
    out
}

fn parse(text: &str, line: usize, last: usize) -> Allow {
    let (head, reason) = match text.split_once("--") {
        Some((head, reason)) => (head, reason.trim()),
        None => (text, ""),
    };
    let (rules, until) = match head.split_once(" until ") {
        Some((rules, day)) => (rules, Some(day.trim().to_string())),
        None => (head, None),
    };
    let rules: Vec<String> = rules
        .split([',', ' '])
        .filter(|r| !r.is_empty())
        .map(str::to_ascii_uppercase)
        .collect();
    let mut allow = Allow {
        line,
        lines: (line, last),
        rules,
        until,
        reason: reason.chars().take(MOST_REASON).collect(),
        fault: None,
    };
    let is_known = |r: &&String| RULES.iter().any(|k| k.id == r.as_str());
    let unknown = allow.rules.iter().find(|r| !is_known(r));
    let never = allow.rules.iter().find(|r| NEVER.contains(&r.as_str()));
    allow.fault = if allow.rules.is_empty() || unknown.is_some() {
        Some("it doesn't name a rule, as in `allow RG026 -- why`".to_string())
    } else if let Some(rule) = never {
        Some(format!(
            "a comment can't answer {rule}, so a person has to judge that one in the change itself"
        ))
    } else if allow.reason.split_whitespace().count() < 2 {
        Some("it gives no reason, as in `allow RG026 -- it only reads its own folder`".to_string())
    } else {
        match &allow.until {
            Some(day) if !is_day(day) => {
                Some("its last day has to be written as in `until 2027-03-01`".to_string())
            }
            Some(day) if *day < today() => Some(format!("it ended on {day}")),
            _ => None,
        }
    };
    allow
}

fn is_day(day: &str) -> bool {
    let parts: Vec<&str> = day.split('-').collect();
    let [year, month, date] = parts[..] else {
        return false;
    };
    let number = |t: &str, len: usize| {
        (t.len() == len && t.bytes().all(|b| b.is_ascii_digit()))
            .then(|| t.parse::<u32>().unwrap_or(0))
    };
    number(year, 4).is_some()
        && number(month, 2).is_some_and(|m| (1..=12).contains(&m))
        && number(date, 2).is_some_and(|d| (1..=31).contains(&d))
}

/// The day in UTC, so that every machine agrees.
fn today() -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    crate::output::markdown::day_of(now.map_or(0, |t| t.as_secs() / 86_400))
}

/// Marks what the comments of one file accept, and says which of them do nothing:
/// the line of each, and why. `is_whole` is false if only a change was looked at.
pub fn apply(
    file: &str,
    allows: &[Allow],
    findings: &mut [Finding],
    is_off: impl Fn(&str) -> bool,
    is_whole: bool,
) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for allow in allows {
        if let Some(fault) = &allow.fault {
            out.push((allow.line, format!("This comment allows nothing: {fault}.")));
            continue;
        }
        for rule in &allow.rules {
            let (first, last) = allow.lines;
            let mut is_used = false;
            let mut is_critical = false;
            for f in findings.iter_mut() {
                if f.file != file || f.rule_id != rule || f.line < first || f.line > last {
                    continue;
                }
                if f.severity == Severity::Critical {
                    is_critical = true;
                    continue;
                }
                is_used = true;
                f.allowed = Some(match &allow.until {
                    Some(day) => format!("{} (until {day})", allow.reason),
                    None => allow.reason.clone(),
                });
            }
            if is_critical {
                out.push((
                    allow.line,
                    format!(
                        "This comment can't allow {rule} here, since that finding is Critical."
                    ),
                ));
            } else if !is_used && is_whole && !is_off(rule) {
                out.push((
                    allow.line,
                    format!("This comment allows {rule}, and there is no such finding here any more. Take it out, so that it can't hide a new one."),
                ));
            }
        }
    }
    out
}

/// The comments that a change adds or edits.
pub fn added(old: &[Allow], new: &[Allow]) -> Vec<Allow> {
    let mut known: Vec<_> = old.iter().map(Allow::said).collect();
    let is_new = |a: &&Allow| match known.iter().position(|k| *k == a.said()) {
        Some(at) => {
            known.swap_remove(at);
            false
        }
        None => a.fault.is_none(),
    };
    new.iter().filter(is_new).cloned().collect()
}
