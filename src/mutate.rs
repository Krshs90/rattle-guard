//! `rattle-guard mutate`: makes one small mistake at a time in the code, and
//! runs the project's own build on each. A mistake that the build accepts is one
//! that no contract there rules out.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::lexer::{clean_rt, parse_fns, LineIndex};
use crate::output::json::escape_json;
use crate::output::text::visible;
use crate::scanner::{is_test_path, plain, read_text_lossy, source_files, ScanOptions};

/// One small mistake: `to` in place of the characters `from..end`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Change {
    file: String,
    function: String,
    line: usize,
    start: usize,
    end: usize,
    old: String,
    new: String,
}

const SWAPS: [(&str, &str); 15] = [
    ("<=", "<"),
    (">=", ">"),
    ("==", "!="),
    ("!=", "=="),
    ("&&", "||"),
    ("||", "&&"),
    ("<", "<="),
    (">", ">="),
    ("+", "-"),
    ("-", "+"),
    ("*", "+"),
    ("/", "*"),
    ("%", "/"),
    ("true", "false"),
    ("false", "true"),
];

/// What starts text for the prover. A mistake there isn't one in the code.
const GHOST: [&str; 14] = [
    "ghost",
    "assert",
    "elim",
    "invariant",
    "decreases",
    "requires",
    "ensures",
    "panics_only_if",
    "total_if",
    "always",
    "canceled",
    "spec",
    "where",
    "logic",
];

fn is_name(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The mistakes to try in one body, in order.
fn in_body(chars: &[char], from: usize) -> Vec<(usize, usize, String)> {
    let mut out = Vec::new();
    let (mut depth, mut i) = (0, from);
    while i < chars.len() {
        let c = chars[i];
        let starts = i == 0 || !is_name(chars[i - 1]);
        if c == '{' {
            depth += 1;
        } else if c == '}' {
            depth -= 1;
            if depth == 0 {
                break;
            }
        }
        if is_name(c) && starts {
            let end = (i..chars.len())
                .find(|k| !is_name(chars[*k]))
                .unwrap_or(chars.len());
            let word: String = chars[i..end].iter().collect();
            if GHOST.contains(&word.as_str()) {
                i = after_ghost(chars, end);
                continue;
            }
            let after = chars.get(end).copied().unwrap_or(' ');
            if let Some((_, new)) = SWAPS.iter().find(|(old, _)| *old == word) {
                out.push((i, end, (*new).to_string()));
            } else if c.is_ascii_digit() && after != '.' && (i == 0 || chars[i - 1] != '.') {
                // `7`, `1_000` or `0u8`, and not `x.0`, `1.5`, `0..9` or `0xff`.
                let digits: String = word
                    .chars()
                    .take_while(|c| c.is_ascii_digit() || *c == '_')
                    .collect();
                let rest = &word[digits.len()..];
                let is_suffix = rest.is_empty() || rest.starts_with(['u', 'i']);
                if let (true, Ok(n)) = (is_suffix, digits.replace('_', "").parse::<u64>()) {
                    // One less for the largest of a type, so that it still fits.
                    let is_most = matches!(n, 255 | 65_535 | 4_294_967_295 | u64::MAX);
                    let new = if is_most { n - 1 } else { n + 1 };
                    out.push((i, end, format!("{new}{rest}")));
                }
            }
            i = end;
            continue;
        }
        // With spaces around it, `<` compares and `-` subtracts.
        if i > 0 && chars[i - 1] == ' ' && !c.is_whitespace() {
            let end = (i..chars.len())
                .find(|k| chars[*k].is_whitespace())
                .unwrap_or(chars.len());
            let word: String = chars[i..end].iter().collect();
            let before = chars[from..i].iter().rev().find(|c| !c.is_whitespace());
            let has_left = before
                .is_some_and(|c| is_name(*c) || matches!(c, ')' | ']' | '}' | '\'' | '"' | '?'));
            if let (true, Some((_, new))) = (has_left, SWAPS.iter().find(|(old, _)| *old == word)) {
                out.push((i, end, (*new).to_string()));
                i = end;
                continue;
            }
        }
        i += 1;
    }
    out
}

/// Past `ghost x = {..};`, `ensures name {..}` or `assert!(..)`.
fn after_ghost(chars: &[char], mut i: usize) -> usize {
    let mut depth = 0;
    while i < chars.len() {
        match chars[i] {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => {
                if depth == 0 {
                    return i;
                }
                depth -= 1;
                if depth == 0 {
                    return i + 1;
                }
            }
            ';' if depth == 0 => return i + 1,
            _ => {}
        }
        i += 1;
    }
    i
}

fn changes(file: &str, raw: &str) -> Vec<Change> {
    let chars: Vec<char> = clean_rt(raw).chars().collect();
    let text: Vec<char> = raw.chars().collect();
    let lines = LineIndex::new(&chars);
    let mut out: Vec<Change> = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for f in parse_fns(&chars) {
        if chars.get(f.header_end) != Some(&'{') || f.prefix.contains("#[test]") {
            continue;
        }
        for (start, end, new) in in_body(&chars, f.header_end) {
            // A function inside another is read twice.
            if !seen.insert(start) {
                continue;
            }
            out.push(Change {
                file: file.to_string(),
                function: f.name.clone(),
                line: lines.locate(start).0,
                start,
                end,
                old: text[start..end].iter().collect(),
                new,
            });
        }
    }
    out
}

/// Up to `most`, from as many functions as there are, instead of all of the first.
fn pick(all: Vec<Change>, most: usize) -> Vec<Change> {
    let mut groups: Vec<Vec<Change>> = Vec::new();
    for change in all {
        match groups.last_mut() {
            Some(g) if g[0].file == change.file && g[0].function == change.function => {
                g.push(change);
            }
            _ => groups.push(vec![change]),
        }
    }
    let longest = groups.iter().map(Vec::len).max().unwrap_or(0);
    let mut out: Vec<Change> = (0..longest)
        .flat_map(|round| groups.iter().filter_map(move |g| g.get(round)))
        .take(most)
        .cloned()
        .collect();
    out.sort_by(|a, b| (&a.file, a.start).cmp(&(&b.file, b.start)));
    out
}

/// A copy of the project to break, removed at the end.
pub(crate) struct Copy(pub PathBuf);

impl Drop for Copy {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl Copy {
    /// Next to the project, so that a `../rattle` in it still leads there.
    pub(crate) fn of(project: &Path) -> io::Result<Self> {
        let parent = project.parent().unwrap_or(project);
        let name = format!(".rattle-guard-copy-{}", std::process::id());
        let copy = Copy(parent.join(name));
        fs::create_dir(&copy.0)?;
        copy_all(project, &copy.0)?;
        Ok(copy)
    }
}

fn copy_all(from: &Path, to: &Path) -> io::Result<()> {
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        let text = name.to_string_lossy();
        if matches!(text.as_ref(), ".git" | "target" | "node_modules") || text.starts_with("bazel-")
        {
            continue;
        }
        let (path, target) = (entry.path(), to.join(&name));
        let kind = entry.file_type()?;
        if kind.is_dir() {
            fs::create_dir(&target)?;
            copy_all(&path, &target)?;
        } else if kind.is_symlink() {
            #[cfg(unix)]
            std::os::unix::fs::symlink(fs::read_link(&path)?, &target)?;
        } else if kind.is_file() {
            fs::copy(&path, &target)?;
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Accepted,
    Refused,
    TooSlow,
}

fn build(dir: &Path, command: &[String], limit: Option<Duration>) -> Result<Outcome, String> {
    let failed = |e: io::Error| format!("can't run '{}': {e}", visible(&command[0]));
    let mut child = Command::new(&command[0])
        .args(&command[1..])
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(failed)?;
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait().map_err(failed)? {
            return Ok(if status.success() {
                Outcome::Accepted
            } else {
                Outcome::Refused
            });
        }
        if limit.is_some_and(|l| start.elapsed() > l) {
            let _ = child.kill();
            let _ = child.wait();
            return Ok(Outcome::TooSlow);
        }
        sleep(Duration::from_millis(20));
    }
}

pub struct Settings {
    pub most: usize,
    /// Only files below here, by their path in the project.
    pub only: Option<String>,
    pub command: Vec<String>,
}

pub struct Mutations {
    tried: Vec<(Change, String, String, Outcome)>,
    /// How many mistakes there were to choose from.
    found: usize,
}

pub fn run(
    project: &Path,
    opts: &ScanOptions,
    settings: &Settings,
    mut say: impl FnMut(&str),
) -> Result<Mutations, String> {
    let shown = |e: io::Error| visible(&e.to_string());
    let project = fs::canonicalize(project)
        .ok()
        .filter(|p| p.is_dir())
        .map(plain)
        .ok_or("mutate needs the project's folder")?;
    let only = settings
        .only
        .as_deref()
        .map(|o| o.trim_start_matches("./").trim_end_matches('/'));
    let mut all = Vec::new();
    let mut texts = std::collections::BTreeMap::new();
    for (path, rel) in source_files(&project, opts).map_err(shown)? {
        let is_wanted = only
            .is_none_or(|o| rel == o || rel.strip_prefix(o).is_some_and(|r| r.starts_with('/')));
        if !rel.ends_with(".rt") || is_test_path(&rel) || !is_wanted {
            continue;
        }
        let raw = read_text_lossy(&path).map_err(shown)?;
        all.extend(changes(&rel, &raw));
        texts.insert(rel, raw);
    }
    if all.is_empty() {
        return Err("found no code to change".into());
    }
    let found = all.len();
    let chosen = pick(all, settings.most);

    let copy = Copy::of(&project)
        .map_err(|e| format!("can't copy the project next to itself: {}", shown(e)))?;
    say(&format!(
        "Working in a copy at {}\n",
        visible(&copy.0.display().to_string())
    ));
    let start = Instant::now();
    if build(&copy.0, &settings.command, None)? != Outcome::Accepted {
        return Err("the command fails on the code as it is, so it can't tell a mistake. It ran in a copy of the project".into());
    }
    let took = start.elapsed();
    let limit = took * 5 + Duration::from_secs(60);
    say(&format!(
        "The code as it is passes, in {}s. Trying {} of {found} mistakes.\n",
        took.as_secs(),
        chosen.len()
    ));

    let mut tried = Vec::new();
    for (i, change) in chosen.iter().enumerate() {
        let raw = &texts[&change.file];
        let chars: Vec<char> = raw.chars().collect();
        let mut broken: String = chars[..change.start].iter().collect();
        broken += &change.new;
        broken.extend(&chars[change.end..]);
        let file = copy.0.join(&change.file);
        fs::write(&file, &broken).map_err(shown)?;
        let outcome = build(&copy.0, &settings.command, Some(limit))?;
        fs::write(&file, raw).map_err(shown)?;
        let line_of = |text: &str| {
            let line = text.lines().nth(change.line - 1).unwrap_or("");
            visible(line.trim())
        };
        say(&format!(
            "[{}/{}] {}:{}  {} → {}  {}\n",
            i + 1,
            chosen.len(),
            visible(&change.file),
            change.line,
            visible(&change.old),
            change.new,
            match outcome {
                Outcome::Accepted => "ACCEPTED",
                Outcome::Refused => "refused",
                Outcome::TooSlow => "took too long",
            }
        ));
        tried.push((change.clone(), line_of(raw), line_of(&broken), outcome));
    }
    // An answer counts only if the command still tells right from wrong.
    if build(&copy.0, &settings.command, Some(limit))? != Outcome::Accepted {
        return Err(
            "the command now fails on the code as it was, so its answers can't be trusted".into(),
        );
    }
    Ok(Mutations { tried, found })
}

impl Mutations {
    fn count(&self, outcome: Outcome) -> usize {
        self.tried.iter().filter(|t| t.3 == outcome).count()
    }

    pub fn has_accepted(&self) -> bool {
        self.count(Outcome::Accepted) > 0
    }

    pub fn text(&self) -> String {
        let mut out = String::from("\n");
        let accepted = self.count(Outcome::Accepted);
        if accepted > 0 {
            out.push_str("Mistakes that the build accepts\n\n");
        }
        for (change, old, new, _) in self.tried.iter().filter(|t| t.3 == Outcome::Accepted) {
            out.push_str(&format!(
                "  {}:{}  {}\n    - {old}\n    + {new}\n\n",
                visible(&change.file),
                change.line,
                visible(&change.function)
            ));
        }
        out.push_str(&format!(
            "The build refused {} of {} mistakes",
            self.count(Outcome::Refused),
            self.tried.len()
        ));
        out.push_str(&match self.count(Outcome::TooSlow) {
            0 => ".\n".to_string(),
            n => format!(", and {n} took too long to tell.\n"),
        });
        if self.found > self.tried.len() {
            out.push_str(&format!(
                "There are {} in all. Try more with --max.\n",
                self.found
            ));
        }
        if accepted > 0 {
            out.push_str(
                "For each one above, either the contract doesn't rule it out, or the change makes no difference.\n",
            );
        }
        out
    }

    pub fn json(&self) -> String {
        let text = |s: &str| format!("\"{}\"", escape_json(s));
        let tried: Vec<String> = self
            .tried
            .iter()
            .map(|(c, old, new, outcome)| {
                format!(
                    "{{\"file\":{},\"line\":{},\"function\":{},\"before\":{},\"after\":{},\"outcome\":\"{}\"}}",
                    text(&c.file),
                    c.line,
                    text(&c.function),
                    text(old),
                    text(new),
                    match outcome {
                        Outcome::Accepted => "accepted",
                        Outcome::Refused => "refused",
                        Outcome::TooSlow => "too_slow",
                    }
                )
            })
            .collect();
        format!(
            "{{\"found\":{},\"tried\":[{}]}}\n",
            self.found,
            tried.join(",")
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tried(body: &str) -> Vec<String> {
        let raw = format!("fn f(x: u8) -> Vec<u8> ensures {{ x + 1 ≡ 2 }}\n{{\n{body}\n}}\n");
        changes("a.rt", &raw)
            .into_iter()
            .map(|c| format!("{}→{}", c.old, c.new))
            .collect()
    }

    #[test]
    fn changes_only_the_code() {
        assert_eq!(tried("x + 1"), ["+→-", "1→2"]);
        assert_eq!(
            tried("x < 255u8 && !true"),
            ["<→<=", "255u8→254u8", "&&→||", "true→false"]
        );
        for quiet in [
            "// x + 1\n\"1 + 1\"",
            "let v: Vec<u8> = Vec::new(); v",
            "ghost n = { x + 1 }; x",
            "assert!(x < 1); x",
            "x.0 .. y.1",
            "xs.iter().map(|x| -> u8 { x })",
            "let f = || x; f()",
            "-x",
            "0xff",
            "1.5",
            "f1(x2)",
            "while go requires { x < 1 } ensures ok { x < 2 } { }",
        ] {
            assert_eq!(tried(quiet), Vec::<String>::new(), "{quiet}");
        }
    }

    #[test]
    fn spreads_over_functions() {
        let raw = "fn a() -> u8 { 1 + 2 + 3 }\nfn b() -> u8 { 4 }\n#[test]\nfn t() { 5; }\n";
        let all = changes("a.rt", raw);
        assert_eq!(all.len(), 6);
        let olds: Vec<String> = pick(all, 2).into_iter().map(|c| c.old).collect();
        assert_eq!(olds, ["1", "4"]);
    }
}
