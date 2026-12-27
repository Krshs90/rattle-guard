//! `rattle-guard cheat --rattle`: has Rattle itself build the wrong code that a
//! contract lets through, in a copy of the project and with its proofs.
//!
//! Each wrong function goes next to the one that it copies, so that it sees the
//! same imports and definitions. Beside it goes a control: a function that breaks
//! its contract. If Rattle doesn't refuse that one, this place isn't checked, and
//! its answer about the wrong one would mean nothing.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::io::{self, BufReader};
use std::path::Path;

use crate::cheat::{self, Cheat};
use crate::lexer::clean_rt;
use crate::mutate::Copy;
use crate::output::text::visible;
use crate::scanner::{read_text_lossy, ScanOptions};
use crate::specs::crate_of;
use crate::verify::{self, Bazel, Settings, Temp, FLAGS};

/// What Rattle says of one wrong function.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Said {
    /// It is built, with a proof that it meets the contract.
    Proved,
    /// Its tactics find no proof. A longer one, by hand, could still exist.
    NoProof,
    /// It couldn't be asked, and why.
    Unasked(String),
}

impl Said {
    pub fn key(&self) -> &'static str {
        match self {
            Said::Proved => "proved",
            Said::NoProof => "no-proof",
            Said::Unasked(_) => "unasked",
        }
    }
}

const WRONG: &str = "rattle_guard_wrong_";
const CONTROL: &str = "rattle_guard_control_";
/// How often to leave out what doesn't compile, and build again.
const MOST_BUILDS: usize = 6;
/// What Rattle says of a function without a proof. Any other error is another mistake.
const UNPROVED: &str = "has goals that its tactic doesn't prove";

/// Where a function of ours would go, and its text.
struct Added {
    at: usize,
    wrong: String,
    control: String,
}

/// The end of a block that starts at or after `from`: the place behind its `}`.
fn end_of_block(chars: &[char], from: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (i, c) in chars.iter().enumerate().skip(from) {
        match c {
            '{' => depth += 1,
            '}' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(i + 1);
                }
            }
            _ => {}
        }
    }
    None
}

/// What the blocks around a place start with, the innermost first.
fn around(chars: &[char], at: usize) -> Vec<String> {
    let mut depth = 0usize;
    let mut out = Vec::new();
    let mut i = at;
    while i > 0 {
        i -= 1;
        match chars[i] {
            '}' => depth += 1,
            '{' if depth > 0 => depth -= 1,
            '{' => {
                let from = chars[..i]
                    .iter()
                    .rposition(|c| matches!(c, '{' | '}' | ';'))
                    .map_or(0, |p| p + 1);
                let head: String = chars[from..i].iter().collect();
                out.push(head.split_whitespace().collect::<Vec<_>>().join(" "));
            }
            _ => {}
        }
    }
    out
}

/// Whether a block may get one more function.
fn takes_more(head: &str) -> bool {
    let words: Vec<&str> = head
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .collect();
    !words.contains(&"trait")
        && !words.contains(&"fn")
        && !(words.contains(&"impl") && words.contains(&"for"))
        && !words.contains(&"macro_rules")
}

fn added(raw: &[char], clean: &[char], cheat: &Cheat, i: usize) -> Result<Added, String> {
    let place = &cheat.place;
    if !around(clean, place.start).iter().all(|h| takes_more(h)) {
        return Err("a second function can't stand next to this one".to_string());
    }
    let at = end_of_block(clean, place.header_end).ok_or("it has no body here")?;
    let header: String = raw[place.start..place.header_end].iter().collect();
    let rest = header
        .strip_prefix("fn")
        .and_then(|h| h.trim_start().strip_prefix(cheat.name.as_str()))
        .ok_or("its header can't be read")?;
    // A comment at the end would hide the brace.
    Ok(Added {
        at,
        wrong: format!(
            "\n\npub fn {WRONG}{i}{}\n{{\n    {}\n}}",
            rest.trim_end(),
            place.body
        ),
        control: format!(
            "\n\npub fn {CONTROL}{i}() -> u8\n    ensures {{ result ≡ 1 }}\n{{\n    0\n}}"
        ),
    })
}

/// One error of Rattle's: its text, and the file and line that it points to.
#[derive(Debug, PartialEq, Eq)]
struct Mistake {
    text: String,
    place: Option<(String, usize)>,
}

fn mistakes(text: &str) -> Vec<Mistake> {
    let mut out: Vec<Mistake> = Vec::new();
    for line in text.lines() {
        let line = line.trim_end();
        if line.starts_with("error") {
            out.push(Mistake {
                text: line.to_string(),
                place: None,
            });
        } else if let Some(rest) = line.trim_start().strip_prefix("--> ") {
            let mut parts = rest.rsplitn(3, ':');
            let (_, row, file) = (parts.next(), parts.next(), parts.next());
            if let (Some(last), Some(row), Some(file)) =
                (out.last_mut(), row.and_then(|r| r.parse().ok()), file)
            {
                last.place.get_or_insert((file.to_string(), row));
            }
        }
    }
    out
}

/// The function of ours that an error is about, and whether it is the control.
fn whose(text: &str) -> Option<(usize, bool)> {
    let number = |after: &str| {
        let digits: String = after.chars().take_while(char::is_ascii_digit).collect();
        digits.parse().ok()
    };
    let find = |name: &str| {
        text.find(name)
            .and_then(|p| number(&text[p + name.len()..]))
    };
    find(CONTROL)
        .map(|i| (i, true))
        .or_else(|| find(WRONG).map(|i| (i, false)))
}

/// A file with the functions of ours in it, and the lines that each takes up.
type Lines = Vec<(std::ops::RangeInclusive<usize>, usize, bool)>;

fn with_added(raw: &[char], added: &[(usize, &Added)], controls: bool) -> (String, Lines) {
    let mut all: Vec<(usize, &Added)> = added.to_vec();
    all.sort_by_key(|(i, a)| (a.at, *i));
    let mut out = String::new();
    let mut lines = Lines::new();
    let mut from = 0;
    let mut line = 1;
    let mut push = |out: &mut String, text: &str| {
        let start = line;
        out.push_str(text);
        line += text.matches('\n').count();
        start + 1..=line
    };
    for (i, a) in all {
        let before: String = raw[from..a.at].iter().collect();
        push(&mut out, &before);
        from = a.at;
        lines.push((push(&mut out, &a.wrong), i, false));
        if controls {
            lines.push((push(&mut out, &a.control), i, true));
        }
    }
    let rest: String = raw[from..].iter().collect();
    push(&mut out, &rest);
    (out, lines)
}

struct Build<'a> {
    bazel: &'a Bazel,
    settings: &'a Settings,
    /// Its own folder, for Bazel's list of events.
    temp: &'a Temp,
}

impl Build<'_> {
    /// Whether it was built, and all that Rattle said.
    fn run(&self, label: &str) -> Result<(bool, String), String> {
        let shown = |e: io::Error| visible(&e.to_string());
        let file = self.temp.0.join("events.json");
        let mut events_flag = OsString::from("--build_event_json_file=");
        events_flag.push(&file);
        let mut cmd = self.bazel.command();
        cmd.arg("build").args(&self.settings.options).args(FLAGS);
        cmd.arg(events_flag).arg("--").arg(label);
        cmd.stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        let mut child = cmd.spawn().map_err(shown)?;
        let done = verify::wait(&mut child, self.settings.limit).map_err(shown)?;
        if done.is_none() {
            let minutes = self.settings.limit.as_secs() / 60;
            return Err(format!("no answer in {minutes} minutes"));
        }
        let events = match fs::File::open(&file) {
            Ok(file) => verify::read_events(BufReader::new(file)),
            Err(_) => return Err("Bazel stopped before it built anything".to_string()),
        };
        let _ = fs::remove_file(&file);
        let is_built = done == Some(true) && events.done.get(label).is_some_and(|d| d.0);
        Ok((is_built, events.said.concat()))
    }
}

/// The wrong functions of one crate, by their number.
struct Group<'a> {
    label: String,
    added: BTreeMap<usize, (&'a str, Added)>,
}

fn ask(
    group: &Group,
    files: &BTreeMap<String, Vec<char>>,
    copy: &Path,
    build: &Build,
    say: &mut impl FnMut(&str),
) -> Result<BTreeMap<usize, Said>, String> {
    let shown = |e: io::Error| visible(&e.to_string());
    let mut out = BTreeMap::new();
    let mut left: BTreeSet<usize> = group.added.keys().copied().collect();
    let mut is_checked = false;
    for _ in 0..MOST_BUILDS {
        if left.is_empty() {
            return Ok(out);
        }
        say(&if is_checked {
            format!(
                "Building {} with {} wrong functions that Rattle didn't refuse\n",
                visible(&group.label),
                left.len()
            )
        } else {
            format!(
                "Building {} with {} wrong functions, and as many that it must refuse\n",
                visible(&group.label),
                left.len()
            )
        });
        let mut lines: BTreeMap<&str, Lines> = BTreeMap::new();
        let used: BTreeSet<&str> = group.added.values().map(|(file, _)| *file).collect();
        for file in used {
            let own: Vec<(usize, &Added)> = group
                .added
                .iter()
                .filter(|(i, (f, _))| *f == file && left.contains(i))
                .map(|(i, (_, a))| (*i, a))
                .collect();
            let (text, at) = with_added(&files[file], &own, !is_checked);
            fs::write(copy.join(file), text).map_err(shown)?;
            lines.insert(file, at);
        }
        let (is_built, said) = build.run(&group.label)?;
        if is_built {
            if !is_checked {
                return Err("its build accepts a function that breaks its contract, so it doesn't check proofs".into());
            }
            out.extend(left.iter().map(|i| (*i, Said::Proved)));
            return Ok(out);
        }
        let mut refused = BTreeSet::new();
        let mut broken = BTreeMap::new();
        let mut other = None;
        for m in mistakes(&said) {
            let by_place = m.place.as_ref().and_then(|(file, row)| {
                let own = lines
                    .iter()
                    .find(|(f, _)| *f == file || f.ends_with(&format!("/{file}")))?;
                let found = own.1.iter().find(|(range, _, _)| range.contains(row))?;
                Some((found.1, found.2))
            });
            match whose(&m.text).or(by_place) {
                Some(who) if m.text.contains(UNPROVED) => {
                    refused.insert(who);
                }
                Some((i, _)) => {
                    broken.entry(i).or_insert(m.text);
                }
                None if m.place.is_some() => {
                    other.get_or_insert(m.text);
                }
                None => {}
            }
        }
        if let Some(text) = other.filter(|_| broken.is_empty()) {
            return Err(format!(
                "the project's own code doesn't build in a copy: {text}"
            ));
        }
        if refused.is_empty() && broken.is_empty() {
            return Err(verify::first_error(&said).unwrap_or_else(|| {
                "the build failed without saying where. `rattle-guard verify` may say why".into()
            }));
        }
        let is_compiled = broken.is_empty();
        for (i, text) in broken {
            left.remove(&i);
            out.insert(
                i,
                Said::Unasked(format!("the wrong code doesn't compile here: {text}")),
            );
        }
        if !is_compiled {
            continue;
        }
        for i in left.clone() {
            if refused.contains(&(i, false)) {
                out.insert(i, Said::NoProof);
            } else if !is_checked && !refused.contains(&(i, true)) {
                out.insert(
                    i,
                    Said::Unasked("the build doesn't check this place".into()),
                );
            } else {
                continue;
            }
            left.remove(&i);
        }
        is_checked = true;
    }
    for i in left {
        out.insert(
            i,
            Said::Unasked(format!("no answer after {MOST_BUILDS} builds")),
        );
    }
    Ok(out)
}

/// What would run, for a person to read first.
pub fn plan(path: &Path, opts: &ScanOptions) -> Result<String, String> {
    let root = verify::find_workspace(path, opts)?;
    let prefix = verify::prefix_of(path, &root)?;
    let (mut found, _) = cheat::run(&root, opts, None)?;
    found.retain(|c| c.file.starts_with(&prefix));
    let mut out = format!(
        "This would copy {} next to itself, add wrong code to the copy, and have Rattle\nbuild that with its proofs:\n\n",
        visible(&root.to_string_lossy())
    );
    for c in found.iter().take(20) {
        out.push_str(&format!(
            "  {}:{}  {}\n",
            visible(&c.file),
            c.line,
            visible(&c.code)
        ));
    }
    if found.len() > 20 {
        out.push_str(&format!("  and {} more\n", found.len() - 20));
    }
    if found.is_empty() {
        out.push_str("  nothing: this found no wrong code that a contract lets through\n");
    }
    out.push_str(verify::RUNS);
    Ok(out)
}

/// Finds the wrong code that contracts let through, and asks Rattle about each.
pub fn run(
    path: &Path,
    opts: &ScanOptions,
    settings: &Settings,
    most: usize,
    mut say: impl FnMut(&str),
) -> Result<(Vec<Cheat>, usize), String> {
    let shown = |e: io::Error| visible(&e.to_string());
    let root = verify::find_workspace(path, opts)?;
    let prefix = verify::prefix_of(path, &root)?;
    let bazel = Bazel::find(settings.bazel.as_ref(), &root)?;
    let crates = verify::planned(&root, &prefix, opts).map_err(shown)?;
    let (mut found, tried) = cheat::run(&root, opts, None)?;
    found.retain(|c| c.file.starts_with(&prefix));

    let mut files: BTreeMap<String, Vec<char>> = BTreeMap::new();
    let mut groups: Vec<Group> = Vec::new();
    let mut said: BTreeMap<usize, Said> = BTreeMap::new();
    for (i, cheat) in found.iter().enumerate() {
        if i >= most {
            said.insert(
                i,
                Said::Unasked(format!(
                    "this asked about the first {most}, and --max raises that"
                )),
            );
            continue;
        }
        let home = crate_of(&cheat.file);
        let own = |c: &&(String, crate::bazel::Crate)| home.trim_end_matches('/') == c.0;
        // A library is quicker: a program also gets a proof of its machine code.
        let home = crates
            .iter()
            .filter(own)
            .min_by_key(|c| c.1.is_program)
            .map(|(folder, c)| verify::label_of(folder, &c.name));
        let Some(label) = home else {
            said.insert(i, Said::Unasked("no build file has its crate".into()));
            continue;
        };
        if !files.contains_key(&cheat.file) {
            let raw = read_text_lossy(&root.join(&cheat.file)).map_err(shown)?;
            let raw = crate::macros::text(&raw);
            files.insert(cheat.file.clone(), raw.chars().collect());
        }
        let raw = &files[&cheat.file];
        let text: String = raw.iter().collect();
        let clean: Vec<char> = clean_rt(&text).chars().collect();
        match added(raw, &clean, cheat, i) {
            Ok(added) => {
                let at = groups.iter().position(|g| g.label == label);
                let at = at.unwrap_or_else(|| {
                    groups.push(Group {
                        label,
                        added: BTreeMap::new(),
                    });
                    groups.len() - 1
                });
                groups[at].added.insert(i, (cheat.file.as_str(), added));
            }
            Err(why) => {
                said.insert(i, Said::Unasked(why));
            }
        }
    }

    if !groups.is_empty() {
        let copy = Copy::of(&root)
            .map_err(|e| format!("can't copy the project next to itself: {}", shown(e)))?;
        say(&format!(
            "Working in a copy at {}\n",
            visible(&copy.0.display().to_string())
        ));
        let temp = Temp::new().map_err(shown)?;
        let bazel = Bazel {
            program: bazel.program,
            dir: copy.0.clone(),
        };
        let build = Build {
            bazel: &bazel,
            settings,
            temp: &temp,
        };
        for group in &groups {
            match ask(group, &files, &copy.0, &build, &mut say) {
                Ok(answers) => said.extend(answers),
                Err(why) => {
                    said.extend(group.added.keys().map(|i| (*i, Said::Unasked(why.clone()))))
                }
            }
            for (file, _) in group.added.values() {
                let text: String = files[*file].iter().collect();
                fs::write(copy.0.join(file), text).map_err(shown)?;
            }
        }
        // The files that Bazel made for this copy, which nothing would use again.
        let mut cmd = bazel.command();
        cmd.args(["clean", "--expunge"])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        if let Ok(mut child) = cmd.spawn() {
            let _ = verify::wait(&mut child, std::time::Duration::from_secs(300));
        }
    }
    for (i, answer) in said {
        found[i].rattle = Some(answer);
    }
    Ok((found, tried))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::specs::Specs;

    fn put(raw: &str) -> Vec<Result<Added, String>> {
        let chars: Vec<char> = raw.chars().collect();
        let clean: Vec<char> = clean_rt(raw).chars().collect();
        let found = cheat::check_file("src/lib.rt", raw, &Specs::default());
        let all = found.iter().enumerate();
        all.map(|(i, c)| added(&chars, &clean, c, i)).collect()
    }

    #[test]
    fn puts_the_wrong_code_beside_the_function() {
        let raw = "impl M {\n    /// }\n    pub fn cap(&self, x: u8) -> u8\n        ensures { result ≤ 9 } // most\n    {\n        if x < 9 { x } else { 9 }\n    }\n}\n";
        let all = put(raw);
        let one = all[0].as_ref().unwrap();
        let chars: Vec<char> = raw.chars().collect();
        let (text, lines) = with_added(&chars, &[(0, one)], true);
        assert!(
            text.contains("pub fn rattle_guard_wrong_0(&self, x: u8) -> u8"),
            "{text}"
        );
        assert!(text.ends_with("    0\n}\n}\n"), "{text}");
        let row = |n: usize| text.lines().nth(n - 1).unwrap();
        for (range, _, is_control) in lines {
            let name = if is_control { CONTROL } else { WRONG };
            assert!(row(range.start() + 1).contains(name), "{text}");
            assert_eq!(row(*range.end()), "}", "{text}");
        }
    }

    #[test]
    fn leaves_a_trait_alone() {
        for raw in [
            "impl Cap for M {\n    pub fn cap(x: u8) -> u8 ensures { result ≤ 9 } { 9 }\n}\n",
            "trait Cap {\n    pub fn cap(x: u8) -> u8 ensures { result ≤ 9 } { 9 }\n}\n",
        ] {
            assert!(put(raw)[0].is_err(), "{raw}");
        }
        assert!(put("mod a {\n    impl<T> M<T> {\n        pub fn cap(x: u8) -> u8 ensures { result ≤ 9 } { 9 }\n    }\n}\n")[0].is_ok());
    }

    #[test]
    fn reads_whom_an_error_is_about() {
        let said = "error: `rattle_guard_wrong_12` has goals that its tactic doesn't prove\n  --> src/lib.rt:21:1\n   |\n\nerror[E0308]: mismatched types\n  --> C:/a/src/lib.rt:4:9\n\nfound 2 errors\n";
        let found = mistakes(said);
        assert_eq!(found.len(), 2);
        assert_eq!(whose(&found[0].text), Some((12, false)));
        assert_eq!(found[0].place, Some(("src/lib.rt".into(), 21)));
        assert_eq!(whose(&found[1].text), None);
        assert_eq!(found[1].place, Some(("C:/a/src/lib.rt".into(), 4)));
    }
}
