//! `rattle-guard verify`: has Rattle build a project with its proofs, and says of
//! each function both whether it is proved and whether its contract says enough.
//!
//! Rattle and AnTT do the proving. This asks Bazel for it, checks that the proofs
//! were part of the build, and puts the answer beside what a scan knows.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::env;
use std::ffi::OsString;
use std::fs;
use std::io::{self, BufRead, BufReader, Read, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::bazel;
use crate::digest;
use crate::git;
use crate::hash;
use crate::json::Json;
use crate::label;
use crate::model::Severity;
use crate::output::json::escape_json;
use crate::output::text::visible;
use crate::passes::{self, Verdict};
use crate::scanner::{
    plain, read_text_lossy, scan_path_with_options, source_files, ScanOptions, TOOL_VERSION,
};
use crate::specs::Specs;

/// The compilers that several people built from Rattle's sources and got byte
/// for byte alike. https://github.com/anthropics/rattle/issues/13 has the reports.
const KNOWN_COMPILERS: [(&str, &str); 1] = [(
    "3237c1496bb7566637d2bacf51c67d8c984d4e56",
    "f33002fbf311d44a0c1d4df229dbcbed5bdb06e401a992fb12f615fdc35747e0",
)];

/// Flags that take back what a `.bazelrc` could turn off or leave out. The
/// command line comes after it, so these win.
pub(crate) const FLAGS: [&str; 9] = [
    "--keep_going",
    "--run_validations",
    "--output_groups=default",
    "--build_tag_filters=",
    "--deleted_packages=",
    "--remote_cache=",
    "--remote_executor=",
    "--color=no",
    "--curses=no",
];

/// The compiler that Rattle's rules run, whatever a project names it.
const COMPILER: &str = "@rattle//bazel:rattle";

/// The environment that a build gets. The rest stays here, since a project's
/// build can run any program, and tokens are often in variables.
const KEPT: [&str; 22] = [
    "PATH",
    "HOME",
    "USER",
    "LOGNAME",
    "SHELL",
    "TMPDIR",
    "TMP",
    "TEMP",
    "LANG",
    "LC_ALL",
    "TERM",
    "SYSTEMROOT",
    "USERPROFILE",
    "LOCALAPPDATA",
    "XDG_CACHE_HOME",
    "BAZELISK_HOME",
    "BAZELISK_BASE_URL",
    "USE_BAZEL_VERSION",
    "HTTP_PROXY",
    "HTTPS_PROXY",
    "NO_PROXY",
    "BAZEL_SH",
];

/// What a person should know before a build.
pub(crate) const RUNS: &str =
    "\nA build runs programs that the project picks, as you, with your files and network.\n\
         So only do this for a project that you trust, or in a container. Tokens and other\n\
         variables aren't passed on. Proofs can take an hour the first time, and 16 GB of memory.\n\n\
         To go on, add --run.\n";

/// How long a step takes at least to be worth a word, in milliseconds.
const SLOW: u64 = 1_000;

/// The longest message of Bazel to keep, in bytes.
const MAX_EVENT: u64 = 64 << 20;

pub struct Settings {
    pub bazel: Option<PathBuf>,
    /// Labels to build. Without any, each Rattle crate below the path.
    pub targets: Vec<String>,
    /// More options for Bazel, as they are.
    pub options: Vec<String>,
    pub limit: Duration,
    /// Whether to check every proof here, and take none from a cache.
    pub fresh: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Proof {
    Proved,
    /// Bazel asked for the proofs, and the build failed.
    Failed(String),
    /// The build doesn't check them.
    Skipped(String),
}

impl Proof {
    fn key(&self) -> &'static str {
        match self {
            Proof::Proved => "proved",
            Proof::Failed(_) => "failed",
            Proof::Skipped(_) => "skipped",
        }
    }

    fn why(&self) -> &str {
        match self {
            Proof::Proved => "",
            Proof::Failed(why) | Proof::Skipped(why) => why,
        }
    }
}

struct Crate {
    label: String,
    /// The crate's folder, from the workspace, with a slash at the end if it has a name.
    folder: String,
    is_program: bool,
    unproved: Vec<String>,
    proof: Proof,
    axioms: Vec<String>,
}

/// How much a contract says, going by the scan and by the wrong answers tried.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Strength {
    Strong,
    Weak(String),
    Unknown,
}

struct Function {
    file: String,
    line: usize,
    name: String,
    /// The hash of its clauses, or nothing if it has none.
    contract: Option<String>,
    proof: Proof,
    strength: Strength,
}

pub struct Verified {
    commit: Option<String>,
    is_clean: bool,
    pinned: String,
    compiler: Option<String>,
    bazel: String,
    options: Vec<String>,
    files: BTreeMap<String, String>,
    /// What else the build may have used.
    others: BTreeMap<String, String>,
    /// A file that changed while the build ran.
    moved: Vec<String>,
    crates: Vec<Crate>,
    functions: Vec<Function>,
    /// Findings about the build itself that a proof can't outweigh.
    doubts: Vec<String>,
    /// The steps of this project that took longest: target, kind and milliseconds.
    slowest: Vec<(String, String, u64)>,
}

/// The nearest folder at or above this one that Bazel takes for a workspace.
fn workspace(path: &Path) -> Option<PathBuf> {
    path.ancestors()
        .find(|dir| dir.join("MODULE.bazel").is_file())
        .map(Path::to_path_buf)
}

/// The folders below that are workspaces of their own.
fn workspaces_below(sources: &[(PathBuf, String)]) -> Vec<&str> {
    sources
        .iter()
        .filter_map(|(_, rel)| rel.strip_suffix("MODULE.bazel"))
        .filter(|folder| !folder.is_empty())
        .collect()
}

pub fn find_workspace(path: &Path, opts: &ScanOptions) -> Result<PathBuf, String> {
    let full = fs::canonicalize(path)
        .map(plain)
        .map_err(|_| format!("path not found: {}", visible(&path.to_string_lossy())))?;
    if !full.is_dir() {
        return Err("verify needs a folder".to_string());
    }
    if let Some(root) = workspace(&full) {
        return Ok(root);
    }
    let sources = source_files(&full, opts).map_err(|e| visible(&e.to_string()))?;
    let below = workspaces_below(&sources);
    Err(match below.as_slice() {
        [] => "no MODULE.bazel here or above, so Bazel can't build this".to_string(),
        all => {
            let named: Vec<String> = all
                .iter()
                .take(5)
                .map(|f| visible(f.trim_end_matches('/')))
                .collect();
            format!(
                "no MODULE.bazel here or above. Run it in one of these: {}",
                named.join(", ")
            )
        }
    })
}

/// Bazel, with only the variables that it needs.
pub(crate) struct Bazel {
    pub program: PathBuf,
    pub dir: PathBuf,
}

impl Bazel {
    pub fn find(given: Option<&PathBuf>, dir: &Path) -> Result<Bazel, String> {
        let program = match given {
            Some(path) => {
                let full = fs::canonicalize(path).map(plain);
                full.map_err(|_| format!("no such program: {}", visible(&path.to_string_lossy())))?
            }
            None => {
                let paths = env::var_os("PATH").unwrap_or_default();
                let ends = if cfg!(windows) { ".exe" } else { "" };
                env::split_paths(&paths)
                    // A relative one could lead into the project.
                    .filter(|folder| folder.is_absolute() && !folder.starts_with(dir))
                    .flat_map(|folder| {
                        ["bazel", "bazelisk"].map(|name| folder.join(format!("{name}{ends}")))
                    })
                    .find(|path| path.is_file())
                    .ok_or("Bazel isn't installed. Rattle's README says how to set both up, or name it with --bazel PATH")?
            }
        };
        Ok(Bazel {
            program,
            dir: dir.to_path_buf(),
        })
    }

    pub fn command(&self) -> Command {
        let mut cmd = Command::new(&self.program);
        cmd.current_dir(&self.dir).env_clear();
        for (name, value) in env::vars_os() {
            let upper = name.to_string_lossy().to_uppercase();
            if KEPT.contains(&upper.as_str()) {
                cmd.env(name, value);
            }
        }
        // `tools/bazel` in a project would run in place of Bazel.
        cmd.env("BAZELISK_SKIP_WRAPPER", "true")
            .stdin(Stdio::null());
        cmd
    }

    /// What a query prints, or nothing if it fails.
    fn ask(&self, args: &[OsString], limit: Duration) -> Option<String> {
        let mut cmd = self.command();
        cmd.args(args).stdout(Stdio::piped()).stderr(Stdio::null());
        let mut child = cmd.spawn().ok()?;
        let mut stdout = child.stdout.take()?;
        let reader = std::thread::spawn(move || {
            let mut text = Vec::new();
            let _ = stdout.by_ref().take(MAX_EVENT).read_to_end(&mut text);
            text
        });
        let is_ok = wait(&mut child, limit).ok()??;
        let text = reader.join().ok()?;
        is_ok.then(|| String::from_utf8_lossy(&text).into_owned())
    }
}

/// Whether it succeeded, or nothing if the time ran out.
pub(crate) fn wait(child: &mut std::process::Child, limit: Duration) -> io::Result<Option<bool>> {
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(Some(status.success()));
        }
        if start.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            return Ok(None);
        }
        sleep(Duration::from_millis(50));
    }
}

/// What Bazel's list of events says of each target.
#[derive(Debug, Default)]
pub(crate) struct Events {
    /// Each target that finished, with whether it was built and its files.
    pub done: BTreeMap<String, (bool, Vec<String>)>,
    /// The first error of each target.
    errors: BTreeMap<String, String>,
    /// All that failed steps said.
    pub said: Vec<String>,
    /// How many steps took their result from a cache.
    cached: usize,
    /// How long each step ran, in milliseconds: its target and what kind it is. For one from a
    /// cache, that is how long it ran when it did.
    pub steps: Vec<(String, String, u64)>,
}

/// A label as we write it: `@@//a:b` and `//a:b` are the same.
fn own_label(label: &str) -> String {
    let label = label.strip_prefix("@@").unwrap_or(label);
    let label = label.strip_prefix('@').unwrap_or(label);
    match (label.starts_with("//"), label.contains(':')) {
        (true, false) => {
            let name = label.rsplit('/').next().unwrap_or_default();
            format!("{label}:{name}")
        }
        _ => label.to_string(),
    }
}

/// The milliseconds since 1970 of a time such as `2026-12-26T19:55:24.960911948Z`.
fn millis(text: &str) -> Option<u64> {
    let (date, time) = text.strip_suffix('Z')?.split_once('T')?;
    let mut date = date.split('-').map(|n| n.parse::<u64>().ok());
    let (year, month, day) = (date.next()??, date.next()??, date.next()??);
    if !(1970..=9999).contains(&year) || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let (time, part) = time.split_once('.').unwrap_or((time, "0"));
    let mut time = time.split(':').map(|n| n.parse::<u64>().ok());
    let (hour, minute, second) = (time.next()??, time.next()??, time.next()??);
    let part: String = part.chars().chain("000".chars()).take(3).collect();
    // Days as if each year began in March, so that the leap day comes last.
    let (y, m) = if month > 2 {
        (year, month - 3)
    } else {
        (year - 1, month + 9)
    };
    let days = 365 * y + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + day - 1;
    let seconds = (days - 719_468) * 86_400 + hour * 3_600 + minute * 60 + second;
    Some(seconds * 1_000 + part.parse::<u64>().ok()?)
}

/// The path of a `file://` address.
fn local(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let mut out = Vec::new();
    let mut bytes = rest.bytes();
    while let Some(b) = bytes.next() {
        if b == b'%' {
            let hex = [bytes.next()?, bytes.next()?];
            let hex = std::str::from_utf8(&hex).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
        } else {
            out.push(b);
        }
    }
    let path = String::from_utf8(out).ok()?;
    // `file:///C:/a` on Windows.
    let path = match path.as_bytes() {
        [b'/', drive, b':', ..] if drive.is_ascii_alphabetic() => path[1..].to_string(),
        _ => path,
    };
    Some(PathBuf::from(path))
}

/// The lines of a message that say what went wrong.
pub(crate) fn first_error(text: &str) -> Option<String> {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let at = lines.iter().position(|l| l.starts_with("error"))?;
    let said: Vec<&str> = lines[at..].iter().take(3).copied().collect();
    let said = said.join(" ");
    Some(match said.char_indices().nth(300) {
        Some((end, _)) => format!("{}…", &said[..end]),
        None => said,
    })
}

pub(crate) fn read_events(lines: impl BufRead) -> Events {
    let mut out = Events::default();
    // Each set of files, with the sets that are part of it.
    let mut sets: BTreeMap<String, (Vec<String>, Vec<String>)> = BTreeMap::new();
    let mut wants: Vec<(String, bool, Vec<String>)> = Vec::new();
    let strings = |json: Option<&Json>, key: &str| -> Vec<String> {
        let Some(Json::Array(all)) = json else {
            return Vec::new();
        };
        all.iter()
            .filter_map(|x| x.get(key)?.as_str().map(str::to_string))
            .collect()
    };
    for line in lines.lines().map_while(Result::ok) {
        let Some(event) = Json::parse(&line) else {
            continue;
        };
        let Some(id) = event.get("id") else {
            continue;
        };
        if let Some(set) = id.get("namedSet").and_then(|s| s.get("id")) {
            let files = event.get("namedSetOfFiles");
            sets.insert(
                set.as_str().unwrap_or_default().to_string(),
                (
                    strings(files.and_then(|f| f.get("files")), "uri"),
                    strings(files.and_then(|f| f.get("fileSets")), "id"),
                ),
            );
        } else if let Some(done) = id.get("targetCompleted") {
            let Some(label) = done.get("label").and_then(Json::as_str) else {
                continue;
            };
            let completed = event.get("completed");
            let is_ok = completed.and_then(|c| c.get("success")) == Some(&Json::Bool(true));
            let mut from = Vec::new();
            if let Some(Json::Array(groups)) = completed.and_then(|c| c.get("outputGroup")) {
                for group in groups {
                    from.extend(strings(group.get("fileSets"), "id"));
                }
            }
            wants.push((own_label(label), is_ok, from));
        } else if id.get("buildMetrics").is_some() {
            let runners = event
                .get("buildMetrics")
                .and_then(|m| m.get("actionSummary"))
                .and_then(|a| a.get("runnerCount"));
            if let Some(Json::Array(all)) = runners {
                for runner in all {
                    let name = runner.get("name").and_then(Json::as_str);
                    if name.is_some_and(|n| n.contains("cache hit")) {
                        if let Some(Json::Number(n)) = runner.get("count") {
                            out.cached += n.parse::<usize>().unwrap_or(0);
                        }
                    }
                }
            }
        } else if let Some(action) = id.get("actionCompleted") {
            let label = action.get("label").and_then(Json::as_str);
            let about = |key: &str| {
                let of = event.get("action").and_then(|a| a.get(key));
                of.and_then(Json::as_str)
            };
            let time = |key: &str| about(key).and_then(millis);
            let took = time("startTime").zip(time("endTime"));
            if let (Some(label), Some(kind), Some((from, to))) = (label, about("type"), took) {
                out.steps
                    .push((own_label(label), kind.to_string(), to.saturating_sub(from)));
            }
            // A step that worked can still warn, and that is no error.
            let is_fine = event.get("action").and_then(|a| a.get("success"));
            if is_fine == Some(&Json::Bool(true)) {
                continue;
            }
            let said = event.get("action").and_then(|a| a.get("stderr"));
            let text = said
                .and_then(|s| s.get("uri"))
                .and_then(Json::as_str)
                .and_then(local)
                .and_then(|path| {
                    let mut text = Vec::new();
                    let file = fs::File::open(path).ok()?;
                    file.take(1 << 20).read_to_end(&mut text).ok()?;
                    Some(String::from_utf8_lossy(&text).into_owned())
                });
            if let (Some(label), Some(said)) = (label, text.as_deref().and_then(first_error)) {
                out.errors.entry(own_label(label)).or_insert(said);
            }
            out.said.extend(text);
        }
    }
    for (label, is_ok, from) in wants {
        let mut files = Vec::new();
        let mut seen = BTreeSet::new();
        let mut next = from;
        while let Some(set) = next.pop() {
            if let Some((own, below)) = sets.get(&set).filter(|_| seen.insert(set.clone())) {
                files.extend(own.iter().cloned());
                next.extend(below.iter().cloned());
            }
        }
        out.done.insert(label, (is_ok, files));
    }
    out
}

/// The targets with a step of this name, from what `bazel aquery` prints.
fn targets_with(text: &str, step: &str) -> HashSet<String> {
    let mut out = HashSet::new();
    let mut is_it = false;
    for line in text.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix("Mnemonic: ") {
            is_it = name == step;
        } else if let Some(label) = line.strip_prefix("Target: ").filter(|_| is_it) {
            out.insert(own_label(label));
        }
    }
    out
}

/// The names in a `.verdict.axioms` file. Rattle writes `axiom path::name, of ..`
/// with the contract below it.
fn axioms_in(text: &str) -> Vec<String> {
    let lines = || {
        text.lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
    };
    let named: Vec<String> = lines()
        .filter_map(|l| l.strip_prefix("axiom "))
        .map(|l| l.split(',').next().unwrap_or(l).trim().to_string())
        .collect();
    if named.is_empty() {
        lines().map(str::to_string).collect()
    } else {
        named
    }
}

/// The module that a file of a crate is, as `unproved` names it: `io-error`.
fn module_of(file: &str, folder: &str) -> String {
    let path = file.strip_prefix(folder).unwrap_or(file);
    let path = path.strip_prefix("src/").unwrap_or(path);
    let path = path.strip_suffix(".rt").unwrap_or(path);
    let path = path.strip_suffix("/mod").unwrap_or(path);
    match path {
        "lib" | "main" | "mod" => String::new(),
        path => path.replace('/', "-"),
    }
}

/// Whether a function of this file can be in a module that the theorem leaves out.
fn is_left_out(file: &str, unproved: &[String], folder: &str) -> bool {
    let module = module_of(file, folder);
    unproved.iter().any(|name| {
        *name == module
            || module.starts_with(&format!("{name}-"))
            // `mod name { .. }` in this file.
            || module.is_empty()
            || name.starts_with(&format!("{module}-"))
    })
}

/// A folder of our own, for Bazel's events or old files, removed at the end.
pub(crate) struct Temp(pub PathBuf);

impl Temp {
    pub fn new(what: &str) -> io::Result<Temp> {
        let name = format!("rattle-guard-{what}-{}", std::process::id());
        let path = env::temp_dir().join(name);
        fs::create_dir(&path)?;
        Ok(Temp(path))
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The crates to build, by the build files below `prefix`.
pub(crate) fn planned(
    root: &Path,
    prefix: &str,
    opts: &ScanOptions,
) -> io::Result<Vec<(String, bazel::Crate)>> {
    let sources = source_files(root, opts)?;
    let below = workspaces_below(&sources);
    let mut out = Vec::new();
    for (path, rel) in &sources {
        let (folder, name) = rel
            .rsplit_once('/')
            .map_or(("", rel.as_str()), |(f, n)| (f, n));
        let is_build = matches!(name, "BUILD.bazel" | "BUILD");
        // Both can be there, and Bazel reads only the longer name.
        let is_shadowed = name == "BUILD" && path.with_file_name("BUILD.bazel").is_file();
        let is_other = below.iter().any(|b| rel.starts_with(b));
        if !is_build || is_shadowed || is_other || !rel.starts_with(prefix) {
            continue;
        }
        for found in bazel::crates(&read_text_lossy(path)?) {
            out.push((folder.to_string(), found));
        }
    }
    Ok(out)
}

pub(crate) fn label_of(folder: &str, name: &str) -> String {
    format!("//{folder}:{name}")
}

/// What would run, for a person to read first.
pub fn plan(path: &Path, opts: &ScanOptions, settings: &Settings) -> Result<String, String> {
    let shown = |e: io::Error| visible(&e.to_string());
    let root = find_workspace(path, opts)?;
    let crates = planned(&root, &prefix_of(path, &root)?, opts).map_err(shown)?;
    let mut labels = settings.targets.clone();
    if labels.is_empty() {
        labels = crates.iter().map(|(f, c)| label_of(f, &c.name)).collect();
    }
    let mut out = format!(
        "This would build {} with its proofs:\n\n",
        visible(&root.to_string_lossy())
    );
    for label in labels.iter().take(20) {
        out.push_str(&format!("  {}\n", visible(label)));
    }
    if labels.len() > 20 {
        out.push_str(&format!("  and {} more\n", labels.len() - 20));
    }
    if labels.is_empty() {
        out.push_str("  nothing: there is no rattle_library or rattle_binary here\n");
    }
    out.push_str(&format!(
        "\nIts compiler: {}\n",
        visible(&label::compiler(&root, opts).map_err(shown)?)
    ));
    out.push_str(RUNS);
    Ok(out)
}

pub(crate) fn prefix_of(path: &Path, root: &Path) -> Result<String, String> {
    let full = fs::canonicalize(path)
        .map(plain)
        .map_err(|e| visible(&e.to_string()))?;
    let rel = full.strip_prefix(root).unwrap_or(Path::new(""));
    let rel = rel.to_string_lossy().replace('\\', "/");
    Ok(if rel.is_empty() {
        rel
    } else {
        format!("{rel}/")
    })
}

/// The hash of each file that a scan reads.
fn hashes(root: &Path, opts: &ScanOptions) -> io::Result<BTreeMap<String, String>> {
    source_files(root, opts)?
        .into_iter()
        .map(|(path, rel)| Ok((rel, hash::sha256_file(&path)?)))
        .collect()
}

/// The hash of what else a build may use and no scan reads: patches, C, headers and `.rs`.
fn other_inputs(root: &Path, opts: &ScanOptions) -> io::Result<BTreeMap<String, String>> {
    const ENDS: [&str; 14] = [
        "c", "h", "cc", "cpp", "cxx", "hpp", "s", "S", "ld", "patch", "diff", "rs", "bzl", "sh",
    ];
    const MOST: usize = 20_000;
    let mut out = BTreeMap::new();
    let mut folders = vec![(root.to_path_buf(), 0)];
    while let Some((folder, depth)) = folders.pop() {
        for entry in fs::read_dir(&folder)? {
            let entry = entry?;
            let (kind, path) = (entry.file_type()?, entry.path());
            let name = entry.file_name().to_string_lossy().into_owned();
            if kind.is_dir() && depth < 40 && !crate::scanner::is_output_dir(&path, &name) {
                folders.push((path, depth + 1));
            } else if kind.is_file()
                && path
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| ENDS.contains(&e))
                && out.len() < MOST
            {
                let rel = crate::scanner::display_relative(root, &path);
                if !opts.is_ignored(&rel) && !crate::scanner::is_scanned(&path) {
                    out.insert(rel, hash::sha256_file(&path)?);
                }
            }
        }
    }
    Ok(out)
}

pub fn run(path: &Path, opts: &ScanOptions, settings: &Settings) -> Result<Verified, String> {
    let shown = |e: io::Error| visible(&e.to_string());
    let root = find_workspace(path, opts)?;
    let prefix = prefix_of(path, &root)?;
    let bazel = Bazel::find(settings.bazel.as_ref(), &root)?;
    let found = planned(&root, &prefix, opts).map_err(shown)?;
    let known: BTreeMap<String, &(String, bazel::Crate)> = found
        .iter()
        .map(|c| (label_of(&c.0, &c.1.name), c))
        .collect();
    let mut labels: Vec<String> = settings.targets.iter().map(|t| own_label(t)).collect();
    if let Some(odd) = labels
        .iter()
        .find(|l| !l.starts_with("//") || l.contains("..."))
    {
        return Err(format!(
            "'{}' isn't one target. Write it as //folder:name",
            visible(odd)
        ));
    }
    if labels.is_empty() {
        labels = known.keys().cloned().collect();
    }
    if labels.is_empty() {
        return Err("there is no rattle_library or rattle_binary here".to_string());
    }

    let files = hashes(&root, opts).map_err(shown)?;
    let others = other_inputs(&root, opts).map_err(shown)?;
    let temp = Temp::new("verify").map_err(shown)?;
    let events_file = temp.0.join("events.json");
    let mut flags: Vec<OsString> = settings.options.iter().map(OsString::from).collect();
    if settings.fresh {
        flags.extend(["--disk_cache=", "--noremote_accept_cached"].map(OsString::from));
    }
    let version = bazel
        .ask(&["--version".into()], Duration::from_secs(300))
        .map(|v| v.trim().trim_start_matches("bazel ").to_string())
        .unwrap_or_else(|| "unknown".to_string());

    let mut cmd = bazel.command();
    cmd.arg("build");
    cmd.args(&flags).args(FLAGS);
    // So that it says how long each step took.
    cmd.arg("--build_event_publish_all_actions");
    let mut events_flag = OsString::from("--build_event_json_file=");
    events_flag.push(&events_file);
    // The compiler too, so that it is here to be hashed.
    cmd.arg(events_flag).arg("--").args(&labels).arg(COMPILER);
    // Bazel's own progress goes to stderr, where a person can watch it.
    cmd.stdout(Stdio::null());
    let mut child = cmd.spawn().map_err(shown)?;
    let is_ok = wait(&mut child, settings.limit).map_err(shown)?;
    let is_late = is_ok.is_none();
    let events = match fs::File::open(&events_file) {
        Ok(file) => read_events(BufReader::new(file)),
        Err(_) => Events::default(),
    };

    // What the rules asked for, whatever the build files seem to say.
    flags.insert(0, "aquery".into());
    let set = format!(
        "mnemonic(\"Rattle(Theorem|Typing|Verdict)\", set({}))",
        labels.join(" ")
    );
    let mut query = flags.clone();
    query.extend(FLAGS[2..5].iter().map(OsString::from));
    query.extend([
        "--include_commandline=false".into(),
        "--include_artifacts=false".into(),
        "--".into(),
        set.into(),
    ]);
    let steps = bazel
        .ask(&query, Duration::from_secs(900))
        .unwrap_or_default();
    let (theorem, verdict) = (
        targets_with(&steps, "RattleTheorem"),
        targets_with(&steps, "RattleVerdict"),
    );

    let mut crates = Vec::new();
    for label in &labels {
        let (folder, is_program, unproved) = match known.get(label) {
            Some((folder, c)) => (folder.clone(), c.is_program, c.unproved.clone()),
            None => {
                let folder = label[2..].split(':').next().unwrap_or_default();
                (folder.to_string(), verdict.contains(label), Vec::new())
            }
        };
        let (was_built, made) = events.done.get(label).cloned().unwrap_or_default();
        let has = |end: &str| made.iter().any(|f| f.ends_with(end));
        let name = label.rsplit(':').next().unwrap_or_default();
        let is_asked = if is_program {
            // A program with foreign code gets its verdict from the same target.
            verdict.contains(label)
        } else {
            theorem.contains(label)
        };
        // A library's theorem is among its files if the build checked it.
        let is_checked =
            is_program || has(&format!("/{name}.typing")) || has(&format!("/{name}.theorem"));
        let proof = if is_late && !was_built {
            Proof::Failed(format!(
                "no answer in {} minutes",
                settings.limit.as_secs() / 60
            ))
        } else if !was_built {
            let said = events.errors.get(label).cloned();
            Proof::Failed(
                said.unwrap_or_else(|| "the build failed, and Bazel says why above".into()),
            )
        } else if !is_asked {
            Proof::Skipped("it is built without proofs".to_string())
        } else if !is_checked {
            Proof::Skipped("the build doesn't check its theorem".to_string())
        } else {
            Proof::Proved
        };
        let mut axioms = Vec::new();
        for uri in made.iter().filter(|f| f.ends_with(".verdict.axioms")) {
            if let Some(text) = local(uri).and_then(|p| read_text_lossy(&p).ok()) {
                axioms.extend(axioms_in(&text));
            }
        }
        crates.push(Crate {
            label: label.clone(),
            folder: if folder.is_empty() {
                folder
            } else {
                format!("{folder}/")
            },
            is_program,
            unproved,
            proof,
            axioms,
        });
    }

    let after = hashes(&root, opts).map_err(shown)?;
    let moved = files
        .iter()
        .filter(|(rel, hash)| after.get(*rel) != Some(hash))
        .map(|(rel, _)| rel.clone())
        .chain(
            after
                .keys()
                .filter(|rel| !files.contains_key(*rel))
                .cloned(),
        )
        .collect();

    flags[0] = "cquery".into();
    let mut query = flags.clone();
    query.extend(FLAGS[2..5].iter().map(OsString::from));
    query.extend(["--output=files".into(), "--".into(), COMPILER.into()]);
    let compiler = compiler_hash(&bazel, &query);
    let (functions, mut doubts) = functions(&root, &prefix, opts, &crates).map_err(shown)?;
    for (label, (_, found)) in &known {
        if let Some(from) = found.rule_from.as_ref().filter(|_| labels.contains(label)) {
            doubts.push(format!(
                "The rule of {label} comes from {from} and not from Rattle, so read what it does"
            ));
        }
    }
    let mut slowest = events.steps;
    slowest.retain(|(label, kind, took)| {
        label.starts_with("//") && kind.starts_with("Rattle") && *took >= SLOW
    });
    slowest.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.cmp(b)));
    slowest.truncate(5);
    if events.cached > 0 {
        doubts.push(format!(
            "{} step(s) took their result from a cache on this machine. With --fresh, they run again",
            events.cached
        ));
    }
    let is_read = |p: &Path| {
        let rel = p.to_string_lossy().replace('\\', "/");
        files.contains_key(rel.trim_start_matches("./")) || files.keys().any(|f| rel.ends_with(f))
    };
    Ok(Verified {
        commit: git::head(&root),
        is_clean: git::changed_files(&root, "HEAD", is_read).is_ok_and(|c| c.is_empty()),
        pinned: label::compiler(&root, opts).map_err(shown)?,
        compiler,
        bazel: version,
        options: settings.options.clone(),
        files,
        others,
        moved,
        crates,
        functions,
        doubts,
        slowest,
    })
}

fn compiler_hash(bazel: &Bazel, query: &[OsString]) -> Option<String> {
    let limit = Duration::from_secs(900);
    let files = bazel.ask(query, limit)?;
    let file = files.lines().next()?.trim();
    let top = bazel.ask(&["info".into(), "execution_root".into()], limit)?;
    hash::sha256_file(&Path::new(top.trim()).join(file)).ok()
}

/// Each function that a caller can see, and what the scan holds against the build.
fn functions(
    root: &Path,
    prefix: &str,
    opts: &ScanOptions,
    crates: &[Crate],
) -> io::Result<(Vec<Function>, Vec<String>)> {
    let context = passes::context(root, opts)?;
    let mut report = scan_path_with_options(root, opts)?;
    digest::group(&mut report);
    let none = Specs::default();
    let mut out = Vec::new();
    for (rel, raw) in &context.files {
        let home = crate::specs::crate_of(rel);
        if !rel.ends_with(".rt") || !rel.starts_with(prefix) {
            continue;
        }
        // A crate can be built twice, as with and without optimizing. One proof is enough.
        let builds: Vec<&Crate> = crates.iter().filter(|c| c.folder == home).collect();
        let Some(best) = builds
            .iter()
            .find(|c| c.proof == Proof::Proved)
            .or(builds.first())
        else {
            continue;
        };
        let specs = passes::specs_of(&context.specs, rel).unwrap_or(&none);
        let all = passes::all_functions(raw, specs);
        for (i, f) in all.iter().enumerate() {
            let next = all.get(i + 1).map_or(usize::MAX, |n| n.line);
            let mut said: Vec<_> = report
                .findings
                .iter()
                .filter(|x| x.file == *rel && x.line >= f.line && x.line < next)
                .filter(|x| x.severity >= Severity::Medium && is_about_contracts(x.rule_id))
                .collect();
            said.sort_by_key(|x| std::cmp::Reverse(x.severity));
            let clauses: Vec<String> = f
                .decl
                .clauses
                .iter()
                .map(|c| {
                    let body: Vec<&str> = c.body.split_whitespace().collect();
                    format!("{} {{ {} }}", c.keyword, body.join(" "))
                })
                .collect();
            let strength = if let Some(x) = said.first() {
                Strength::Weak(format!("{}: {}", x.rule_id, x.message))
            } else if !f.decl.has("ensures") {
                Strength::Weak("it has no `ensures`, so nothing says what it returns".to_string())
            } else {
                match f.verdict() {
                    Verdict::Several { call, answers, .. } => {
                        Strength::Weak(format!("`{call}` {} {answers}", passes::may(&answers)))
                    }
                    Verdict::Always { answer } => {
                        Strength::Weak(format!("it may return {answer} for any input"))
                    }
                    Verdict::Open { places } => Strength::Weak(format!(
                        "it says nothing about what `{}` holds afterwards",
                        places.join("` and `")
                    )),
                    Verdict::One { .. } | Verdict::Pinned { .. } => Strength::Strong,
                    Verdict::Nothing { .. } | Verdict::Unknown => Strength::Unknown,
                }
            };
            let proof = match &best.proof {
                Proof::Proved if is_left_out(rel, &best.unproved, &best.folder) => {
                    Proof::Skipped("it may be in a module that `unproved` leaves out".to_string())
                }
                other => other.clone(),
            };
            out.push(Function {
                file: rel.clone(),
                line: f.line,
                name: f.decl.name.clone(),
                contract: (!clauses.is_empty())
                    .then(|| hash::sha256(clauses.join("\n").as_bytes())),
                proof,
                strength,
            });
        }
    }
    let doubts = report
        .findings
        .iter()
        .filter(|f| matches!(f.rule_id, "RG005" | "RG011" | "RG037" | "RG045" | "RG046"))
        .filter(|f| {
            f.severity >= Severity::Medium && (f.file.starts_with(prefix) || !f.file.contains('/'))
        })
        .map(|f| format!("{}:{}: {}", f.file, f.line, f.message))
        .collect();
    Ok((out, doubts))
}

/// Rules that say that a contract promises less than it seems to.
fn is_about_contracts(rule: &str) -> bool {
    !matches!(
        rule,
        "RG003"
            | "RG004"
            | "RG005"
            | "RG006"
            | "RG007"
            | "RG008"
            | "RG009"
            | "RG010"
            | "RG011"
            | "RG012"
            | "RG019"
            | "RG023"
            | "RG026"
            | "RG034"
            | "RG035"
            | "RG038"
            | "RG042"
    )
}

impl Verified {
    fn count(&self, wants: impl Fn(&Function) -> bool) -> usize {
        self.functions.iter().filter(|f| wants(f)).count()
    }

    /// Whether every crate is proved, and the files stayed as they were.
    pub fn is_proved(&self) -> bool {
        self.moved.is_empty() && self.crates.iter().all(|c| c.proof == Proof::Proved)
    }

    /// Whether every contract also leaves one answer.
    pub fn is_strong(&self) -> bool {
        self.is_proved()
            && self
                .functions
                .iter()
                .all(|f| f.proof == Proof::Proved && f.strength == Strength::Strong)
    }

    fn compiler_text(&self) -> String {
        let Some(hash) = &self.compiler else {
            return "couldn't be read".to_string();
        };
        match KNOWN_COMPILERS.iter().find(|(_, known)| known == hash) {
            Some((commit, _)) => format!(
                "sha256 {}…, the same as others built from Rattle {}",
                &hash[..12],
                &commit[..7]
            ),
            None => format!("sha256 {}…, which isn't one that this knows", &hash[..12]),
        }
    }

    pub fn text(&self, all: bool) -> String {
        let mut out = String::from("\nWhat Rattle and AnTT proved\n\n");
        for c in &self.crates {
            let kind = if c.is_program { "program" } else { "library" };
            let said = match &c.proof {
                Proof::Proved if c.is_program && c.axioms.is_empty() => {
                    "proved, with a verdict and no axioms".to_string()
                }
                Proof::Proved if c.is_program => {
                    format!("proved, if {} axiom(s) are true", c.axioms.len())
                }
                Proof::Proved => "proved".to_string(),
                Proof::Failed(why) => format!("NOT proved: {why}"),
                Proof::Skipped(why) => format!("NOT proved: {why}"),
            };
            out.push_str(&format!(
                "  {}  {kind}, {}\n",
                visible(&c.label),
                visible(&said)
            ));
            for axiom in c.axioms.iter().take(10) {
                out.push_str(&format!("      axiom: {}\n", visible(axiom)));
            }
        }
        let proved = |f: &Function| f.proof == Proof::Proved;
        let groups: [(&str, Vec<&Function>); 4] = [
            (
                "Proved, but the contract is weak",
                self.functions
                    .iter()
                    .filter(|f| proved(f) && matches!(f.strength, Strength::Weak(_)))
                    .collect(),
            ),
            (
                "Not proved",
                self.functions.iter().filter(|f| !proved(f)).collect(),
            ),
            (
                "Proved, and this can't tell how much the contract says",
                self.functions
                    .iter()
                    .filter(|f| proved(f) && f.strength == Strength::Unknown)
                    .collect(),
            ),
            (
                "Proved, and one answer fits",
                self.functions
                    .iter()
                    .filter(|f| proved(f) && f.strength == Strength::Strong)
                    .collect(),
            ),
        ];
        let most = if all { usize::MAX } else { 15 };
        for (title, found) in &groups {
            if found.is_empty() {
                continue;
            }
            out.push_str(&format!("\n{title}\n"));
            for f in found.iter().take(most) {
                out.push_str(&format!(
                    "  {}  {}:{}\n",
                    visible(&f.name),
                    visible(&f.file),
                    f.line
                ));
                if let (true, Strength::Weak(why)) = (proved(f), &f.strength) {
                    out.push_str(&format!("      {}\n", visible(why)));
                }
            }
            if found.len() > most {
                out.push_str(&format!("  and {} more, with --all\n", found.len() - most));
            }
        }
        if !self.slowest.is_empty() {
            out.push_str("\nWhat took longest\n");
            for (label, kind, took) in &self.slowest {
                let what = match kind.as_str() {
                    "RattleTheorem" => "the proofs",
                    "RattleContracts" => "the contracts",
                    "RattleTyping" => "the types",
                    "RattleVerdict" => "the verdict",
                    "RattleObject" => "the machine code",
                    other => other,
                };
                out.push_str(&format!(
                    "  {}.{} s  {}, {}\n",
                    took / 1_000,
                    took % 1_000 / 100,
                    visible(label),
                    visible(what)
                ));
            }
        }
        if !self.doubts.is_empty() {
            out.push_str("\nThe proof is only as good as these\n");
            for doubt in self.doubts.iter().take(most) {
                out.push_str(&format!("  {}\n", visible(doubt)));
            }
        }
        if !self.moved.is_empty() {
            out.push_str(&format!(
                "\n{} file(s) changed while the build ran, such as {}. Run it again.\n",
                self.moved.len(),
                visible(&self.moved[0])
            ));
        }
        out.push_str(&format!(
            "\n{} proved with one answer, {} proved but weak, {} proved and not worked out, {} not proved\n",
            groups[3].1.len(),
            groups[0].1.len(),
            groups[2].1.len(),
            groups[1].1.len()
        ));
        out.push_str(&format!("Compiler: {}\n", self.compiler_text()));
        if self
            .crates
            .iter()
            .any(|c| !c.is_program && c.proof == Proof::Proved)
        {
            out.push_str(
                "Some checks run only for a whole program, so rely on a library once a program that uses it has a verdict.\n",
            );
        }
        out
    }

    pub fn json(&self) -> String {
        self.record().render()
    }

    /// The receipt: enough to run the same proof again and compare.
    fn record(&self) -> Json {
        let text = |s: &str| Json::String(s.to_string());
        let maybe = |s: &Option<String>| s.as_deref().map_or(Json::Null, text);
        let list = |all: &[String]| Json::Array(all.iter().map(|s| text(s)).collect());
        let object = |items: Vec<(&str, Json)>| {
            Json::Object(items.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
        };
        let number = |n: usize| Json::Number(n.to_string());
        object(vec![
            ("format", text(RECEIPT)),
            ("summary", text(&self.summary())),
            ("tool", text(TOOL_VERSION)),
            ("commit", maybe(&self.commit)),
            ("clean", Json::Bool(self.is_clean && self.moved.is_empty())),
            ("rattle", text(&self.pinned)),
            ("compiler_sha256", maybe(&self.compiler)),
            ("bazel", text(&self.bazel)),
            ("options", list(&self.options)),
            (
                "targets",
                Json::Array(
                    self.crates
                        .iter()
                        .map(|c| {
                            object(vec![
                                ("label", text(&c.label)),
                                (
                                    "kind",
                                    text(if c.is_program { "program" } else { "library" }),
                                ),
                                ("result", text(c.proof.key())),
                                ("why", text(c.proof.why())),
                                ("axioms", list(&c.axioms)),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "functions",
                Json::Array(
                    self.functions
                        .iter()
                        .map(|f| {
                            let (strength, why) = match &f.strength {
                                Strength::Strong => ("one answer", ""),
                                Strength::Weak(why) => ("weak", why.as_str()),
                                Strength::Unknown => ("not worked out", ""),
                            };
                            object(vec![
                                ("file", text(&f.file)),
                                ("line", number(f.line)),
                                ("name", text(&f.name)),
                                ("contract_sha256", maybe(&f.contract)),
                                ("result", text(f.proof.key())),
                                ("contract", text(strength)),
                                ("why", text(why)),
                            ])
                        })
                        .collect(),
                ),
            ),
            ("doubts", list(&self.doubts)),
            (
                "files",
                Json::Object(
                    self.files
                        .iter()
                        .map(|(file, hash)| (file.clone(), text(hash)))
                        .collect(),
                ),
            ),
            (
                "other_inputs",
                Json::Object(
                    self.others
                        .iter()
                        .map(|(file, hash)| (file.clone(), text(hash)))
                        .collect(),
                ),
            ),
        ])
    }

    /// The receipt as a file, with one entry on each line.
    pub fn receipt(&self) -> String {
        let Json::Object(items) = self.record() else {
            return String::new();
        };
        let quoted = |s: &str| format!("\"{}\"", escape_json(s));
        let mut out = String::from("{\n");
        for (i, (key, value)) in items.iter().enumerate() {
            let value = match value {
                Json::Array(all) if !all.is_empty() => {
                    let all: Vec<String> =
                        all.iter().map(|x| format!("    {}", x.render())).collect();
                    format!("[\n{}\n  ]", all.join(",\n"))
                }
                Json::Object(all) if !all.is_empty() => {
                    let all: Vec<String> = all
                        .iter()
                        .map(|(k, v)| format!("    {}: {}", quoted(k), v.render()))
                        .collect();
                    format!("{{\n{}\n  }}", all.join(",\n"))
                }
                other => other.render(),
            };
            let comma = if i + 1 < items.len() { "," } else { "" };
            out.push_str(&format!("  {}: {value}{comma}\n", quoted(key)));
        }
        out.push_str("}\n");
        out
    }

    /// Whether every public function here is proved, as a short line for a badge or a comment.
    pub fn summary(&self) -> String {
        let proved = self.count(|f| f.proof == Proof::Proved);
        let strong = self.count(|f| f.proof == Proof::Proved && f.strength == Strength::Strong);
        format!(
            "{proved} of {} public functions proved, {strong} of them with one answer",
            self.functions.len()
        )
    }
}

const RECEIPT: &str = "rattle-guard receipt 1";

/// What a receipt says, and whether the files are still those that it is about.
pub struct Checked {
    changed: Vec<String>,
    summary: String,
    /// Of this many functions, how many it calls proved.
    proved: (usize, usize),
    commit: Option<String>,
    compiler: Option<String>,
    is_proved: bool,
    /// Each target and function that has no proof, with why if it says so.
    pub unproved: Vec<Place>,
    /// Each function whose proof is worth less, as its contract has room.
    pub weak: Vec<Place>,
}

/// A line of a receipt, for the comment on a pull request.
pub struct Place {
    pub name: String,
    /// The file and line of a function.
    pub at: Option<(String, usize)>,
    pub why: String,
}

impl Place {
    fn read(json: &Json) -> Place {
        let text = |key: &str| json.get(key).and_then(Json::as_str).map(str::to_string);
        let line = match json.get("line") {
            Some(Json::Number(n)) => n.parse().ok(),
            _ => None,
        };
        Place {
            name: text("label").or(text("name")).unwrap_or_default(),
            at: text("file").zip(line),
            why: text("why").unwrap_or_default(),
        }
    }
}

/// Compares a receipt with the files that are here, and builds nothing.
pub fn check(receipt: &str, path: &Path, opts: &ScanOptions) -> Result<Checked, String> {
    let json = Json::parse(receipt).ok_or("the receipt isn't JSON")?;
    if json.get("format").and_then(Json::as_str) != Some(RECEIPT) {
        return Err("this isn't a receipt that this version can read".to_string());
    }
    let root = find_workspace(path, opts)?;
    let mut now = hashes(&root, opts).map_err(|e| visible(&e.to_string()))?;
    let Some(Json::Object(then)) = json.get("files") else {
        return Err("the receipt has no files".to_string());
    };
    let mut then: BTreeMap<&str, &str> = then
        .iter()
        .filter_map(|(k, v)| Some((k.as_str(), v.as_str()?)))
        .collect();
    // A receipt from before 0.15.0 doesn't have them.
    if let Some(Json::Object(others)) = json.get("other_inputs") {
        then.extend(
            others
                .iter()
                .filter_map(|(k, v)| Some((k.as_str(), v.as_str()?))),
        );
        now.extend(other_inputs(&root, opts).map_err(|e| visible(&e.to_string()))?);
    }
    let mut changed: Vec<String> = then
        .iter()
        .filter(|(file, hash)| now.get(**file).map(String::as_str) != Some(**hash))
        .map(|(file, _)| (*file).to_string())
        .chain(
            now.keys()
                .filter(|file| !then.contains_key(file.as_str()))
                .cloned(),
        )
        .collect();
    changed.sort();
    let all = |key: &str| match json.get(key) {
        Some(Json::Array(all)) => all.as_slice(),
        _ => &[],
    };
    let is = |x: &Json, key: &str, value: &str| x.get(key).and_then(Json::as_str) == Some(value);
    let functions = all("functions");
    let proved = functions.iter().filter(|f| is(f, "result", "proved"));
    let strong = proved.clone().filter(|f| is(f, "contract", "one answer"));
    let targets = all("targets");
    let failed = targets.iter().chain(functions);
    let failed = failed.filter(|x| !is(x, "result", "proved"));
    let weak = proved.clone().filter(|f| is(f, "contract", "weak"));
    Ok(Checked {
        changed,
        proved: (proved.clone().count(), functions.len()),
        summary: format!(
            "{} of {} public functions proved, {} of them with one answer",
            proved.count(),
            functions.len(),
            strong.count()
        ),
        commit: json
            .get("commit")
            .and_then(Json::as_str)
            .map(str::to_string),
        compiler: json
            .get("compiler_sha256")
            .and_then(Json::as_str)
            .map(str::to_string),
        unproved: failed.map(Place::read).collect(),
        weak: weak.map(Place::read).collect(),
        is_proved: !targets.is_empty() && targets.iter().all(|t| is(t, "result", "proved")),
    })
}

impl Checked {
    pub fn summary(&self) -> &str {
        &self.summary
    }

    /// Whether the files are the ones that it is about.
    pub fn is_for_these(&self) -> bool {
        self.changed.is_empty()
    }

    pub fn is_same(&self) -> bool {
        self.changed.is_empty() && self.is_proved
    }

    /// The line for the card of proof facts.
    pub fn claim(&self) -> label::Claim {
        let (proved, all) = self.proved;
        label::Claim {
            says: if self.changed.is_empty() {
                format!("{proved} of {all}")
            } else {
                "for other files".to_string()
            },
            is_open: !self.is_same() || proved < all,
        }
    }

    pub fn text(&self) -> String {
        let mut out = format!("\nThe receipt says: {}\n", visible(&self.summary));
        if let Some(commit) = &self.commit {
            out.push_str(&format!("  at commit {}\n", visible(commit)));
        }
        if let Some(compiler) = &self.compiler {
            out.push_str(&format!(
                "  by the compiler with sha256 {}\n",
                visible(compiler)
            ));
        }
        if !self.is_proved {
            out.push_str("\nNot everything in it was proved.\n");
        }
        if self.changed.is_empty() {
            out.push_str("\nEvery file is still the same.\n");
        } else {
            out.push_str(&format!(
                "\n{} file(s) are different now:\n",
                self.changed.len()
            ));
            for file in self.changed.iter().take(15) {
                out.push_str(&format!("  {}\n", visible(file)));
            }
            if self.changed.len() > 15 {
                out.push_str(&format!("  and {} more\n", self.changed.len() - 15));
            }
        }
        out.push_str(
            "\nAnyone can write a receipt, so it is a claim and not a proof. Run `rattle-guard verify --run` to check it yourself.\n",
        );
        out
    }
}

/// Writes a receipt, but not over a file that isn't one.
pub fn save(path: &Path, text: &str) -> Result<(), String> {
    let shown = visible(&path.to_string_lossy());
    if let Ok(meta) = fs::symlink_metadata(path) {
        let is_ours =
            meta.is_file() && read_text_lossy(path).is_ok_and(|old| old.contains(RECEIPT));
        if !is_ours {
            return Err(format!("{shown} is there already, and isn't a receipt"));
        }
    }
    let mut file = fs::File::create(path).map_err(|e| format!("can't write {shown}: {e}"))?;
    file.write_all(text.as_bytes())
        .map_err(|e| format!("can't write {shown}: {e}"))
}
