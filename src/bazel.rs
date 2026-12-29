//! The targets of a Bazel file: which are only for tests, and which are a copy
//! of another that is proved.

use std::collections::{HashMap, HashSet};

use crate::lexer::{clean_bazel, find_word, is_ident_char};
use crate::scanner::{bazel_settings, is_nonempty_list, is_test_path, lines_of, Names};

/// One `rule(name = "x", ..)`.
#[derive(Debug)]
pub struct Target {
    pub name: String,
    /// The first and last line.
    pub lines: (usize, usize),
    pub is_test: bool,
    pub is_unproved: bool,
    /// Why `bazel build //...` skips it, if it does, and the line that says so.
    hidden: Option<(usize, &'static str)>,
    /// Whether it makes a program, and not a library.
    pub is_program: bool,
    /// The target whose proofs this one checks, for a `theorem_test`.
    pub checks: Option<String>,
    /// The rule and its arguments, apart from those that change no meaning.
    same: Vec<String>,
}

/// The targets of one file, with what it takes to look one up quickly.
pub struct Targets {
    all: Vec<Target>,
    /// The innermost target on each line, from 1.
    on_line: Vec<Option<usize>>,
    /// The first proved target of each make.
    proved: HashMap<Vec<String>, usize>,
    checked: HashSet<String>,
}

impl Targets {
    pub fn read(raw: &str) -> Targets {
        let all = targets(raw);
        let mut on_line = vec![None; raw.matches('\n').count() + 2];
        let mut order: Vec<usize> = (0..all.len()).collect();
        // The shortest one is painted last, and of two alike the first.
        order.sort_by_key(|&i| std::cmp::Reverse((all[i].lines.1 - all[i].lines.0, i)));
        for i in order {
            on_line[all[i].lines.0..=all[i].lines.1].fill(Some(i));
        }
        let mut proved = HashMap::new();
        for (i, t) in all.iter().enumerate() {
            if !t.is_unproved && !t.is_test {
                proved.entry(t.same.clone()).or_insert(i);
            }
        }
        let checked = all.iter().filter_map(|t| t.checks.clone()).collect();
        Targets {
            all,
            on_line,
            proved,
            checked,
        }
    }

    /// The innermost target that a line is in.
    pub fn at(&self, line: usize) -> Option<&Target> {
        self.on_line
            .get(line)
            .copied()
            .flatten()
            .map(|i| &self.all[i])
    }

    /// The target that is the same as this one, and has its proofs.
    pub fn proved_twin(&self, of: &Target) -> Option<&Target> {
        let twin = self.proved.get(&of.same).map(|&i| &self.all[i])?;
        (twin.name != of.name).then_some(twin)
    }

    /// Whether a `theorem_test` in this file checks the proofs of a target.
    pub fn is_checked(&self, of: &Target) -> bool {
        self.checked.contains(&of.name)
    }

    /// Whether what this file says at a line is about a test alone.
    pub fn is_for_tests(&self, file: &str, line: usize) -> bool {
        is_test_path(file) || self.at(line).is_some_and(|t| t.is_test)
    }
}

/// Whether a folder of this file is for examples or benchmarks.
pub fn is_for_show(file: &str) -> bool {
    file.rsplit_once('/')
        .is_some_and(|(folders, _)| folders.split('/').any(is_show_name))
}

/// Words in the name of a folder or a program that shows or tries something out.
/// Nobody ships what these build, and what they try has proofs of its own.
const FOR_SHOW: [&str; 23] = [
    "trial",
    "trials",
    "bench",
    "benches",
    "benchmark",
    "benchmarks",
    "corpus",
    "demo",
    "demos",
    "example",
    "examples",
    "experiment",
    "experimental",
    "experiments",
    "fixture",
    "fixtures",
    "fuzz",
    "harness",
    "interop",
    "parity",
    "probe",
    "probes",
    "smoke",
];

/// Whether the comment right above a target says that it is for tests.
pub fn is_said_for_tests(lines: &[&str], first: usize) -> bool {
    lines[..(first - 1).min(lines.len())]
        .iter()
        .rev()
        .map_while(|l| l.strip_prefix('#'))
        .any(|l| {
            ["test", "tests", "benchmark", "benchmarks"]
                .iter()
                .any(|w| find_word(l, w).is_some())
        })
}

pub fn is_show_name(name: &str) -> bool {
    name.split(['_', '-']).any(|w| FOR_SHOW.contains(&w))
}

/// Arguments that two builds of one program may differ in.
const FREE: [&str; 10] = [
    "name",
    "proved",
    "o3",
    "visibility",
    "tags",
    "testonly",
    "size",
    "timeout",
    "whole_program",
    "unproved_tests",
];

/// The settings that make a target promise less.
const WEAK: [&str; 5] = [
    "proved",
    "unproved",
    "axioms",
    "proves_on_build",
    "unproved_tests",
];

fn is_weak<'a>(names: &Names<'a>, key: &str, value: &'a str) -> bool {
    match key {
        "proved" | "proves_on_build" => find_word(names.resolve(value), "False").is_some(),
        _ => is_nonempty_list(names.resolve(value)),
    }
}

/// Whether a name has the word `test` in it, as in `parser_test_helper`.
fn names_a_test(name: &str) -> bool {
    name.split(|c: char| !c.is_ascii_alphanumeric())
        .any(|word| matches!(word, "test" | "tests"))
}

/// Every call with a `name`, in the order that they start.
fn targets(raw: &str) -> Vec<Target> {
    // Both keep the lines and columns, and only the first has what is in quotes.
    let text: Vec<char> = clean_bazel(raw, false).chars().collect();
    let code: Vec<char> = clean_bazel(raw, true).chars().collect();
    let mut open: Vec<(char, usize, usize)> = Vec::new();
    let mut out = Vec::new();
    let mut line = 1;
    for (i, c) in code.iter().enumerate() {
        match c {
            '\n' => line += 1,
            '(' | '[' | '{' => open.push((*c, i, line)),
            ')' | ']' | '}' => {
                let Some((opener, start, first)) = open.pop() else {
                    continue;
                };
                let rule: Vec<char> = code[..start]
                    .iter()
                    .rev()
                    .take_while(|c| is_ident_char(**c) || **c == '.')
                    .copied()
                    .collect();
                if opener != '(' || rule.is_empty() {
                    continue;
                }
                let rule: String = rule.into_iter().rev().collect();
                out.extend(target(&rule, &code, &text, (start + 1, i), (first, line)));
            }
            _ => {}
        }
    }
    out.sort_by_key(|t: &Target| t.lines);
    out
}

fn target(
    rule: &str,
    code: &[char],
    text: &[char],
    (from, to): (usize, usize),
    lines: (usize, usize),
) -> Option<Target> {
    let mut same = vec![rule.to_string()];
    let mut name = None;
    let mut of = None;
    let (mut is_test, mut is_unproved) = (false, false);
    let mut hidden = None;
    let mut depth = 0i32;
    let mut start = from;
    for i in from..=to {
        match code[i] {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' if i < to => depth -= 1,
            _ => {}
        }
        if i < to && (code[i] != ',' || depth > 0) {
            continue;
        }
        let plain: String = text[start..i].iter().collect();
        let at = start;
        start = i + 1;
        let Some((key, value)) = plain.split_once('=') else {
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        match key {
            "name" => {
                let quoted = value.trim_matches(['"', '\'']);
                name = Some(quoted.to_string());
                is_test |= quoted != value && names_a_test(quoted);
            }
            "root" => is_test |= is_test_path(value.trim_matches(['"', '\''])),
            "crate" => {
                of = value
                    .trim_matches(['"', '\''])
                    .strip_prefix(':')
                    .map(str::to_string)
            }
            "testonly" => is_test |= matches!(value, "True" | "1"),
            "proved" => is_unproved = value == "False",
            "tags" | "target_compatible_with" => {
                let has = |what: &str| value.split(['"', '\'']).any(|word| word == what);
                let why = if key == "tags" && has("manual") {
                    Some("it has the tag `manual`")
                } else if key != "tags"
                    && !value.contains("select")
                    && crate::chain::fits_nothing(
                        &value
                            .split(['"', '\''])
                            .skip(1)
                            .step_by(2)
                            .collect::<Vec<_>>(),
                    )
                {
                    Some("it says that it fits no platform")
                } else {
                    None
                };
                let above = text[from..at].iter().filter(|c| **c == '\n').count();
                let blank = plain.chars().take_while(|c| c.is_whitespace());
                let line = lines.0 + above + blank.filter(|c| *c == '\n').count();
                hidden = why.map(|why| (line, why)).or(hidden);
            }
            _ => {}
        }
        if !FREE.contains(&key) {
            let words: Vec<&str> = value.split_whitespace().collect();
            same.push(format!("{key}={}", words.concat()));
        }
    }
    let last = rule.rsplit('.').next().unwrap_or(rule);
    is_test |= last.ends_with("_test") || last.ends_with("_tests");
    same[1..].sort();
    Some(Target {
        name: name?,
        lines,
        is_test,
        is_unproved,
        hidden,
        is_program: last.ends_with("_binary"),
        checks: of.filter(|_| last == "theorem_test"),
        same,
    })
}

/// The Rattle targets that `bazel build //...` skips since a change, each with a
/// line and with why.
pub fn newly_hidden(old: &str, new: &str) -> Vec<(usize, String, &'static str)> {
    let is_ours = |t: &Target| {
        let rule = t.same[0].rsplit('.').next().unwrap_or_default();
        rule.starts_with("rattle_") || rule == "theorem_test"
    };
    let seen: HashSet<String> = targets(old)
        .into_iter()
        .filter(|t| t.hidden.is_none() && !t.is_unproved)
        .map(|t| t.name)
        .collect();
    targets(new)
        .into_iter()
        .filter(|t| is_ours(t) && !t.is_unproved && seen.contains(&t.name))
        .filter_map(|t| t.hidden.map(|(line, why)| (line, t.name, why)))
        .collect()
}

/// The targets of a file that run tests or check a theorem, each with its rule,
/// its line and the file or the target that it is about.
pub fn checking_targets(raw: &str) -> Vec<(String, String, usize, String)> {
    let about = |t: &Target| {
        let of = ["root=", "crate=", "crate_root="]
            .iter()
            .find_map(|key| t.same.iter().find_map(|s| s.strip_prefix(key)));
        of.unwrap_or_default()
            .trim_matches(['"', '\''])
            .trim_start_matches(':')
            .to_string()
    };
    targets(raw)
        .into_iter()
        .filter_map(|t| {
            let rule = t.same[0].rsplit('.').next().unwrap_or_default().to_string();
            let is_ours = matches!(rule.as_str(), "rattle_test" | "theorem_test");
            is_ours.then(|| (rule, t.name.clone(), t.lines.0, about(&t)))
        })
        .collect()
}

/// Whether a target of a build file may be this crate in a way that can't be read here, as
/// with a macro of the project, or has a finding of its own that says it isn't proved.
pub fn may_build(file: &str, raw: &str, name: &str, root: &str, is_its_file: bool) -> bool {
    // A build file speaks of what is in its own folder.
    let folder = file.rfind('/').map_or("", |i| &file[..=i]);
    if !root.starts_with(folder) {
        return false;
    }
    let root = root.rsplit('/').next().unwrap_or(root);
    targets(raw).into_iter().any(|t| {
        let rule = t.same[0].rsplit('.').next().unwrap_or_default();
        let has_root = t.same.iter().any(|s| has_file(s, root));
        if matches!(rule, "rattle_library" | "rattle_binary") {
            // `root = NAME` or `root = name + ".rt"`
            let is_unread = t.same.iter().any(|s| {
                s.split_once('=').is_some_and(|(key, value)| {
                    let quotes = value.matches(['"', '\'']).count();
                    matches!(key, "root" | "crate_root")
                        && (quotes != 2 || value.contains(['+', '%']))
                })
            });
            return is_its_file
                && t.name == name
                && (is_unread || t.is_unproved || t.hidden.is_some());
        }
        let is_known = matches!(
            rule,
            "filegroup" | "exports_files" | "genrule" | "alias" | "test_suite"
        ) || [
            "rattle_", "cc_", "sh_", "py_", "java_", "rust_", "go_", "proto_", "pkg_",
        ]
        .iter()
        .any(|known| rule.starts_with(known));
        !is_known && (is_its_file && t.name == name || has_root)
    })
}

fn has_file(text: &str, file: &str) -> bool {
    text.split(['"', '\'', '/', ':']).any(|part| part == file)
}

/// The file that each proved crate of a build file starts at, with the crate's name.
pub fn roots(file: &str, raw: &str) -> Vec<(String, String)> {
    let folder = file.rfind('/').map_or("", |i| &file[..=i]);
    targets(raw)
        .into_iter()
        .filter(|t| !t.is_test && !t.is_unproved && t.hidden.is_none())
        .filter(|t| {
            let rule = t.same[0].rsplit('.').next().unwrap_or_default();
            matches!(rule, "rattle_library" | "rattle_binary")
        })
        .filter_map(|t| {
            let root = ["root=", "crate_root="]
                .iter()
                .find_map(|key| t.same.iter().find_map(|s| s.strip_prefix(key)));
            let Some(root) = root else {
                // Where Rattle's own rules look if nobody says.
                let is_program = t.same[0].ends_with("rattle_binary");
                let stem = if is_program { "main" } else { "lib" };
                let is_open = t.same.iter().any(|s| s.starts_with("**"));
                return (!is_open).then(|| (format!("{folder}src/{stem}.rt"), t.name));
            };
            let bare = root.trim_matches(['"', '\'']).trim_start_matches("./");
            let is_plain = bare.len() + 2 == root.len() && !bare.contains(['"', '\'', '+']);
            let path = match bare.strip_prefix("//") {
                Some(label) => label.replacen(':', "/", 1),
                None => format!("{folder}{}", bare.trim_start_matches(':')),
            };
            is_plain.then_some((path, t.name))
        })
        .collect()
}

/// A `rattle_library` or a `rattle_binary`, as `verify` builds them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Crate {
    pub name: String,
    pub is_program: bool,
    pub is_test: bool,
    /// The modules that its theorem leaves out, such as `io-error`.
    pub unproved: Vec<String>,
    /// Where its rule is loaded from, if that isn't Rattle.
    pub rule_from: Option<String>,
}

/// Rattle's own rules.
const RULES: &str = "@rattle//bazel:rules.bzl";

/// The file that each name of a build file is loaded from.
fn loads(raw: &str) -> HashMap<String, String> {
    let text = clean_bazel(raw, false);
    let mut out = HashMap::new();
    let mut rest = text.as_str();
    while let Some(at) = find_word(rest, "load") {
        rest = &rest[at + 4..];
        let Some(call) = rest.trim_start().strip_prefix('(') else {
            continue;
        };
        let call = &call[..call.find(')').unwrap_or(call.len())];
        let mut parts = call.split(',').map(str::trim).filter(|p| !p.is_empty());
        let quoted = |p: &str| p.trim_matches(['"', '\'']).to_string();
        let Some(from) = parts.next().map(quoted) else {
            continue;
        };
        for part in parts {
            // `new = "old"` gives it another name here.
            let name = part.split_once('=').map_or(part, |(name, _)| name.trim());
            let renamed = part.contains('=') && !part.contains(&format!("\"{name}\""));
            let from = if renamed {
                format!("{from} under another name")
            } else {
                from.clone()
            };
            out.insert(quoted(name), from);
        }
    }
    out
}

pub fn crates(raw: &str) -> Vec<Crate> {
    let ours = |t: &Target| {
        let rule = t.same[0].rsplit('.').next().unwrap_or_default();
        matches!(rule, "rattle_library" | "rattle_binary")
    };
    let loads = loads(raw);
    targets(raw)
        .into_iter()
        .filter(ours)
        .map(|t| Crate {
            rule_from: loads
                .get(t.same[0].split('.').next().unwrap_or_default())
                .filter(|from| *from != RULES)
                .cloned(),
            unproved: t
                .same
                .iter()
                .find_map(|s| s.strip_prefix("unproved="))
                .map(|list| list.split(['"', '\'']).skip(1).step_by(2))
                .into_iter()
                .flatten()
                .map(str::to_string)
                .collect(),
            name: t.name,
            is_program: t.is_program,
            is_test: t.is_test,
        })
        .collect()
}

/// Whether a file has a target of this name.
pub fn has_target(raw: &str, name: &str) -> bool {
    targets(raw).iter().any(|t| t.name == name)
}

/// The lines where a change makes a target that was there promise less.
pub fn newly_weak(old: &str, new: &str) -> HashSet<usize> {
    let settings = |raw: &str| -> Vec<(usize, String, &'static str)> {
        let code = clean_bazel(raw, true);
        let all = Targets::read(raw);
        let line_of = lines_of(&code);
        let names = Names::of(&code);
        let mut out = Vec::new();
        for key in WEAK {
            for (offset, value) in bazel_settings(&code, key) {
                let line = line_of(offset);
                if let Some(target) = all.at(line).filter(|_| is_weak(&names, key, value)) {
                    out.push((line, target.name.clone(), key));
                }
            }
        }
        out
    };
    let before: HashSet<(String, &str)> = settings(old)
        .into_iter()
        .map(|(_, name, key)| (name, key))
        .collect();
    let known: HashSet<String> = targets(old).into_iter().map(|t| t.name).collect();
    settings(new)
        .into_iter()
        .filter(|(_, name, key)| known.contains(name) && !before.contains(&(name.clone(), *key)))
        .map(|(line, ..)| line)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_tests_and_twins() {
        let raw = "rattle_binary(\n    name = \"app\",\n    deps = [\"//a\", \"//b\"],\n)\n\
                   rattle_binary(name = \"dev\", proved = False, deps = [\n  \"//a\",  \"//b\"])\n\
                   rattle_binary(name = \"other\", proved = False, deps = [\"//a\"])\n\
                   x.rattle_test(name = \"é\", proved = False)\n\
                   rattle_library(name = \"my-test-kit\")\nrattle_library(name = \"latest\")\n\
                   rattle_binary(name = \"probe\", root = \"tests/probe.rt\")\n\
                   theorem_test(name = \"app_theorem\", crate = \":app\")\n\
                   [lib(name = n, testonly = True) for n in (1, 2)]\n";
        let targets = Targets::read(raw);
        let all = &targets.all;
        let names: Vec<_> = all.iter().map(|t| (t.name.as_str(), t.is_test)).collect();
        assert_eq!(
            names,
            [
                ("app", false),
                ("dev", false),
                ("other", false),
                ("é", true),
                ("my-test-kit", true),
                ("latest", false),
                ("probe", true),
                ("app_theorem", true),
                ("n", true)
            ]
        );
        assert_eq!(all[1].lines, (5, 6));
        assert_eq!(targets.proved_twin(&all[1]).unwrap().name, "app");
        assert!(targets.proved_twin(&all[2]).is_none());
        assert!(targets.is_checked(&all[0]));
        assert!(!targets.is_checked(&all[1]));
        assert_eq!(targets.at(3).unwrap().name, "app");
    }

    #[test]
    fn says_where_a_rule_comes_from() {
        let from = |load: &str| {
            let raw = format!("{load}\nrattle_library(name = \"a\", unproved = [\"x\", 'y-z'])\n");
            let all = crates(&raw);
            assert_eq!(all[0].unproved, ["x", "y-z"]);
            all[0].rule_from.clone()
        };
        assert_eq!(
            from("load(\"@rattle//bazel:rules.bzl\", \"rattle_binary\", \"rattle_library\")"),
            None
        );
        assert_eq!(
            from("load(\n  \"//:x.bzl\", rattle_library = \"mine\")").unwrap(),
            "//:x.bzl under another name"
        );
        assert_eq!(
            from("load(\"//:x.bzl\", 'rattle_library')").unwrap(),
            "//:x.bzl"
        );
    }

    #[test]
    fn finds_what_a_change_turns_off() {
        let old = "t(name = \"a\")\nt(name = \"b\", proved = False)\n";
        let new = "t(name = \"a\", proved = False)\nt(name = \"b\", proved = False)\n\
                   t(name = \"c\", proved = False)\n";
        assert_eq!(newly_weak(old, new), HashSet::from([1]));
        assert!(newly_weak(new, old).is_empty());
    }
}
