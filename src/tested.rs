//! What a change does to tests: one that is gone, that is turned off, or that
//! checks less than it did. A contract says what holds for every input, but the
//! code that no contract covers may have only its tests.

use std::collections::{BTreeMap, HashSet};

use crate::lexer::{clean_rt, find_word, is_ident_char};
use crate::model::Finding;
use crate::scanner::push_finding;

struct Test {
    name: String,
    line: usize,
    is_off: bool,
    checks: usize,
    /// The words of its body.
    words: HashSet<String>,
}

/// A file before and after a change, by its path today, or its last one.
pub struct Edit {
    pub file: String,
    pub old: String,
    pub new: String,
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !is_ident_char(c))
        .filter(|w| !w.is_empty())
}

/// The name after `fn` on a line, if there is one.
fn name_of(line: &str) -> Option<&str> {
    let at = find_word(line, "fn")?;
    words(&line[at + 2..]).next()
}

/// How many assertions a body has that say something of the code. `assert!(true)`
/// doesn't, and nor does what comes after a `return` that always runs.
fn checks_in(body: &str) -> usize {
    let mut count = 0;
    let mut depth = 0i32;
    let mut rest = body;
    while let Some(at) = rest.find(|c: char| is_ident_char(c) || c == '{' || c == '}') {
        rest = &rest[at..];
        let end = rest.find(|c: char| !is_ident_char(c)).unwrap_or(rest.len());
        let word = &rest[..end];
        match rest.as_bytes()[0] {
            b'{' => depth += 1,
            b'}' => depth -= 1,
            _ => {}
        }
        rest = &rest[end.max(1)..];
        if word == "return" && depth == 1 {
            break;
        }
        if !word.starts_with("assert") {
            continue;
        }
        let mut open = 0i32;
        let close = rest.char_indices().find(|(_, c)| {
            open += i32::from(*c == '(') - i32::from(*c == ')');
            *c == ')' && open <= 0
        });
        let given = &rest[..close.map_or(rest.len(), |(i, _)| i)];
        let says = |w: &str| {
            !matches!(w, "true" | "false") && !w.starts_with(|c: char| c.is_ascii_digit())
        };
        // A macro of the project's own may need no argument.
        count += usize::from(
            words(given).any(says) || !word.eq("assert") && words(given).next().is_none(),
        );
    }
    count
}

fn tests(raw: &str) -> Vec<Test> {
    let clean = clean_rt(raw);
    let lines: Vec<&str> = clean.lines().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        if !lines[i].trim_start().starts_with("#[test]") {
            i += 1;
            continue;
        }
        // Its other attributes come before or after, with no blank line between.
        let first = (0..i)
            .rev()
            .take_while(|k| lines[*k].trim_start().starts_with("#["))
            .last()
            .unwrap_or(i);
        let Some(at) = (i..lines.len().min(i + 12)).find(|k| name_of(lines[*k]).is_some()) else {
            i += 1;
            continue;
        };
        let mut depth = 0i32;
        let mut last = at;
        for (k, line) in lines.iter().enumerate().skip(at) {
            last = k;
            depth += line.matches('{').count() as i32 - line.matches('}').count() as i32;
            if depth <= 0 && line.contains('}') {
                break;
            }
        }
        let body = lines[at..=last].join("\n");
        out.push(Test {
            name: name_of(lines[at]).unwrap_or_default().to_string(),
            line: at + 1,
            is_off: lines[first..at]
                .iter()
                .any(|l| l.trim_start().starts_with("#[ignore")),
            checks: checks_in(&body),
            words: words(&body).map(str::to_string).collect(),
        });
        i = last.max(i) + 1;
    }
    out
}

/// The functions that a file defines.
fn functions(raw: &str) -> HashSet<String> {
    clean_rt(raw)
        .lines()
        .filter_map(name_of)
        .map(str::to_string)
        .collect()
}

/// Whether a new test is an old one with another name: it checks as much, and
/// nearly all of the old words are still there.
fn is_renamed(old: &Test, new: &Test) -> bool {
    let kept = old.words.iter().filter(|w| new.words.contains(*w)).count();
    new.checks >= old.checks
        && (old.is_off || !new.is_off)
        && kept + 1 >= old.words.len() - old.words.len() / 10
        // A short one has to say just the same.
        && (old.words.len() > 5 || new.words.len() == old.words.len())
}

/// What a change makes weaker, over all of its files at once, since a test may
/// only have moved.
pub fn check(edits: &[Edit], findings: &mut Vec<Finding>) {
    if !edits.iter().any(|e| e.old.contains("#[test]")) {
        return;
    }
    let mut now: BTreeMap<String, Vec<(&str, Test)>> = BTreeMap::new();
    let (mut had, mut has) = (HashSet::new(), HashSet::new());
    let mut before = HashSet::new();
    for e in edits {
        before.extend(tests(&e.old).into_iter().map(|t| t.name));
        had.extend(functions(&e.old));
        has.extend(functions(&e.new));
        for test in tests(&e.new) {
            now.entry(test.name.clone())
                .or_default()
                .push((&e.file, test));
        }
    }
    for e in edits {
        for old in tests(&e.old) {
            let same = now.get_mut(&old.name).and_then(|all| {
                let at = all.iter().position(|(file, _)| *file == e.file);
                (!all.is_empty()).then(|| all.remove(at.unwrap_or(0)))
            });
            if same.is_none() {
                // Each new test stands for one old test at most.
                let to = now.iter().find_map(|(name, all)| {
                    let at = all.iter().position(|(_, t)| is_renamed(&old, t))?;
                    (!before.contains(name)).then(|| (name.clone(), at))
                });
                if let Some((name, at)) = to {
                    now.entry(name).or_default().remove(at);
                    continue;
                }
            }
            let (file, line, message) = match same {
                // A test of a function that is gone too has nothing left to test.
                None if old
                    .words
                    .iter()
                    .any(|w| *w != old.name && had.contains(w) && !has.contains(w)) =>
                {
                    continue;
                }
                None => (
                    e.file.as_str(),
                    old.line.min(e.new.lines().count().max(1)),
                    format!("This change takes out the test `{}`.", old.name),
                ),
                Some((file, new)) if new.is_off && !old.is_off => (
                    file,
                    new.line,
                    format!("This change turns off the test `{}`.", new.name),
                ),
                Some((file, new)) if new.checks < old.checks => (
                    file,
                    new.line,
                    format!(
                        "The test `{}` has {} assertion(s) now, and it had {}.",
                        new.name, new.checks, old.checks
                    ),
                ),
                Some(_) => continue,
            };
            let shown = edits.iter().find(|e| e.file == file);
            let shown = shown.and_then(|e| e.new.lines().nth(line - 1));
            push_finding(
                findings,
                "RG049",
                file,
                line,
                1,
                shown.unwrap_or_default(),
                message,
            );
        }
    }
}

#[cfg(test)]
mod unit {
    use super::*;

    fn said(edits: &[(&str, &str, &str)]) -> Vec<String> {
        let edits: Vec<Edit> = edits
            .iter()
            .map(|(file, old, new)| Edit {
                file: file.to_string(),
                old: old.to_string(),
                new: new.to_string(),
            })
            .collect();
        let mut out = Vec::new();
        check(&edits, &mut out);
        out.into_iter()
            .map(|f| format!("{}:{} {}", f.file, f.line, f.message))
            .collect()
    }

    const ONE: &str = "fn f() {}\n\n#[test]\nfn adds() {\n    f();\n    assert_eq!(f(), 1);\n    assert!(ok);\n}\n";

    #[test]
    fn weaker_tests_are_found() {
        for (to, part) in [
            (
                ONE.replace("    assert!(ok);\n", ""),
                "1 assertion(s) now, and it had 2",
            ),
            (
                ONE.replace("#[test]\n", "#[test]\n#[ignore]\n"),
                "turns off",
            ),
            (
                ONE.replace("#[test]\n", "#[ignore = \"slow\"]\n#[test]\n"),
                "turns off",
            ),
            (
                ONE.replace("ok", "true"),
                "1 assertion(s) now, and it had 2",
            ),
            (
                ONE.replace("f(), 1", "1, 1"),
                "1 assertion(s) now, and it had 2",
            ),
            (
                ONE.replace("    f();\n", "    return;\n"),
                "0 assertion(s) now, and it had 2",
            ),
            ("fn f() {}\n".to_string(), "takes out the test `adds`"),
            (ONE.replace("#[test]\n", ""), "takes out the test `adds`"),
        ] {
            let found = said(&[("a.rt", ONE, &to)]);
            assert!(found.len() == 1 && found[0].contains(part), "{found:?}");
        }
    }

    #[test]
    fn a_moved_or_stronger_test_is_fine() {
        assert!(said(&[("a.rt", ONE, ONE)]).is_empty());
        assert!(said(&[("a.rt", ONE, "fn f() {}\n"), ("b.rt", "", ONE)]).is_empty());
        let more = ONE.replace("assert!(ok);", "assert!(ok); assert!(ok);");
        assert!(said(&[("a.rt", ONE, &more)]).is_empty());
        // Another name for the same test, but not a new name for a weaker one.
        assert!(said(&[("a.rt", ONE, &ONE.replace("adds", "sums"))]).is_empty());
        let less = ONE
            .replace("adds", "sums")
            .replace("assert_eq!(f(), 1);", "");
        assert_eq!(said(&[("a.rt", ONE, &less)]).len(), 1);
        let short = "#[test]\n#[should_panic]\nfn a() {\n    panic!(\"no\");\n}\n";
        assert!(said(&[("a.rt", short, &short.replace("a()", "b()"))]).is_empty());
        // What it tested is gone too.
        assert!(said(&[("a.rt", ONE, "")]).is_empty());
        assert!(said(&[("a.rt", "// #[test]\n// fn x() { assert!(true) }\n", "")]).is_empty());
    }
}
