//! `rattle-guard lsp`: findings and answers in any editor that speaks the
//! Language Server Protocol, over stdin and stdout. It reads the open files and
//! the specs of their crates. It runs nothing, writes nothing and opens no port.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::{self, BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use crate::allow;
use crate::cheat::{self, Cheat};
use crate::config::Config;
use crate::git;
use crate::json::Json;
use crate::model::Severity;
use crate::output::json::escape_json;
use crate::output::text::visible;
use crate::passes::{self, Entry};
use crate::rules::{rule_by_id, url};
use crate::says::{self, Says};
use crate::scanner::{
    check_text, push_finding, read_text_lossy, source_files, ScanOptions, TOOL_VERSION,
};
use crate::specs::{crate_of, read_all, Specs};
use crate::suggest::{self, Fix};

/// The longest message to read, in bytes.
const MAX_MESSAGE: u64 = 64 << 20;
/// How long the typing has to stop before it checks again.
const PAUSE: Duration = Duration::from_millis(200);

fn quoted(text: &str) -> String {
    format!("\"{}\"", escape_json(text))
}

/// The path of a `file:` address, or `None` for a file that has no path.
fn path_of(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    // `file://host/share` names another machine.
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    let mut bytes = Vec::new();
    let mut from = rest.strip_prefix('/').map(|_| rest.as_bytes())?;
    while let Some((first, more)) = from.split_first() {
        let hex = more.get(..2).and_then(|h| std::str::from_utf8(h).ok());
        match (first, hex.and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(byte)) => {
                bytes.push(byte);
                from = &more[2..];
            }
            _ => {
                bytes.push(*first);
                from = more;
            }
        }
    }
    let path = String::from_utf8(bytes).ok()?;
    // `/C:/work` on Windows.
    let is_drive = path.as_bytes().get(2) == Some(&b':') && cfg!(windows);
    Some(PathBuf::from(if is_drive { &path[1..] } else { &path }))
}

struct Document {
    text: String,
    version: Option<String>,
    path: Option<PathBuf>,
}

/// What to show for one file.
#[derive(Default)]
struct Shown {
    entries: Vec<Entry>,
    says: Vec<Says>,
    cheats: Vec<Cheat>,
    fixes: Vec<Fix>,
}

struct Server {
    root: Option<PathBuf>,
    documents: BTreeMap<String, Document>,
    shown: HashMap<String, Shown>,
    /// Whether columns count bytes, as a few editors ask, or UTF-16 units.
    in_bytes: bool,
    has_lenses: bool,
    has_versions: bool,
    least: Severity,
    is_shut_down: bool,
}

/// The sentence to show for a contract, and whether it leaves only one answer.
fn says_of(entry: &Entry) -> Option<(String, bool)> {
    let is_exact = entry.verdict.is_exact();
    entry.sentence().map(|s| (s, is_exact))
}

impl Server {
    fn new() -> Self {
        Server {
            root: None,
            documents: BTreeMap::new(),
            shown: HashMap::new(),
            in_bytes: false,
            has_lenses: false,
            has_versions: false,
            least: Severity::Medium,
            is_shut_down: false,
        }
    }

    fn width(&self, text: &str) -> usize {
        if self.in_bytes {
            text.len()
        } else {
            text.encode_utf16().count()
        }
    }

    /// Where the file is in the project, with `/`, and the folder that is from.
    fn place(&self, path: &Path) -> (PathBuf, String) {
        let root = self.root.as_deref().filter(|r| path.starts_with(r));
        let root = root.or_else(|| path.parent()).unwrap_or(path);
        let rel = path.strip_prefix(root).unwrap_or(path);
        let rel = rel.to_string_lossy().replace('\\', "/");
        (root.to_path_buf(), rel)
    }

    fn settings(root: &Path) -> ScanOptions {
        // One that can't be read is the command line's to complain about.
        let config = Config::of_project(root).ok().flatten().unwrap_or_default();
        ScanOptions {
            ignore_prefixes: config.ignore,
            disable_rules: config.disable_rules,
            ..ScanOptions::default()
        }
    }

    /// The definitions of the crate that a file is in, as the editor has them.
    fn specs(&self, root: &Path, rel: &str) -> Option<Specs> {
        let home = crate_of(rel);
        let folder = root.join(home);
        let mut files: BTreeMap<String, String> = BTreeMap::new();
        let everything = ScanOptions::default();
        let specs = folder.join("specs");
        let is_folder = fs::symlink_metadata(&specs).is_ok_and(|m| m.is_dir());
        if is_folder {
            for (path, name) in source_files(&specs, &everything).ok()? {
                if name.ends_with(".antt") {
                    files.insert(format!("{home}specs/{name}"), read_text_lossy(&path).ok()?);
                }
            }
        }
        for name in ["src/lib.rt", "src/main.rt"] {
            let path = folder.join(name);
            if fs::symlink_metadata(&path).is_ok_and(|m| m.is_file()) {
                files.insert(format!("{home}{name}"), read_text_lossy(&path).ok()?);
            }
        }
        for document in self.documents.values() {
            let Some(path) = &document.path else { continue };
            let (_, name) = self.place(path);
            if crate_of(&name) == home && (name.ends_with(".rt") || name.ends_with(".antt")) {
                files.insert(name, document.text.clone());
            }
        }
        let mut all = read_all(files.iter().map(|(k, v)| (k.as_str(), v.as_str())));
        all.remove(home)
    }

    /// Checks an open file, and gives the message that shows its findings.
    fn check(&mut self, uri: &str) -> Option<String> {
        let document = self.documents.get(uri)?;
        let path = document.path.clone()?;
        let (root, rel) = self.place(&path);
        let opts = Self::settings(&root);
        let (mut findings, mut shown) = (Vec::new(), Shown::default());
        if !opts.is_ignored(&rel) {
            let specs = self.specs(&root, &rel);
            findings = check_text(&rel, &document.text, specs.as_ref())?;
            let is_off = |rule: &str| opts.disable_rules.iter().any(|r| r == rule);
            let allows = allow::read(&rel, &document.text);
            // What only a whole project shows can be allowed too, so say nothing of the unused.
            for (line, message) in allow::apply(&rel, &allows, &mut findings, is_off, false) {
                push_finding(&mut findings, "RG012", &rel, line, 1, "", message);
            }
            if rel.ends_with(".rt") {
                let (text, specs) = (&document.text, specs.unwrap_or_default());
                shown = Shown {
                    entries: passes::check_file(&rel, text, &specs),
                    says: says::check_file(&rel, text, &specs),
                    cheats: cheat::check_file(&rel, text, &specs),
                    fixes: suggest::fixes(&rel, text, &specs),
                };
            }
        }
        let lines: Vec<&str> = document.text.lines().collect();
        let items: Vec<String> = findings
            .iter()
            .filter(|f| f.severity >= self.least)
            .filter(|f| !opts.disable_rules.iter().any(|r| r == f.rule_id))
            .map(|f| {
                let line = f.line.max(1) - 1;
                let text = lines.get(line).copied().unwrap_or("");
                let indent = text.len() - text.trim_start().len();
                let start = match f.column {
                    0 | 1 => &text[..indent],
                    n => text.char_indices().nth(n - 1).map_or(text, |(at, _)| &text[..at]),
                };
                let level = match f.severity {
                    _ if f.allowed.is_some() => 3,
                    Severity::Critical | Severity::High => 1,
                    Severity::Medium => 2,
                    _ => 3,
                };
                let rule = rule_by_id(f.rule_id);
                format!(
                    "{{\"range\":{},\"severity\":{level},\"code\":\"{}\",\"codeDescription\":{{\"href\":\"{}\"}},\"source\":\"rattle-guard\",\"message\":{}}}",
                    range(line, self.width(start), self.width(text)),
                    f.rule_id,
                    url(f.rule_id),
                    quoted(&match f.allowed {
                        Some(_) => f.says(),
                        None => format!("{}\n{}", f.message, rule.remediation),
                    }),
                )
            })
            .collect();
        let version = document
            .version
            .as_ref()
            .filter(|_| self.has_versions)
            .map_or(String::new(), |v| format!("\"version\":{v},"));
        self.shown.insert(uri.to_string(), shown);
        Some(note(
            "textDocument/publishDiagnostics",
            &format!(
                "{{\"uri\":{},{version}\"diagnostics\":[{}]}}",
                quoted(uri),
                items.join(",")
            ),
        ))
    }

    fn lenses(&self, uri: &str) -> String {
        let items: Vec<String> = self
            .entries(uri)
            .filter_map(|e| {
                let (text, is_exact) = says_of(e)?;
                let mark = if is_exact { "✓" } else { "ⓘ" };
                Some(format!(
                    "{{\"range\":{},\"command\":{{\"title\":{},\"command\":\"\"}}}}",
                    range(e.line - 1, 0, 0),
                    quoted(&format!("{mark} {text}"))
                ))
            })
            .collect();
        format!("[{}]", items.join(","))
    }

    /// The same at the end of a function's line, for editors without lenses.
    fn hints(&self, uri: &str, from: usize, to: usize) -> String {
        let Some(document) = self.documents.get(uri) else {
            return "[]".to_string();
        };
        let lines: Vec<&str> = document.text.lines().collect();
        let items: Vec<String> = self
            .entries(uri)
            .filter(|e| (from..=to).contains(&(e.line - 1)))
            .filter_map(|e| {
                let (text, is_exact) = says_of(e)?;
                let mark = if is_exact { "✓" } else { "ⓘ" };
                let line = lines.get(e.line - 1)?;
                Some(format!(
                    "{{\"position\":{{\"line\":{},\"character\":{}}},\"label\":{},\"paddingLeft\":true}}",
                    e.line - 1,
                    self.width(line),
                    quoted(&format!("{mark} {text}"))
                ))
            })
            .collect();
        format!("[{}]", items.join(","))
    }

    /// What the contract on this line says, and which answers it lets through.
    fn hover(&self, uri: &str, line: usize) -> Option<String> {
        let shown = self.shown.get(uri)?;
        let line = line + 1;
        let says = shown
            .says
            .iter()
            .find(|s| (s.line..=s.last).contains(&line));
        let line = says.map_or(line, |s| s.line);
        let mut parts = Vec::new();
        if let Some(says) = says {
            parts.push(says.lines().join("\n"));
        }
        if let Some((text, is_exact)) = self.entries(uri).find(|e| e.line == line).and_then(says_of)
        {
            let more = if is_exact {
                "rattle-guard tried small inputs, or the contract says it outright. This is no proof."
            } else {
                "Wrong code could meet this contract, unless every one of these answers is right."
            };
            parts.push(format!("{text}\n{more}"));
        }
        if let Some(cheat) = shown.cheats.iter().find(|c| c.line == line) {
            parts.push(format!(
                "Wrong code that it accepts: {}\n{} gives {}.",
                cheat.code, cheat.call, cheat.returns
            ));
        }
        if let Some(blame) = says.and_then(|s| self.blame(uri, s.line, s.last)) {
            parts.push(blame);
        }
        (!parts.is_empty()).then(|| {
            format!(
                "{{\"contents\":{{\"kind\":\"plaintext\",\"value\":{}}}}}",
                quoted(&visible_lines(&parts.join("\n\n")))
            )
        })
    }

    /// Who last changed the contract on these lines. Asked only when somebody looks at one.
    fn blame(&self, uri: &str, from: usize, to: usize) -> Option<String> {
        let document = self.documents.get(uri)?;
        let path = document.path.as_deref()?;
        let name = path.file_name()?.to_str()?;
        let lines: Vec<&str> = document.text.lines().collect();
        let lines = lines.get(from - 1..to)?;
        let (who, day) = git::who_last(path.parent()?, name, lines)?;
        Some(format!("{who} last changed this contract, on {day}."))
    }

    /// Where a character of a document is, as a position in it.
    fn position(&self, chars: &[char], at: usize) -> String {
        let at = at.min(chars.len());
        let start = chars[..at].iter().rposition(|c| *c == '\n');
        let start = start.map_or(0, |i| i + 1);
        let line = chars[..start].iter().filter(|c| **c == '\n').count();
        let before: String = chars[start..at].iter().collect();
        format!("{{\"line\":{line},\"character\":{}}}", self.width(&before))
    }

    /// The changes to offer for these lines, with the findings that each answers.
    fn actions(&self, uri: &str, (from, to): (usize, usize), context: Option<&Json>) -> String {
        let (Some(document), Some(shown)) = (self.documents.get(uri), self.shown.get(uri)) else {
            return "[]".to_string();
        };
        let wants = |key: &str| match context.and_then(|c| c.get(key)) {
            Some(Json::Array(all)) => Some(all),
            _ => None,
        };
        let is_quick = |k: &Json| k.as_str().is_some_and(|k| "quickfix".starts_with(k));
        if wants("only").is_some_and(|only| !only.iter().any(is_quick)) {
            return "[]".to_string();
        }
        let chars: Vec<char> = document.text.chars().collect();
        let found = wants("diagnostics").map_or(&[][..], Vec::as_slice);
        let items: Vec<String> = shown
            .fixes
            .iter()
            .filter(|f| f.lines.0 <= to + 1 && from < f.lines.1)
            .map(|f| {
                let answers = |d: &&Json| {
                    d.get("code")
                        .and_then(Json::as_str)
                        .is_some_and(|code| f.rules.contains(&code))
                };
                let answered: Vec<String> = found.iter().filter(answers).map(Json::render).collect();
                format!(
                    "{{\"title\":{},\"kind\":\"quickfix\",\"diagnostics\":[{}],\"edit\":{{\"changes\":{{{}:[{{\"range\":{{\"start\":{},\"end\":{}}},\"newText\":{}}}]}}}}}}",
                    quoted(&visible(&f.title)),
                    answered.join(","),
                    quoted(uri),
                    self.position(&chars, f.edit.start),
                    self.position(&chars, f.edit.end),
                    quoted(&f.edit.text)
                )
            })
            .chain(found.iter().filter_map(|d| {
                let rule = d.get("code").and_then(Json::as_str).filter(|r| allow::can(r))?;
                let line = d.get("range")?.get("start")?.get("line")?.render().parse::<usize>().ok()?;
                let text = document.text.lines().nth(line)?;
                let indent = &text[..text.len() - text.trim_start().len()];
                let path = document.path.as_ref()?.to_string_lossy().into_owned();
                Some(format!(
                    "{{\"title\":{},\"kind\":\"quickfix\",\"diagnostics\":[{}],\"edit\":{{\"changes\":{{{}:[{{\"range\":{},\"newText\":{}}}]}}}}}}",
                    quoted(&format!("Allow {rule} here, and write why")),
                    d.render(),
                    quoted(uri),
                    range(line, 0, 0),
                    quoted(&format!("{indent}{}\n", allow::start(&path, rule)))
                ))
            }))
            .collect();
        format!("[{}]", items.join(","))
    }

    fn entries(&self, uri: &str) -> impl Iterator<Item = &Entry> {
        self.shown.get(uri).into_iter().flat_map(|s| &s.entries)
    }

    fn start(&mut self, params: &Json) -> String {
        let folder = match params.get("workspaceFolders") {
            Some(Json::Array(all)) => all.first().and_then(|f| f.get("uri")),
            _ => params.get("rootUri"),
        };
        self.root = folder.and_then(Json::as_str).and_then(path_of);
        let least = params
            .get("initializationOptions")
            .and_then(|o| o.get("minimumSeverity"))
            .and_then(Json::as_str);
        if let Some(least) = least.and_then(Severity::parse) {
            self.least = least;
        }
        let can = |path: &[&str]| {
            let mut at = params.get("capabilities");
            for key in path {
                at = at.and_then(|a| a.get(key));
            }
            at
        };
        self.has_lenses = can(&["textDocument", "codeLens"]).is_some();
        self.has_versions = can(&["textDocument", "publishDiagnostics", "versionSupport"])
            == Some(&Json::Bool(true));
        self.in_bytes = match can(&["general", "positionEncodings"]) {
            Some(Json::Array(all)) => all.first().and_then(Json::as_str) == Some("utf-8"),
            _ => false,
        };
        let answers = if self.has_lenses {
            "\"codeLensProvider\":{\"resolveProvider\":false}"
        } else {
            "\"inlayHintProvider\":true"
        };
        format!(
            "{{\"capabilities\":{{\"positionEncoding\":\"{}\",\"textDocumentSync\":{{\"openClose\":true,\"change\":1,\"save\":true}},\"hoverProvider\":true,\"codeActionProvider\":{{\"codeActionKinds\":[\"quickfix\"]}},{answers}}},\"serverInfo\":{{\"name\":\"rattle-guard\",\"version\":\"{TOOL_VERSION}\"}}}}",
            if self.in_bytes { "utf-8" } else { "utf-16" }
        )
    }

    /// Whether to check again, after a message that expects no answer.
    fn notice(&mut self, method: &str, params: &Json) -> (bool, Option<String>) {
        let item = params.get("textDocument");
        let text = |json: Option<&Json>, key: &str| {
            json.and_then(|j| j.get(key))
                .and_then(Json::as_str)
                .map(str::to_string)
        };
        let Some(uri) = text(item, "uri") else {
            return (method == "workspace/didChangeWatchedFiles", None);
        };
        let version = match item.and_then(|i| i.get("version")) {
            Some(Json::Number(n)) => Some(n.clone()),
            _ => None,
        };
        match method {
            "textDocument/didOpen" => {
                let document = Document {
                    text: text(item, "text").unwrap_or_default(),
                    version,
                    path: path_of(&uri),
                };
                self.documents.insert(uri, document);
                (true, None)
            }
            "textDocument/didChange" => {
                let last = match params.get("contentChanges") {
                    Some(Json::Array(all)) => text(all.last(), "text"),
                    _ => None,
                };
                if let (Some(document), Some(last)) = (self.documents.get_mut(&uri), last) {
                    document.text = last;
                    document.version = version;
                }
                (true, None)
            }
            "textDocument/didClose" => {
                self.documents.remove(&uri);
                self.shown.remove(&uri);
                let clear = format!("{{\"uri\":{},\"diagnostics\":[]}}", quoted(&uri));
                (true, Some(note("textDocument/publishDiagnostics", &clear)))
            }
            "textDocument/didSave" => (true, None),
            _ => (false, None),
        }
    }

    fn answer(&mut self, id: &str, method: &str, params: &Json) -> String {
        let uri = params
            .get("textDocument")
            .and_then(|t| t.get("uri"))
            .and_then(Json::as_str)
            .unwrap_or("");
        let line = |at: Option<&Json>| match at.and_then(|a| a.get("line")) {
            Some(Json::Number(n)) => n.parse::<usize>().unwrap_or(0),
            _ => 0,
        };
        let result = match method {
            "initialize" => self.start(params),
            "shutdown" => {
                self.is_shut_down = true;
                "null".to_string()
            }
            "textDocument/codeLens" => self.lenses(uri),
            "textDocument/inlayHint" => {
                let range = params.get("range");
                let at = |key: &str| line(range.and_then(|r| r.get(key)));
                self.hints(uri, at("start"), at("end"))
            }
            "textDocument/codeAction" => {
                let range = params.get("range");
                let at = |key: &str| line(range.and_then(|r| r.get(key)));
                self.actions(uri, (at("start"), at("end")), params.get("context"))
            }
            "textDocument/hover" => self
                .hover(uri, line(params.get("position")))
                .unwrap_or_else(|| "null".to_string()),
            _ => {
                return format!(
                    "{{\"jsonrpc\":\"2.0\",\"id\":{id},\"error\":{{\"code\":-32601,\"message\":\"no such method\"}}}}"
                )
            }
        };
        format!("{{\"jsonrpc\":\"2.0\",\"id\":{id},\"result\":{result}}}")
    }
}

fn range(line: usize, start: usize, end: usize) -> String {
    format!(
        "{{\"start\":{{\"line\":{line},\"character\":{start}}},\"end\":{{\"line\":{line},\"character\":{end}}}}}"
    )
}

/// Text from a scanned file, safe to show, with its line breaks.
fn visible_lines(text: &str) -> String {
    text.lines().map(visible).collect::<Vec<_>>().join("\n")
}

fn note(method: &str, params: &str) -> String {
    format!("{{\"jsonrpc\":\"2.0\",\"method\":\"{method}\",\"params\":{params}}}")
}

/// One message, or `None` at the end or at something that isn't one.
fn read_message(input: &mut impl BufRead) -> Option<String> {
    let mut length = None;
    loop {
        let mut line = Vec::new();
        if input
            .by_ref()
            .take(8192)
            .read_until(b'\n', &mut line)
            .ok()?
            == 0
        {
            return None;
        }
        let line = String::from_utf8_lossy(&line);
        let line = line.trim();
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                length = value.trim().parse::<u64>().ok();
            }
        }
    }
    let length = length.filter(|n| *n <= MAX_MESSAGE)?;
    let mut body = Vec::new();
    input.by_ref().take(length).read_to_end(&mut body).ok()?;
    (body.len() as u64 == length).then(|| String::from_utf8_lossy(&body).into_owned())
}

fn send(message: &str) -> io::Result<()> {
    let mut out = io::stdout().lock();
    write!(out, "Content-Length: {}\r\n\r\n{message}", message.len())?;
    out.flush()
}

/// Serves until the editor says to stop. True if it did so properly.
pub fn serve() -> bool {
    let (sender, inbox) = channel();
    thread::spawn(move || {
        let mut input = io::stdin().lock();
        while let Some(message) = read_message(&mut input) {
            if sender.send(message).is_err() {
                return;
            }
        }
    });
    let mut server = Server::new();
    let mut is_stale = false;
    loop {
        let next = if is_stale {
            inbox.recv_timeout(PAUSE)
        } else {
            inbox.recv().map_err(|_| RecvTimeoutError::Disconnected)
        };
        let message = match next {
            Ok(message) => Json::parse(&message),
            Err(RecvTimeoutError::Timeout) => {
                is_stale = false;
                if server.show_all().is_err() {
                    return false;
                }
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => return server.is_shut_down,
        };
        let Some(message) = message else { continue };
        let Some(method) = message.get("method").and_then(Json::as_str) else {
            continue;
        };
        let none = Json::Object(Vec::new());
        let params = message.get("params").unwrap_or(&none);
        let id = match message.get("id") {
            Some(Json::String(s)) => Some(quoted(s)),
            Some(Json::Number(n)) => Some(n.clone()),
            _ => None,
        };
        let reply = if let Some(id) = id {
            // An answer has to be about the text as it is now.
            if is_stale && method.starts_with("textDocument/") {
                is_stale = false;
                if server.show_all().is_err() {
                    return false;
                }
            }
            Some(server.answer(&id, method, params))
        } else if method == "exit" {
            return server.is_shut_down;
        } else {
            let (changed, reply) = server.notice(method, params);
            is_stale |= changed;
            reply
        };
        if reply.is_some_and(|r| send(&r).is_err()) {
            return false;
        }
    }
}

impl Server {
    /// A definition in one file can change what a contract in another says, so
    /// this checks each file that is open.
    fn show_all(&mut self) -> io::Result<()> {
        let open: Vec<String> = self.documents.keys().cloned().collect();
        for uri in open {
            if let Some(message) = self.check(&uri) {
                send(&message)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_addresses() {
        let path = |uri| path_of(uri).map(|p| p.to_string_lossy().into_owned());
        #[cfg(not(windows))]
        assert_eq!(
            path("file:///a%20b/%C3%A9.rt").as_deref(),
            Some("/a b/é.rt")
        );
        #[cfg(windows)]
        assert_eq!(path("file:///c%3A/a/b.rt").as_deref(), Some("c:/a/b.rt"));
        assert_eq!(path("untitled:one"), None);
        assert_eq!(path("file://server/share/a.rt"), None);
        assert_eq!(path("file:///a%"), Some("/a%".into()));
    }

    #[test]
    fn reads_messages() {
        let read = |text: &str| read_message(&mut text.as_bytes());
        assert_eq!(read("Content-Length: 2\r\n\r\n{}x").as_deref(), Some("{}"));
        assert_eq!(
            read("content-length:3\nX: y\n\nabc").as_deref(),
            Some("abc")
        );
        for bad in [
            "",
            "Content-Length: 9\r\n\r\n{}",
            "\r\n{}",
            "Content-Length: 99999999999\r\n\r\n",
        ] {
            assert_eq!(read(bad), None, "{bad}");
        }
    }
}
