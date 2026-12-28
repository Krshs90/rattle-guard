//! `rattle-guard review`: the text that a person still has to read. A proof
//! covers the code, so what is left is the contracts and what they cite.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::fs;
use std::io;
use std::path::Path;

use crate::lexer::{clean_rt, is_ident_char, parse_fns, scopes, LineIndex};
use crate::output::text::visible;
use crate::scanner::{
    constants, file_is_total, foreign_blocks, read_text_lossy, scan_path_with_options,
    source_files, spec_definitions, ScanOptions,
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

/// A public contract, with all that it says.
pub struct Contract {
    pub file: String,
    pub line: usize,
    pub name: String,
    /// The line that it starts on.
    pub head: String,
    clauses: Vec<String>,
    cites: BTreeSet<String>,
    /// Its types and clauses, and each definition that they cite, however deep.
    pub says: String,
    /// Whether it is about code in another language, which no proof covers.
    pub is_foreign: bool,
    /// What it is in, such as `impl Account`, if its file has another of its name.
    pub scope: Option<String>,
}

/// The contracts of a folder, the definitions that they may cite, and the
/// places of public functions that say nothing.
struct Found {
    contracts: Vec<Contract>,
    definitions: BTreeMap<String, Vec<(String, String)>>,
    silent: Vec<String>,
}

fn find(target: &Path, opts: &ScanOptions) -> io::Result<Found> {
    let mut out = Found {
        contracts: Vec::new(),
        definitions: BTreeMap::new(),
        silent: Vec::new(),
    };
    for (path, rel) in source_files(target, opts)? {
        let raw = read_text_lossy(&path)?;
        if rel.ends_with(".antt") {
            if rel.split('/').any(|seg| seg == "specs") {
                for (name, line, text) in spec_definitions(&raw) {
                    out.definitions
                        .entry(name)
                        .or_default()
                        .push((format!("{rel}:{line}"), text.trim().replace('\n', "")));
                }
            }
            continue;
        }
        if !rel.ends_with(".rt") {
            continue;
        }
        for (name, line, text) in constants(&raw) {
            out.definitions
                .entry(name)
                .or_default()
                .push((format!("{rel}:{line}"), text));
        }
        let clean = clean_rt(&crate::macros::text(&raw));
        let chars: Vec<char> = clean.chars().collect();
        let lines = LineIndex::new(&chars);
        let raw_lines: Vec<&str> = raw.lines().collect();
        let all_total = file_is_total(&clean);
        let foreign = foreign_blocks(&chars, &raw);
        let decls = parse_fns(&chars);
        let scopes = scopes(&chars, &decls);
        let from = out.contracts.len();
        for (decl, scope) in decls.into_iter().zip(scopes) {
            let is_foreign = foreign
                .iter()
                .any(|(a, b)| *a < decl.offset && decl.offset < *b);
            if !decl.is_pub && decl.name != "main" && !is_foreign {
                continue;
            }
            let line = lines.locate(decl.offset).0;
            if decl.clauses.is_empty() && !is_foreign {
                out.silent.push(format!("{rel}:{line}  {}", decl.name));
                continue;
            }
            let clauses: Vec<String> = decl
                .clauses
                .iter()
                .map(|c| {
                    let io = if c.io { " io" } else { "" };
                    format!("{}{io} {{ {} }}", c.keyword, c.body)
                })
                .collect();
            let marks: String = ["#[never_panics]", "#[unconfined]"]
                .into_iter()
                .filter(|m| decl.prefix.contains(m))
                .collect();
            let is_total = decl.is_total || (all_total && !decl.is_partial());
            let params: Vec<&str> = decl.params.split_whitespace().collect();
            out.contracts.push(Contract {
                says: format!(
                    "{marks}{} {is_total} {}({}) -> {}\n{}\n",
                    if is_foreign { " foreign" } else { "" },
                    decl.name,
                    params.join(" "),
                    decl.return_type.as_deref().unwrap_or("()"),
                    clauses.join("\n")
                ),
                cites: decl.clauses.iter().flat_map(|c| cited(&c.body)).collect(),
                file: rel.clone(),
                line,
                head: raw_lines.get(line - 1).unwrap_or(&"").trim().to_string(),
                name: decl.name,
                clauses,
                is_foreign,
                scope: Some(scope),
            });
        }
        // Alone, a name says enough, and then a move into another module changes nothing.
        let mut count: BTreeMap<String, usize> = BTreeMap::new();
        for c in &out.contracts[from..] {
            *count.entry(c.name.clone()).or_default() += 1;
        }
        for c in &mut out.contracts[from..] {
            if count[&c.name] == 1 {
                c.scope = None;
            }
        }
    }
    Ok(out)
}

/// Adds the names that these definitions cite in turn.
fn all_cited(
    wanted: &BTreeSet<String>,
    definitions: &BTreeMap<String, Vec<(String, String)>>,
) -> BTreeSet<String> {
    let mut out = wanted.clone();
    let mut queue: Vec<String> = wanted.iter().cloned().collect();
    while let Some(name) = queue.pop() {
        for (_, text) in definitions.get(&name).into_iter().flatten() {
            for word in text.split(|c: char| !(is_ident_char(c) || c == '-')) {
                if definitions.contains_key(word) && out.insert(word.to_string()) {
                    queue.push(word.to_string());
                }
            }
        }
    }
    out
}

/// Each public contract, with all that it says.
pub fn contracts(target: &Path, opts: &ScanOptions) -> io::Result<Vec<Contract>> {
    let mut found = find(target, opts)?;
    for contract in &mut found.contracts {
        for name in all_cited(&contract.cites, &found.definitions) {
            for (_, text) in found.definitions.get(&name).into_iter().flatten() {
                contract.says.push_str(text);
                contract.says.push('\n');
            }
        }
    }
    Ok(found.contracts)
}

pub fn render(target: &Path, opts: &ScanOptions) -> io::Result<String> {
    let report = scan_path_with_options(target, opts)?;
    let Found {
        contracts: all,
        definitions,
        silent,
    } = find(target, opts)?;
    let count = all.len();
    let mut contracts = String::new();
    let mut wanted = BTreeSet::new();
    for c in &all {
        wanted.extend(c.cites.iter().cloned());
        let _ = writeln!(
            contracts,
            "  {}",
            visible(&format!(
                "{}:{}  {}{}",
                c.file,
                c.line,
                c.name,
                if c.is_foreign {
                    "  (foreign: Rattle takes this on trust)"
                } else {
                    ""
                }
            ))
        );
        for clause in &c.clauses {
            let _ = writeln!(contracts, "      {}", visible(clause));
        }
    }
    let wanted = all_cited(&wanted, &definitions);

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
        for (place, text) in &definitions[name] {
            let _ = writeln!(out, "  {}", visible(&format!("{place}  {text}")));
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
