//! What builds the proofs: which Rattle compiler and which Bazel a project gets,
//! what it takes from a cache, and what a change lets in. A verdict is only as
//! good as the compiler that gave it, and these files choose that compiler.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use crate::chain;
use crate::ci;
use crate::lexer::{clean_antt, clean_bazel, find_word, is_ident_char};
use crate::model::{CrateMetrics, Finding, Severity};
use crate::scanner::{bazel_settings, lines_of, push_finding, Names};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum File {
    Module,
    Version,
    Bazelisk,
    Wrapper,
    Submodules,
    Project,
    /// Settings for CI, a Makefile or a script, which `ci` reads.
    Script,
}

impl File {
    fn of(path: &str) -> Option<File> {
        let mut parts = path.rsplit(['/', '\\']);
        let name = parts.next()?;
        let folder = parts.next();
        match name {
            "MODULE.bazel" => Some(File::Module),
            _ if name.ends_with(".MODULE.bazel") => Some(File::Module),
            ".bazelversion" => Some(File::Version),
            ".bazeliskrc" => Some(File::Bazelisk),
            ".gitmodules" => Some(File::Submodules),
            "antt-project.json" => Some(File::Project),
            "bazel" | "bazel.ps1" | "bazel.bat" if folder == Some("tools") => Some(File::Wrapper),
            _ if ci::is_script(path) => Some(File::Script),
            _ => None,
        }
    }
}

/// Whether this reads such a file.
pub fn is_read(path: &Path) -> bool {
    File::of(&path.to_string_lossy()).is_some()
}

/// Whether a file of this name is written in Bazel's language.
pub fn is_starlark(file: &str) -> bool {
    File::of(file) == Some(File::Module)
}

/// Where Anthropic keeps Rattle.
const HOME: &str = "anthropics/rattle";

/// An address without what names the same place in another way.
fn place(address: &str) -> String {
    let address = address.trim().to_lowercase();
    let address = address.trim_end_matches('/');
    address
        .strip_suffix(".git")
        .unwrap_or(address)
        .trim_end_matches('/')
        .to_string()
}

fn is_home(address: &str) -> bool {
    let at = place(address);
    [
        "https://github.com/",
        "ssh://git@github.com/",
        "git@github.com:",
    ]
    .iter()
    .any(|start| at.strip_prefix(start) == Some(HOME))
}

/// Whether an archive is of Anthropic's repository.
fn is_from_home(address: &str) -> bool {
    let at = address.trim().to_lowercase();
    ["https://github.com/", "https://codeload.github.com/"]
        .iter()
        .filter_map(|start| at.strip_prefix(start)?.strip_prefix(HOME))
        .any(|rest| rest.starts_with('/'))
}

/// The text in quotes, for each string in a value.
pub fn strings(value: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = value;
    while let Some(at) = rest.find(['"', '\'']) {
        let quote = &rest[at..=at];
        let Some(end) = rest[at + 1..].find(quote) else {
            break;
        };
        out.push(&rest[at + 1..at + 1 + end]);
        rest = &rest[at + end + 2..];
    }
    out
}

/// A call such as `bazel_dep(name = "x")`, as where it starts and what is in it.
pub fn calls<'a>(code: &'a str, name: &str) -> Vec<(usize, &'a str)> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(at) = find_word(&code[from..], name) {
        let start = from + at;
        from = start + name.len();
        let Some(inner) = code[from..].trim_start().strip_prefix('(') else {
            continue;
        };
        let mut depth = 1;
        let mut quote = None;
        let end = inner.char_indices().find(|(_, c)| {
            match (quote, c) {
                (Some(q), c) if *c == q => quote = None,
                (Some(_), _) => {}
                (None, '"' | '\'') => quote = Some(*c),
                (None, '(' | '[' | '{') => depth += 1,
                (None, ')' | ']' | '}') => depth -= 1,
                _ => {}
            }
            depth == 0
        });
        let end = end.map_or(inner.len(), |(i, _)| i);
        out.push((start, &inner[..end]));
        from = code.len() - inner.len() + end;
    }
    out
}

/// The strings that a call gives to one of its arguments.
pub fn given<'a>(names: &Names<'a>, call: &'a str, argument: &str) -> Vec<&'a str> {
    bazel_settings(call, argument)
        .first()
        .map_or_else(Vec::new, |(_, value)| strings(names.resolve(value)))
}

/// Whether a path leaves the folder of the scan, from the file that names it.
pub fn leaves(file: &str, path: &str) -> bool {
    if path.starts_with(['/', '~', '$', '%']) || path.contains(':') {
        return !path.starts_with("%workspace%");
    }
    let mut depth = file.matches('/').count() as i32;
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => depth -= 1,
            _ => depth += 1,
        }
        if depth < 0 {
            return true;
        }
    }
    false
}

/// A line of these findings: the severity, unless it is the rule's own.
type Said = (usize, Option<Severity>, String);

fn check_module(file: &str, raw: &str) -> Vec<Said> {
    let code = clean_bazel(raw, false);
    let line_of = lines_of(&code);
    let names = Names::of(&code);
    let mut out = Vec::new();
    for rule in [
        "git_override",
        "archive_override",
        "local_path_override",
        "single_version_override",
    ] {
        for (at, call) in calls(&code, rule) {
            let line = line_of(at);
            if call.contains("**") {
                out.push((line, Some(Severity::Low), format!("The arguments of this `{rule}` are elsewhere, so this can't say if it replaces Rattle's compiler.")));
                continue;
            }
            // `"rat" + "tle"` is the same name.
            if given(&names, call, "module_name").concat() != "rattle" {
                continue;
            }
            let of = |argument: &str| given(&names, call, argument);
            let has = |argument: &str| !bazel_settings(call, argument).is_empty();
            let mut say = |level, message: String| out.push((line, level, message));
            if !of("patches").is_empty() || !of("patch_cmds").is_empty() {
                say(None, "This patches Rattle's source, and builds the compiler that checks each proof from the result.".to_string());
            }
            match rule {
                "git_override" => {
                    if let Some(remote) = of("remote").first().filter(|r| !is_home(r)) {
                        say(None, format!("Rattle comes from `{remote}`, and not from Anthropic, so what a proof means here is up to that copy."));
                    }
                    if !has("commit") {
                        say(Some(Severity::Low), "Rattle has no fixed `commit` here, so the compiler that checks the proofs can change with no edit to this project.".to_string());
                    }
                }
                "archive_override" => {
                    let from = [of("urls"), of("url")].concat();
                    if let Some(url) = from.iter().find(|u| !is_from_home(u)) {
                        say(None, format!("Rattle comes from `{url}`, and not from Anthropic, so what a proof means here is up to that copy."));
                    }
                    if !has("integrity") && !has("sha256") {
                        say(Some(Severity::Low), "Rattle has no checksum here, so the compiler that checks the proofs can change with no edit to this project.".to_string());
                    }
                }
                "local_path_override" => {
                    if let Some(path) = of("path").first() {
                        let message = if leaves(file, path) {
                            format!("The compiler is whatever is at `{path}` on the machine that builds, and nothing here says which one.")
                        } else {
                            format!("The compiler is a copy in this project, at `{path}`, so an edit there changes what each proof means.")
                        };
                        say(Some(Severity::Low), message);
                    }
                }
                _ => {
                    if let Some(from) = of("registry").first() {
                        say(None, format!("Rattle comes from the registry `{from}`, and not from Anthropic, so what a proof means here is up to that copy."));
                    }
                }
            }
        }
    }
    out
}

/// Which Rattle a module asks for, in a few words.
pub fn compiler_of(file: &str, raw: &str) -> Option<String> {
    let code = clean_bazel(raw, false);
    let names = Names::of(&code);
    for rule in ["git_override", "archive_override", "local_path_override"] {
        for (_, call) in calls(&code, rule) {
            let of = |argument: &str| given(&names, call, argument).first().copied();
            if of("module_name") != Some("rattle") {
                continue;
            }
            if of("patches").is_some() || of("patch_cmds").is_some() {
                return Some("patched here".to_string());
            }
            return match rule {
                "git_override" => {
                    let is_ours = of("remote").is_some_and(is_home);
                    let short = |c: &str| c.chars().take(8).collect::<String>();
                    match of("commit") {
                        _ if !is_ours => Some("a copy, not Anthropic's".to_string()),
                        Some(commit) => Some(format!("Anthropic's at {}", short(commit))),
                        None => Some("Anthropic's, not pinned".to_string()),
                    }
                }
                "archive_override" => {
                    let is_ours = of("urls").or(of("url")).is_some_and(is_from_home);
                    let what = match (is_ours, of("integrity").or(of("sha256"))) {
                        (false, _) => "a copy, not Anthropic's",
                        (_, Some(_)) => "Anthropic's at a checksum",
                        (_, None) => "Anthropic's, not pinned",
                    };
                    Some(what.to_string())
                }
                _ if of("path").is_some_and(|p| leaves(file, p)) => {
                    Some("whatever is installed".to_string())
                }
                _ => Some("a copy in this project".to_string()),
            };
        }
    }
    None
}

/// A version of Bazel from a fork, as `owner/version`.
fn fork_of(version: &str) -> Option<&str> {
    let version = version.trim();
    let owner = version.split_once('/')?.0;
    (owner != "bazelbuild" && !owner.is_empty()).then_some(version)
}

fn check_bazelisk(raw: &str) -> Vec<Said> {
    let mut out = Vec::new();
    for (i, line) in raw.lines().enumerate() {
        let Some((key, value)) = line.trim().split_once('=') else {
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        let is_other = match key {
            "BAZELISK_BASE_URL" | "BAZELISK_FORMAT_URL" => {
                !value.is_empty() && !value.starts_with("https://github.com/bazelbuild/")
            }
            "USE_BAZEL_VERSION" => fork_of(value).is_some(),
            _ => false,
        };
        if is_other {
            out.push((
                i + 1,
                None,
                format!("Bazelisk takes Bazel from `{value}`, and Bazel runs each check of a proof, so a changed one can pass them all."),
            ));
        }
    }
    out
}

fn check_submodules(raw: &str) -> Vec<Said> {
    let mut out = Vec::new();
    let mut is_compiler = false;
    for (i, line) in raw.lines().enumerate() {
        let line = line.trim();
        if let Some(section) = line.strip_prefix("[submodule") {
            let name = section.trim_end_matches(']').trim().trim_matches('"');
            is_compiler = matches!(
                name.rsplit('/').next(),
                Some("rattle" | "rattle-src" | "rattle-upstream")
            );
            continue;
        }
        let Some(("url", url)) = line.split_once('=').map(|(k, v)| (k.trim(), v.trim())) else {
            continue;
        };
        let is_named = place(url).rsplit(['/', ':']).next() == Some("rattle");
        if is_compiler && is_named && url.contains(':') && !is_home(url) {
            out.push((
                i + 1,
                Some(Severity::Low),
                format!("This copy of Rattle comes from `{url}`, and not from Anthropic. If it builds the compiler, what a proof means here is up to that copy."),
            ));
        }
    }
    out
}

/// The axioms that an `antt-project.json` lets every check use.
fn allowed_axioms(raw: &str) -> Vec<(usize, Vec<String>)> {
    const KEY: &str = "\"axioms\"";
    let mut out = Vec::new();
    let line_of = lines_of(raw);
    let mut from = 0;
    while let Some(at) = raw[from..].find(KEY) {
        let at = from + at;
        from = at + KEY.len();
        let list = raw[from..]
            .trim_start()
            .strip_prefix(':')
            .and_then(|r| r.trim_start().strip_prefix('['));
        let Some(list) = list else {
            continue;
        };
        let end = list.find(']').unwrap_or(list.len());
        let names: Vec<String> = strings(&list[..end])
            .into_iter()
            .map(str::to_string)
            .collect();
        from = raw.len() - list.len() + end;
        if !names.is_empty() {
            out.push((line_of(at), names));
        }
    }
    out
}

/// What one of these files says of what checks the proofs.
pub fn check(file: &str, raw: &str, metrics: &mut CrateMetrics, findings: &mut Vec<Finding>) {
    let raw = raw.strip_prefix('\u{FEFF}').unwrap_or(raw);
    let lines: Vec<&str> = raw.lines().collect();
    let Some(kind) = File::of(file) else {
        return;
    };
    if kind == File::Script {
        for said in ci::unproved_builds(file, raw) {
            push(findings, "RG051", file, &lines, said);
        }
        for (rule, line, level, message) in chain::workflow(file, raw) {
            push(findings, rule, file, &lines, (line, level, message));
        }
        return;
    }
    metrics.bazel_files += 1;
    let found = match kind {
        File::Module => check_module(file, raw),
        File::Version => {
            let version = raw.lines().map(str::trim).find(|l| !l.is_empty());
            let at = raw.lines().position(|l| !l.trim().is_empty()).unwrap_or(0);
            version
                .and_then(fork_of)
                .map(|fork| {
                    (at + 1, None, format!("Bazelisk takes Bazel from `{fork}`, a fork, and Bazel runs each check of a proof, so a changed one can pass them all."))
                })
                .into_iter()
                .collect()
        }
        File::Bazelisk => check_bazelisk(raw),
        File::Wrapper => vec![(
            1,
            Some(Severity::Low),
            "Bazelisk runs this file in place of Bazel, so it decides what `bazel build` does and what it prints.".to_string(),
        )],
        File::Submodules => check_submodules(raw),
        File::Project => {
            for (line, names) in allowed_axioms(raw) {
                metrics.axiom_count += names.len();
                let message = format!(
                    "Each check that starts from this file may use {}, which nothing proves.",
                    listed(&names)
                );
                push(findings, "RG005", file, &lines, (line, None, message));
            }
            Vec::new()
        }
        File::Script => return,
    };
    for said in found {
        push(findings, "RG045", file, &lines, said);
    }
    if kind == File::Module {
        for (rule, line, level, message) in chain::modules(raw) {
            push(findings, rule, file, &lines, (line, level, message));
        }
    }
}

fn listed(names: &[String]) -> String {
    const SHOWN: usize = 8;
    let quoted: Vec<String> = names.iter().take(SHOWN).map(|n| format!("`{n}`")).collect();
    let more = match names.len().saturating_sub(SHOWN) {
        0 => String::new(),
        n => format!(" and {n} more"),
    };
    format!("{}{more}", quoted.join(", "))
}

fn push(findings: &mut Vec<Finding>, rule: &'static str, file: &str, lines: &[&str], said: Said) {
    let (line, level, message) = said;
    // The same thing said twice of one line helps nobody.
    let is_same =
        |f: &Finding| f.rule_id == rule && f.file == file && f.line == line && f.message == message;
    if findings.last().is_some_and(is_same) {
        return;
    }
    let shown = lines.get(line - 1).copied().unwrap_or_default();
    push_finding(findings, rule, file, line, 1, shown, message);
    if let (Some(level), Some(last)) = (level, findings.last_mut()) {
        last.severity = level;
    }
}

/// What a `.bazelrc` says of where the compiler and the checked proofs come from.
pub fn check_options(file: &str, raw: &str, findings: &mut Vec<Finding>) {
    let raw = raw.strip_prefix('\u{FEFF}').unwrap_or(raw);
    let lines: Vec<&str> = raw.lines().collect();
    for (rule, line, level, message) in chain::options(raw) {
        push(findings, rule, file, &lines, (line, level, message));
    }
    for (i, line) in clean_bazel(raw, false).lines().enumerate() {
        let mut words = line.split_whitespace();
        if let (Some("import" | "try-import"), Some(path)) = (words.next(), words.next()) {
            let path = path.trim_matches(['"', '\'']);
            let is_inside = path.starts_with("%workspace%");
            if !is_inside || !path.ends_with(".bazelrc") {
                let message = format!("Bazel takes more options from `{path}`, which this scan doesn't read. One line there can skip the proofs.");
                // What may be missing is a person's own, and not in the repository.
                let level =
                    (!is_inside || line.trim_start().starts_with("try-")).then_some(Severity::Low);
                push(findings, "RG023", file, &lines, (i + 1, level, message));
            }
        }
        for word in line.split_whitespace() {
            let Some((flag, value)) = word.split_once('=') else {
                continue;
            };
            let value = value.trim_matches(['"', '\'']);
            match flag {
                "--override_module" | "--override_repository" => {
                    let Some(path) = value
                        .strip_prefix("rattle=")
                        .or_else(|| value.strip_prefix("rattle+="))
                    else {
                        continue;
                    };
                    if leaves(file, path) {
                        let message = format!("The compiler is whatever is at `{path}` on the machine that builds, and nothing here says which one.");
                        push(
                            findings,
                            "RG045",
                            file,
                            &lines,
                            (i + 1, Some(Severity::Low), message),
                        );
                    }
                }
                "--remote_cache" | "--remote_executor" if !value.is_empty() => {
                    let what = if flag == "--remote_cache" {
                        "A build takes results from"
                    } else {
                        "A build runs its checks at"
                    };
                    let is_open = ["http://", "grpc://"].iter().any(|scheme| {
                        value.strip_prefix(scheme).is_some_and(|host| {
                            !["localhost", "127.0.0.1", "[::1]"]
                                .iter()
                                .any(|here| host.starts_with(here))
                        })
                    });
                    let (level, more) = if is_open {
                        (
                            None,
                            "with no encryption, so anyone on the way can hand it a proof that never passed.",
                        )
                    } else {
                        (
                            Some(Severity::Low),
                            "so whoever can write there can hand it a proof that never passed.",
                        )
                    };
                    let message = format!("{what} `{value}`, {more}");
                    push(findings, "RG046", file, &lines, (i + 1, level, message));
                }
                _ => {}
            }
        }
    }
}

/// How much an allowance lets a function do, or `None` if it isn't one of Rattle's.
#[derive(Debug, Clone, PartialEq)]
struct Allowance {
    /// Whether the heap may abort, whether pages may be mapped, and whether anything goes.
    level: u8,
    calls: Vec<String>,
    shown: String,
}

impl Allowance {
    fn read(text: &str) -> Option<Allowance> {
        let shown = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let (level, calls) = match shown.as_str() {
            "no_more" => (0, Vec::new()),
            "heap_aborts" => (1, Vec::new()),
            "fallible_allocations" => (2, Vec::new()),
            "allocations" => (3, Vec::new()),
            "unrestricted" => (4, Vec::new()),
            _ => {
                let list = shown.strip_prefix("calls_named")?;
                (3, strings(list).iter().map(|s| s.to_string()).collect())
            }
        };
        Some(Allowance {
            level,
            calls,
            shown,
        })
    }

    fn all() -> Allowance {
        Allowance {
            level: 4,
            calls: Vec::new(),
            shown: "no limit".to_string(),
        }
    }

    /// Whether this lets a function do all that the other does.
    fn covers(&self, other: &Allowance) -> bool {
        self.level == 4
            || other.level <= self.level
                // The heap's abort and pages are apart.
                && !(self.level == 2 && other.level == 1)
                && other.calls.iter().all(|c| self.calls.contains(c))
    }
}

/// The entries of a `specs/Allows.antt`, each with its line.
fn allowances(raw: &str) -> Vec<(String, usize, Allowance)> {
    let mut out: Vec<(String, usize, Allowance)> = Vec::new();
    let clean = clean_antt(raw);
    for (i, (line, shown)) in clean.lines().zip(raw.lines()).enumerate() {
        if !line.trim_start().starts_with('(') {
            continue;
        }
        let entry = shown.trim().trim_end_matches(',');
        let read = || {
            let inner = entry.strip_prefix("(\"")?;
            let (path, rest) = inner.split_once('"')?;
            let what = rest.trim_start().strip_prefix(',')?;
            let what = what.trim().strip_suffix(')')?;
            Some((path.to_string(), i + 1, Allowance::read(what)?))
        };
        out.extend(read());
    }
    out
}

/// What the table allows a path: the entry of the longest path that it is in.
fn allowed(table: &HashMap<String, Allowance>, path: &str) -> Allowance {
    let mut at = Some(path);
    while let Some(here) = at {
        if let Some(found) = table.get(here) {
            return found.clone();
        }
        at = match here.rsplit_once("::") {
            Some((above, _)) => Some(above),
            None if here.is_empty() => None,
            None => Some(""),
        };
    }
    Allowance::all()
}

pub fn is_table(file: &str) -> bool {
    matches!(file, "specs/Allows.antt" | "Allows.antt") || file.ends_with("/specs/Allows.antt")
}

/// Which functions a change to a table lets do more.
fn check_table(file: &str, old: &str, new: &str, findings: &mut Vec<Finding>) {
    let lines: Vec<&str> = new.lines().collect();
    let (before, after) = (allowances(old), allowances(new));
    if before.is_empty() {
        return;
    }
    let by_path = |all: &'_ [(String, usize, Allowance)]| -> HashMap<String, Allowance> {
        all.iter().map(|(p, _, a)| (p.clone(), a.clone())).collect()
    };
    let (old_table, new_table) = (by_path(&before), by_path(&after));
    let places: HashMap<&str, usize> = after
        .iter()
        .map(|(p, line, _)| (p.as_str(), *line))
        .collect();
    let mut paths: Vec<&String> = after.iter().chain(&before).map(|(p, _, _)| p).collect();
    let mut seen = HashSet::new();
    paths.retain(|p| seen.insert(p.as_str()));
    for path in paths {
        let (was, is) = (allowed(&old_table, path), allowed(&new_table, path));
        if was.covers(&is) {
            continue;
        }
        let who = if path.is_empty() {
            "Every function with no entry of its own".to_string()
        } else {
            format!("`{path}`")
        };
        let message = format!(
            "{who} may do more after this change: `{}`, and it was `{}`.",
            is.shown, was.shown
        );
        let line = places.get(path.as_str()).copied().unwrap_or(1);
        push(findings, "RG047", file, &lines, (line, None, message));
    }
}

/// Code beside the proofs that a target takes in, as its kind and its label.
fn outside_code(raw: &str) -> Vec<(usize, &'static str, String)> {
    let code = clean_bazel(raw, false);
    let line_of = lines_of(&code);
    let names = Names::of(&code);
    let mut out = Vec::new();
    for (setting, what) in [("cc_deps", "C code"), ("rust_deps", "Rust code")] {
        for (at, value) in bazel_settings(&code, setting) {
            for label in strings(names.resolve(value)) {
                out.push((line_of(at), what, label.to_string()));
            }
        }
    }
    out
}

/// What a change to one of these files, or to a build file, lets in.
pub fn compare(file: &str, old: &str, new: &str, findings: &mut Vec<Finding>) {
    let lines: Vec<&str> = new.lines().collect();
    if is_table(file) {
        check_table(file, old, new, findings);
        return;
    }
    if File::of(file) != Some(File::Module) {
        let known: HashSet<(&str, String)> = outside_code(old)
            .into_iter()
            .map(|(_, what, label)| (what, label))
            .collect();
        for (line, what, label) in outside_code(new) {
            if !known.contains(&(what, label.clone())) {
                let message = format!("This change adds `{label}` to what a target is linked with. It is {what}, which no proof covers.");
                push(findings, "RG048", file, &lines, (line, None, message));
            }
        }
        return;
    }
    let (before, after) = (clean_bazel(old, false), clean_bazel(new, false));
    let (names, next) = (Names::of(&before), Names::of(&after));
    let line_of = lines_of(&after);
    let known: HashSet<&str> = calls(&before, "bazel_dep")
        .iter()
        .flat_map(|(_, call)| given(&names, call, "name"))
        .collect();
    for (at, call) in calls(&after, "bazel_dep") {
        for name in given(&next, call, "name") {
            if !known.contains(name) {
                let message = format!("This change adds the Bazel module `{name}`. A module can run code that changes how proofs are checked, even if no target uses it.");
                push(
                    findings,
                    "RG048",
                    file,
                    &lines,
                    (line_of(at), None, message),
                );
            }
        }
    }
    let commit = |code: &str| -> Option<(usize, String)> {
        let of = |call: &str, argument: &str| -> Option<String> {
            let (_, value) = *bazel_settings(call, argument).first()?;
            Some(strings(value).first()?.to_string())
        };
        let (at, call) = calls(code, "git_override")
            .into_iter()
            .find(|(_, call)| of(call, "module_name").as_deref() == Some("rattle"))?;
        Some((at, of(call, "commit")?))
    };
    if let (Some((_, was)), Some((at, is))) = (commit(&before), commit(&after)) {
        if was != is {
            let short = |c: &str| {
                c.chars()
                    .take(12)
                    .filter(|c| is_ident_char(*c))
                    .collect::<String>()
            };
            let message = format!("This change moves the compiler from commit `{}` to `{}`. GitHub also serves a fork's commits under Anthropic's address, so check that this one is in Rattle's own history.", short(&was), short(&is));
            push(
                findings,
                "RG045",
                file,
                &lines,
                (line_of(at), Some(Severity::Low), message),
            );
        }
    }
}
