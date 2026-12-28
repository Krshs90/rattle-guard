//! Read-only git calls, hardened for repositories that nobody has vetted.
//!
//! A checkout's own `.git/config` can name programs to run. These calls turn
//! off every such hook, and never fetch.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn git(dir: &Path) -> Command {
    let mut cmd = Command::new("git");
    cmd.arg("-C")
        .arg(dir)
        .args(["-c", "core.fsmonitor=false"])
        .args(["-c", "core.hooksPath=/dev/null"])
        .args(["-c", "core.quotePath=false"])
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_ALLOW_PROTOCOL", "none")
        .env("GIT_TERMINAL_PROMPT", "0");
    cmd
}

fn output(cmd: &mut Command) -> Option<Vec<u8>> {
    cmd.output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| out.stdout)
}

fn line(cmd: &mut Command) -> Option<String> {
    let text = String::from_utf8_lossy(&output(cmd)?).trim().to_string();
    (!text.is_empty()).then_some(text)
}

pub fn check_ref(base_ref: &str) -> Result<(), String> {
    // Git would read such a ref as an option.
    if base_ref.is_empty() || base_ref.starts_with('-') || base_ref.contains(char::is_whitespace) {
        return Err(format!("invalid git ref '{}'", base_ref.escape_debug()));
    }
    Ok(())
}

/// Files under `target` that `wants` picks and that changed since its merge base
/// with `base_ref`, committed or not, as paths relative to `target`'s folder.
///
/// `git diff` would run a checkout's own filters on files that aren't committed.
/// So this only lists what git has, and compares the files itself.
pub fn changed_files(
    target: &Path,
    base_ref: &str,
    wants: impl Fn(&Path) -> bool,
) -> Result<HashSet<String>, String> {
    check_ref(base_ref)?;
    let dir = if target.is_dir() {
        target
    } else {
        target
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."))
    };
    let found = git(dir)
        .args(["merge-base", base_ref, "HEAD"])
        .output()
        .map_err(|e| format!("failed to run git: {e}"))?;
    if !found.status.success() {
        let why = String::from_utf8_lossy(&found.stderr);
        let why = why.trim();
        return Err(if why.is_empty() {
            format!("'{base_ref}' and HEAD share no history here. In CI, check out with `fetch-depth: 0`")
        } else {
            format!("git can't compare with '{base_ref}': {why}")
        });
    }
    let base = String::from_utf8_lossy(&found.stdout).trim().to_string();
    let failed = || format!("git can't list the files of '{base_ref}'");

    // `MODE TYPE ID\tPATH`, for what is below `dir`.
    let tree = output(git(dir).args(["ls-tree", "-r", "-z", &base])).ok_or_else(failed)?;
    let old: Vec<(bool, String, String)> = tree
        .split(|b| *b == 0)
        .filter_map(|entry| {
            let entry = String::from_utf8_lossy(entry);
            let (head, path) = entry.split_once('\t')?;
            let mut head = head.split(' ');
            let is_link = match head.next()? {
                "160000" => return None, // A submodule has no content here.
                mode => mode == "120000",
            };
            let id = head.nth(1)?.to_string();
            Some((is_link, id, path.to_string()))
        })
        .collect();
    let known: HashSet<&str> = old.iter().map(|(_, _, path)| path.as_str()).collect();

    // A link can lead to a folder, so its name doesn't say what it hides.
    let is_link =
        |path: &str| fs::symlink_metadata(dir.join(path)).is_ok_and(|m| m.file_type().is_symlink());

    // Files that are new, and neither ignored nor build output.
    let listed = output(git(dir).args([
        "ls-files",
        "-z",
        "--cached",
        "--others",
        "--exclude-standard",
    ]))
    .ok_or_else(failed)?;
    let mut changed: HashSet<String> = listed
        .split(|b| *b == 0)
        .map(|p| String::from_utf8_lossy(p).into_owned())
        .filter(|p| {
            !p.is_empty() && !known.contains(p.as_str()) && (wants(Path::new(p)) || is_link(p))
        })
        .collect();

    let old: Vec<_> = old
        .into_iter()
        .filter(|(was_link, _, path)| *was_link || wants(Path::new(path)) || is_link(path))
        .collect();
    let ids: Vec<&str> = old.iter().map(|(_, id, _)| id.as_str()).collect();
    let mut at = 0;
    let read = blobs(dir, &ids, |blob| {
        let (was_link, _, path) = &old[at];
        at += 1;
        if differs(&dir.join(path), *was_link, blob) {
            changed.insert(path.clone());
        }
    });
    if read.is_none() || at != old.len() {
        return Err(failed());
    }
    Ok(changed)
}

/// Whether a file isn't what it was. A checkout may have changed its line ends.
fn differs(path: &Path, was_link: bool, blob: &[u8]) -> bool {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return false; // Deleted, so there is nothing to scan.
    };
    if meta.file_type().is_symlink() {
        return !was_link
            || fs::read_link(path).map_or(true, |to| {
                to.to_string_lossy().replace('\\', "/") != String::from_utf8_lossy(blob)
            });
    }
    // Without symbolic links, as on some Windows systems, git writes a file.
    let Ok(text) = fs::read(path) else {
        return true;
    };
    let ends = |text: &[u8]| -> Vec<u8> { text.iter().copied().filter(|b| *b != b'\r').collect() };
    text != blob && ends(&text) != ends(blob)
}

/// Gives each object's content to `use_blob`, in order.
fn blobs(dir: &Path, ids: &[&str], mut use_blob: impl FnMut(&[u8])) -> Option<()> {
    let mut child = git(dir)
        .args(["cat-file", "--batch"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdin = child.stdin.take()?;
    let list = ids.join("\n") + "\n";
    // Git answers while it reads, so write from another thread.
    let writer = std::thread::spawn(move || stdin.write_all(list.as_bytes()));
    let mut out = BufReader::new(child.stdout.take()?);
    let mut read = || -> Option<()> {
        for _ in ids {
            let mut head = String::new();
            out.read_line(&mut head).ok()?;
            let size: u64 = head.trim_end().rsplit(' ').next()?.parse().ok()?;
            let mut blob = Vec::new();
            (&mut out).take(size + 1).read_to_end(&mut blob).ok()?;
            use_blob(blob.get(..usize::try_from(size).ok()?)?);
        }
        Some(())
    };
    let done = read();
    if done.is_none() {
        let _ = child.kill();
    }
    let _ = writer.join();
    let _ = child.wait();
    done
}

/// The commit that is checked out.
pub fn head(dir: &Path) -> Option<String> {
    line(git(dir).args(["rev-parse", "HEAD"]))
}

/// Where a file of ours goes in the folder of git, which no commit has.
pub fn own_path(dir: &Path, name: &str) -> Option<PathBuf> {
    let path = line(git(dir).args(["rev-parse", "--git-path", name]))?;
    Some(dir.join(path))
}

/// Whether a commit is one that `HEAD` comes from.
pub fn is_before_head(dir: &Path, commit: &str) -> bool {
    output(git(dir).args(["merge-base", "--is-ancestor", commit, "HEAD"])).is_some()
}

pub fn merge_base(dir: &Path, base_ref: &str) -> String {
    line(git(dir).args(["merge-base", base_ref, "HEAD"])).unwrap_or_else(|| base_ref.to_string())
}

/// A file as it was at `commit`. `rel_path` is relative to `dir`.
pub fn file_at(dir: &Path, commit: &str, rel_path: &str) -> Option<String> {
    // `./` makes the path relative to `dir`, which may be below the repo root.
    // `cat-file` is plumbing: it runs no filter and no text conversion.
    let spec = format!("{commit}:./{rel_path}");
    output(git(dir).args(["cat-file", "blob", &spec]))
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

/// The lines of a file at `commit` that weren't there at its merge base with `base_ref`, as a
/// pull request shows them. `None` if git can't say.
pub fn added_lines(
    dir: &Path,
    base_ref: &str,
    commit: &str,
    rel_path: &str,
) -> Option<Vec<(usize, usize)>> {
    let base = line(git(dir).args(["merge-base", base_ref, commit]))?;
    // Both are commits, so this reads no file that a filter could be for.
    let options = [
        "diff",
        "-U0",
        "--no-color",
        "--no-ext-diff",
        "--no-textconv",
        "--no-renames",
    ];
    let path = format!("./{rel_path}");
    let out = output(git(dir).args(options).args([&base, commit, "--", &path]))?;
    let out = String::from_utf8_lossy(&out);
    let ranges = out.lines().filter_map(|l| {
        // `@@ -3,0 +4,2 @@`, where a number of 1 is left out.
        let new = l.strip_prefix("@@ -")?.split_once(" +")?.1;
        let new = new.split_once(" @@")?.0;
        let (from, count) = new.split_once(',').unwrap_or((new, "1"));
        let (from, count): (usize, usize) = (from.parse().ok()?, count.parse().ok()?);
        (count > 0).then(|| (from, from + count - 1))
    });
    Some(ranges.collect())
}

/// The files that were there at `commit` and aren't any more, with their text.
/// Only those that `wants` picks, and not too many, since a change can delete a
/// whole tree.
pub fn gone_files(dir: &Path, commit: &str, wants: impl Fn(&str) -> bool) -> Vec<(String, String)> {
    let Some(tree) = output(git(dir).args(["ls-tree", "-r", "-z", commit])) else {
        return Vec::new();
    };
    let tree = String::from_utf8_lossy(&tree);
    let paths: Vec<&str> = tree
        .split('\0')
        .filter_map(|entry| entry.split_once('\t'))
        .filter(|(head, _)| head.starts_with("100"))
        .map(|(_, path)| path)
        .filter(|path| wants(path) && fs::symlink_metadata(dir.join(path)).is_err())
        .take(2_000)
        .collect();
    if paths.is_empty() {
        return Vec::new();
    }
    files_at(dir, commit, &paths).into_iter().collect()
}

/// The files that were there at `commit`, by path. `paths` are relative to `dir`.
pub fn files_at(dir: &Path, commit: &str, paths: &[&str]) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let Some(tree) = output(git(dir).args(["ls-tree", "-r", "-z", commit])) else {
        return out;
    };
    let tree = String::from_utf8_lossy(&tree);
    let wanted: HashSet<&str> = paths.iter().copied().collect();
    let found: Vec<(&str, &str)> = tree
        .split('\0')
        .filter_map(|entry| {
            let (head, path) = entry.split_once('\t')?;
            let id = head.strip_prefix("100")?.split(' ').nth(2)?;
            wanted.contains(path).then_some((id, path))
        })
        .collect();
    let ids: Vec<&str> = found.iter().map(|(id, _)| *id).collect();
    let mut at = 0;
    blobs(dir, &ids, |blob| {
        let text = String::from_utf8_lossy(blob).into_owned();
        out.insert(found[at].1.to_string(), text);
        at += 1;
    });
    out
}

/// Every file that was there at `commit` and that `wants` picks, by its path in `dir`.
pub fn all_at(
    dir: &Path,
    commit: &str,
    wants: impl Fn(&str) -> bool,
) -> Result<BTreeMap<String, String>, String> {
    let tree = output(git(dir).args(["ls-tree", "-r", "-z", commit]))
        .ok_or_else(|| "git can't list the files of that commit".to_string())?;
    let tree = String::from_utf8_lossy(&tree);
    let paths: Vec<&str> = tree
        .split('\0')
        .filter_map(|entry| entry.split_once('\t'))
        .map(|(_, path)| path)
        .filter(|path| wants(path))
        .collect();
    Ok(files_at(dir, commit, &paths))
}

/// Who committed a line and on which day, or nothing if the last commit doesn't have it.
///
/// It asks about the commit and not the file here, since git would run a checkout's own
/// filters on that.
pub fn who(dir: &Path, rel_path: &str, line: &str) -> Option<(String, String)> {
    let text = file_at(dir, "HEAD", rel_path)?;
    let at = text.lines().position(|l| l.trim() == line.trim())? + 1;
    let range = format!("{at},{at}");
    let args = [
        "blame",
        "--porcelain",
        "--no-textconv",
        "-L",
        &range,
        "HEAD",
        "--",
        rel_path,
    ];
    let text = output(git(dir).args(args))?;
    let text = String::from_utf8_lossy(&text);
    let field = |name: &str| {
        text.lines()
            .find_map(|l| l.strip_prefix(name))
            .map(str::trim)
    };
    let seconds: u64 = field("author-time ")?.parse().ok()?;
    let day = crate::output::markdown::day_of(seconds / 86_400);
    Some((field("author ")?.to_string(), day))
}

/// Who last changed one of these lines that follow each other, and on which day. Nothing if the
/// last commit doesn't have them like this, or has them twice.
pub fn who_last(dir: &Path, rel_path: &str, lines: &[&str]) -> Option<(String, String)> {
    let text = file_at(dir, "HEAD", rel_path)?;
    let all: Vec<&str> = text.lines().map(str::trim).collect();
    let wanted: Vec<&str> = lines.iter().map(|l| l.trim()).collect();
    let mut same = all
        .windows(wanted.len().max(1))
        .enumerate()
        .filter(|(_, w)| *w == wanted);
    let (Some((at, _)), None) = (same.next(), same.next()) else {
        return None;
    };
    let range = format!("{},{}", at + 1, at + wanted.len());
    let args = [
        "blame",
        "--line-porcelain",
        "--no-textconv",
        "-L",
        &range,
        "HEAD",
        "--",
        rel_path,
    ];
    let text = output(git(dir).args(args))?;
    let text = String::from_utf8_lossy(&text);
    let mut newest: Option<(u64, String)> = None;
    let mut author = "";
    for line in text.lines() {
        if let Some(name) = line.strip_prefix("author ") {
            author = name;
        } else if let Some(time) = line.strip_prefix("author-time ") {
            let time: u64 = time.trim().parse().ok()?;
            if newest.as_ref().is_none_or(|(t, _)| *t < time) {
                newest = Some((time, author.to_string()));
            }
        }
    }
    let (time, author) = newest?;
    Some((author, crate::output::markdown::day_of(time / 86_400)))
}

/// Where `dir` is inside its repository, such as `crates/json/`.
pub fn prefix(dir: &Path) -> String {
    line(git(dir).args(["rev-parse", "--show-prefix"])).unwrap_or_default()
}

/// The branch that a repository calls its main one, or else the current one.
pub fn default_branch(dir: &Path) -> Option<String> {
    let head = "refs/remotes/origin/HEAD";
    line(git(dir).args(["symbolic-ref", "--quiet", "--short", head]))
        .and_then(|b| b.strip_prefix("origin/").map(str::to_string))
        .or_else(|| {
            let known = |b: &&str| {
                let name = format!("refs/heads/{b}");
                line(git(dir).args(["rev-parse", "--quiet", "--verify", &name])).is_some()
            };
            ["main", "master"]
                .iter()
                .find(|b| known(b))
                .map(|b| b.to_string())
        })
        .or_else(|| line(git(dir).args(["symbolic-ref", "--quiet", "--short", "HEAD"])))
}

/// Whether the last commit has this file with this content, so that it can be
/// brought back.
pub fn is_saved(path: &Path, content: &[u8]) -> bool {
    let (Some(name), Some(dir)) = (path.file_name().and_then(|n| n.to_str()), path.parent()) else {
        return false;
    };
    let dir = if dir.as_os_str().is_empty() {
        Path::new(".")
    } else {
        dir
    };
    let old = output(git(dir).args(["cat-file", "blob", &format!("HEAD:./{name}")]));
    // On Windows, git may have changed the ends of lines on the way out.
    let same = |text: &[u8]| -> Vec<u8> {
        let text = String::from_utf8_lossy(text);
        text.replace("\r\n", "\n").into_bytes()
    };
    old.is_some_and(|old| same(&old) == same(content))
}

/// Where `origin` is. This only reads the settings, and contacts nobody.
pub fn origin(dir: &Path) -> Option<String> {
    line(git(dir).args(["config", "--get", "remote.origin.url"]))
}

/// A file that a commit changed, with the ids of what it was and is.
pub struct Edit {
    pub old: String,
    pub new: String,
    /// For a merge, the same file on each other side.
    pub sides: Vec<String>,
    /// Its path after the commit, from the folder that was asked about.
    pub path: String,
}

pub struct Commit {
    pub id: String,
    pub author: String,
    pub date: String,
    pub subject: String,
    pub edits: Vec<Edit>,
}

/// The last commits that changed or renamed files that `wants` picks, newest
/// first. Files that a commit added or deleted aren't in it.
pub fn commits(
    dir: &Path,
    since: Option<&str>,
    most: usize,
    wants: impl Fn(&str) -> bool,
) -> Result<Vec<Commit>, String> {
    let range = match since {
        Some(base) => {
            check_ref(base)?;
            format!("{base}..HEAD")
        }
        None => "HEAD".to_string(),
    };
    let out = git(dir)
        .args([
            "log",
            // A setting of the project could name a program to check them with.
            "--no-show-signature",
            // Of a merge, only what neither side had.
            "-c",
            "--raw",
            "-r",
            "-z",
            "--no-abbrev",
            "-M",
        ])
        .args([
            "--no-ext-diff",
            "--no-textconv",
            "--relative",
            "--diff-filter=MR",
        ])
        .arg(format!("--max-count={most}"))
        .args(["--format=%x01%H%x02%an%x02%as%x02%s", &range, "--", "."])
        .output()
        .map_err(|e| format!("failed to run git: {e}"))?;
    if !out.status.success() {
        let why = String::from_utf8_lossy(&out.stderr);
        return Err(format!("git can't read the history here: {}", why.trim()));
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut all = Vec::new();
    for part in text.split('\u{1}').skip(1) {
        let (head, files) = part.split_once('\0').unwrap_or((part, ""));
        let mut head = head.splitn(4, '\u{2}').map(str::to_string);
        let mut next = || head.next().unwrap_or_default();
        let mut commit = Commit {
            id: next(),
            author: next(),
            date: next(),
            subject: next(),
            edits: Vec::new(),
        };
        // `:MODE MODE OLD NEW STATUS`, then a path, or two for a new name.
        let mut fields = files.split('\0').map(str::trim_start);
        while let Some(field) = fields.next() {
            let Some(row) = field.strip_prefix(':') else {
                continue;
            };
            let row: Vec<&str> = row.split(' ').collect();
            // Of a merge: `::MODE MODE MODE ONE OTHER NEW STATUS`.
            let parents = row[0].len() - row[0].trim_start_matches(':').len() + 1;
            if row.len() != 2 * parents + 3 {
                continue;
            }
            let (mode, new, status) = (row[parents], row[2 * parents + 1], row[2 * parents + 2]);
            let (old, sides) = (row[parents + 1], &row[parents + 2..2 * parents + 1]);
            let Some(first) = fields.next() else { break };
            let path = if status.starts_with('R') {
                fields.next().unwrap_or_default()
            } else {
                first
            };
            if mode.starts_with("100") && old != new && wants(path) {
                commit.edits.push(Edit {
                    old: old.to_string(),
                    new: new.to_string(),
                    sides: sides.iter().map(|s| (*s).to_string()).collect(),
                    path: path.to_string(),
                });
            }
        }
        if !commit.edits.is_empty() {
            all.push(commit);
        }
    }
    Ok(all)
}

/// The text of each object, by its id.
pub fn texts(dir: &Path, ids: &[&str]) -> Option<BTreeMap<String, String>> {
    let mut out = BTreeMap::new();
    let mut at = 0;
    blobs(dir, ids, |blob| {
        out.insert(
            ids[at].to_string(),
            String::from_utf8_lossy(blob).into_owned(),
        );
        at += 1;
    })?;
    Some(out)
}
