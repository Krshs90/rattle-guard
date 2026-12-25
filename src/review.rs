//! `rattle-guard review`: the text that a person still has to read. A proof
//! covers the code, so what is left is the contracts and what they cite.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::fs;
use std::io;
use std::path::Path;

use crate::lexer::{clean_rt, is_ident_char, parse_fns, LineIndex};
use crate::output::text::visible;
use crate::scanner::{
    constants, read_text_lossy, scan_path_with_options, source_files, spec_definitions, ScanOptions,
};

/// What makes a build rest on something unproved.
pub const TRUST_RULES: &[&str] = &["RG003", "RG004", "RG005", "RG007", "RG011", "RG019"];

/// The names after `specs.` and `types.` in a clause, without their modules.
fn cited(body: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for word in body.split(|c: char| !(is_ident_char(c) || c == '.' || c == '-')) {
        if word.starts_with("specs.") || word.starts_with("types.") {
            if let Some(name) = word.rsplit('.').next().filter(|n| !n.is_empty()) {
                out.insert(name.to_string());
            }
        }
    }
    out
}

pub fn render(target: &Path, opts: &ScanOptions) -> io::Result<String> {
    let report = scan_path_with_options(target, opts)?;
    let mut contracts = String::new();
    let mut count = 0usize;
    let mut silent = Vec::new();
    let mut wanted = BTreeSet::new();
    let mut definitions: BTreeMap<String, Vec<String>> = BTreeMap::new();

    for (path, rel) in source_files(target, opts)? {
        let raw = read_text_lossy(&path)?;
        if rel.ends_with(".antt") {
            if rel.split('/').any(|seg| seg == "specs") {
                for (name, line, text) in spec_definitions(&raw) {
                    definitions
                        .entry(name)
                        .or_default()
                        .push(format!("{rel}:{line}  {}", text.trim().replace('\n', "")));
                }
            }
            continue;
        }
        if !rel.ends_with(".rt") {
            continue;
        }
        for (name, line, text) in constants(&raw) {
            definitions
                .entry(name)
                .or_default()
                .push(format!("{rel}:{line}  {text}"));
        }
        let chars: Vec<char> = clean_rt(&raw).chars().collect();
        let lines = LineIndex::new(&chars);
        for decl in parse_fns(&chars) {
            if !decl.is_pub && decl.name != "main" {
                continue;
            }
            let at = format!("{rel}:{}  {}", lines.locate(decl.offset).0, decl.name);
            if decl.clauses.is_empty() {
                silent.push(at);
                continue;
            }
            count += 1;
            let _ = writeln!(contracts, "  {}", visible(&at));
            for clause in &decl.clauses {
                wanted.extend(cited(&clause.body));
                let _ = writeln!(
                    contracts,
                    "      {}{} {{ {} }}",
                    clause.keyword,
                    if clause.io { " io" } else { "" },
                    visible(&clause.body)
                );
            }
        }
    }

    // A definition can cite others, and those need reading too.
    let mut queue: Vec<String> = wanted.iter().cloned().collect();
    while let Some(name) = queue.pop() {
        for text in definitions.get(&name).into_iter().flatten() {
            for word in text.split(|c: char| !(is_ident_char(c) || c == '-')) {
                if definitions.contains_key(word) && wanted.insert(word.to_string()) {
                    queue.push(word.to_string());
                }
            }
        }
    }

    let mut out = String::new();
    let _ = writeln!(
        out,
        "What to read in {}\n\nA proof covers the code. These say what was proved.\n",
        visible(&target.display().to_string())
    );
    let _ = writeln!(out, "CONTRACTS ({count})\n{contracts}");

    let (known, unknown): (Vec<_>, Vec<_>) =
        wanted.iter().partition(|n| definitions.contains_key(*n));
    let _ = writeln!(out, "WHAT THEY CITE ({})", known.len());
    for name in known {
        for text in &definitions[name] {
            let _ = writeln!(out, "  {}", visible(text));
        }
    }
    if !unknown.is_empty() {
        let names: Vec<String> = unknown.iter().map(|n| visible(n)).collect();
        let _ = writeln!(out, "  Not found here: {}", names.join(", "));
    }

    let trusted: Vec<_> = report
        .findings
        .iter()
        .filter(|f| TRUST_RULES.contains(&f.rule_id))
        .collect();
    let _ = writeln!(out, "\nTRUSTED WITHOUT PROOF ({})", trusted.len());
    for f in trusted {
        let _ = writeln!(
            out,
            "  {}:{}  {}",
            visible(&f.file),
            f.line,
            visible(&f.snippet)
        );
    }
    let _ = writeln!(out, "\nPUBLIC AND SAYING NOTHING ({})", silent.len());
    for at in silent {
        let _ = writeln!(out, "  {}", visible(&at));
    }
    for note in &report.notes {
        let _ = writeln!(out, "\nNote: {}", visible(note));
    }
    Ok(out)
}

/// Writes a report file without following a link that is already there.
pub fn write_file(path: &Path, text: &str) -> io::Result<()> {
    if fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "refusing to write through a symbolic link",
        ));
    }
    fs::write(path, text)
}
