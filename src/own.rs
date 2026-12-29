//! Rules that a project writes for itself, as `[[rule]]` in `rattle-guard.toml`.
//!
//! They are a project's own taste, so they fail its gates and never touch its
//! score, which has to mean the same everywhere.

use crate::expr::split_conjuncts;
use crate::lexer::{
    clean_antt, clean_bazel, clean_rt, find_clauses, is_ident_char, parse_fns, FnDecl, LineIndex,
};
use crate::model::{Category, Finding, Severity};
use crate::scanner::{file_is_total, says_why};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Place {
    /// Rattle code, without comments and strings.
    #[default]
    Code,
    /// The clauses of contracts.
    Contracts,
    /// AnTT files.
    Proofs,
    /// Bazel files.
    Builds,
}

impl Place {
    pub fn read(word: &str) -> Option<Place> {
        Some(match word {
            "code" => Place::Code,
            "contracts" => Place::Contracts,
            "proofs" => Place::Proofs,
            "builds" => Place::Builds,
            _ => return None,
        })
    }
}

/// What `require` may ask of each public function.
pub const REQUIRED: [&str; 7] = [
    "safety",
    "ensures",
    "requires",
    "always",
    "total",
    "never_panics",
    "result",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnRule {
    pub id: &'static str,
    pub message: String,
    pub severity: Severity,
    /// Only these files and folders. Empty for all.
    pub files: Vec<String>,
    /// Files and folders in those that this isn't about.
    pub except: Vec<String>,
    /// Only functions of these names, where `*` is any text. Empty for all.
    pub functions: Vec<String>,
    /// Text that mustn't be there. `*` is any text on the same line.
    pub forbid: Vec<String>,
    pub place: Place,
    /// What each public function must have.
    pub require: Vec<String>,
    /// The least that a contract here must refuse, of 100 wrong answers.
    pub min_strength: Option<u32>,
}

/// Whether a pattern such as `contracts/*.rt` or `**/specs` names this file or a folder that it is in.
fn fits_path(pattern: &[&str], parts: &[&str]) -> bool {
    // For each place in the path, whether the pattern so far can end there.
    let mut can = vec![false; parts.len() + 1];
    can[0] = true;
    for part in pattern {
        let mut next = vec![false; parts.len() + 1];
        for i in 0..=parts.len() {
            if *part == "**" {
                next[i] = can[i] || i > 0 && next[i - 1];
            } else if i > 0 {
                next[i] = can[i - 1] && fits_name(part, parts[i - 1]);
            }
        }
        can = next;
    }
    // At the end of the path, or at a folder.
    can[1..].contains(&true)
}

/// Whether a name fits a pattern with `*` and `?`.
fn fits_name(pattern: &str, name: &str) -> bool {
    let name: Vec<char> = name.chars().collect();
    let mut can = vec![false; name.len() + 1];
    can[0] = true;
    for p in pattern.chars() {
        let mut next = vec![false; name.len() + 1];
        for i in 0..=name.len() {
            next[i] = if p == '*' {
                can[i] || i > 0 && next[i - 1]
            } else {
                i > 0 && can[i - 1] && (p == '?' || p == name[i - 1])
            };
        }
        can = next;
    }
    can[name.len()]
}

/// Whether one of these files and folders is or holds `file`.
pub fn is_in(places: &[String], file: &str) -> bool {
    places.iter().any(|f| {
        // `/contracts` is from the top of the project, as in CODEOWNERS.
        let f = f
            .trim_start_matches("./")
            .trim_start_matches('/')
            .trim_end_matches('/');
        if f.contains(['*', '?']) {
            let pattern: Vec<&str> = f.split('/').collect();
            let parts: Vec<&str> = file.split('/').collect();
            return fits_path(&pattern, &parts);
        }
        let rest = file.strip_prefix(f);
        rest.is_some_and(|rest| {
            f.is_empty() || f == "." || rest.is_empty() || rest.starts_with('/')
        })
    })
}

impl OwnRule {
    pub fn is_about(&self, file: &str) -> bool {
        (self.files.is_empty() || is_in(&self.files, file)) && !is_in(&self.except, file)
    }

    /// Whether this is about a function of this name.
    pub fn has_function(&self, name: &str) -> bool {
        self.functions.is_empty() || self.functions.iter().any(|f| fits(f, name))
    }

    pub fn finding(
        &self,
        file: &str,
        line: usize,
        column: usize,
        snippet: &str,
        why: &str,
    ) -> Finding {
        Finding {
            rule_id: self.id,
            severity: self.severity,
            category: Category::OwnRule,
            title: "Rule of This Project",
            file: file.to_string(),
            line,
            column,
            snippet: snippet.trim().to_string(),
            message: if self.message.is_empty() {
                why.to_string()
            } else {
                format!("{} {why}", self.message)
            },
            remediation: "This project made this rule in its `rattle-guard.toml`.",
            count: 1,
            proved: None,
            allowed: None,
        }
    }
}

/// Whether a name is what a pattern says from start to end.
fn fits(pattern: &str, name: &str) -> bool {
    let Some((first, rest)) = pattern.split_once('*') else {
        return pattern == name;
    };
    let Some(name) = name.strip_prefix(first) else {
        return false;
    };
    // Each place where the rest could go on.
    let mut ends = name.char_indices().map(|(at, _)| at).chain([name.len()]);
    ends.any(|at| fits(rest, &name[at..]))
}

/// Where a pattern fits in a line, in bytes. A word in it has to be a whole one.
fn find(line: &str, pattern: &str) -> Option<usize> {
    let pieces: Vec<&str> = pattern.split('*').filter(|p| !p.is_empty()).collect();
    let (first, rest) = pieces.split_first()?;
    let is_whole = |at: usize, piece: &str| {
        let ends = |c: Option<char>, p: Option<char>| {
            !(c.is_some_and(is_ident_char) && p.is_some_and(is_ident_char))
        };
        ends(line[..at].chars().next_back(), piece.chars().next())
            && ends(
                line[at + piece.len()..].chars().next(),
                piece.chars().next_back(),
            )
    };
    // Next to a `*`, a piece may be part of a word.
    let is_plain = pieces.len() == 1 && !pattern.contains('*');
    for (at, _) in line.match_indices(first) {
        if is_plain && !is_whole(at, first) {
            continue;
        }
        let mut from = at + first.len();
        let fits = rest.iter().all(|piece| match line[from..].find(piece) {
            Some(next) => {
                from += next + piece.len();
                true
            }
            None => false,
        });
        if fits {
            return Some(at);
        }
    }
    None
}

pub fn check(file: &str, raw: &str, rules: &[OwnRule], in_total: bool) -> Vec<Finding> {
    let mut out = Vec::new();
    if rules.is_empty() {
        return out;
    }
    let raw_lines: Vec<&str> = raw.lines().collect();
    let shown = |line: usize| raw_lines.get(line - 1).copied().unwrap_or("");
    let (is_rt, is_antt) = (file.ends_with(".rt"), file.ends_with(".antt"));
    for rule in rules.iter().filter(|r| r.is_about(file)) {
        if !rule.forbid.is_empty() {
            // Each piece of text to look in, with its line and column.
            let texts: Vec<(usize, String)> = match rule.place {
                Place::Code if is_rt => numbered(&clean_rt(raw)),
                Place::Proofs if is_antt => numbered(&clean_antt(raw)),
                Place::Builds if !is_rt && !is_antt => numbered(&clean_bazel(raw, true)),
                Place::Contracts if is_rt => {
                    let chars: Vec<char> = clean_rt(raw).chars().collect();
                    let lines = LineIndex::new(&chars);
                    find_clauses(&chars)
                        .into_iter()
                        .map(|c| {
                            let io = if c.io { " io" } else { "" };
                            let text = format!("{}{io} {{ {} }}", c.keyword, c.body);
                            (lines.locate(c.offset).0, text)
                        })
                        .collect()
                }
                _ => Vec::new(),
            };
            for (line, text) in &texts {
                for pattern in &rule.forbid {
                    if let Some(at) = find(text, pattern) {
                        let column = if rule.place == Place::Contracts {
                            1
                        } else {
                            text[..at].chars().count() + 1
                        };
                        out.push(rule.finding(
                            file,
                            *line,
                            column,
                            shown(*line),
                            &format!("It has `{pattern}`."),
                        ));
                    }
                }
            }
        }
        if !rule.require.is_empty() && is_rt {
            let clean = clean_rt(&crate::macros::text(raw));
            let chars: Vec<char> = clean.chars().collect();
            let lines = LineIndex::new(&chars);
            let all_total = in_total || file_is_total(&clean);
            if rule.require.iter().any(|r| r == "safety") {
                for (i, line) in clean.lines().enumerate() {
                    let at = crate::lexer::find_word(line, "unsafe");
                    if let Some(at) = at.filter(|_| !says_why(&raw_lines, i)) {
                        let why = "No `SAFETY:` comment says why this `unsafe` is fine.";
                        let column = line[..at].chars().count() + 1;
                        out.push(rule.finding(file, i + 1, column, shown(i + 1), why));
                    }
                }
            }
            let asked = |d: &&FnDecl| d.is_pub && rule.has_function(&d.name);
            for decl in parse_fns(&chars).iter().filter(asked) {
                let is_total = decl.is_total || (all_total && !decl.is_partial());
                let has = |what: &str| match what {
                    "total" => is_total,
                    "never_panics" => is_total || decl.prefix.contains("#[never_panics]"),
                    "result" => {
                        matches!(decl.return_type.as_deref(), None | Some("()" | "!"))
                            || decl.bodies("ensures").iter().any(|c| {
                                split_conjuncts(&c.body)
                                    .iter()
                                    .any(|c| crate::lexer::find_word(c, "result").is_some())
                            })
                    }
                    "safety" => true,
                    clause => decl.has(clause),
                };
                for what in rule.require.iter().filter(|w| !has(w)) {
                    let (line, column) = lines.locate(decl.offset);
                    let what = match what.as_str() {
                        "total" => "`#[total]`".to_string(),
                        "never_panics" => "`#[never_panics]` or `#[total]`".to_string(),
                        "result" => "a clause about its `result`".to_string(),
                        clause => format!("`{clause}`"),
                    };
                    out.push(rule.finding(
                        file,
                        line,
                        column,
                        shown(line),
                        &format!("Public function `{}` has no {what}.", decl.name),
                    ));
                }
            }
        }
    }
    out
}

fn numbered(text: &str) -> Vec<(usize, String)> {
    text.lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
        .map(|(i, l)| (i + 1, l.to_string()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_fit_from_start_to_end() {
        for (pattern, name, is) in [
            ("verify_*", "verify_tag", true),
            ("verify_*", "reverify_tag", false),
            ("*_eq", "ct_eq", true),
            ("*_eq", "ct_eq_all", false),
            ("a*b*c", "aXbYbc", true),
            ("open", "open", true),
            ("open", "opened", false),
        ] {
            assert_eq!(fits(pattern, name), is, "{pattern} {name}");
        }
    }

    #[test]
    fn finds_whole_words_and_stars() {
        assert_eq!(find("let x = unsafe { y };", "unsafe"), Some(8));
        assert_eq!(find("let unsafely = 1;", "unsafe"), None);
        assert_eq!(find("a.unwrap()", ".unwrap()"), Some(1));
        assert_eq!(find("result ≤ 255", "result ≤*"), Some(0));
        assert_eq!(find("é specs.weak x", "specs.*"), Some(3));
        assert_eq!(find("b then a", "a*b"), None);
        assert_eq!(find("anything", "*"), None);
    }
}
