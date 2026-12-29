//! `rattle-guard history`: the commits that made a contract promise less, and
//! whether what they took away has come back since.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::path::Path;

use crate::changes::{is_still_less, shared_contracts, Shared};
use crate::git;
use crate::model::{Finding, Severity};
use crate::output::json::escape_json;
use crate::output::text::visible;
use crate::scanner::{
    compare_versions, in_parallel, is_scanned, is_test_path, read_text_lossy, source_files,
    ScanOptions,
};

/// The commits whose files are held at a time.
const CHUNK: usize = 100;

pub struct Weakening {
    pub finding: Finding,
    /// The function, if it is about one.
    pub name: Option<String>,
    /// `None` if there's nothing to compare it with.
    pub is_back: Option<bool>,
}

pub struct Entry {
    pub id: String,
    pub author: String,
    pub date: String,
    pub subject: String,
    pub found: Vec<Weakening>,
}

pub struct History {
    pub entries: Vec<Entry>,
    /// How many commits it looked at.
    pub seen: usize,
}

fn function_of(finding: &Finding) -> Option<String> {
    if !matches!(finding.rule_id, "RG015" | "RG022") {
        return None;
    }
    finding.message.split('`').nth(1).map(str::to_string)
}

pub struct Asked<'a> {
    /// Only what is after this commit.
    pub since: Option<&'a str>,
    pub most: usize,
    pub function: Option<&'a str>,
    /// Also rewrites that it can't judge.
    pub all: bool,
}

pub fn run(target: &Path, opts: &ScanOptions, asked: &Asked) -> Result<History, String> {
    let dir = if target.is_dir() {
        target
    } else {
        target
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."))
    };
    let only = (!target.is_dir()).then(|| target.file_name().unwrap_or_default());
    let commits = git::commits(dir, asked.since, asked.most, |path| {
        is_scanned(Path::new(path))
            && !opts.is_ignored(path)
            && !is_test_path(path)
            && only.is_none_or(|name| Path::new(path) == Path::new(name))
    })?;

    // What each function says today, to see if a promise is back.
    let mut today: BTreeMap<String, Vec<Shared>> = BTreeMap::new();
    let sources = source_files(target, opts).map_err(|e| visible(&e.to_string()))?;
    for (path, rel) in &sources {
        if rel.ends_with(".rt") && !is_test_path(rel) {
            let raw = read_text_lossy(path).map_err(|e| visible(&e.to_string()))?;
            for one in shared_contracts(&raw) {
                today.entry(one.name().to_string()).or_default().push(one);
            }
        }
    }

    let mut entries = Vec::new();
    for chunk in commits.chunks(CHUNK) {
        let ids: BTreeSet<&str> = chunk
            .iter()
            .flat_map(|c| &c.edits)
            .flat_map(|e| {
                let sides = e.sides.iter().map(String::as_str);
                [e.old.as_str(), e.new.as_str()].into_iter().chain(sides)
            })
            .collect();
        let ids: Vec<&str> = ids.into_iter().collect();
        let texts = git::texts(dir, &ids)
            .ok_or("git can't read the files of some commits. A shallow or partial clone doesn't have them all")?;
        let found = in_parallel(chunk, |commit| {
            let mut found = Vec::new();
            for edit in &commit.edits {
                let (Some(old), Some(new)) = (texts.get(&edit.old), texts.get(&edit.new)) else {
                    continue;
                };
                let mut before = None;
                // A side that had it already has a commit of its own that says so.
                let sides: Vec<Vec<Finding>> = edit
                    .sides
                    .iter()
                    .filter_map(|s| texts.get(s))
                    .map(|side| compare_versions(&edit.path, side, new))
                    .collect();
                for finding in compare_versions(&edit.path, old, new) {
                    // A new module or another version of the compiler promises no less.
                    let is_sure = match finding.rule_id {
                        "RG022" | "RG028" | "RG046" | "RG048" => false,
                        "RG045" => finding.severity > Severity::Low,
                        _ => true,
                    };
                    let is_the_merges = sides.iter().all(|side| {
                        side.iter()
                            .any(|f| f.rule_id == finding.rule_id && f.line == finding.line)
                    });
                    if !is_the_merges {
                        continue;
                    }
                    let name = function_of(&finding);
                    let is_asked = asked.function.is_none_or(|f| name.as_deref() == Some(f));
                    if finding.severity == Severity::Info || !(is_sure || asked.all) || !is_asked {
                        continue;
                    }
                    let is_back = name.as_deref().and_then(|name| {
                        let before = before.get_or_insert_with(|| shared_contracts(old));
                        let mut was = before.iter().filter(|s| s.name() == name);
                        let (Some(was), None) = (was.next(), was.next()) else {
                            return None;
                        };
                        let mut now = today.get(name)?.iter().filter(|n| was.looks_like(n));
                        let (Some(now), None) = (now.next(), now.next()) else {
                            return None;
                        };
                        Some(!is_still_less(was, now))
                    });
                    found.push(Weakening {
                        finding,
                        name,
                        is_back,
                    });
                }
            }
            found
        });
        for (commit, found) in chunk.iter().zip(found) {
            if !found.is_empty() {
                entries.push(Entry {
                    id: commit.id.clone(),
                    author: commit.author.clone(),
                    date: commit.date.clone(),
                    subject: commit.subject.clone(),
                    found,
                });
            }
        }
    }
    Ok(History {
        entries,
        seen: commits.len(),
    })
}

impl History {
    /// Whether a promise that a commit took away is still gone, as far as known.
    pub fn has_open(&self) -> bool {
        self.entries
            .iter()
            .flat_map(|e| &e.found)
            .any(|w| w.is_back != Some(true))
    }

    pub fn text(&self, target: &str) -> String {
        let mut out = format!(
            "Commits that made a promise weaker in {}\n\n",
            visible(target)
        );
        let (mut open, mut back) = (0, 0);
        for entry in &self.entries {
            let _ = writeln!(
                out,
                "{}  {}  {}\n  {}",
                &entry.id[..entry.id.len().min(10)],
                entry.date,
                visible(&entry.author),
                visible(&entry.subject)
            );
            for w in &entry.found {
                let state = match w.is_back {
                    Some(true) => {
                        back += 1;
                        " It is back today."
                    }
                    Some(false) => {
                        open += 1;
                        " It is still so today."
                    }
                    None => "",
                };
                let _ = writeln!(
                    out,
                    "    {}  {}\n      {}{state}",
                    w.finding.rule_id,
                    visible(&w.finding.file),
                    visible(&w.finding.message.replace(" compared to diff base", ""))
                );
            }
            out.push('\n');
        }
        let many = |n: usize, one: &str| format!("{n} {one}{}", if n == 1 { "" } else { "s" });
        let _ = writeln!(
            out,
            "{} of {} that changed Rattle files.",
            self.entries.len(),
            many(self.seen, "commit")
        );
        if open + back > 0 {
            let _ = writeln!(out, "{open} still so today, {back} back since.");
        }
        out.push_str(
            "\nWeaker can be right, as when a promise was wrong. This says where to look.\n",
        );
        out
    }

    pub fn json(&self) -> String {
        let entries: Vec<String> = self
            .entries
            .iter()
            .map(|e| {
                let found: Vec<String> = e
                    .found
                    .iter()
                    .map(|w| {
                        let text = |t: &Option<String>| {
                            t.as_ref().map_or("null".into(), |t| format!("\"{}\"", escape_json(t)))
                        };
                        let is_back = w.is_back.map_or("null".to_string(), |b| b.to_string());
                        format!(
                            "{{\"rule_id\": \"{}\", \"file\": \"{}\", \"line\": {}, \"function\": {}, \"message\": \"{}\", \"back_today\": {is_back}}}",
                            w.finding.rule_id,
                            escape_json(&w.finding.file),
                            w.finding.line,
                            text(&w.name),
                            escape_json(&w.finding.message),
                        )
                    })
                    .collect();
                format!(
                    "    {{\"commit\": \"{}\", \"date\": \"{}\", \"author\": \"{}\", \"subject\": \"{}\", \"findings\": [{}]}}",
                    escape_json(&e.id),
                    escape_json(&e.date),
                    escape_json(&e.author),
                    escape_json(&e.subject),
                    found.join(", ")
                )
            })
            .collect();
        format!(
            "{{\n  \"commits_seen\": {},\n  \"commits\": [\n{}\n  ]\n}}\n",
            self.seen,
            entries.join(",\n")
        )
    }
}
