//! `rattle-guard deps`: what a crate trusts through the crates below it. Its own
//! proofs can be complete while one of those leaves a module out, states an
//! axiom, or takes a foreign function at its word.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt::Write;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::git;
use crate::output::json::escape_json;
use crate::output::map::{self, Node};
use crate::output::text::{markdown, markdown_code, visible};
use crate::review::TRUST_RULES;
use crate::scanner::{
    is_scanned, is_test_path, read_text_lossy, scan_path_with_options, source_files, ScanOptions,
    IS_UNPROVED_TEST,
};
use crate::verify::Temp;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    Word(String),
    Text(String),
    Sign(char),
}

/// The tokens of a Bazel file, each with its line.
fn tokens(raw: &str) -> Vec<(Token, usize)> {
    let chars: Vec<char> = raw.chars().collect();
    let mut out = Vec::new();
    let (mut i, mut line) = (0, 1);
    while i < chars.len() {
        match chars[i] {
            '\n' => {
                line += 1;
                i += 1;
            }
            '#' => {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
            }
            q @ ('"' | '\'') => {
                let width = if chars[i..].starts_with(&[q, q, q]) {
                    3
                } else {
                    1
                };
                let start = line;
                let mut text = String::new();
                i += width;
                while i < chars.len() && !chars[i..].starts_with(&[q, q, q][..width]) {
                    if width == 1 && chars[i] == '\n' {
                        break;
                    }
                    if chars[i] == '\\' {
                        i += 1;
                    }
                    if let Some(c) = chars.get(i) {
                        line += usize::from(*c == '\n');
                        text.push(*c);
                    }
                    i += 1;
                }
                i += width;
                out.push((Token::Text(text), start));
            }
            c if c.is_alphanumeric() || c == '_' => {
                let start = i;
                while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                    i += 1;
                }
                out.push((Token::Word(chars[start..i].iter().collect()), line));
            }
            c => {
                if !c.is_whitespace() {
                    out.push((Token::Sign(c), line));
                }
                i += 1;
            }
        }
    }
    out
}

fn depth_of(token: &Token) -> i32 {
    match token {
        Token::Sign('(' | '[' | '{') => 1,
        Token::Sign(')' | ']' | '}') => -1,
        _ => 0,
    }
}

/// `kind(name = value, ..)`, with the lines that it takes.
struct Call<'a> {
    kind: &'a str,
    line: usize,
    end: usize,
    settings: BTreeMap<&'a str, &'a [(Token, usize)]>,
}

impl Call<'_> {
    /// A setting that is one string.
    fn text(&self, name: &str) -> Option<&str> {
        match self.settings.get(name)? {
            [(Token::Text(text), _)] => Some(text),
            _ => None,
        }
    }
}

fn calls(tokens: &[(Token, usize)]) -> Vec<Call<'_>> {
    let mut out = Vec::new();
    let mut i = 0;
    while i + 1 < tokens.len() {
        let (Token::Word(kind), line) = &tokens[i] else {
            i += 1;
            continue;
        };
        if tokens[i + 1].0 != Token::Sign('(') {
            i += 1;
            continue;
        }
        let mut settings = BTreeMap::new();
        let (mut depth, mut at) = (1, i + 2);
        let mut open: Option<(&str, usize)> = None;
        while at < tokens.len() && depth > 0 {
            let token = &tokens[at].0;
            depth += depth_of(token);
            if depth == 0 || (depth == 1 && *token == Token::Sign(',')) {
                if let Some((name, from)) = open.take() {
                    settings.insert(name, &tokens[from..at]);
                }
            } else if let (1, None, Token::Word(name)) = (depth, open, token) {
                let is_setting = tokens.get(at + 1).is_some_and(|t| t.0 == Token::Sign('='))
                    && tokens.get(at + 2).is_some_and(|t| t.0 != Token::Sign('='));
                if is_setting {
                    open = Some((name, at + 2));
                    at += 1;
                }
            }
            at += 1;
        }
        out.push(Call {
            kind,
            line: *line,
            end: tokens[at - 1].1,
            settings,
        });
        i = at;
    }
    out
}

/// Where each `NAME = value` of a file has its value. The first one counts.
fn assignments(all: &[(Token, usize)]) -> BTreeMap<&str, usize> {
    let mut out = BTreeMap::new();
    for (n, w) in all.windows(3).enumerate() {
        // At the start of its line, and no argument of a call.
        let starts =
            n == 0 || (all[n - 1].1 < w[0].1 && !matches!(all[n - 1].0, Token::Sign('(' | ',')));
        if let (Token::Word(name), Token::Sign('='), true) = (&w[0].0, &w[1].0, starts) {
            if w[2].0 != Token::Sign('=') {
                out.entry(name.as_str()).or_insert(n + 2);
            }
        }
    }
    out
}

/// The labels in a value. One that is only a name is looked up in the same file.
fn labels(
    value: &[(Token, usize)],
    all: &[(Token, usize)],
    assigned: &BTreeMap<&str, usize>,
) -> Vec<String> {
    let mut out = Vec::new();
    let mut looked_up = BTreeSet::new();
    let mut queue = vec![value];
    while let Some(part) = queue.pop() {
        for (i, (token, _)) in part.iter().enumerate() {
            match token {
                // A key, as in `select({"//conditions:default": [..]})`.
                Token::Text(_) if part.get(i + 1).is_some_and(|t| t.0 == Token::Sign(':')) => {}
                Token::Text(text) => out.push(text.clone()),
                Token::Word(name) if looked_up.insert(name.as_str()) => {
                    if let Some(at) = assigned.get(name.as_str()) {
                        queue.push(expression(&all[*at..]));
                    }
                }
                _ => {}
            }
        }
    }
    out
}

/// The expression at the start, up to the end of its last line.
fn expression(tokens: &[(Token, usize)]) -> &[(Token, usize)] {
    let mut depth = 0;
    for (i, (token, line)) in tokens.iter().enumerate() {
        depth += depth_of(token);
        let goes_on = *token == Token::Sign('+');
        let is_last = tokens.get(i + 1).is_none_or(|t| t.1 > *line);
        if depth <= 0 && is_last && !goes_on {
            return &tokens[..=i];
        }
    }
    tokens
}

/// What a crate trusts without proof, of one kind.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Trust {
    rule: &'static str,
    count: usize,
    file: String,
    line: usize,
}

#[derive(Debug, Default)]
struct Target {
    kind: String,
    file: String,
    line: usize,
    end: usize,
    deps: Vec<String>,
    /// The modules that it leaves unproved, and the axioms that it adds.
    unproved: Vec<String>,
    axioms: Vec<String>,
    own: Vec<Trust>,
}

impl Target {
    /// A crate that ships, and not a test or a helper.
    fn is_crate(&self) -> bool {
        matches!(self.kind.as_str(), "rattle_library" | "rattle_binary")
            && !is_test_path(&self.file)
    }
}

/// A module from outside this folder, and what decides its content.
#[derive(Debug)]
struct Outside {
    /// The name that labels use for it here, and its own.
    name: String,
    module: String,
    source: String,
    is_fixed: bool,
    file: String,
    line: usize,
    /// The folder that a `local_path_override` names.
    path: Option<String>,
    /// Whether its crates were followed too.
    is_read: bool,
}

/// Where to look for the modules from outside the folder.
#[derive(Debug, Clone, Default)]
pub struct Follow {
    /// A folder of modules that Bazel fetched. Without it, `bazel-*/external`.
    pub external: Option<PathBuf>,
}

/// The most modules to follow.
const MAX_MODULES: usize = 200;

/// Something that a crate rests on, with the crates that lead there.
struct Below<'a> {
    target: &'a str,
    through: Vec<&'a str>,
    trust: &'a Trust,
}

#[derive(Default)]
pub struct Deps {
    targets: BTreeMap<String, Target>,
    outside: Vec<Outside>,
    /// Flags that turn off proofs, which belong to no crate.
    flags: Vec<(String, usize)>,
    /// Labels in this folder that no `BUILD` file here declares by name.
    missing: BTreeSet<String>,
    /// The modules from outside that were followed.
    read: BTreeSet<String>,
}

fn folder(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}

fn join(a: &str, b: &str) -> String {
    match (a, b) {
        ("", b) => b.to_string(),
        (a, "") => a.to_string(),
        (a, b) => format!("{a}/{b}"),
    }
}

/// The nearest of `folders` that `dir` is in.
fn nearest<'a>(folders: &'a BTreeSet<String>, mut dir: &str) -> Option<&'a str> {
    loop {
        if let Some(found) = folders.get(dir) {
            return Some(found);
        }
        if dir.is_empty() {
            return None;
        }
        dir = folder(dir);
    }
}

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// `label` as its folder here and its target, or the module that it is in.
fn resolve(
    label: &str,
    root: &str,
    package: &str,
    modules: &BTreeMap<String, String>,
) -> Result<String, String> {
    let (root, rest) = match label.strip_prefix('@') {
        Some(rest) => {
            let rest = rest.trim_start_matches('@');
            let (name, path) = rest.split_once("//").unwrap_or((rest, ""));
            match modules.get(name) {
                // The module's own name for itself.
                Some(home) if home == root || name.is_empty() => (root, path),
                _ if name.is_empty() => (root, path),
                _ => return Err(name.to_string()),
            }
        }
        None => match label.strip_prefix("//") {
            Some(rest) => (root, rest),
            None => {
                let name = label.strip_prefix(':').unwrap_or(label);
                return Ok(format!("{package}:{name}"));
            }
        },
    };
    let (path, name) = rest.split_once(':').unwrap_or((rest, file_name(rest)));
    Ok(format!("{}:{name}", join(root, path)))
}

/// What decides the content of each module that `MODULE.bazel` names.
fn outside(file: &str, raw: &str) -> Vec<Outside> {
    let tokens = tokens(raw);
    let all = calls(&tokens);
    let short = |text: &str| text.chars().take(12).collect::<String>();
    all.iter()
        .filter(|c| c.kind == "bazel_dep")
        .filter_map(|dep| {
            let name = dep.text("name")?;
            let by = all
                .iter()
                .find(|c| c.kind.ends_with("_override") && c.text("module_name") == Some(name));
            let has = |c: &Call, keys: &[&str]| keys.iter().any(|k| c.settings.contains_key(k));
            let (source, is_fixed) = match by {
                Some(c) if c.kind == "git_override" => {
                    match (c.text("commit"), c.text("tag"), c.text("branch")) {
                        (Some(id), _, _) => (format!("git commit {}", short(id)), true),
                        (_, Some(tag), _) => (format!("git tag {tag}, which can be moved"), false),
                        (_, _, Some(branch)) => {
                            (format!("git branch {branch}, which changes"), false)
                        }
                        _ => ("git, at no fixed commit".to_string(), false),
                    }
                }
                Some(c) if c.kind == "local_path_override" => (
                    format!(
                        "whatever is in {}",
                        c.text("path").unwrap_or("a local folder")
                    ),
                    false,
                ),
                Some(c) if c.kind == "archive_override" => {
                    if has(c, &["integrity"]) {
                        ("an archive with a checksum".to_string(), true)
                    } else {
                        ("an archive with no checksum".to_string(), false)
                    }
                }
                other => match other
                    .and_then(|c| c.text("version"))
                    .or(dep.text("version"))
                {
                    Some(version) => (format!("version {version}"), true),
                    None => ("no version".to_string(), false),
                },
            };
            Some(Outside {
                name: dep.text("repo_name").unwrap_or(name).to_string(),
                module: name.to_string(),
                path: by
                    .filter(|c| c.kind == "local_path_override")
                    .and_then(|c| c.text("path"))
                    .map(str::to_string),
                is_read: false,
                source,
                is_fixed,
                file: file.to_string(),
                line: by.unwrap_or(dep).line,
            })
        })
        .collect()
}

/// A folder that holds this module, among those that Bazel fetched. Bazel adds a
/// `+` or a `~` to its name, and a version if there are several.
fn fetched(external: &Path, module: &str) -> Option<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(external)
        .ok()?
        .filter_map(Result::ok)
        .filter(|e| {
            let name = e.file_name();
            let name = name.to_string_lossy();
            name.strip_prefix(module).is_some_and(|rest| {
                let version = rest.strip_prefix(['+', '~']).unwrap_or(rest);
                rest.is_empty()
                    || (version.len() < rest.len()
                        && version.chars().all(|c| c.is_ascii_digit() || c == '.'))
            })
        })
        .map(|e| e.path())
        .filter(|p| p.join("MODULE.bazel").is_file())
        .collect();
    found.sort();
    found.into_iter().next()
}

/// What each crate rests on. With `follow`, also through modules from outside.
pub fn run(target: &Path, opts: &ScanOptions, follow: Option<&Follow>) -> io::Result<Deps> {
    let mut out = read(target, opts)?;
    if let Some(follow) = follow {
        let base = if target.is_dir() {
            target
        } else {
            target.parent().unwrap_or(target)
        };
        follow_outside(base, &mut out, follow)?;
    }
    for target in out.targets.values().filter(|t| t.is_crate()) {
        for dep in &target.deps {
            let is_known = out.targets.contains_key(dep);
            let is_outside = follow.is_none() && module_of(dep).is_some();
            if !is_known && !is_outside {
                out.missing.insert(dep.clone());
            }
        }
    }
    Ok(out)
}

/// The module of an id such as `@json//lib:lib`.
fn module_of(id: &str) -> Option<&str> {
    id.strip_prefix('@')?.split_once("//").map(|(m, _)| m)
}

fn follow_outside(base: &Path, out: &mut Deps, follow: &Follow) -> io::Result<()> {
    let mut externals: Vec<PathBuf> = follow.external.iter().cloned().collect();
    if externals.is_empty() {
        // Bazel's own link, such as `bazel-my_project`, to where it builds.
        let links = fs::read_dir(base)?.filter_map(Result::ok).filter(|e| {
            let name = e.file_name();
            let is_output = ["bazel-bin", "bazel-out", "bazel-testlogs"];
            let name = name.to_string_lossy();
            name.starts_with("bazel-") && !is_output.contains(&name.as_ref())
        });
        externals.extend(links.map(|e| e.path().join("external")));
    }
    // Only the project's own overrides count, whoever asks for the module.
    let paths: BTreeMap<String, PathBuf> = out
        .outside
        .iter()
        .filter_map(|m| {
            let path = base.join(folder(&m.file)).join(m.path.as_deref()?);
            Some((m.module.clone(), path))
        })
        .collect();
    let wanted = |targets: &BTreeMap<String, Target>| -> Vec<String> {
        let deps = targets.values().flat_map(|t| &t.deps);
        deps.filter_map(|d| module_of(d))
            .map(str::to_string)
            .collect()
    };
    let mut queue = VecDeque::from(wanted(&out.targets));
    let mut seen = BTreeSet::new();
    while let Some(module) = queue.pop_front() {
        if seen.len() == MAX_MODULES || !seen.insert(module.clone()) {
            continue;
        }
        let found = match paths.get(&module) {
            Some(path) => Some(path.clone()).filter(|p| p.is_dir()),
            None => externals.iter().find_map(|e| fetched(e, &module)),
        };
        let Some(dir) = found else { continue };
        let inner = read(&dir, &ScanOptions::default())?;
        out.read.insert(module.clone());
        queue.extend(wanted(&inner.targets));
        for (id, mut target) in inner.targets {
            let rename = |id: &str| match module_of(id) {
                Some(_) => id.to_string(),
                None => format!("@{module}//{id}"),
            };
            target.deps = target.deps.iter().map(|d| rename(d)).collect();
            target.file = format!("@{module}/{}", target.file);
            for trust in &mut target.own {
                trust.file = format!("@{module}/{}", trust.file);
            }
            out.targets.insert(rename(&id), target);
        }
    }
    for m in &mut out.outside {
        m.is_read = out.read.contains(&m.module);
    }
    Ok(())
}

fn read(target: &Path, opts: &ScanOptions) -> io::Result<Deps> {
    let mut out = Deps::default();
    let mut builds = Vec::new();
    let mut packages = BTreeSet::new();
    let mut roots = BTreeSet::new();
    let mut names: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    let mut modules: BTreeMap<String, Vec<Outside>> = BTreeMap::new();
    for (path, rel) in source_files(target, opts)? {
        let dir = folder(&rel).to_string();
        match file_name(&rel) {
            "BUILD" | "BUILD.bazel" => {
                packages.insert(dir);
                builds.push((rel, read_text_lossy(&path)?));
            }
            _ => {}
        }
    }
    // The scan leaves these out, since no rule reads them.
    let base = if target.is_dir() {
        target
    } else {
        target.parent().unwrap_or(target)
    };
    let mut seen = BTreeSet::new();
    for package in &packages {
        let mut dir = package.as_str();
        while seen.insert(dir) && !dir.is_empty() {
            dir = folder(dir);
        }
    }
    for dir in seen {
        let is_file =
            |name: &str| fs::symlink_metadata(base.join(dir).join(name)).is_ok_and(|m| m.is_file());
        if is_file("WORKSPACE") || is_file("WORKSPACE.bazel") {
            roots.insert(dir.to_string());
        }
        if !is_file("MODULE.bazel") {
            continue;
        }
        let raw = read_text_lossy(&base.join(dir).join("MODULE.bazel"))?;
        let own = tokens(&raw);
        for call in calls(&own).iter().filter(|c| c.kind == "module") {
            for name in ["name", "repo_name"].iter().filter_map(|k| call.text(k)) {
                let of = names.entry(dir.to_string()).or_default();
                of.insert(name.to_string(), dir.to_string());
            }
        }
        modules.insert(dir.to_string(), outside(&join(dir, "MODULE.bazel"), &raw));
        roots.insert(dir.to_string());
    }

    let none = BTreeMap::new();
    let mut used: BTreeSet<(String, String)> = BTreeSet::new();
    for (file, raw) in &builds {
        let package = folder(file);
        let root = nearest(&roots, package).unwrap_or("");
        let own_names = names.get(root).unwrap_or(&none);
        let tokens = tokens(raw);
        let assigned = assignments(&tokens);
        for call in calls(&tokens) {
            let Some(name) = call.text("name") else {
                continue;
            };
            let names = |key: &str| {
                let value = call.settings.get(key);
                value.map_or(Vec::new(), |v| labels(v, &tokens, &assigned))
            };
            let mut deps = Vec::new();
            for key in ["deps", "actual", "crate"] {
                let Some(value) = call.settings.get(key) else {
                    continue;
                };
                for label in labels(value, &tokens, &assigned) {
                    match resolve(&label, root, package, own_names) {
                        Ok(id) => deps.push(id),
                        Err(module) if call.kind.starts_with("rattle_") => {
                            let known = modules.get(root).into_iter().flatten();
                            let own = known.into_iter().find(|m| m.name == module);
                            let own = own.map_or(module.as_str(), |m| &m.module);
                            let path = label.split_once("//").map_or("", |(_, path)| path);
                            let (dir, name) = path.split_once(':').unwrap_or((
                                path,
                                if path.is_empty() {
                                    &module
                                } else {
                                    file_name(path)
                                },
                            ));
                            deps.push(format!("@{own}//{dir}:{name}"));
                            used.insert((root.to_string(), module));
                        }
                        Err(_) => {}
                    }
                }
            }
            if call.kind.starts_with("rattle_") {
                // Each of its rules is loaded from there.
                used.insert((root.to_string(), "rattle".to_string()));
            }
            out.targets.insert(
                format!("{package}:{name}"),
                Target {
                    kind: call.kind.to_string(),
                    file: file.clone(),
                    line: call.line,
                    end: call.end,
                    deps,
                    unproved: names("unproved"),
                    axioms: names("axioms"),
                    own: Vec::new(),
                },
            );
        }
    }
    for (root, all) in modules {
        out.outside.extend(
            all.into_iter()
                .filter(|m| used.contains(&(root.clone(), m.name.clone()))),
        );
    }

    // Only the whole picture counts here, so nothing older is left out.
    let everything = ScanOptions {
        only_files: None,
        diff_base: None,
        baseline: None,
        new_only: false,
        ..opts.clone()
    };
    for mut f in scan_path_with_options(target, &everything)?.findings {
        // A target that is only called a test can still be under one that isn't.
        let is_unproved =
            |m: &str| m == IS_UNPROVED_TEST || m.contains("only shows or tries something");
        if f.rule_id == "RG012" && is_unproved(&f.message) && !is_test_path(&f.file) {
            f.rule_id = "RG003";
        }
        if !TRUST_RULES.contains(&f.rule_id) {
            continue;
        }
        let is_build = matches!(file_name(&f.file), "BUILD" | "BUILD.bazel");
        if !is_build && f.rule_id == "RG003" {
            out.flags.push((f.file, f.line));
            continue;
        }
        let Some(package) = nearest(&packages, folder(&f.file)) else {
            continue;
        };
        for (id, target) in &mut out.targets {
            let is_here = folder(&target.file) == package
                && id.rsplit_once(':').is_some_and(|(p, _)| p == package);
            let is_its_own = if is_build {
                target.file == f.file && (target.line..=target.end).contains(&f.line)
            } else {
                target.is_crate() && !is_test_path(&f.file)
            };
            if !is_here || !is_its_own {
                continue;
            }
            match target.own.iter_mut().find(|t| t.rule == f.rule_id) {
                Some(known) => {
                    known.count += 1;
                    if (&f.file, f.line) < (&known.file, known.line) {
                        (known.file, known.line) = (f.file.clone(), f.line);
                    }
                }
                None => target.own.push(Trust {
                    rule: f.rule_id,
                    count: 1,
                    file: f.file.clone(),
                    line: f.line,
                }),
            }
        }
    }
    Ok(out)
}

fn phrase(target: &Target, Trust { rule, count, .. }: &Trust) -> String {
    let what = match *rule {
        "RG019" if !target.unproved.is_empty() => {
            let names = list(&visible_all(&target.unproved), false);
            return format!("proves all but {names}");
        }
        "RG005" if !target.axioms.is_empty() => {
            return format!(
                "assumes {} as {}",
                list(&visible_all(&target.axioms), false),
                if target.axioms.len() == 1 {
                    "an axiom"
                } else {
                    "axioms"
                }
            )
        }
        "RG003" => return "builds without proofs".to_string(),
        "RG004" => "takes foreign code at its word",
        "RG005" => "adds an axiom",
        "RG007" => "has a verdict that rests on axioms",
        "RG011" => "takes proofs that were checked elsewhere",
        _ => "leaves modules unproved",
    };
    match count {
        1 => what.to_string(),
        n => format!("{what}, in {n} places"),
    }
}

/// `dir:name` as Bazel writes it.
fn label(id: &str) -> String {
    let (start, id) = match module_of(id) {
        Some(module) => (format!("@{module}"), &id[module.len() + 3..]),
        None => (String::new(), id),
    };
    match id.rsplit_once(':') {
        Some(("", name)) if start.strip_prefix('@') == Some(name) => start,
        Some((dir, name)) if file_name(dir) == name => format!("{start}//{dir}"),
        _ => format!("{start}//{id}"),
    }
}

impl Deps {
    /// The crates of this folder, and not those that were followed outside.
    fn crates(&self) -> impl Iterator<Item = (&String, &Target)> {
        let mut all = self.targets.iter();
        std::iter::from_fn(move || all.find(|(id, t)| t.is_crate() && module_of(id).is_none()))
    }

    /// All that a crate rests on, nearest first, and how many crates are below it.
    fn below<'a>(&'a self, top: &'a str) -> (Vec<Below<'a>>, usize) {
        let mut from: BTreeMap<&str, Option<&str>> = BTreeMap::from([(top, None)]);
        let mut queue = VecDeque::from([top]);
        let (mut out, mut count) = (Vec::new(), 0);
        while let Some(id) = queue.pop_front() {
            let Some((id, target)) = self.targets.get_key_value(id) else {
                continue;
            };
            count += usize::from(id != top && target.kind.starts_with("rattle_"));
            let mut through = Vec::new();
            let mut at = from[id.as_str()];
            while let Some(parent) = at.filter(|p| *p != top) {
                through.push(parent);
                at = from[parent];
            }
            through.reverse();
            for trust in &target.own {
                out.push(Below {
                    target: id,
                    through: through.clone(),
                    trust,
                });
            }
            for dep in &target.deps {
                if !from.contains_key(dep.as_str()) {
                    from.insert(dep, Some(id));
                    queue.push_back(dep);
                }
            }
        }
        (out, count)
    }

    /// Whether any crate here rests on something unproved.
    pub fn has_trust(&self) -> bool {
        let crates = self.crates();
        !self.flags.is_empty()
            || crates
                .into_iter()
                .any(|(id, _)| !self.below(id).0.is_empty())
    }

    pub fn text(&self, target: &str, all: bool) -> String {
        const SHOWN: usize = 12;
        let mut out = String::new();
        let _ = writeln!(
            out,
            "What the crates in {} trust without proof\n",
            visible(target)
        );
        // Bazel skips the proofs of all that is below one of these too.
        let is_unproved = |t: &Target| t.own.iter().any(|t| t.rule == "RG003");
        let crates = || self.crates();
        let unproved: Vec<String> = crates()
            .filter(|(_, t)| is_unproved(t))
            .map(|(id, _)| visible(&label(id)))
            .collect();
        let proved: Vec<&str> = crates()
            .filter(|(_, t)| !is_unproved(t))
            .map(|(id, _)| id.as_str())
            .collect();

        // Each thing once, with the crates that rest on it, the most used first.
        type Reach<'a> = (&'a Trust, Vec<Below<'a>>, Vec<&'a str>);
        let mut reach: BTreeMap<(&str, &str), Reach> = BTreeMap::new();
        let mut clean = 0;
        for id in &proved {
            let (found, _) = self.below(id);
            clean += usize::from(found.is_empty());
            for b in found {
                let key = (b.target, b.trust.rule);
                let (_, ways, users) =
                    reach
                        .entry(key)
                        .or_insert((b.trust, Vec::new(), Vec::new()));
                if b.target != *id {
                    users.push(id);
                    ways.push(b);
                }
            }
        }
        let mut reach: Vec<_> = reach.into_iter().collect();
        reach.sort_by_key(|(_, (_, _, users))| std::cmp::Reverse(users.len()));
        let shown = if all { reach.len() } else { SHOWN };
        for ((id, rule), (trust, ways, users)) in reach.iter().take(shown) {
            let what = phrase(&self.targets[*id], trust);
            let _ = writeln!(out, "  {} {what}", visible(&label(id)));
            let _ = writeln!(out, "    {rule}  {}:{}", visible(&trust.file), trust.line);
            // The longest way there is the hardest to see by hand.
            let far = ways.iter().zip(users).max_by_key(|(w, _)| w.through.len());
            if let Some((way, user)) = far {
                let mut path = vec![visible(&label(user))];
                path.extend(way.through.iter().map(|t| visible(&label(t))));
                path.push(visible(&label(id)));
                let crates = if users.len() == 1 {
                    "crate rests"
                } else {
                    "crates rest"
                };
                let _ = writeln!(
                    out,
                    "    {} {crates} on it, as in {}",
                    users.len(),
                    path.join(" → ")
                );
            }
            out.push('\n');
        }
        if reach.len() > shown {
            let _ = writeln!(
                out,
                "  {} more. See them with --all.\n",
                reach.len() - shown
            );
        }
        if proved.is_empty() && unproved.is_empty() {
            out.push_str("  No rattle_library or rattle_binary with a plain name found.\n\n");
        } else {
            let _ = writeln!(
                out,
                "  Nothing found under {clean} of {} proved crates.\n",
                proved.len()
            );
        }
        if !unproved.is_empty() {
            let _ = writeln!(
                out,
                "  Built without proofs, so nothing in or below these is guaranteed:\n    {}\n",
                list(&unproved, all)
            );
        }
        if !self.flags.is_empty() {
            let places: Vec<String> = self
                .flags
                .iter()
                .map(|(file, line)| format!("{}:{line}", visible(file)))
                .collect();
            let _ = writeln!(
                out,
                "  Proofs are also turned off at {}\n",
                list(&places, all)
            );
        }
        if !self.outside.is_empty() {
            out.push_str("From outside this folder\n\n");
            let most = if all { usize::MAX } else { SHOWN };
            for m in self.outside.iter().take(most) {
                let fixed = if m.is_fixed { "fixed" } else { "NOT FIXED" };
                let _ = writeln!(
                    out,
                    "  @{}  {}  ({fixed}, {})  {}:{}",
                    visible(&m.name),
                    visible(&m.source),
                    if m.is_read {
                        "followed"
                    } else {
                        "not followed"
                    },
                    visible(&m.file),
                    m.line
                );
            }
            if self.outside.len() > most {
                let _ = writeln!(
                    out,
                    "  {} more. See them with --all.",
                    self.outside.len() - most
                );
            }
            if self.outside.iter().all(|m| !m.is_read) {
                out.push_str("  To see what their crates trust, add --outside.\n");
            }
            out.push('\n');
        }
        if !self.missing.is_empty() {
            let names: Vec<String> = self.missing.iter().map(|m| visible(&label(m))).collect();
            let _ = writeln!(
                out,
                "Not found here, so not followed: {}",
                list(&names, all)
            );
        }
        out.push_str(
            "This reads BUILD files as text. `bazel query` knows macros and computed names, and this doesn't.\n",
        );
        out
    }

    /// The crates as one picture, in a page of its own.
    pub fn map(&self, target: &str) -> String {
        const MOST: usize = 300;
        let is_drawn = |t: &Target| t.is_crate() || (!t.own.is_empty() && !is_test_path(&t.file));
        let mut ids: Vec<&String> = self
            .targets
            .iter()
            .filter(|(_, t)| is_drawn(t))
            .map(|(id, _)| id)
            .collect();
        let all = ids.len();
        if all > MOST {
            // Then only those that have something to show.
            ids.retain(|id| !self.below(id).0.is_empty());
            ids.truncate(MOST);
        }
        let at: BTreeMap<&str, usize> = ids
            .iter()
            .enumerate()
            .map(|(i, id)| (id.as_str(), i))
            .collect();
        let nodes: Vec<Node> = ids
            .iter()
            .map(|id| {
                let t = &self.targets[*id];
                let mut uses: Vec<usize> = t
                    .deps
                    .iter()
                    .filter_map(|d| at.get(d.as_str()).copied())
                    .collect();
                uses.sort_unstable();
                uses.dedup();
                Node {
                    label: label(id),
                    uses,
                    trusts: t
                        .own
                        .iter()
                        .map(|own| (phrase(t, own), format!("{}:{}", own.file, own.line)))
                        .collect(),
                    place: format!("{}:{}", t.file, t.line),
                    is_outside: module_of(id).is_some(),
                }
            })
            .collect();
        map::render(target, &nodes, all - nodes.len())
    }

    pub fn json(&self) -> String {
        let text = |s: &str| format!("\"{}\"", escape_json(s));
        let crates: Vec<String> = self
            .crates()
            .map(|(id, t)| {
                let (found, count) = self.below(id);
                let trusts: Vec<String> = found
                    .iter()
                    .map(|b| {
                        let through: Vec<String> =
                            b.through.iter().map(|t| text(&label(t))).collect();
                        format!(
                            "{{\"target\":{},\"what\":{},\"rule\":\"{}\",\"count\":{},\"file\":{},\"line\":{},\"through\":[{}]}}",
                            text(&label(b.target)),
                            text(&phrase(&self.targets[b.target], b.trust)),
                            b.trust.rule,
                            b.trust.count,
                            text(&b.trust.file),
                            b.trust.line,
                            through.join(",")
                        )
                    })
                    .collect();
                format!(
                    "{{\"target\":{},\"file\":{},\"line\":{},\"crates_below\":{count},\"trusts\":[{}]}}",
                    text(&label(id)),
                    text(&t.file),
                    t.line,
                    trusts.join(",")
                )
            })
            .collect();
        let outside: Vec<String> = self
            .outside
            .iter()
            .map(|m| {
                format!(
                    "{{\"module\":{},\"source\":{},\"fixed\":{},\"followed\":{},\"file\":{},\"line\":{}}}",
                    text(&m.name),
                    text(&m.source),
                    m.is_fixed,
                    m.is_read,
                    text(&m.file),
                    m.line
                )
            })
            .collect();
        let flags: Vec<String> = self
            .flags
            .iter()
            .map(|(file, line)| format!("{{\"file\":{},\"line\":{line}}}", text(file)))
            .collect();
        let missing: Vec<String> = self.missing.iter().map(|m| text(&label(m))).collect();
        format!(
            "{{\"crates\":[{}],\"outside\":[{}],\"flags\":[{}],\"not_followed\":[{}]}}\n",
            crates.join(","),
            outside.join(","),
            flags.join(","),
            missing.join(",")
        )
    }

    /// The same as a bill of materials in the CycloneDX format, for the tools that collect those.
    /// It has no date and no random number, so the same code gives the same file.
    pub fn bom(&self) -> String {
        let text = |s: &str| format!("\"{}\"", escape_json(s));
        let property = |name: &str, value: &str| {
            format!(
                "        {{ \"name\": \"rattle-guard:{name}\", \"value\": {} }}",
                text(value)
            )
        };
        // A label can't start like this, so a module is never taken for a crate.
        let module = |m: &Outside| format!("module:{}", m.name);
        let mut parts: Vec<String> = Vec::new();
        let mut links: Vec<String> = Vec::new();
        for (id, t) in self.targets.iter().filter(|(_, t)| t.is_crate()) {
            let mut has = vec![property("declared-at", &format!("{}:{}", t.file, t.line))];
            let is_unproved = t.own.iter().any(|own| own.rule == "RG003");
            has.push(property(
                "skips-proofs",
                if is_unproved { "yes" } else { "no" },
            ));
            let (below, _) = self.below(id);
            for b in &below {
                let what = phrase(&self.targets[b.target], b.trust);
                let place = format!("{}:{}", b.trust.file, b.trust.line);
                has.push(property(
                    "trusts-without-proof",
                    &format!("{} {what} ({}, {place})", label(b.target), b.trust.rule),
                ));
            }
            parts.push(format!(
                "    {{\n      \"type\": \"{}\",\n      \"bom-ref\": {},\n      \"name\": {},\n      \"properties\": [\n{}\n      ]\n    }}",
                if t.kind == "rattle_binary" { "application" } else { "library" },
                text(&label(id)),
                text(&label(id)),
                has.join(",\n")
            ));
            let mut uses: Vec<String> = t
                .deps
                .iter()
                .filter(|d| self.targets.get(*d).is_some_and(Target::is_crate))
                .map(|d| text(&label(d)))
                .collect();
            uses.sort();
            uses.dedup();
            links.push(format!(
                "    {{ \"ref\": {}, \"dependsOn\": [{}] }}",
                text(&label(id)),
                uses.join(", ")
            ));
        }
        let mut seen = BTreeSet::new();
        for m in self.outside.iter().filter(|m| seen.insert(m.name.as_str())) {
            parts.push(format!(
                "    {{\n      \"type\": \"library\",\n      \"bom-ref\": {},\n      \"name\": {},\n      \"version\": {},\n      \"properties\": [\n{},\n{}\n      ]\n    }}",
                text(&module(m)),
                text(&m.module),
                text(&m.source),
                property("declared-at", &format!("{}:{}", m.file, m.line)),
                property("content-is-fixed", if m.is_fixed { "yes" } else { "no" })
            ));
        }
        format!(
            "{{\n  \"bomFormat\": \"CycloneDX\",\n  \"specVersion\": \"1.6\",\n  \"version\": 1,\n  \"metadata\": {{\n    \"tools\": {{ \"components\": [{{ \"type\": \"application\", \"name\": \"rattle-guard\", \"version\": \"{}\" }}] }}\n  }},\n  \"components\": [\n{}\n  ],\n  \"dependencies\": [\n{}\n  ]\n}}\n",
            env!("CARGO_PKG_VERSION"),
            parts.join(",\n"),
            links.join(",\n")
        )
    }
}

/// The same crates at a commit, from a folder of our own that is gone afterwards.
pub fn at(target: &Path, base_ref: &str, opts: &ScanOptions) -> Result<Deps, String> {
    const MOST: usize = 20_000;
    if !target.is_dir() {
        return Err("--diff needs a folder here".to_string());
    }
    git::check_ref(base_ref)?;
    let commit = git::merge_base(target, base_ref);
    let wants = |path: &str| {
        // What git has can be made by hand, so a path in it can lead anywhere.
        let is_inside = Path::new(path)
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_)));
        let name = file_name(path);
        is_inside
            && (is_scanned(Path::new(path))
                || name.starts_with("WORKSPACE")
                || name.starts_with("MODULE"))
    };
    let files = git::all_at(target, &commit, wants)?;
    if files.len() > MOST {
        return Err(format!("that commit has over {MOST} files to read"));
    }
    let failed = |e: io::Error| e.to_string();
    let folder = Temp::new("deps").map_err(failed)?;
    for (path, text) in &files {
        let to = folder.0.join(path);
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent).map_err(failed)?;
        }
        fs::write(to, text).map_err(failed)?;
    }
    run(&folder.0, opts, None).map_err(failed)
}

/// What a change makes the crates trust that they didn't, and what it takes away.
pub struct Change {
    came: Vec<Rests>,
    went: Vec<Rests>,
    /// Modules from outside with another source, and settings that turn proofs off.
    other: Vec<String>,
}

/// Something without proof, and the crates that rest on it.
struct Rests {
    on: String,
    what: String,
    rule: &'static str,
    place: String,
    crates: Vec<String>,
}

impl Deps {
    /// For each thing without proof, the crates on it. What it is comes without its place, since
    /// that moves with any edit.
    fn rests(&self) -> BTreeMap<(String, String), Rests> {
        let mut out: BTreeMap<(String, String), Rests> = BTreeMap::new();
        for (id, _) in self.crates() {
            for b in self.below(id).0 {
                let on = label(b.target);
                let what = phrase(&self.targets[b.target], b.trust);
                let rests = out.entry((on.clone(), what.clone())).or_insert(Rests {
                    on,
                    what,
                    rule: b.trust.rule,
                    place: format!("{}:{}", b.trust.file, b.trust.line),
                    crates: Vec::new(),
                });
                let user = label(id);
                if !rests.crates.contains(&user) {
                    rests.crates.push(user);
                }
            }
        }
        out
    }

    pub fn since(&self, before: &Deps) -> Change {
        // What is in `a`, for crates that it wasn't there for in `b`.
        let more = |a: &Deps, b: &Deps| -> Vec<Rests> {
            let old = b.rests();
            a.rests()
                .into_iter()
                .filter_map(|(key, mut rests)| {
                    if let Some(known) = old.get(&key) {
                        rests.crates.retain(|c| !known.crates.contains(c));
                    }
                    (!rests.crates.is_empty()).then_some(rests)
                })
                .collect()
        };
        let mut other = Vec::new();
        // Each MODULE.bazel has modules of its own, and names can repeat.
        let known = |m: &Outside| {
            before
                .outside
                .iter()
                .find(|b| b.name == m.name && b.file == m.file)
        };
        for m in &self.outside {
            let fixed = if m.is_fixed { "" } else { ", which can change" };
            let place = format!("({}:{})", m.file, m.line);
            match known(m) {
                Some(b) if b.source != m.source => other.push(format!(
                    "@{} comes from {}{fixed}, and came from {}  {place}",
                    m.name, m.source, b.source
                )),
                Some(b) if b.is_fixed && !m.is_fixed => other.push(format!(
                    "the content of @{} isn't fixed any more  {place}",
                    m.name
                )),
                None => other.push(format!(
                    "@{} is new, from {}{fixed}  {place}",
                    m.name, m.source
                )),
                _ => {}
            }
        }
        for (file, line) in &self.flags {
            if !before.flags.iter().any(|(f, _)| f == file) {
                other.push(format!("{file}:{line} turns proofs off"));
            }
        }
        Change {
            came: more(self, before),
            went: more(before, self),
            other,
        }
    }
}

impl Change {
    /// Whether a crate rests on something that it didn't before.
    pub fn is_more(&self) -> bool {
        !self.came.is_empty() || !self.other.is_empty()
    }

    pub fn text(&self, base: &str) -> String {
        let mut out = format!(
            "\nWhat the crates trust without proof, compared with {}\n\n",
            visible(base)
        );
        let mut part = |title: &str, all: &[Rests]| {
            if all.is_empty() {
                return;
            }
            let _ = writeln!(out, "  {title}");
            for r in all {
                let _ = writeln!(
                    out,
                    "    {} {}  {}  {}",
                    visible(&r.on),
                    r.what,
                    r.rule,
                    visible(&r.place)
                );
                let users: Vec<&String> = r.crates.iter().filter(|c| **c != r.on).collect();
                if !users.is_empty() {
                    let names: Vec<String> = users.iter().map(|c| visible(c)).collect();
                    let _ = writeln!(
                        out,
                        "      and so does what rests on it: {}",
                        list(&names, false)
                    );
                }
            }
            out.push('\n');
        };
        part("New", &self.came);
        part("Gone", &self.went);
        if !self.other.is_empty() {
            out.push_str("  From outside, or in settings\n");
            for line in &self.other {
                let _ = writeln!(out, "    {}", visible(line));
            }
            out.push('\n');
        }
        if self.came.is_empty() && self.went.is_empty() && self.other.is_empty() {
            out.push_str("  Nothing changed.\n\n");
        }
        out
    }

    /// How far what is new reaches, for the comment on a pull request: a finding shows where it
    /// is, and this shows the crates that rest on it. Nothing if no other crate does.
    pub fn reach(&self) -> String {
        const SHOWN: usize = 10;
        let far = |r: &&Rests| r.crates.iter().any(|c| *c != r.on);
        let all: Vec<&Rests> = self.came.iter().filter(far).collect();
        // A comment on GitHub has a limit, and names are as long as somebody likes.
        let short = |s: &str| s.chars().take(200).collect::<String>();
        let mut out = String::new();
        for r in all.iter().take(SHOWN) {
            let users = r.crates.iter().filter(|c| **c != r.on);
            let users: Vec<String> = users.map(|c| short(c)).collect();
            let _ = writeln!(
                out,
                "- {} {}. {} {} on it: {}",
                markdown_code(&short(&r.on)),
                markdown(&short(&r.what)),
                users.len(),
                if users.len() == 1 {
                    "crate rests"
                } else {
                    "crates rest"
                },
                markdown(&list(&users, false))
            );
        }
        if all.len() > SHOWN {
            let _ = writeln!(out, "- and {} more", all.len() - SHOWN);
        }
        out
    }

    pub fn json(&self) -> String {
        let text = |s: &str| format!("\"{}\"", escape_json(s));
        let rests = |all: &[Rests]| {
            let all: Vec<String> = all
                .iter()
                .map(|r| {
                    let crates: Vec<String> = r.crates.iter().map(|c| text(c)).collect();
                    format!(
                        "{{\"target\":{},\"what\":{},\"rule\":\"{}\",\"place\":{},\"crates\":[{}]}}",
                        text(&r.on),
                        text(&r.what),
                        r.rule,
                        text(&r.place),
                        crates.join(",")
                    )
                })
                .collect();
            all.join(",")
        };
        let other: Vec<String> = self.other.iter().map(|o| text(o)).collect();
        format!(
            "{{\"new\":[{}],\"gone\":[{}],\"other\":[{}]}}\n",
            rests(&self.came),
            rests(&self.went),
            other.join(",")
        )
    }
}

fn visible_all(names: &[String]) -> Vec<String> {
    names.iter().map(|n| visible(n)).collect()
}

fn list(names: &[String], all: bool) -> String {
    const SHOWN: usize = 5;
    if all || names.len() <= SHOWN {
        return names.join(", ");
    }
    format!(
        "{}, and {} more",
        names[..SHOWN].join(", "),
        names.len() - SHOWN
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_calls_and_labels() {
        let raw = r##"
COMMON = ["//a", "//b:c"] + [
    "//d",
]
# rattle_library(name = "no")
rattle_library(
    name = "x",  # rattle_library(name = "no2")
    deps = COMMON + [":y"] + select({"//k:key": ["@m//z"], "//conditions:default": []}),
    note = """)(""",
    ok = a == b,
)
"##;
        let tokens = tokens(raw);
        let calls = calls(&tokens);
        assert_eq!(calls.len(), 1);
        assert_eq!((calls[0].line, calls[0].end), (6, 11));
        assert_eq!(calls[0].text("name"), Some("x"));
        let mut deps = labels(calls[0].settings["deps"], &tokens, &assignments(&tokens));
        deps.sort();
        assert_eq!(deps, ["//a", "//b:c", "//d", ":y", "@m//z"]);
    }

    #[test]
    fn resolves_labels() {
        let modules = BTreeMap::from([("me".to_string(), "w".to_string())]);
        let at = |label| resolve(label, "w", "w/p", &modules);
        assert_eq!(at("//a/b"), Ok("w/a/b:b".into()));
        assert_eq!(at("//a:b"), Ok("w/a:b".into()));
        assert_eq!(at("//:b"), Ok("w:b".into()));
        assert_eq!(at(":b"), Ok("w/p:b".into()));
        assert_eq!(at("@me//a"), Ok("w/a:a".into()));
        assert_eq!(at("@//a"), Ok("w/a:a".into()));
        assert_eq!(at("@@rattle//library/std"), Err("rattle".into()));
    }

    #[test]
    fn says_which_modules_can_change() {
        let raw = r#"
bazel_dep(name = "a", version = "1.0")
bazel_dep(name = "b")
git_override(module_name = "b", commit = "0123456789abcdef")
bazel_dep(name = "c", repo_name = "cc")
git_override(module_name = "c", branch = "main")
bazel_dep(name = "d")
local_path_override(module_name = "d", path = "../d")
bazel_dep(name = "e")
"#;
        let all: Vec<(String, bool)> = outside("MODULE.bazel", raw)
            .into_iter()
            .map(|m| (format!("{} {}", m.name, m.source), m.is_fixed))
            .collect();
        let want = [
            ("a version 1.0", true),
            ("b git commit 0123456789ab", true),
            ("cc git branch main, which changes", false),
            ("d whatever is in ../d", false),
            ("e no version", false),
        ];
        let want: Vec<_> = want.iter().map(|(s, f)| (s.to_string(), *f)).collect();
        assert_eq!(all, want);
    }
}
