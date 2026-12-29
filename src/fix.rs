//! `rattle-guard fix`: makes the changes that need no judgement, and shows them
//! as a patch first. It only ever makes a contract say more, never less.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::io;
use std::path::Path;

use crate::git;
use crate::hash::sha256;
use crate::lexer::{clean_antt, clean_rt, find_word, parse_fns, FnDecl, LineIndex};
use crate::output::json::escape_json;
use crate::output::text::{acts, markdown, visible};
use crate::passes::{self, specs_of};
use crate::review::write_file;
use crate::scanner::{check_text, hidden_char, is_test_path, source_files, ScanOptions};
use crate::specs::Specs;
use crate::suggest::{self, Edit, Found, Source};

/// How many lines a patch shows around a change.
const AROUND: usize = 3;
/// The most to say in one review. More would bury what people wrote.
const MOST_COMMENTS: usize = 10;

/// One change, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Change {
    line: usize,
    why: String,
    /// Whether it writes down what the code does, right or wrong.
    is_guess: bool,
    edit: Edit,
}

struct File {
    name: String,
    old: String,
    new: String,
    changes: Vec<Change>,
}

pub struct Fixes {
    files: Vec<File>,
    /// Contracts that it could write, without being asked to.
    offered: usize,
}

/// A name for a new clause that the function doesn't use yet, so that the
/// proofs of the others still find them.
fn free_name(decl: &FnDecl, chars: &[char]) -> Option<&'static str> {
    let header: String = chars[decl.offset..decl.header_end].iter().collect();
    ["exact", "full", "says"]
        .into_iter()
        .find(|name| find_word(&header, name).is_none())
}

/// Characters that nobody can see. In a string they may be there on purpose.
fn hidden(file: &str, raw: &str) -> Vec<Change> {
    let clean = if file.ends_with(".rt") {
        clean_rt(raw)
    } else {
        clean_antt(raw)
    };
    let code: Vec<char> = clean.chars().collect();
    let mut out = Vec::new();
    let mut at = 0;
    for (i, line) in raw.split_inclusive('\n').enumerate() {
        let is_comment = ["//", "--"].iter().any(|s| {
            line.trim_start_matches('\u{FEFF}')
                .trim_start()
                .starts_with(s)
        });
        for c in line.chars() {
            if let Some(what) = hidden_char(c) {
                let is_code = code.get(at) == Some(&c);
                // A byte order mark at the start is how some editors save a file.
                let is_bom = at == 0 && c == '\u{FEFF}';
                if !is_bom && (is_code || is_comment && what.ends_with("mark")) {
                    out.push(Change {
                        line: i + 1,
                        why: format!("take out {what}"),
                        is_guess: false,
                        edit: Edit {
                            start: at,
                            end: at + 1,
                            text: String::new(),
                        },
                    });
                }
            }
            at += 1;
        }
    }
    out
}

/// Full contracts for the functions whose own code or contract says what
/// `result` is.
fn contracts(file: &str, raw: &str, specs: &Specs) -> Vec<Change> {
    let chars: Vec<char> = clean_rt(raw).chars().collect();
    let lines = LineIndex::new(&chars);
    let decls = parse_fns(&chars);
    let vacuous: Vec<usize> = check_text(file, raw, Some(specs))
        .unwrap_or_default()
        .iter()
        .filter(|f| matches!(f.rule_id, "RG001" | "RG016"))
        .map(|f| f.line)
        .collect();
    let mut out = Vec::new();
    for s in suggest::check_file(file, raw, specs, &[]) {
        let Found::Clauses {
            source,
            clauses,
            apart: None,
            too_big: None,
        } = s.found
        else {
            continue;
        };
        // More than one means that somebody has to pick.
        let [(clause, edit)] = clauses.as_slice() else {
            continue;
        };
        let at = |d: &&FnDecl| lines.locate(d.offset).0 == s.line && d.name == s.name;
        let Some(decl) = decls.iter().find(at) else {
            continue;
        };
        // What it returns isn't all that one of these does.
        if decl.prefix.contains("unconfined") {
            continue;
        }
        let first = decl
            .clauses
            .iter()
            .find(|c| c.keyword == "ensures" && !c.io);
        let edit = match first {
            // One that says something stays, so that this can't say less.
            Some(first) if !vacuous.contains(&lines.locate(first.offset).0) => {
                let Some(name) = free_name(decl, &chars) else {
                    continue;
                };
                let start = chars[..first.offset].iter().rposition(|c| *c == '\n');
                let start = start.map_or(0, |at| at + 1);
                let before = &chars[start..first.offset];
                let gap: String = if before.iter().all(|c| c.is_whitespace()) {
                    let indent: String = before.iter().collect();
                    let line_end = if raw.contains("\r\n") { "\r\n" } else { "\n" };
                    format!("{line_end}{indent}")
                } else {
                    " ".to_string()
                };
                Edit {
                    start: first.offset,
                    end: first.offset,
                    text: format!("ensures {name} {{ {clause} }}{gap}"),
                }
            }
            _ => edit.clone(),
        };
        out.push(Change {
            line: s.line,
            why: match source {
                Source::Body => format!("say what the code of {} returns", s.name),
                _ => format!("say what the contract of {} seems to mean", s.name),
            },
            is_guess: true,
            edit,
        });
    }
    out
}

/// The text with these changes. `None` if two of them touch the same place.
fn apply(raw: &str, changes: &[Change]) -> Option<String> {
    let chars: Vec<char> = raw.chars().collect();
    let mut out = String::with_capacity(raw.len());
    let mut at = 0;
    for Edit { start, end, text } in changes.iter().map(|c| &c.edit) {
        out.extend(chars.get(at..*start)?);
        out.push_str(text);
        at = *end;
    }
    out.extend(chars.get(at..)?);
    Some(out)
}

pub fn find(target: &Path, opts: &ScanOptions, with_contracts: bool) -> io::Result<Fixes> {
    let context = passes::context(target, opts)?;
    let none = Specs::default();
    let mut out = Fixes {
        files: Vec::new(),
        offered: 0,
    };
    for (name, raw) in &context.files {
        // Tests are often wrong on purpose.
        let is_wanted = opts.only_files.as_ref().is_none_or(|f| f.contains(name));
        // Bytes that aren't text would be lost on the way back.
        if !is_wanted || is_test_path(name) || raw.contains('\u{FFFD}') {
            continue;
        }
        let specs = specs_of(&context.specs, name).unwrap_or(&none);
        let mut changes = hidden(name, raw);
        if name.ends_with(".rt") {
            let mut more = contracts(name, raw, specs);
            for fix in suggest::fixes(name, raw, specs) {
                // Two contracts from two sources may not fit together.
                let is_free = |c: &Change| c.line != fix.lines.0;
                if fix.rules == ["RG057"] && more.iter().all(is_free) {
                    more.push(Change {
                        line: fix.lines.0,
                        why: "also say when the answer has to be the other one. Rattle says if the code keeps that".to_string(),
                        is_guess: true,
                        edit: fix.edit,
                    });
                } else if fix.rules == ["RG021"] {
                    changes.push(Change {
                        line: fix.lines.0,
                        why: fix.title.replacen("Change", "change", 1).replace('`', "'"),
                        is_guess: false,
                        edit: fix.edit,
                    });
                }
            }
            if with_contracts {
                changes.append(&mut more);
            }
            out.offered += more.len();
        }
        changes.sort_by_key(|c| (c.edit.start, c.edit.end));
        changes.dedup();
        if changes.is_empty() {
            continue;
        }
        let Some(new) = apply(raw, &changes) else {
            continue;
        };
        // Whatever this is meant to do, it must never let in a wrong answer.
        let opened = passes::compare_files(name, (raw, specs), (&new, specs));
        if !opened.is_empty() {
            continue;
        }
        out.files.push(File {
            name: name.clone(),
            old: raw.clone(),
            new,
            changes,
        });
    }
    Ok(out)
}

/// A patch that `git apply` takes. With `is_safe`, for a terminal instead, where
/// what a file holds could move the cursor or hide a line.
fn patch(file: &File, prefix: &str, is_safe: bool, use_color: bool) -> String {
    let old: Vec<&str> = file.old.split_inclusive('\n').collect();
    let new: Vec<&str> = file.new.split_inclusive('\n').collect();
    // The lines that each change touches, before and after it.
    let index = LineIndex::new(&file.old.chars().collect::<Vec<_>>());
    let mut spans: Vec<(usize, usize, usize, usize)> = Vec::new();
    let mut shift = 0isize;
    for Edit { start, end, text } in file.changes.iter().map(|c| &c.edit) {
        let (from, to) = (index.locate(*start).0 - 1, index.locate(*end).0);
        let grown = text.matches('\n').count() as isize - (to - from - 1) as isize;
        let new_from = (from as isize + shift) as usize;
        // A last line that is all gone is no line there.
        let new_to = new.len().min((to as isize + shift + grown) as usize);
        shift += grown;
        match spans.last_mut() {
            Some(last) if from < last.1 => {
                last.1 = last.1.max(to);
                last.3 = new_to;
            }
            _ => spans.push((from, to, new_from, new_to)),
        }
    }
    // A line that stays the same is no part of the change.
    for (from, to, new_from, new_to) in &mut spans {
        while from < to && new_from < new_to && old[*from] == new[*new_from] {
            *from += 1;
            *new_from += 1;
        }
        while from < to && new_from < new_to && old[*to - 1] == new[*new_to - 1] {
            *to -= 1;
            *new_to -= 1;
        }
    }
    let shown = format!("{prefix}{}", file.name);
    let mut out = format!("--- a/{0}\n+++ b/{0}\n", visible(&shown));
    let line = |sign: char, text: &str| -> String {
        let end = if text.ends_with('\n') {
            ""
        } else {
            "\n\\ No newline at end of file\n"
        };
        if is_safe {
            let text = visible(text.trim_end_matches(['\r', '\n']));
            return match (sign, use_color) {
                ('+', true) => format!("\x1b[32m+{text}\x1b[0m\n"),
                ('-', true) => format!("\x1b[31m-{text}\x1b[0m\n"),
                _ => format!("{sign}{text}\n"),
            };
        }
        format!("{sign}{text}{end}")
    };
    let mut i = 0;
    while i < spans.len() {
        let mut j = i;
        while j + 1 < spans.len() && spans[j + 1].0 <= spans[j].1 + 2 * AROUND {
            j += 1;
        }
        let from = spans[i].0.saturating_sub(AROUND);
        let to = (spans[j].1 + AROUND).min(old.len());
        let new_from = spans[i].2 - (spans[i].0 - from);
        let new_to = spans[j].3 + (to - spans[j].1);
        let _ = writeln!(
            out,
            "@@ -{},{} +{},{} @@",
            from + 1,
            to - from,
            new_from + 1,
            new_to - new_from
        );
        let mut at = from;
        for (start, end, new_start, new_end) in &spans[i..=j] {
            old[at..*start].iter().for_each(|l| out += &line(' ', l));
            old[*start..*end].iter().for_each(|l| out += &line('-', l));
            new[*new_start..*new_end]
                .iter()
                .for_each(|l| out += &line('+', l));
            at = *end;
        }
        old[at..to].iter().for_each(|l| out += &line(' ', l));
        i = j + 1;
    }
    out
}

impl Fixes {
    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// The patch alone, for `git apply` or, with `is_safe`, for a terminal.
    pub fn patch(&self, prefix: &str, is_safe: bool, use_color: bool, is_exact: bool) -> String {
        self.files
            .iter()
            .map(|f| {
                let exact = patch(f, prefix, is_safe, use_color);
                let is_odd = |c: char| acts(c) && !matches!(c, '\n' | '\r' | '\t');
                if is_safe || is_exact || !exact.contains(is_odd) {
                    return exact;
                }
                // A log or a terminal that gets this later would act on them.
                let shown = patch(f, prefix, true, false);
                format!("# {} has hidden characters, shown here as \\u{{..}}, so git can't apply this part. Use --write, or --exact for a patch with the characters themselves.\n{shown}", visible(&f.name))
            })
            .collect()
    }

    pub fn summary(&self, is_written: bool) -> String {
        let count: usize = self.files.iter().map(|f| f.changes.len()).sum();
        let mut out = String::new();
        if count == 0 {
            out.push_str("Nothing to fix without a decision of yours.\n");
        } else {
            let verb = if is_written { "Made" } else { "Would make" };
            let _ = writeln!(
                out,
                "{verb} {count} change(s) in {} file(s):",
                self.files.len()
            );
            for file in &self.files {
                for c in &file.changes {
                    let _ = writeln!(
                        out,
                        "  {}:{}: {}",
                        visible(&file.name),
                        c.line,
                        visible(&c.why)
                    );
                }
            }
            if !is_written {
                out.push_str("Add --write to make them.\n");
            }
        }
        if self.offered > 0 {
            let _ = writeln!(
                out,
                "With --contracts, it can also write a full contract for {} function(s), from their code.",
                self.offered
            );
        }
        let mut changes = self.files.iter().flat_map(|f| &f.changes);
        if changes.any(|c| c.is_guess) {
            out.push_str(
                "The new contracts say what the code does, right or wrong, so read each one. Then build, since\n\
                 a contract that says more can need more of a proof.\n",
            );
        }
        out
    }

    pub fn json(&self, is_written: bool) -> String {
        let text = |s: &str| format!("\"{}\"", escape_json(s));
        let files: Vec<String> = self
            .files
            .iter()
            .map(|f| {
                let changes: Vec<String> = f
                    .changes
                    .iter()
                    .map(|c| {
                        format!(
                            "{{\"line\":{},\"why\":{},\"from_code\":{}}}",
                            c.line,
                            text(&c.why),
                            c.is_guess
                        )
                    })
                    .collect();
                format!(
                    "{{\"file\":{},\"changes\":[{}]}}",
                    text(&f.name),
                    changes.join(",")
                )
            })
            .collect();
        format!(
            "{{\"written\":{is_written},\"files\":[{}],\"contracts_offered\":{}}}\n",
            files.join(","),
            self.offered
        )
    }

    /// The changes as a review of a pull request, for GitHub's `POST /pulls/N/reviews`, with a
    /// button on each that takes it over. `known` is the text of the comments that are there.
    /// Empty if there is nothing new to say.
    pub fn review(&self, target: &Path, base: &str, commit: &str, known: &str) -> String {
        let prefix = git::prefix(target);
        let text = |s: &str| format!("\"{}\"", escape_json(s));
        let mut comments = Vec::new();
        for file in &self.files {
            // GitHub counts the lines of the commit, and a checkout can be a merge.
            if git::file_at(target, commit, &file.name).as_deref() != Some(file.old.as_str()) {
                continue;
            }
            let Some(added) = git::added_lines(target, base, commit, &file.name) else {
                continue;
            };
            let old: Vec<&str> = file.old.split_inclusive('\n').collect();
            let index = LineIndex::new(&file.old.chars().collect::<Vec<_>>());
            for change in &file.changes {
                let Some(new) = apply(&file.old, std::slice::from_ref(change)) else {
                    continue;
                };
                let (from, to) = (
                    index.locate(change.edit.start).0,
                    index.locate(change.edit.end).0,
                );
                // It takes a comment only on lines that the pull request shows.
                if !added.iter().any(|(a, b)| *a <= from && to <= *b) {
                    continue;
                }
                let new: Vec<&str> = new.split_inclusive('\n').collect();
                let Some(end) = (new.len() + to).checked_sub(old.len()) else {
                    continue;
                };
                let lines: String = new[from - 1..end].concat();
                let lines = lines.trim_end_matches(['\r', '\n']);
                let path = format!("{prefix}{}", file.name);
                let mark =
                    sha256(format!("{path}\n{}\n{lines}", old[from - 1..to].concat()).as_bytes());
                let mark = format!("<!-- rattle-guard fix {} -->", &mark[..16]);
                if known.contains(&mark) {
                    continue;
                }
                // Longer than any in the code, so that nothing there can end the block.
                let ticks = lines.split(|c| c != '`').map(str::len).max().unwrap_or(0);
                let fence = "`".repeat(ticks.max(2) + 1);
                let mut why = markdown(&change.why);
                if let Some(first) = why.get(..1).map(str::to_uppercase) {
                    why.replace_range(..1, &first);
                }
                let note = if change.is_guess {
                    " Take it only if it says what you want: it comes from the code, right or wrong. Rattle then has to prove it."
                } else {
                    ""
                };
                let body = format!("{mark}\n{why}.{note}\n\n{fence}suggestion\n{lines}\n{fence}\n");
                let start = if from < to {
                    format!("\"start_line\":{from},\"start_side\":\"RIGHT\",")
                } else {
                    String::new()
                };
                comments.push(format!(
                    "{{\"path\":{},{start}\"line\":{to},\"side\":\"RIGHT\",\"body\":{}}}",
                    text(&path),
                    text(&body)
                ));
                if comments.len() == MOST_COMMENTS {
                    break;
                }
            }
        }
        comments.truncate(MOST_COMMENTS);
        if comments.is_empty() {
            return String::new();
        }
        format!(
            "{{\"commit_id\":{},\"event\":\"COMMENT\",\"comments\":[{}]}}\n",
            text(commit),
            comments.join(",")
        )
    }

    /// Writes the changes. Nothing is written if git couldn't bring back every
    /// file as it was, unless that is allowed.
    pub fn write(
        &self,
        target: &Path,
        opts: &ScanOptions,
        allow_dirty: bool,
    ) -> Result<(), String> {
        let sources = source_files(target, opts).map_err(|e| visible(&e.to_string()))?;
        let paths: BTreeMap<&str, &Path> = sources
            .iter()
            .map(|(path, rel)| (rel.as_str(), path.as_path()))
            .collect();
        let mut all = Vec::new();
        for file in &self.files {
            let path = paths
                .get(file.name.as_str())
                .ok_or_else(|| format!("'{}' is gone", visible(&file.name)))?;
            let now = std::fs::read(path)
                .map_err(|e| format!("can't read '{}': {e}", visible(&file.name)))?;
            if now != file.old.as_bytes() {
                return Err(format!(
                    "'{}' changed since it was read, or isn't UTF-8",
                    visible(&file.name)
                ));
            }
            if !allow_dirty && !git::is_saved(path, &now) {
                return Err(format!(
                    "'{}' has changes that git doesn't have, so nobody could undo this. Commit it first, or \
                     pass --allow-dirty",
                    visible(&file.name)
                ));
            }
            all.push((path, file));
        }
        for (path, file) in all {
            write_file(path, &file.new)
                .map_err(|e| format!("can't write '{}': {e}", visible(&file.name)))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(raw: &str) -> String {
        let specs = Specs::default();
        let mut changes = hidden("a.rt", raw);
        changes.extend(contracts("a.rt", raw, &specs));
        apply(raw, &changes).unwrap()
    }

    #[test]
    fn keeps_a_clause_that_says_something() {
        let raw = "pub fn larger(x: u8, y: u8) -> u8\n    ensures at_least { x ≤ result }\n{ max(x, y) }\n";
        let new = after(raw);
        if new != raw {
            assert!(new.contains("ensures at_least { x ≤ result }"), "{new}");
        }
    }

    #[test]
    fn a_last_line_can_go() {
        let raw = "fn f() { }\n\u{200B}";
        let changes = hidden("a.rt", raw);
        let file = File {
            name: "a.rt".into(),
            old: raw.into(),
            new: apply(raw, &changes).unwrap(),
            changes,
        };
        let shown = patch(&file, "", false, false);
        assert!(
            shown.contains("@@ -1,2 +1,1 @@\n fn f() { }\n-\u{200B}\n"),
            "{shown}"
        );
    }

    #[test]
    fn takes_out_only_what_is_no_text() {
        let raw = "\u{FEFF}// a\u{202E}b\nfn f() { g(\"x\u{200B}y\"); h\u{200B}(); }\n";
        assert_eq!(
            after(raw),
            "\u{FEFF}// ab\nfn f() { g(\"x\u{200B}y\"); h(); }\n"
        );
    }
}
