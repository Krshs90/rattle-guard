//! Functions that Rattle doesn't check: what an `extern` block declares. Rattle
//! takes each contract there as an axiom, so one that promises more isn't better,
//! and every change to one is a change to what a proof rests on.

use std::collections::BTreeMap;

use crate::lexer::{clean_rt, find_word, parse_fns, FnDecl, LineIndex};
use crate::model::Finding;
use crate::scanner::{foreign_blocks, push_finding, split_top_level_commas};

pub struct Foreign {
    pub name: String,
    pub line: usize,
    /// Its declaration with one space between words: what Rattle assumes.
    pub says: String,
}

/// The functions that the `extern` blocks of a file declare.
pub fn functions(raw: &str) -> Vec<Foreign> {
    let clean = clean_rt(raw);
    if find_word(&clean, "extern").is_none() {
        return Vec::new();
    }
    let chars: Vec<char> = clean.chars().collect();
    let blocks = foreign_blocks(&chars, raw);
    let lines = LineIndex::new(&chars);
    parse_fns(&chars)
        .into_iter()
        .filter(|d| blocks.iter().any(|(a, b)| *a < d.offset && d.offset < *b))
        .map(|d| {
            let header: String = chars[d.offset..d.header_end.min(chars.len())]
                .iter()
                .collect();
            let is_safe = find_word(&d.prefix, "safe").is_some();
            let words: Vec<&str> = header.split_whitespace().collect();
            Foreign {
                line: lines.locate(d.offset).0,
                says: format!("{}{}", if is_safe { "safe " } else { "" }, words.join(" ")),
                name: d.name,
            }
        })
        .collect()
}

/// What a change makes a proof assume about code in other languages.
pub fn compare(file: &str, old: &str, new: &str, findings: &mut Vec<Finding>) {
    let now = functions(new);
    if now.is_empty() {
        return;
    }
    let mut before: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for f in functions(old) {
        before.entry(f.name).or_default().push(f.says);
    }
    let lines: Vec<&str> = new.lines().collect();
    for f in now {
        let message = match before.get(&f.name) {
            Some(known) if known.contains(&f.says) => continue,
            Some(_) => format!("The declaration of the foreign function `{}` says something else now. Rattle takes it on trust, so no proof fails if it is wrong.", f.name),
            None => format!("This change adds the foreign function `{}`. Rattle takes what its declaration says on trust.", f.name),
        };
        let shown = lines.get(f.line - 1).copied().unwrap_or_default();
        push_finding(findings, "RG052", file, f.line, 1, shown, message);
    }
}

/// Parameters without the types of functions among them. What a callback takes isn't
/// what this takes.
pub fn without_functions(params: &str) -> String {
    let mut out = String::new();
    let mut rest = params;
    while let Some(at) = rest.find("fn(") {
        out.push_str(&rest[..at]);
        let mut depth = 0i32;
        let end = rest[at + 2..].find(|c| {
            depth += i32::from(c == '(') - i32::from(c == ')');
            depth == 0
        });
        rest = end.map_or("", |end| &rest[at + 2 + end + 1..]);
    }
    out + rest
}

/// The length of a raw buffer that no clause mentions, for a foreign function that
/// has some. A pointer without a length says nothing of how far the code may go.
pub fn loose_length(decl: &FnDecl) -> Option<(String, String)> {
    const LENGTHS: [&str; 10] = [
        "len", "length", "size", "count", "n", "nbytes", "nbyte", "bytes", "num", "cap",
    ];
    const NUMBERS: [&str; 7] = ["usize", "u32", "u64", "i32", "i64", "size_t", "c_int"];
    let params: Vec<(&str, &str)> = split_top_level_commas(&decl.params)
        .into_iter()
        .filter_map(|p| p.split_once(':'))
        .map(|(name, ty)| (name.trim(), ty.trim()))
        .collect();
    let (buffer, _) = params
        .iter()
        .find(|(_, ty)| ty.starts_with("*mut ") || ty.starts_with("*const "))?;
    let (length, _) = params.iter().find(|(name, ty)| {
        let last = name.rsplit('_').next().unwrap_or(name);
        LENGTHS.contains(&last) && NUMBERS.contains(ty)
    })?;
    let is_named = |name: &str| {
        decl.clauses
            .iter()
            .any(|c| find_word(&c.body, name).is_some())
    };
    (is_named(buffer) && !is_named(length)).then(|| ((*buffer).to_string(), (*length).to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: &str = "unsafe extern \"C\" {\n    fn read(fd: i32, buf: *mut u8, len: usize) -> isize\n        ensures { result ≤ 0 };\n    safe fn abs(x: i32) -> i32;\n}\n";

    fn said(old: &str, new: &str) -> Vec<String> {
        let mut out = Vec::new();
        compare("src/lib.rt", old, new, &mut out);
        out.into_iter()
            .map(|f| format!("{}: {}", f.line, f.message))
            .collect()
    }

    #[test]
    fn finds_what_a_change_assumes() {
        assert!(said(ONE, ONE).is_empty());
        assert!(said(ONE, &format!("// More.\n{}", ONE.replace("    ", "  "))).is_empty());
        for (old, new) in [
            ("result ≤ 0", "result ≤ 5"),
            ("usize)", "u32)"),
            ("fn read", "safe fn read"),
        ] {
            let found = said(ONE, &ONE.replace(old, new));
            assert!(
                found.len() == 1
                    && found[0].starts_with("2: ")
                    && found[0].contains("something else"),
                "{found:?}"
            );
        }
        assert!(
            said(ONE, &ONE.replace("abs", "labs"))[0].contains("adds the foreign function `labs`")
        );
        // A body of our own is checked, and one that is gone is assumed no more.
        let own = "extern \"C\" fn f(x: i32) -> i32 { x }\n";
        assert!(said("", own).is_empty());
        assert!(said(ONE, "fn f() {}\n").is_empty());
    }

    #[test]
    fn finds_a_length_that_nothing_mentions() {
        let of = |text: &str| {
            let chars: Vec<char> = clean_rt(text).chars().collect();
            loose_length(&parse_fns(&chars)[0])
        };
        let one = "fn read(buf: *mut u8, buf_len: usize) -> isize requires* { specs.room buf };";
        assert_eq!(of(one).unwrap(), ("buf".into(), "buf_len".into()));
        assert!(of(&one.replace("room buf", "room buf buf_len")).is_none());
        assert!(of(&one.replace("buf_len", "flags")).is_none());
        assert!(of("fn f(x: &[u8], len: usize) ensures { x };").is_none());
    }
}
