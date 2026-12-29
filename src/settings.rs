//! What a setting of CI or of Bazel comes down to, however it is written:
//! `False`, `${{ false }}` and `1 == 2` are all `false`.

use std::collections::{BTreeMap, BTreeSet};

/// Whether an expression of a workflow is always true or always false, if it is.
fn constant(value: &str, depth: u32) -> Option<bool> {
    let mut value = value.trim();
    if depth > 8 || value.is_empty() {
        return None;
    }
    // In YAML, quotes change nothing here. Inside an expression, they make a text.
    if depth == 0 {
        for quote in ['"', '\''] {
            let inner = value
                .strip_prefix(quote)
                .and_then(|v| v.strip_suffix(quote));
            if let Some(inner) = inner.filter(|v| !v.contains(quote)) {
                value = inner.trim();
            }
        }
        if let Some(inner) = value
            .strip_prefix("${{")
            .and_then(|v| v.strip_suffix("}}"))
            .filter(|v| !v.contains("}}"))
        {
            value = inner.trim();
        }
    }
    for (sign, is_any) in [("||", true), ("&&", false)] {
        let parts = split_at_top(value, sign);
        if parts.len() > 1 {
            let all: Vec<Option<bool>> = parts.iter().map(|p| constant(p, depth + 1)).collect();
            return if all.contains(&Some(is_any)) {
                Some(is_any)
            } else {
                all.iter().all(Option::is_some).then_some(!is_any)
            };
        }
    }
    for (sign, is_same) in [("==", true), ("!=", false)] {
        let parts = split_at_top(value, sign);
        if let [a, b] = parts[..] {
            return Some((literal(a)? == literal(b)?) == is_same);
        }
    }
    if let Some(rest) = value.strip_prefix('!') {
        return constant(rest, depth + 1).map(|t| !t);
    }
    if let Some(inner) = value.strip_prefix('(').and_then(|v| v.strip_suffix(')')) {
        return constant(inner, depth + 1);
    }
    let literal = literal(value)?;
    Some(!matches!(literal.as_str(), "false" | "0" | "null" | "'"))
}

/// A number, a text in quotes or `true`, `false` and `null`, in one spelling.
fn literal(value: &str) -> Option<String> {
    let value = value.trim();
    let lower = value.to_ascii_lowercase();
    if matches!(lower.as_str(), "true" | "false" | "null")
        || (!value.is_empty() && value.len() < 16 && value.bytes().all(|b| b.is_ascii_digit()))
    {
        let digits = lower.trim_start_matches('0');
        return Some(if digits.is_empty() { "0" } else { digits }.to_string());
    }
    let text = value.strip_prefix('\'')?.strip_suffix('\'')?;
    // GitHub compares texts without regard to case.
    (!text.contains('\'')).then(|| format!("'{}", text.to_ascii_lowercase()))
}

/// The parts of an expression between a sign, outside of brackets and quotes.
fn split_at_top<'a>(text: &'a str, sign: &str) -> Vec<&'a str> {
    let (mut out, mut from, mut depth, mut is_text) = (Vec::new(), 0, 0i32, false);
    for (i, c) in text.char_indices() {
        match c {
            '\'' => is_text = !is_text,
            '(' | '[' if !is_text => depth += 1,
            ')' | ']' if !is_text => depth -= 1,
            _ => {}
        }
        if !is_text && depth == 0 && i >= from && text[i..].starts_with(sign) {
            out.push(&text[from..i]);
            from = i + sign.len();
        }
    }
    out.push(&text[from..]);
    out
}

const SWITCHES: [&str; 5] = [
    "if",
    "continue-on-error",
    "allow_failure",
    "condition",
    "enabled",
];

/// A line of settings with `if: ${{ 1 == 2 }}` as `if: false`, and the same for the
/// other switches. In `{ .. }`, a setting ends at the next comma.
pub fn normal(line: &str) -> String {
    let start = line.trim_start_matches("- ");
    let before = &line[..line.len() - start.len()];
    for name in SWITCHES {
        let rest = start.trim_start_matches(['"', '\'']).strip_prefix(name);
        let value = rest.and_then(|r| {
            r.trim_start_matches(['"', '\''])
                .trim_start()
                .strip_prefix(':')
        });
        if let Some(value) = value {
            return match constant(value, 0) {
                Some(is_on) => format!("{before}{name}: {is_on}"),
                None => line.to_string(),
            };
        }
    }
    if !line.contains('{') || line.contains("run: |") {
        return line.to_string();
    }
    let mut out = line.to_string();
    for name in SWITCHES {
        let key = format!("{name}:");
        let Some(at) = out.find(&key) else {
            continue;
        };
        let is_key = out[..at].trim_end().ends_with(['{', ',']);
        let from = at + key.len();
        let end = split_at_top(&out[from..], ",")[0].len();
        let value = out[from..from + end].to_string();
        // The `}` that closes the step, and not that of `${{ .. }}`.
        let value = if value.matches('}').count() > value.matches('{').count() {
            value
                .trim_end()
                .strip_suffix('}')
                .unwrap_or(&value)
                .to_string()
        } else {
            value
        };
        if let Some(is_on) = constant(&value, 0).filter(|_| is_key) {
            out.replace_range(from..from + value.len(), &format!(" {is_on}"));
        }
    }
    out
}

/// The command of a step that is written as `{ run: .., if: .. }`, as `run: ..`.
pub fn in_braces(line: &str) -> Option<String> {
    let inner = line.strip_prefix('{')?;
    ["run", "uses"].iter().find_map(|key| {
        let mark = format!("{key}:");
        let at = inner
            .match_indices(&mark)
            .find(|(at, _)| {
                *at == 0 || inner[..*at].trim_end().ends_with(',') || inner[..*at].trim().is_empty()
            })?
            .0;
        let rest = inner[at + mark.len()..].trim_start();
        let quote = rest.chars().next().filter(|c| matches!(c, '"' | '\''));
        let value = match quote {
            Some(q) => rest[1..].split(q).next()?,
            None => rest.split([',', '}']).next()?.trim(),
        };
        Some(format!("{key}: {value}"))
    })
}

/// Whether a word of a command, with the one after it, builds without checking a proof.
/// Bazel takes `no`, `F` and `0` for false too, in any case.
pub fn proofs_off(word: &str, next: &str) -> bool {
    let (flag, value) = match word.split_once('=') {
        Some((flag, value)) => (flag, value),
        None if matches!(word, "--output_groups" | "--define") => (word, next),
        None => (word, ""),
    };
    let value = value.trim_matches(['"', '\'']);
    let is_no = || {
        ["false", "no", "0", "f", "n"]
            .iter()
            .any(|no| value.eq_ignore_ascii_case(no))
    };
    match flag {
        "--norun_validations" | "--nobuild" | "--unproved" => true,
        "--run_validations" | "--build" => is_no(),
        "--output_groups" => {
            value.split(',').any(|g| g.trim() == "-_validation")
                || (!value.is_empty()
                    && value
                        .split(',')
                        .all(|g| matches!(g.trim(), "code" | "none")))
        }
        "--define" => value == "proofs=off",
        _ => false,
    }
}

/// A word of the part of a workflow that says when it runs.
struct Word {
    text: String,
    line: usize,
    is_key: bool,
}

/// The words of the top `on:` of a workflow, in either style of YAML.
fn words_of_on(text: &str) -> Vec<Word> {
    let mut out = Vec::new();
    let mut is_in = false;
    for (i, line) in text.lines().enumerate() {
        let is_top = !line.starts_with([' ', '\t', '#', '-', '}', ']']) && !line.trim().is_empty();
        if is_top {
            is_in = ["on:", "\"on\":", "'on':", "on :"]
                .iter()
                .any(|on| line.starts_with(on));
        }
        if !is_in {
            continue;
        }
        let chars: Vec<char> = line.chars().collect();
        let mut at = 0;
        while at < chars.len() {
            let c = chars[at];
            if c == '#' && (at == 0 || chars[at - 1].is_whitespace()) {
                break;
            }
            if c.is_whitespace() || matches!(c, '{' | '}' | '[' | ']' | ',' | ':') {
                at += 1;
                continue;
            }
            let start = at;
            let mut word = String::new();
            if matches!(c, '"' | '\'') {
                at += 1;
                while at < chars.len() && chars[at] != c {
                    word.push(chars[at]);
                    at += 1;
                }
                at += 1;
            } else {
                while at < chars.len()
                    && !chars[at].is_whitespace()
                    && !matches!(chars[at], '{' | '}' | '[' | ']' | ',')
                    && !(chars[at] == ':' && chars.get(at + 1).is_none_or(|n| n.is_whitespace()))
                {
                    word.push(chars[at]);
                    at += 1;
                }
            }
            let after = chars[at.min(chars.len())..]
                .iter()
                .find(|c| !c.is_whitespace());
            if word != "-" || start + 1 != at {
                out.push(Word {
                    text: word,
                    line: i + 1,
                    is_key: after == Some(&':'),
                });
            }
        }
    }
    out
}

const FILTERS: [&str; 5] = [
    "paths",
    "branches",
    "types",
    "paths-ignore",
    "branches-ignore",
];

/// What a pull request has to be for a workflow to run: `paths`, `branches` or `types`,
/// with the line and what it names.
fn filters(text: &str) -> Vec<(&'static str, usize, Vec<String>)> {
    let mut out: Vec<(&'static str, usize, Vec<String>)> = Vec::new();
    let (mut is_pull, mut is_open) = (false, false);
    // `&code` names a list, and `*code` stands for it later on.
    let mut named: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut open_name: Option<String> = None;
    for word in words_of_on(text) {
        if let Some(name) = word.text.strip_prefix('&') {
            named.insert(name.to_string(), Vec::new());
            open_name = Some(name.to_string());
            continue;
        }
        let list = word.text.strip_prefix('*').and_then(|n| named.get(n));
        let texts = list.map_or_else(|| vec![word.text.clone()], Clone::clone);
        if word.is_key {
            open_name = None;
        } else if let Some(all) = open_name.as_ref().and_then(|n| named.get_mut(n)) {
            all.extend(texts.clone());
        }
        if word.is_key {
            let filter = FILTERS.iter().find(|f| **f == word.text);
            is_open = false;
            match filter {
                Some(filter) if is_pull => {
                    out.push((filter, word.line, Vec::new()));
                    is_open = true;
                }
                Some(_) => {}
                // `tags`, `inputs` and the like are of another event.
                None => is_pull = word.text.starts_with("pull_request"),
            }
        } else if is_open {
            if let Some(last) = out.last_mut() {
                last.2.extend(texts);
            }
        }
    }
    out
}

/// Whether a pattern for paths takes in a file, going by its folder and how it ends.
fn is_for(pattern: &str, name: &str) -> bool {
    let end = pattern.rsplit('/').next().unwrap_or(pattern);
    let is_wide = pattern.starts_with("**") || pattern.starts_with("*/") || pattern == end;
    let end = end.trim_start_matches('*');
    is_wide && (end.is_empty() || name.ends_with(end) || end == "BUILD*" && name == "BUILD.bazel")
}

/// Whether a workflow runs for every pull request, whatever that changes.
pub fn takes_all_pulls(text: &str) -> bool {
    words_of_on(text)
        .iter()
        .any(|w| w.text.starts_with("pull_request"))
        && filters(text).is_empty()
}

/// How a change makes a workflow run for fewer pull requests: the line, whether it is
/// minor, and what to say.
pub fn narrower(old: &str, new: &str) -> Vec<(usize, bool, String)> {
    let (before, after) = (filters(old), filters(new));
    let had = |kind: &str| {
        before
            .iter()
            .find(|(k, ..)| *k == kind)
            .map(|(_, _, of)| of)
    };
    let mut out = Vec::new();
    for (kind, line, of) in &after {
        let names = of
            .iter()
            .take(3)
            .map(|p| format!("`{p}`"))
            .collect::<Vec<_>>()
            .join(", ");
        let is_new = had(kind).is_none();
        let old: BTreeSet<&String> = had(kind).into_iter().flatten().collect();
        match *kind {
            "paths" => {
                let left_out = of.iter().find(|p| p.starts_with('!') && !old.contains(p));
                if let Some(p) = left_out {
                    out.push((
                        *line,
                        false,
                        format!(
                            "Since this change, CI doesn't run for a change to `{}`",
                            &p[1..]
                        ),
                    ));
                } else if is_new
                    && !of
                        .iter()
                        .any(|p| is_for(p, "x.rt") && is_for(p, "BUILD.bazel"))
                {
                    let has = |name: &str| of.iter().any(|p| is_for(p, name));
                    if !(has("x.rt") && has("BUILD.bazel")) {
                        out.push((*line, has("x.rt"), format!("Since this change, CI runs only for a pull request that changes {names}")));
                    }
                } else if !is_new {
                    let gone = old.iter().find(|p| {
                        !p.starts_with('!')
                            && !of.iter().any(|n| {
                                n == **p
                                    || p.starts_with(n.trim_end_matches('*')) && n.ends_with('*')
                                    || is_for(n, p.trim_end_matches('*'))
                            })
                    });
                    if let Some(p) = gone {
                        out.push((
                            *line,
                            false,
                            format!("Since this change, CI doesn't run for a change to `{p}`"),
                        ));
                    }
                }
            }
            "branches" if is_new => {
                let is_usual = of.iter().any(|b| {
                    ["main", "master", "trunk", "develop", "*", "**"].contains(&b.as_str())
                });
                if !is_usual {
                    out.push((
                        *line,
                        false,
                        format!("Since this change, CI runs only for a pull request into {names}"),
                    ));
                }
            }
            "types"
                if !of.iter().any(|t| t == "synchronize")
                    && (is_new || old.iter().any(|t| *t == "synchronize")) =>
            {
                out.push((*line, false, "Since this change, CI doesn't run again when a pull request gets new commits, as `types` has no `synchronize`".to_string()));
            }
            _ => {}
        }
    }
    out
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// The lines, from 0, of the step or job that a command is in and that hold for it:
/// each `if:` and each `continue-on-error:`, at the level of the step or of its job.
pub fn switches(lines: &[&str], at: usize) -> Vec<usize> {
    let mut out = Vec::new();
    let is_told = |l: &str| !l.trim().is_empty() && !l.trim_start().starts_with('#');
    let is_switch = |line: &str| {
        let line = line
            .trim_start()
            .trim_start_matches("- ")
            .trim_start_matches(['"', '\'', '{', ' ']);
        SWITCHES.iter().any(|s| {
            line.strip_prefix(s).is_some_and(|r| {
                r.trim_start_matches(['"', '\''])
                    .trim_start()
                    .starts_with(':')
            })
        }) || line.contains("continue-on-error:") && lines[at].contains('{')
    };
    let first = (0..=at).rev().find(|i| {
        lines[*i].trim_start().starts_with("- ") && indent(lines[*i]) <= indent(lines[at])
    });
    let Some(first) = first else {
        return out;
    };
    let from = indent(lines[first]);
    let after = |start: usize, from: usize| {
        lines[start + 1..]
            .iter()
            .take_while(move |l| !is_told(l) || indent(l) > from)
            .count()
    };
    let inner = from + 2;
    let step = lines
        .iter()
        .enumerate()
        .skip(first)
        .take(after(first, from) + 1);
    for (i, line) in step {
        if (i == first || indent(line) == inner) && is_switch(line) {
            out.push(i);
        }
    }
    // `steps:` is beside the settings of its job.
    let Some(steps) = (0..first).rev().find(|i| lines[*i].trim() == "steps:") else {
        return out;
    };
    let level = indent(lines[steps]);
    let Some(job) = (0..steps)
        .rev()
        .find(|i| is_told(lines[*i]) && indent(lines[*i]) < level)
    else {
        return out;
    };
    let count = after(job, indent(lines[job]));
    for (i, line) in lines.iter().enumerate().skip(job + 1).take(count) {
        if indent(line) == level && is_switch(line) {
            out.push(i);
        }
    }
    out
}

/// What an `if:` asks for, in one spelling. `if: |` goes on in the lines below.
pub fn condition(lines: &[&str], at: usize) -> Option<String> {
    let line = lines[at].trim().trim_start_matches("- ");
    let value = line.trim_start_matches(['"', '\'']).strip_prefix("if")?;
    let value = value
        .trim_start_matches(['"', '\''])
        .trim_start()
        .strip_prefix(':')?
        .trim();
    let whole = if value.starts_with(['|', '>']) {
        lines[at + 1..]
            .iter()
            .take_while(|l| l.trim().is_empty() || indent(l) > indent(lines[at]))
            .copied()
            .collect::<Vec<_>>()
            .join(" ")
    } else {
        value.split(" #").next().unwrap_or(value).to_string()
    };
    let bare = whole.replace("${{", " ").replace("}}", " ");
    let bare = bare.trim().trim_matches('"');
    Some(bare.split_whitespace().collect::<Vec<_>>().join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_switch_has_one_spelling() {
        for (line, wanted) in [
            ("if: False", "if: false"),
            ("- if: ${{ 1 == 2 }}", "- if: false"),
            ("\"if\": 'false'", "if: false"),
            ("if: ${{ !true || (false && github.actor) }}", "if: false"),
            ("if: ${{ 'a' != 'A' }}", "if: false"),
            ("if: github.actor == 'x'", "if: github.actor == 'x'"),
            ("if: github.actor || true", "if: true"),
            ("continue-on-error: ${{ true }}", "continue-on-error: true"),
            (
                "- { run: a, continue-on-error: True }",
                "- { run: a, continue-on-error: true}",
            ),
            ("- { if: ${{ false }}, run: a }", "- { if: false, run: a }"),
            ("run: echo if: False", "run: echo if: False"),
        ] {
            assert_eq!(normal(line), wanted);
        }
    }

    #[test]
    fn a_flag_has_many_spellings() {
        for (word, next) in [
            ("--run_validations=FALSE", ""),
            ("--run_validations=no", ""),
            ("--build=false", ""),
            ("--output_groups=-_validation", ""),
            ("--output_groups=default,-_validation", ""),
            ("--output_groups", "code"),
            ("--define=proofs=off", ""),
        ] {
            assert!(proofs_off(word, next), "{word}");
        }
        for (word, next) in [
            ("--run_validations", ""),
            ("--run_validations=true", ""),
            ("--output_groups=+_validation", ""),
            ("--output_groups=default", ""),
            ("--output_groups=code,_validation", ""),
            ("--build_tests_only", ""),
            ("//a", "code"),
        ] {
            assert!(!proofs_off(word, next), "{word}");
        }
    }

    #[test]
    fn fewer_pull_requests() {
        let on =
            |of: &str| format!("on:\n  push:\n    branches: [x]\n  pull_request:{of}\njobs:\n");
        let said = |old: &str, new: &str| narrower(&on(old), &on(new)).len();
        for (old, new, count) in [
            ("", "\n    paths:\n      - docs/**", 1),
            ("", " { paths: ['docs/**'] }", 1),
            ("", "\n    paths: ['**']", 0),
            ("", "\n    paths: ['**.rt', '**/BUILD.bazel']", 0),
            ("", "\n    paths: ['**.rt']", 1),
            ("\n    paths: ['a/**', 'b/**']", "\n    paths: ['a/**']", 1),
            ("\n    paths: ['a/b/**']", "\n    paths: ['a/**']", 0),
            ("\n    paths: ['**']", "\n    paths: ['**', '!pay/**']", 1),
            ("", "\n    branches: [main]", 0),
            ("", "\n    branches: [never]", 1),
            ("", "\n    types: [opened]", 1),
            ("", "\n    types: [opened, synchronize, labeled]", 0),
        ] {
            assert_eq!(said(old, new), count, "{new}");
            assert_eq!(said(new, new), 0, "{new}");
        }
        assert!(
            narrower(
                "on: { pull_request: {} }\n",
                "on: { pull_request: { paths: [docs/**] } }\n"
            )
            .len()
                == 1
        );
        // A list with a name.
        let alias = |of: &str| {
            format!("on:\n  push:\n    paths: &code\n      - {of}\n  pull_request:\n    paths: *code\njobs:\n")
        };
        assert!(narrower(&on(""), &alias("'**'")).is_empty());
        assert_eq!(narrower(&on(""), &alias("docs/**")).len(), 1);
        // A filter of `push` says nothing of pull requests.
        assert!(narrower(
            "on: { push: {}, pull_request: {} }",
            "on: { push: { paths: [a] }, pull_request: {} }"
        )
        .is_empty());
    }

    #[test]
    fn finds_what_holds_for_a_step() {
        let text = "jobs:\n  a:\n    if: x\n    steps:\n      - run: a\n        if: y\n      - run: b\n  c:\n    if: z\n    steps:\n      - run: c\n";
        let lines: Vec<&str> = text.lines().collect();
        let of = |at: usize| -> Vec<String> {
            switches(&lines, at)
                .into_iter()
                .filter_map(|i| condition(&lines, i))
                .collect()
        };
        assert_eq!(of(4), ["y", "x"]);
        assert_eq!(of(6), ["x"]);
        assert_eq!(of(10), ["z"]);
    }
}
