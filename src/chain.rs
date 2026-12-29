//! What else can change a proof's meaning on its way: modules that a build takes from
//! anywhere, sources that the build itself writes, and workflows that run what a stranger
//! sent. Rattle doesn't defend against these, so somebody has to look. `site/chain.js` has
//! the same code, and `scripts/check_parity.mjs` compares them.

use crate::lexer::{clean_bazel, find_word};
use crate::model::Severity;
use crate::scanner::{bazel_settings, lines_of, Names};
use crate::settings;
use crate::supply::{calls, given};

/// A finding: its rule, its line, the severity unless it is the rule's own, and what it says.
pub type Said = (&'static str, usize, Option<Severity>, String);

const WHY: &str = "A module can run code while it is loaded, and change how each proof is checked, even if no target uses it.";

/// Modules and archives, other than Rattle itself, that can be another tomorrow.
pub fn modules(raw: &str) -> Vec<Said> {
    let code = clean_bazel(raw, false);
    let line_of = lines_of(&code);
    let names = Names::of(&code);
    let mut out = Vec::new();
    for rule in [
        "git_override",
        "archive_override",
        "http_archive",
        "git_repository",
    ] {
        for (at, call) in calls(&code, rule) {
            let of = |argument: &str| given(&names, call, argument).first().copied();
            let Some(name) = of("module_name").or(of("name")).filter(|n| *n != "rattle") else {
                continue;
            };
            let has = |argument: &str| !bazel_settings(call, argument).is_empty();
            let what = if rule.starts_with("git") {
                (!has("commit")).then_some("no fixed `commit`")
            } else {
                (!has("integrity") && !has("sha256")).then_some("no checksum")
            };
            if let Some(what) = what {
                out.push((
                    "RG062",
                    line_of(at),
                    None,
                    format!("`{name}` has {what} here, so it can change with no edit to this project. {WHY}"),
                ));
            }
        }
    }
    out
}

/// What the options for Bazel say of where modules and results come from.
pub fn options(raw: &str) -> Vec<Said> {
    let mut out = Vec::new();
    for (i, line) in clean_bazel(raw, false).lines().enumerate() {
        let words: Vec<&str> = line
            .split_whitespace()
            .map(|w| w.trim_matches(['"', '\'']))
            .collect();
        for (n, word) in words.iter().enumerate() {
            let next = words.get(n + 1).copied().unwrap_or("");
            // `--define=checked=take` or `--define checked=take`
            let defined = word
                .strip_prefix("--define=")
                .unwrap_or(if *word == "--define" { next } else { "" });
            if defined == "checked=take" {
                out.push((
                    "RG011",
                    i + 1,
                    None,
                    "With `checked=take`, the proofs of Rattle's library are copied from `build/checked`, and nothing checks them again.".to_string(),
                ));
            }
            // Under a name, such as `build:fast`, it is only for who asks for it.
            let is_named = words[0].contains(':');
            if !is_named
                && (*word == "--nobuild"
                    || word.starts_with("--build=")
                    || word.starts_with("--output_groups"))
                && settings::proofs_off(word, next)
            {
                let word = if word.contains('=') || *word == "--nobuild" {
                    (*word).to_string()
                } else {
                    format!("{word} {next}")
                };
                out.push((
                    "RG035",
                    i + 1,
                    None,
                    format!("With `{word}`, a build doesn't check the proofs, and it passes all the same."),
                ));
            }
            if *word == "--build_tests_only" {
                out.push((
                    "RG035",
                    i + 1,
                    Some(Severity::Low),
                    "With `--build_tests_only`, a library without a test isn't built, so nothing checks its proofs.".to_string(),
                ));
            }
            let hidden = match word.split_once('=') {
                Some((flag @ ("--build_tag_filters" | "--deleted_packages"), value)) if !value.is_empty() => {
                    Some(format!("With `{flag}={value}`, `bazel build //...` leaves targets out without a word. Something else has to check their proofs."))
                }
                _ => None,
            };
            if let Some(message) = hidden {
                out.push(("RG035", i + 1, Some(Severity::Low), message));
            }
            if let Some(from) = word.strip_prefix("--registry=") {
                let is_known = [
                    "https://bcr.bazel.build",
                    "https://raw.githubusercontent.com/bazelbuild/bazel-central-registry/",
                ]
                .iter()
                .any(|k| from.starts_with(k));
                if !is_known && !from.is_empty() {
                    out.push((
                        "RG062",
                        i + 1,
                        None,
                        format!("Modules come from the registry `{from}`, so whoever can write there picks them. {WHY}"),
                    ));
                }
            }
        }
    }
    out
}

/// Whether no machine has all of these, as with two systems at once.
pub fn fits_nothing(fits: &[&str]) -> bool {
    let kind = |f: &str| {
        let at = f.trim_start_matches('@').strip_prefix("platforms//")?;
        at.split_once(':')
            .map(|(kind, name)| (kind.to_string(), name.to_string()))
    };
    let kinds: Vec<(String, String)> = fits.iter().filter_map(|f| kind(f)).collect();
    fits.iter().any(|f| f.ends_with(":incompatible"))
        || kinds
            .iter()
            .any(|a| !a.0.is_empty() && kinds.iter().any(|b| a.0 == b.0 && a.1 != b.1))
}

/// What a build file makes of the sources and rules that a proof rests on.
pub fn build(raw: &str) -> Vec<Said> {
    let code = clean_bazel(raw, false);
    let line_of = lines_of(&code);
    let names = Names::of(&code);
    let mut out = Vec::new();
    for rule in [
        "genrule",
        "write_file",
        "copy_file",
        "expand_template",
        "run_binary",
    ] {
        for (at, call) in calls(&code, rule) {
            let made: Vec<&str> = ["outs", "out"]
                .iter()
                .flat_map(|a| given(&names, call, a))
                .collect();
            let is_code = |f: &&&str| {
                f.ends_with(".rt")
                    || f.ends_with(".antt")
                    || f.starts_with("src/") && f.ends_with(".rs")
            };
            if let Some(file) = made.iter().find(is_code) {
                out.push((
                    "RG063",
                    line_of(at),
                    None,
                    format!("The build writes {} itself, so it isn't in the project for anyone to read, and no scan sees it.", if file.starts_with('.') { format!("a `{file}` file") } else { format!("`{file}`") }),
                ));
            }
        }
    }
    // `rattle_library` from anywhere else can be a rule that checks nothing.
    for (at, call) in calls(&code, "load") {
        let mut texts = crate::supply::strings(call).into_iter();
        let Some(from) = texts.next() else { continue };
        let is_rattles = from.starts_with("@rattle//") || from.starts_with("@@rattle");
        let name = texts.find(|n| matches!(*n, "rattle_library" | "rattle_binary"));
        if let Some(name) = name.filter(|_| !is_rattles) {
            out.push((
                "RG045",
                line_of(at),
                Some(Severity::Low),
                format!("`{name}` here comes from `{from}`, and not from Rattle, so that file decides if a proof is checked at all."),
            ));
        }
    }
    for rule in ["rattle_library", "rattle_binary"] {
        for (at, call) in calls(&code, rule) {
            let name = given(&names, call, "name")
                .first()
                .copied()
                .unwrap_or("this target")
                .to_string();
            if given(&names, call, "tags").contains(&"manual") {
                out.push((
                    "RG035",
                    line_of(at),
                    Some(Severity::Low),
                    format!("`{name}` has the tag `manual`, so `bazel build //...` skips it without a word. Something has to build it by its name."),
                ));
            }
            let fits = given(&names, call, "target_compatible_with");
            if fits_nothing(&fits) {
                let is_choice = bazel_settings(call, "target_compatible_with")
                    .first()
                    .is_some_and(|(_, v)| find_word(v, "select").is_some());
                if !is_choice {
                    out.push((
                        "RG035",
                        line_of(at),
                        None,
                        format!("`{name}` fits no machine (`target_compatible_with`), so `bazel build //...` skips it without a word, and nothing checks its proofs."),
                    ));
                }
            }
        }
    }
    out
}

/// The lines of a workflow that a shell runs, each with its place.
fn commands<'a>(lines: &[&'a str]) -> Vec<(usize, &'a str)> {
    let indent = |l: &str| l.len() - l.trim_start().len();
    let mut out = Vec::new();
    let mut block: Option<usize> = None;
    for (i, line) in lines.iter().enumerate() {
        if let Some(from) = block {
            if line.trim().is_empty() || indent(line) > from {
                out.push((i, *line));
                continue;
            }
            block = None;
        }
        let text = line.trim_start();
        let text = text.strip_prefix("- ").map_or(text, str::trim_start);
        let Some(rest) = text.strip_prefix("run:") else {
            continue;
        };
        if rest.trim_start().starts_with(['|', '>']) {
            block = Some(line.len() - text.len());
        } else {
            out.push((i, rest));
        }
    }
    out
}

/// Whether a line runs `bazel build` or `bazel test`.
fn is_build(line: &str) -> bool {
    let words: Vec<&str> = line.split_whitespace().collect();
    words.windows(2).any(|w| {
        matches!(w[0].rsplit('/').next(), Some("bazel" | "bazelisk"))
            && matches!(w[1], "build" | "test")
    })
}

/// What anyone can write into an issue, a pull request or a commit.
const WRITTEN: [&str; 12] = [
    "github.event.issue.title",
    "github.event.issue.body",
    "github.event.pull_request.title",
    "github.event.pull_request.body",
    "github.event.pull_request.head.ref",
    "github.event.pull_request.head.label",
    "github.event.comment.body",
    "github.event.review.body",
    "github.event.discussion.title",
    "github.event.discussion.body",
    "github.event.head_commit.message",
    "github.head_ref",
];

/// A workflow of GitHub's that lets a stranger's code or text run with the project's rights,
/// or that hides a proof that fails.
pub fn workflow(file: &str, raw: &str) -> Vec<Said> {
    let path = file.replace('\\', "/");
    if !(path.starts_with(".github/workflows/") || path.contains("/.github/workflows/")) {
        return Vec::new();
    }
    let lines: Vec<&str> = raw
        .lines()
        .map(|l| {
            if l.trim_start().starts_with('#') {
                ""
            } else {
                l
            }
        })
        .collect();
    let mut out = Vec::new();
    let is_trusted = lines.iter().any(|l| {
        find_word(l, "pull_request_target").is_some() || l.trim_start().starts_with("workflow_run:")
    });
    if is_trusted {
        for (i, line) in lines.iter().enumerate() {
            let text = line.trim_start();
            let text = text.strip_prefix("- ").unwrap_or(text);
            let theirs = [
                "pull_request.head.",
                "github.head_ref",
                "workflow_run.head_",
                "refs/pull/",
                "pull_request.merge_commit_sha",
            ];
            let is_ref = ["ref:", "repository:"].iter().any(|key| {
                text.match_indices(key).any(|(at, _)| {
                    let is_key = at == 0 || text[..at].trim_end().ends_with(['{', ',', '"', '\'']);
                    is_key && theirs.iter().any(|w| text[at..].contains(w))
                })
            });
            let is_fetched = find_word(text, "gh").is_some() && text.contains("pr checkout")
                || find_word(text, "git").is_some()
                    && ["fetch", "pull", "checkout", "switch", "clone"]
                        .iter()
                        .any(|w| find_word(text, w).is_some())
                    && (text.contains("pull/") || theirs.iter().any(|w| text.contains(w)));
            let is_theirs = is_ref || is_fetched && !text.starts_with("name:");
            if is_theirs {
                out.push((
                    "RG064",
                    i + 1,
                    None,
                    "This checks out what a stranger's pull request has, in a workflow that runs with this project's own rights and secrets. A build runs that code.".to_string(),
                ));
            }
        }
    }
    let commands = commands(&lines);
    for (i, line) in commands.iter().filter(|(_, l)| is_build(l)) {
        for (rule, _, level, message) in options(line) {
            // One of these is `ci`'s to say, which knows of the other builds.
            if rule != "RG035" || level.is_some() {
                out.push((rule, i + 1, level, message));
            }
        }
    }
    for (i, line) in &commands {
        let mut rest = *line;
        while let Some(at) = rest.find("${{") {
            let end = rest[at..].find("}}").map_or(rest.len(), |e| at + e);
            let inner = &rest[at + 3..end];
            if let Some(what) = WRITTEN.iter().find(|w| inner.contains(*w)) {
                out.push((
                    "RG064",
                    i + 1,
                    None,
                    format!("Anyone can write `{what}`, and here it becomes part of a command, so what they write runs. Pass it through `env:`."),
                ));
                break;
            }
            rest = &rest[end..];
        }
        let is_piped = ["| sh", "| bash", "| sudo sh", "| sudo bash"]
            .iter()
            .any(|p| {
                line.split_once(p)
                    .is_some_and(|(_, after)| !after.starts_with(|c: char| c.is_alphanumeric()))
            });
        if is_piped && (find_word(line, "curl").is_some() || find_word(line, "wget").is_some()) {
            out.push((
                "RG064",
                i + 1,
                Some(Severity::Low),
                "This runs whatever that address gives on the day, before the proofs are checked. Pin a version, and compare its checksum.".to_string(),
            ));
        }
    }
    // `bash -e` is what GitHub runs, and that takes the last command's word for a pipe.
    let is_strict = lines.iter().any(|l| {
        l.contains("pipefail")
            || l.contains("PIPESTATUS")
            || l.trim().trim_start_matches("- ") == "shell: bash"
    });
    if !is_strict {
        for (i, line) in &commands {
            let Some((before, after)) = line.split_once(" | ") else {
                continue;
            };
            let to = after.split_whitespace().next().unwrap_or("");
            if is_build(before) && matches!(to, "tee" | "tail" | "head" | "cat") {
                out.push((
                    "RG051",
                    i + 1,
                    None,
                    format!("The result of this line is that of `{to}`, so it passes even if a proof fails. Start with `set -o pipefail`."),
                ));
            }
        }
    }
    out
}
