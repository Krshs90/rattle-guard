use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;

use crate::allow;
use crate::baseline::{fingerprint, Baseline};
use crate::bazel;
use crate::cdecl;
use crate::chain;
use crate::changes;
use crate::ci;
use crate::expr::{claims, eval_truth, is_redundant_unsigned_bound, split_conjuncts, Truth};
use crate::fields::Fields;
use crate::foreign;
use crate::git;
use crate::intent;
use crate::left_out;
use crate::lexer::{
    clean_antt, clean_bazel, clean_rt, find_clauses, find_word, is_ident_char, lex_antt, lex_bazel,
    lex_rt, parse_fns, unread, FnDecl, LineIndex,
};
use crate::lock;
use crate::macros;
use crate::model::{AuditReport, CrateMetrics, Finding, Severity, SeverityCounts};
use crate::own::{self, OwnRule};
use crate::passes::{self, specs_of};
use crate::prove::{Fact, Said};
use crate::refused;
use crate::review::TRUST_RULES;
use crate::rules::rule_by_id;
use crate::scoring::compute_score;
use crate::settings;
use crate::signoff::{self, Reviewed};
use crate::speaks;
use crate::specs::{crate_of, Specs};
use crate::stack;
use crate::supply;
use crate::tested;
use crate::traps;
use crate::tricks;

pub const TOOL_VERSION: &str = env!("CARGO_PKG_VERSION");

const SKIP_DIRS: &[&str] = &[".git", "node_modules", ".cargo", "__pycache__"];
const MAX_DEPTH: usize = 64;
const MAX_THREADS: usize = 8;
/// The stack of each thread that reads clauses. The parser recurses.
pub const STACK: usize = 64 * 1024 * 1024;
/// The rule for a file that wasn't read to its end.
pub const UNREAD: &str = "RG038";
const MAX_FILE_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Debug, Clone, Default)]
pub struct ScanOptions {
    pub ignore_prefixes: Vec<String>,
    pub disable_rules: Vec<String>,
    pub only_files: Option<HashSet<String>>,
    pub diff_base: Option<String>,
    /// With `diff_base`, leave out findings that the base already had.
    pub new_only: bool,
    pub baseline: Option<Baseline>,
    /// What AnTT proved of the contracts here, if it was asked.
    pub facts: Option<Vec<Fact>>,
    /// Rules that the project made for itself.
    pub own_rules: Vec<OwnRule>,
    /// Files and folders whose contracts only a person may change.
    pub locked: Vec<String>,
    /// The settings file that the scan was told to use, from the folder that it looks at.
    pub settings: Option<String>,
    /// The contracts that someone approved, if the project keeps a list.
    pub reviewed: Option<Reviewed>,
    /// Wrong answers that the project's contracts have to refuse.
    pub refused: Option<Arc<refused::Refused>>,
    /// Code that somebody else sent. What it says of itself has no say, and no folder is left out.
    pub is_from_stranger: bool,
}

impl ScanOptions {
    pub fn is_ignored(&self, rel: &str) -> bool {
        self.ignore_prefixes.iter().any(|pref| {
            let norm = pref.trim_end_matches('/').replace('\\', "/");
            let norm = norm.trim_start_matches("./");
            !norm.is_empty() && (rel == norm || rel.starts_with(&format!("{norm}/")))
        })
    }
}

pub fn scan_path_with_options(target: &Path, opts: &ScanOptions) -> io::Result<AuditReport> {
    if !target.exists() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("path not found: {}", target.display()),
        ));
    }

    let mut found = Found::default();
    let base_dir = if target.is_dir() {
        collect_files(target, 0, opts.is_from_stranger, &mut found)?;
        target.to_path_buf()
    } else {
        let meta = fs::symlink_metadata(target)?;
        if meta.file_type().is_symlink() {
            found.skip(target, "it's a symbolic link");
        } else if meta.len() > MAX_FILE_BYTES {
            found.skip(target, "it's larger than 16 MB");
        } else {
            found.files.push(target.to_path_buf());
        }
        target
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
    };
    found.files.sort();

    let mut metrics = CrateMetrics::default();
    let mut findings = Vec::new();
    let mut notes = Vec::new();
    let merge_base = opts
        .diff_base
        .as_deref()
        .map(|base| git::merge_base(&base_dir, base));

    let is_wanted = |rel: &str| {
        opts.only_files
            .as_ref()
            .is_none_or(|only| only.contains(rel))
    };

    let context = passes::context(target, opts)?;
    let mut ignored = 0usize;
    let mut wanted = Vec::new();
    for path in &found.files {
        let rel = display_relative(&base_dir, path);
        let Some(kind) = SourceKind::of(path) else {
            continue;
        };
        if opts.is_ignored(&rel) {
            ignored += 1;
        } else if is_wanted(&rel) {
            wanted.push((path, rel, kind));
        }
    }
    // A file with another name still has the contracts that it had.
    let gone = merge_base.as_ref().map_or_else(Vec::new, |base| {
        git::gone_files(&base_dir, base, |rel| {
            is_scanned(Path::new(rel)) && !opts.is_ignored(rel)
        })
    });
    // All at once, as one call of git for each file takes minutes in a large project.
    let before = merge_base.as_ref().map_or_else(BTreeMap::new, |base| {
        let paths: Vec<&str> = wanted.iter().map(|w| w.1.as_str()).collect();
        git::files_at(&base_dir, base, &paths)
    });
    let each = in_parallel(&wanted, |(path, rel, kind)| -> io::Result<_> {
        let kind = *kind;
        let read;
        let content = match context.files.get(rel) {
            Some(text) => text,
            None => {
                read = read_text_lossy(path)?;
                &read
            }
        };
        let mut metrics = CrateMetrics::default();
        let mut findings = Vec::new();
        let allows = if opts.is_from_stranger {
            Vec::new()
        } else {
            allow::read(rel, content)
        };
        let specs = specs_of(&context.specs, rel);
        analyze(kind, rel, content, specs, &mut metrics, &mut findings);
        findings.extend(own::check(
            rel,
            content,
            &opts.own_rules,
            specs.is_some_and(|s| s.is_total),
        ));
        if is_test_path(rel) {
            metrics = metrics.sizes();
        }

        let old = before.get(rel).cloned();
        let mut renamed = None;
        let (old, is_new_file) = match old {
            Some(old) => (old, false),
            None => match same_file(&gone, rel, content) {
                Some((was, old)) => {
                    renamed = Some(was.to_string());
                    (old.to_string(), false)
                }
                // Everything here is new, but a contract may come from elsewhere.
                None => (String::new(), true),
            },
        };
        let more = if merge_base.is_some() {
            allow::added(&allow::read(rel, &old), &allows)
        } else {
            Vec::new()
        };
        let allows = (allows, more);
        if is_new_file && (merge_base.is_none() || kind != SourceKind::Rt) {
            return Ok((metrics, findings, Strays::default(), allows));
        }
        let mut strays = Strays::default();
        if opts.new_only && !is_new_file {
            let mut before = Vec::new();
            let specs = specs_of(&context.old_specs, rel);
            let ignored = &mut CrateMetrics::default();
            analyze(kind, rel, &old, specs, ignored, &mut before);
            before.extend(own::check(
                rel,
                &old,
                &opts.own_rules,
                specs.is_some_and(|s| s.is_total),
            ));
            let mut known = Baseline::from_findings(&before);
            // It is new that nobody knows what this change does to such a file.
            let (was, is) = (functions_of(&old), functions_of(content));
            // One with another name now, by what it takes and gives.
            let gone: HashMap<&str, &str> = {
                let now: HashSet<&str> = is.iter().map(|f| f.2.as_str()).collect();
                was.iter()
                    .map(|f| (f.2.as_str(), f.3.as_str()))
                    .filter(|f| !now.contains(f.0))
                    .collect()
            };
            let had: HashSet<&str> = was.iter().map(|f| f.2.as_str()).collect();
            let mut holes: Vec<(String, String)> = before
                .iter()
                .filter(|f| f.rule_id == "RG006")
                .map(|f| (fingerprint(f), name_at(&was, f.line)))
                .collect();
            findings.retain(|f| {
                // One that was finished gives no other function the right to a hole.
                if f.rule_id == "RG006" && kind == SourceKind::Rt {
                    let (print, name) = (fingerprint(f), name_at(&is, f.line));
                    let shape = is
                        .iter()
                        .find(|f| f.2 == name && !had.contains(name.as_str()))
                        .map(|f| f.3.as_str());
                    let at = holes
                        .iter()
                        .position(|h| h.0 == print && h.1 == name)
                        .or_else(|| {
                            holes.iter().position(|h| {
                                h.0 == print
                                    && shape.is_some()
                                    && gone.get(h.1.as_str()).copied() == shape
                            })
                        });
                    return at.map(|at| holes.swap_remove(at)).is_none();
                }
                f.rule_id == UNREAD || !known.take(&fingerprint(f))
            });
            // A finding about a whole function is the same one when its contract is laid out anew.
            let mut same: Vec<_> = before
                .iter()
                .filter(|f| known.take(&fingerprint(f)) && names_a_function(f))
                .map(|f| (f.rule_id, f.message.clone()))
                .collect();
            findings.retain(|f| {
                let at = same
                    .iter()
                    .position(|(rule, said)| *rule == f.rule_id && *said == f.message);
                at.map(|at| same.swap_remove(at)).is_none()
            });
        }
        match kind {
            SourceKind::Rt => {
                check_constant_changes(rel, &old, content, &mut findings);
                foreign::compare(rel, &old, content, &mut findings);
                check_crate_marks(rel, &old, content, &mut findings);
                let old = changes::shared_contracts(&old);
                let new = changes::shared_contracts(content);
                let lines: Vec<&str> = content.lines().collect();
                let (pairs, gone, came) = changes::pair(&old, &new);
                for (i, j) in pairs {
                    changes::check(
                        rel,
                        (&old[i], &new[j]),
                        &lines,
                        &context.opened,
                        &mut findings,
                    );
                }
                strays = Strays::pick(old, new, &gone, &came);
            }
            SourceKind::Antt => check_spec_changes(rel, &old, content, &mut findings),
            SourceKind::Bazel => {
                check_target_changes(&old, content, &mut findings);
                supply::compare(rel, &old, content, &mut findings);
                left_out::compare(rel, &old, content, &mut findings);
                if old != *content && !rel.ends_with(".bazelrc") {
                    strays.build = Some((old, content.to_string()));
                }
            }
            SourceKind::Setup => supply::compare(rel, &old, content, &mut findings),
            SourceKind::VerdictAxioms => {}
        }
        strays.renamed = renamed;
        Ok((metrics, findings, strays, allows))
    });
    let mut strays = Vec::new();
    let mut allows = Vec::new();
    for (one, (_, rel, _)) in each.into_iter().zip(&wanted) {
        let (more, mut new, stray, accepted) = one?;
        allows.push((rel.as_str(), accepted));
        metrics.add(&more);
        findings.append(&mut new);
        strays.push((rel.as_str(), stray));
    }
    if !gone.is_empty() || strays.iter().any(|(_, s)| !s.gone.is_empty()) {
        // Files that went away for good, whose functions may be elsewhere now.
        let renamed: HashSet<String> = strays
            .iter()
            .filter_map(|(_, s)| s.renamed.clone())
            .collect();
        for (rel, raw) in &gone {
            if rel.ends_with(".rt") && !renamed.contains(rel) {
                strays.push(("", Strays::gone(changes::shared_contracts(raw))));
            }
        }
        check_moved(&strays, &context.files, &context.opened, &mut findings);
    }

    findings.retain(|f| f.rule_id != "RG039" || !limits_main(&context.files, crate_of(&f.file)));
    if let Some(base) = &merge_base {
        let locks = lock::Locks::around(&base_dir, &opts.locked, base);
        let mut edits: Vec<(&str, String, String)> = Vec::new();
        for (path, rel, _) in wanted.iter().filter(|w| locks.has(&w.1)) {
            if let Some(old) = git::file_at(&base_dir, base, rel) {
                edits.push((rel, old, read_text_lossy(path)?));
            }
        }
        let is_gone = |g: &&(String, String)| locks.has(&g.0);
        edits.extend(
            gone.iter()
                .filter(is_gone)
                .map(|(rel, old)| (rel.as_str(), old.clone(), String::new())),
        );
        for (rel, old, new) in &edits {
            for (line, says) in lock::compare(rel, old, new) {
                let shown = new.lines().nth(line - 1).unwrap_or("");
                push_finding(&mut findings, "RG068", rel, line, 1, shown, says);
            }
        }
    }
    if opts.own_rules.iter().any(|r| r.min_strength.is_some()) {
        check_strengths(target, opts, &mut findings)?;
    }
    if let (Some(base), true) = (&merge_base, target.is_dir()) {
        let weaker = ci::check(&base_dir, base, opts);
        // One line of CI needs one finding.
        findings.retain(|f| {
            f.rule_id != "RG051"
                || !weaker
                    .iter()
                    .any(|w| (&w.file, w.line) == (&f.file, f.line))
        });
        findings.extend(weaker);
        let read: Vec<&str> = context.files.keys().map(String::as_str).collect();
        left_out::check(&base_dir, base, &read, &mut findings);
        let builds: Vec<(&str, &str, &str)> = strays
            .iter()
            .filter_map(|(rel, s)| s.build.as_ref().map(|(old, new)| (*rel, &**old, &**new)))
            .collect();
        left_out::check_gone(&builds, &read, &mut findings);
        let lost = gone
            .iter()
            .filter(|(rel, _)| SourceKind::of(Path::new(rel)) == Some(SourceKind::Bazel))
            .filter(|(rel, _)| !rel.ends_with(".bazelrc"));
        let mut edits = builds;
        edits.extend(lost.map(|(rel, old)| (rel.as_str(), old.as_str(), "")));
        if edits
            .iter()
            .any(|(rel, old, _)| !bazel::roots(rel, old).is_empty())
        {
            let mut now = Vec::new();
            for path in &found.files {
                if SourceKind::of(path) == Some(SourceKind::Bazel) {
                    now.push((display_relative(&base_dir, path), read_text_lossy(path)?));
                }
            }
            let now: Vec<(&str, &str)> = now.iter().map(|(f, t)| (&**f, &**t)).collect();
            left_out::check_crates(&edits, &now, &context.files, &mut findings);
        }
        tested::check(&edits_of(&context, &gone, is_wanted), &mut findings);
        // One target that no build sees any more needs one finding.
        let hidden: Vec<(String, usize, String)> = findings
            .iter()
            .filter(|f| f.rule_id == "RG050")
            .filter_map(|f| {
                Some((
                    f.file.clone(),
                    f.line,
                    f.message.split('`').nth(1)?.to_string(),
                ))
            })
            .collect();
        findings.retain(|f| {
            f.rule_id != "RG035"
                || !hidden.iter().any(|(file, line, name)| {
                    *file == f.file
                        && (*line == f.line || f.message.starts_with(&format!("`{name}` ")))
                })
        });
    }
    let changed: Vec<(String, usize)> = findings
        .iter()
        .filter(|f| f.rule_id == "RG052")
        .map(|f| (f.file.clone(), f.line))
        .collect();
    if merge_base.is_none() && target.is_dir() {
        let read: Vec<&str> = context.files.keys().map(String::as_str).collect();
        left_out::hidden(target, &read, &mut findings);
    }
    let rattle = context
        .files
        .iter()
        .filter(|(rel, _)| rel.ends_with(".rt") && !is_test_path(rel));
    for m in cdecl::check(
        rattle.map(|(rel, raw)| (rel.as_str(), raw.as_str())),
        &c_files(target, &context.files, opts),
    ) {
        // What the base had too is no news.
        let is_new = !opts.new_only || changed.contains(&(m.file.clone(), m.line));
        if is_new && is_wanted(&m.file) {
            let shown = context.files[&m.file].lines().nth(m.line - 1).unwrap_or("");
            push_finding(&mut findings, "RG056", &m.file, m.line, 1, shown, m.message);
        }
    }
    if let Some(reviewed) = &opts.reviewed {
        findings.extend(signoff::check(target, opts, reviewed)?);
    } else if let (Some(base), true) = (&merge_base, target.is_dir()) {
        if git::file_at(&base_dir, base, signoff::FILE).is_some_and(|t| !t.trim().is_empty()) {
            push_finding(
                &mut findings,
                "RG041",
                signoff::FILE,
                1,
                1,
                "",
                "This change takes out the list of approved contracts, so nothing says any more when one of them changes.".to_string(),
            );
        }
    }
    if let Some(refused) = &opts.refused {
        findings.extend(refused::check(target, opts, refused)?);
    }
    if let Some(facts) = &opts.facts {
        add_facts(facts, &context.files, &mut findings);
    }

    // Whoever follows the advice to write a better contract shouldn't be told off for it.
    for f in &mut findings {
        if f.rule_id == "RG022"
            && f.message.contains("rewrote part of its `ensures`")
            && context.tighter.contains(&(f.file.clone(), f.line))
        {
            f.severity = Severity::Low;
            f.message = f.message.replace(
                "Check that the new clause isn't weaker.",
                "It looks stronger: each input tried has one answer now, and the old contract allowed that answer too.",
            );
        }
    }

    // A contract can mean something else without a change to its own file.
    // One that says something else, and not less, is left to RG028.
    let is_weaker = |o: &&passes::Opened| o.before == o.after && o.is_weaker;
    for o in context.opened.iter().filter(is_weaker) {
        push_finding(
            &mut findings,
            "RG015",
            &o.file,
            o.line,
            1,
            "",
            format!(
                "A definition or constant that `{}` cites changed, and its contract says less now. For example, {}",
                o.name,
                o.sentence()
            ),
        );
    }

    let scanned = fs::canonicalize(&base_dir)?;
    for (path, why) in &found.skipped {
        // A folder of tools or settings isn't read when it's no link either.
        let is_all = opts.is_from_stranger;
        if !is_all
            && path
                .file_name()
                .is_some_and(|n| SKIP_DIRS.iter().any(|d| n == *d))
        {
            continue;
        }
        // A link to something else in this scan hides nothing.
        let is_covered = fs::canonicalize(path).is_ok_and(|real| {
            let is_link = fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink());
            is_link
                && target.is_dir()
                && real.strip_prefix(&scanned).is_ok_and(|inner| {
                    !inner.components().any(|c| {
                        let part = c.as_os_str().to_string_lossy();
                        SKIP_DIRS.contains(&part.as_ref()) || part == "target"
                    }) && !opts.is_ignored(&inner.to_string_lossy().replace('\\', "/"))
                        && fs::metadata(&real).is_ok_and(|m| {
                            m.is_dir()
                                || SourceKind::of(&real).is_some() && m.len() <= MAX_FILE_BYTES
                        })
                })
        });
        if is_covered {
            continue;
        }
        let rel = display_relative(&base_dir, path);
        if !opts.is_ignored(&rel) && is_wanted(&rel) {
            push_finding(
                &mut findings,
                "RG023",
                &rel,
                1,
                1,
                "",
                format!("This path wasn't scanned, since {why}. A build may still use it."),
            );
        }
    }

    let is_off = |rule: &str| {
        opts.disable_rules
            .iter()
            .any(|d| d.eq_ignore_ascii_case(rule))
    };
    for (rel, (all, _)) in &allows {
        let is_whole = merge_base.is_none();
        for (line, message) in allow::apply(rel, all, &mut findings, is_off, is_whole) {
            push_finding(&mut findings, "RG012", rel, line, 1, "", message);
        }
    }
    let accepted = findings.iter().filter(|f| f.allowed.is_some()).count();
    if accepted > 0 {
        notes.push(format!(
            "{accepted} finding(s) are allowed by a comment that says why. They stop no build, and count in the score as before."
        ));
    }
    if ignored > 0 {
        notes.push(format!(
            "The settings leave out {ignored} file(s): {}.",
            opts.ignore_prefixes.join(", ")
        ));
    }
    if !opts.disable_rules.is_empty() {
        let before = findings.len();
        findings.retain(|f| !is_off(f.rule_id));
        notes.push(format!(
            "The settings turn off {}, which hid {} finding(s).",
            opts.disable_rules.join(", "),
            before - findings.len()
        ));
    }
    if let Some(baseline) = &opts.baseline {
        let mut known = baseline.clone();
        let before = findings.len();
        findings.retain(|f| !known.take(&fingerprint(f)));
        notes.push(format!(
            "The baseline hid {} known finding(s). {} of its entries matched nothing.",
            before - findings.len(),
            known.len()
        ));
    }
    if let Some(ref base_ref) = merge_base {
        // A change can't quietly turn the audit down for itself.
        for (rel, (_, more)) in &allows {
            for a in more {
                push_finding(
                    &mut findings,
                    "RG029",
                    rel,
                    a.line,
                    1,
                    "",
                    format!(
                        "This change accepts {} here, for this reason: {}. Check that a person agrees.",
                        a.rules.join(", "),
                        a.reason.trim_end_matches('.')
                    ),
                );
                if let Some(f) = findings.last_mut() {
                    f.severity = Severity::Medium;
                }
            }
        }
        let other = opts
            .settings
            .as_deref()
            .filter(|f| *f != crate::config::FILE);
        let all = [crate::config::FILE, signoff::FILE, refused::FILE];
        for settings in all.into_iter().chain(other) {
            let old = git::file_at(&base_dir, base_ref, settings);
            if !base_dir.join(settings).is_file() {
                // RG041 has the list of approved contracts.
                if settings != signoff::FILE && old.is_some_and(|o| !o.trim().is_empty()) {
                    push_finding(
                        &mut findings,
                        "RG029",
                        settings,
                        1,
                        1,
                        "",
                        "This change takes out this file, and with it what the audit was told to look at.".to_string(),
                    );
                }
                continue;
            }
            if !is_wanted(settings) && Some(settings) != other {
                continue;
            }
            if Some(settings) == other
                && old.as_deref() == read_text_lossy(&base_dir.join(settings)).ok().as_deref()
            {
                continue;
            }
            if settings == refused::FILE {
                // More of them is what everyone wants. One that is gone may have been in the way.
                let now = read_text_lossy(&base_dir.join(settings)).unwrap_or_default();
                let now: HashSet<&str> = now.lines().map(str::trim).collect();
                let gone = old
                    .iter()
                    .flat_map(|o| o.lines())
                    .map(str::trim)
                    .filter(|l| !l.is_empty() && !l.starts_with('#') && !now.contains(l));
                let gone: Vec<&str> = gone.collect();
                if let Some(first) = gone.first() {
                    push_finding(
                        &mut findings,
                        "RG029",
                        settings,
                        1,
                        1,
                        "",
                        format!("This change takes {} wrong answer(s) off the list that contracts have to refuse, such as `{first}`.", gone.len()),
                    );
                }
                continue;
            }
            push_finding(
                &mut findings,
                "RG029",
                settings,
                1,
                1,
                "",
                match old {
                    Some(_) if settings == signoff::FILE => {
                        "This change edits the list of approved contracts, so check who made it."
                            .to_string()
                    }
                    Some(_) => "This change edits the audit's own settings.".to_string(),
                    None => "This change adds settings for the audit.".to_string(),
                },
            );
            // To approve a contract is an everyday change.
            if settings == signoff::FILE {
                if let Some(f) = findings.last_mut() {
                    f.severity = Severity::Low;
                }
            }
        }
    }

    findings.sort_by(|a, b| {
        // What wasn't read comes before anything that was.
        b.is_unread()
            .cmp(&a.is_unread())
            .then_with(|| b.severity.cmp(&a.severity))
            .then_with(|| b.sure().cmp(&a.sure()))
            .then_with(|| a.file.cmp(&b.file))
            .then_with(|| a.line.cmp(&b.line))
            .then_with(|| a.rule_id.cmp(b.rule_id))
    });

    if metrics.foreign_files > 0 {
        notes.push(format!(
            "{} file(s) that end in `.rt` are Lean or a web template, not Rattle, and weren't read.",
            metrics.foreign_files
        ));
    }
    let counts = SeverityCounts::from_findings(&findings);
    let score = compute_score(&findings, &metrics);

    Ok(AuditReport {
        target: target.display().to_string(),
        tool_version: TOOL_VERSION,
        scored: score.scored,
        trust_score: score.trust_score,
        grade: score.grade,
        tcb_status: score.tcb_status,
        counts,
        metrics,
        findings,
        notes,
        fixes: BTreeMap::new(),
        repo_prefix: if opts.is_from_stranger {
            String::new()
        } else {
            git::prefix(&base_dir)
        },
    })
}

/// The contracts that refuse less than a rule of the project's own asks for.
fn check_strengths(
    target: &Path,
    opts: &ScanOptions,
    findings: &mut Vec<Finding>,
) -> io::Result<()> {
    let now = ScanOptions {
        diff_base: None,
        ..opts.clone()
    };
    let found = passes::run(target, &now)?;
    for (entry, refuses) in crate::strength::of(&found).numbers() {
        let mine = |r: &&OwnRule| r.is_about(&entry.file) && r.has_function(&entry.name);
        for rule in opts.own_rules.iter().filter(mine) {
            let Some(least) = rule.min_strength.filter(|least| refuses < *least) else {
                continue;
            };
            let why = format!(
                "The contract of `{}` refuses {refuses} of 100 wrong answers, and this asks for {least}.",
                entry.name
            );
            findings.push(rule.finding(&entry.file, entry.line, 1, "", &why));
        }
    }
    Ok(())
}

/// Contracts without a partner in the other version of their file.
#[derive(Default)]
struct Strays {
    /// What its file was called, if that is another one now.
    renamed: Option<String>,
    /// A build file before and after the change.
    build: Option<(String, String)>,
    gone: Vec<changes::Shared>,
    came: Vec<changes::Shared>,
}

impl Strays {
    fn gone(gone: Vec<changes::Shared>) -> Self {
        Strays {
            gone,
            ..Strays::default()
        }
    }

    fn pick(
        old: Vec<changes::Shared>,
        new: Vec<changes::Shared>,
        gone: &[usize],
        came: &[usize],
    ) -> Self {
        let at = |all: Vec<changes::Shared>, places: &[usize]| {
            all.into_iter()
                .enumerate()
                .filter(|(i, _)| places.contains(i))
                .map(|(_, one)| one)
                .collect()
        };
        Strays {
            gone: at(old, gone),
            came: at(new, came),
            renamed: None,
            build: None,
        }
    }
}

/// The Rattle files that a change touches, before and after.
fn edits_of(
    context: &passes::Context,
    gone: &[(String, String)],
    is_wanted: impl Fn(&str) -> bool,
) -> Vec<tested::Edit> {
    let edit = |file: &str, old: &str, new: &str| tested::Edit {
        file: file.to_string(),
        old: old.to_string(),
        new: new.to_string(),
    };
    let mut out: Vec<tested::Edit> = context
        .files
        .iter()
        .filter(|(rel, _)| rel.ends_with(".rt") && is_wanted(rel))
        .filter_map(|(rel, new)| {
            let old = context.old_files.get(rel).map_or("", String::as_str);
            (old != new).then(|| edit(rel, old, new))
        })
        .collect();
    let left = gone.iter().filter(|(rel, _)| rel.ends_with(".rt"));
    out.extend(left.map(|(rel, old)| edit(rel, old, "")));
    out
}

/// Compares a function that left a file with the one of its name and types
/// that turned up in another, if there is only one of each.
fn check_moved(
    strays: &[(&str, Strays)],
    files: &BTreeMap<String, String>,
    opened: &[passes::Opened],
    findings: &mut Vec<Finding>,
) {
    let gone: Vec<_> = strays.iter().flat_map(|(_, s)| &s.gone).collect();
    let came: Vec<_> = strays
        .iter()
        .flat_map(|(rel, s)| s.came.iter().map(move |c| (*rel, c)))
        .collect();
    let mut bodies: HashMap<&str, usize> = HashMap::new();
    for old in &gone {
        *bodies.entry(old.body()).or_default() += 1;
    }
    let mut by_name: HashMap<&str, Vec<_>> = HashMap::new();
    let mut by_body: HashMap<&str, Vec<_>> = HashMap::new();
    for (rel, new) in came {
        by_name.entry(new.name()).or_default().push((rel, new));
        by_body.entry(new.body()).or_default().push((rel, new));
    }
    let shown =
        |rel: &str| -> Vec<&str> { files.get(rel).map_or("", String::as_str).lines().collect() };
    for old in gone.iter().filter(|o| o.has_contract()) {
        let Some(new) = by_name.get(old.name()) else {
            // The same code under a new name still has the contract that it had.
            let same = by_body.get(old.body()).map_or(&[][..], Vec::as_slice);
            let mut fits = same.iter().filter(|(_, n)| old.is_renamed(n));
            let is_only = bodies.get(old.body()) == Some(&1);
            if let (Some((rel, new)), None, true) = (fits.next(), fits.next(), is_only) {
                changes::check(rel, (old, new), &shown(rel), opened, findings);
            }
            continue;
        };
        let mut fits = new.iter().filter(|(_, n)| old.looks_like(n));
        let (Some((rel, new)), None) = (fits.next(), fits.next()) else {
            continue;
        };
        if gone.iter().filter(|o| o.looks_like(old)).count() != 1 {
            continue;
        }
        changes::check(rel, (old, new), &shown(rel), opened, findings);
    }
}

/// What a new file was before, if one that went away has most of its lines.
fn same_file<'a>(
    gone: &'a [(String, String)],
    rel: &str,
    content: &str,
) -> Option<(&'a str, &'a str)> {
    let kind = |rel: &str| Path::new(rel).extension().map(|e| e.to_os_string());
    if !gone.iter().any(|(old, _)| kind(old) == kind(rel)) {
        return None;
    }
    let lines = |text: &str| -> HashSet<u64> {
        text.lines()
            .map(str::trim)
            .filter(|l| l.len() > 3)
            .map(|l| {
                let mut hasher = std::collections::hash_map::DefaultHasher::new();
                std::hash::Hash::hash(l, &mut hasher);
                std::hash::Hasher::finish(&hasher)
            })
            .collect()
    };
    let new = lines(content);
    gone.iter()
        .filter(|(old, _)| kind(old) == kind(rel))
        .filter_map(|(path, text)| {
            let old = lines(text);
            let both = old.intersection(&new).count();
            (both * 2 > old.len().max(new.len()) || text == content).then_some((both, path, text))
        })
        .max_by_key(|(both, ..)| *both)
        .map(|(_, path, text)| (path.as_str(), text.as_str()))
}

/// Runs `work` on each item, on several threads, and gives the results in order.
pub fn in_parallel<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let cores = thread::available_parallelism().map_or(1, |n| n.get());
    let next = AtomicUsize::new(0);
    let run = || {
        let mut done = Vec::new();
        while let Some((at, item)) = {
            let at = next.fetch_add(1, Ordering::Relaxed);
            items.get(at).map(|item| (at, item))
        } {
            done.push((at, work(item)));
        }
        done
    };
    let mut all = thread::scope(|scope| {
        let others: Vec<_> = (1..cores.min(MAX_THREADS).min(items.len()))
            .map_while(|_| {
                // As much as the main thread has, for a long clause.
                let builder = thread::Builder::new().stack_size(STACK);
                builder.spawn_scoped(scope, run).ok()
            })
            .collect();
        let mut all = run();
        for other in others {
            match other.join() {
                Ok(done) => all.extend(done),
                Err(panic) => std::panic::resume_unwind(panic),
            }
        }
        all
    });
    all.sort_by_key(|(at, _)| *at);
    all.into_iter().map(|(_, result)| result).collect()
}

/// The sources that a scan with these options reads, as (path, name in reports).
pub fn source_files(target: &Path, opts: &ScanOptions) -> io::Result<Vec<(PathBuf, String)>> {
    let mut found = Found::default();
    if target.is_dir() {
        collect_files(target, 0, opts.is_from_stranger, &mut found)?;
    } else {
        found.files.push(target.to_path_buf());
    }
    found.files.sort();
    let base = if target.is_dir() {
        target
    } else {
        target.parent().unwrap_or(target)
    };
    Ok(found
        .files
        .into_iter()
        .map(|p| {
            let rel = display_relative(base, &p);
            (p, rel)
        })
        .filter(|(_, rel)| !opts.is_ignored(rel))
        .collect())
}

/// Windows writes a full path as `\\?\C:\..`, which many programs can't start in.
pub fn plain(path: PathBuf) -> PathBuf {
    match path.to_str().and_then(|p| p.strip_prefix(r"\\?\")) {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => PathBuf::from(rest),
        _ => path,
    }
}

pub fn read_text_lossy(path: &Path) -> io::Result<String> {
    let bytes = fs::read(path)?;
    Ok(String::from_utf8(bytes)
        .unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned()))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SourceKind {
    Rt,
    Antt,
    Bazel,
    VerdictAxioms,
    /// What chooses the compiler and Bazel, as `supply` reads it.
    Setup,
}

impl SourceKind {
    fn of(path: &Path) -> Option<Self> {
        let name = path.file_name()?.to_string_lossy();
        let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
        match ext {
            "rt" => Some(Self::Rt),
            "antt" => Some(Self::Antt),
            "bzl" => Some(Self::Bazel),
            _ if name == "BUILD.bazel" || name == "BUILD" || name.ends_with(".bazelrc") => {
                Some(Self::Bazel)
            }
            _ if name.ends_with(".verdict.axioms") => Some(Self::VerdictAxioms),
            _ if supply::is_read(path) => Some(Self::Setup),
            _ => None,
        }
    }
}

/// Each function of a file: its first line, its last one, its name, and who can call it with what.
fn functions_of(raw: &str) -> Vec<(usize, usize, String, String)> {
    let chars: Vec<char> = clean_rt(raw).chars().collect();
    let lines = LineIndex::new(&chars);
    parse_fns(&chars)
        .into_iter()
        .map(|f| {
            let end = if chars.get(f.header_end) == Some(&'{') {
                crate::fields::close(&chars, f.header_end).unwrap_or(f.header_end)
            } else {
                f.header_end
            };
            let end = end.min(chars.len().saturating_sub(1));
            let shape: String = format!("{} {}{:?}", f.is_pub, f.params, f.return_type)
                .split_whitespace()
                .collect();
            (lines.locate(f.offset).0, lines.locate(end).0, f.name, shape)
        })
        .collect()
}

/// The name of the innermost function that a line is in.
fn name_at(all: &[(usize, usize, String, String)], line: usize) -> String {
    all.iter()
        .filter(|f| f.0 <= line && line <= f.1)
        .min_by_key(|f| f.1 - f.0)
        .map_or_else(String::new, |f| f.2.clone())
}

/// Whether a scan reads this file.
pub fn is_scanned(path: &Path) -> bool {
    SourceKind::of(path).is_some()
        || path
            .file_name()
            .is_some_and(|n| n == "rattle-guard.toml" || n == signoff::FILE || n == refused::FILE)
}

/// What a test path leaves as serious as elsewhere: what a change does, and what
/// the scan itself can't see.
const SAME_IN_TESTS: [&str; 6] = ["RG015", "RG022", "RG023", "RG024", "RG028", "RG029"];

/// Whether a file that ends in `.rt` is Lean or a web template, going by how it starts. No Rattle
/// file can start like this, since it wouldn't compile, so none can hide here.
fn is_foreign(raw: &str) -> bool {
    const FIRST: [&str; 17] = [
        "abbrev",
        "axiom",
        "def",
        "import",
        "inductive",
        "instance",
        "lemma",
        "namespace",
        "noncomputable",
        "open",
        "private",
        "section",
        "set_option",
        "structure",
        "theorem",
        "universe",
        "variable",
    ];
    let text = raw.trim_start_matches([' ', '\t', '\r', '\n']);
    if ["/-", "--", "@["].iter().any(|s| text.starts_with(s)) {
        return true;
    }
    if let Some(tag) = text.strip_prefix('<') {
        return tag.starts_with(|c: char| c.is_ascii_alphabetic() || c == '!' || c == '?');
    }
    let end = text.find([' ', '\n', '\r']).unwrap_or(0);
    FIRST.contains(&&text[..end])
}

/// The findings of one file, or `None` if it is none that this reads.
pub fn check_text(file: &str, raw: &str, specs: Option<&Specs>) -> Option<Vec<Finding>> {
    let mut findings = Vec::new();
    let kind = SourceKind::of(Path::new(file))?;
    analyze(
        kind,
        file,
        raw,
        specs,
        &mut CrateMetrics::default(),
        &mut findings,
    );
    Some(findings)
}

fn analyze(
    kind: SourceKind,
    file: &str,
    raw: &str,
    specs: Option<&Specs>,
    metrics: &mut CrateMetrics,
    findings: &mut Vec<Finding>,
) {
    if matches!(kind, SourceKind::Rt) && is_foreign(raw) {
        metrics.foreign_files += 1;
        return;
    }
    let from = findings.len();
    match kind {
        SourceKind::Rt => {
            analyze_rt(file, raw, specs, metrics, findings);
            let none = Specs::default();
            let clean = clean_rt(raw);
            let never_panics = file_is_total(&clean)
                || clean
                    .lines()
                    .any(|l| l.trim().starts_with("#![never_panics]"))
                || specs.is_some_and(|s| s.never_panics);
            let known = intent::check(file, raw, specs.unwrap_or(&none), never_panics, findings);
            metrics.promised += known.of;
            metrics.decided += known.known;
        }
        SourceKind::Antt => analyze_antt(file, raw, specs, metrics, findings),
        SourceKind::Bazel => analyze_bazel(file, raw, metrics, findings),
        SourceKind::VerdictAxioms => analyze_verdict_axioms(file, raw, metrics, findings),
        SourceKind::Setup => supply::check(file, raw, metrics, findings),
    }
    let is_code = match kind {
        SourceKind::VerdictAxioms => false,
        SourceKind::Setup => supply::is_starlark(file),
        _ => true,
    };
    // A script can have such text to test itself with.
    if is_code || file.ends_with(".yml") || file.ends_with(".yaml") {
        check_speaks(file, raw, findings);
    }
    if is_code {
        check_hidden_text(kind, file, raw, findings);
        check_unread(kind, file, raw, findings);
    }
    // A task for the reader has its holes on purpose.
    if is_task(file) {
        for f in findings[from..].iter_mut().filter(|f| f.rule_id == "RG006") {
            f.severity = Severity::Info;
        }
    }
    // Nobody relies on what a test promises, and a parser's tests are often
    // broken on purpose. These stay in the report, and count for nothing.
    if is_test_path(file) {
        for f in &mut findings[from..] {
            if !SAME_IN_TESTS.contains(&f.rule_id) {
                f.severity = Severity::Info;
            }
        }
    }
}

/// What a change to one file makes weaker, from its two versions alone. This
/// reads no other file, so it can look at commits that aren't checked out.
pub fn compare_versions(file: &str, old: &str, new: &str) -> Vec<Finding> {
    let Some(kind) = SourceKind::of(Path::new(file)) else {
        return Vec::new();
    };
    let mut findings = Vec::new();
    if kind == SourceKind::Rt {
        if is_foreign(old) || is_foreign(new) {
            return findings;
        }
        let none = Specs::default();
        let opened = passes::compare_files(file, (old, &none), (new, &none));
        let (before, after) = (
            changes::shared_contracts(old),
            changes::shared_contracts(new),
        );
        let lines: Vec<&str> = new.lines().collect();
        for (i, j) in changes::pair(&before, &after).0 {
            changes::check(
                file,
                (&before[i], &after[j]),
                &lines,
                &opened,
                &mut findings,
            );
        }
        check_constant_changes(file, old, new, &mut findings);
        foreign::compare(file, old, new, &mut findings);
        check_crate_marks(file, old, new, &mut findings);
    }
    let of = |text: &str| {
        let mut found = Vec::new();
        analyze(
            kind,
            file,
            text,
            None,
            &mut CrateMetrics::default(),
            &mut found,
        );
        found.retain(|f| {
            TRUST_RULES.contains(&f.rule_id) || matches!(f.rule_id, "RG006" | "RG045" | "RG046")
        });
        found
    };
    let mut known = Baseline::from_findings(&of(old));
    let mut added = of(new);
    added.retain(|f| !known.take(&fingerprint(f)));
    findings.append(&mut added);
    match kind {
        SourceKind::Antt => check_spec_changes(file, old, new, &mut findings),
        SourceKind::Bazel => {
            check_target_changes(old, new, &mut findings);
            supply::compare(file, old, new, &mut findings);
            left_out::compare(file, old, new, &mut findings);
        }
        SourceKind::Setup => supply::compare(file, old, new, &mut findings),
        _ => {}
    }
    findings
}

/// A test may well have no proofs. But one that had them and loses them in this
/// change counts in full.
fn check_target_changes(old: &str, new: &str, findings: &mut [Finding]) {
    let lines = bazel::newly_weak(old, new);
    for f in findings.iter_mut().filter(|f| lines.contains(&f.line)) {
        if f.rule_id == "RG012" {
            let def = rule_by_id(if f.message.contains("`unproved") {
                "RG019"
            } else {
                "RG003"
            });
            f.rule_id = def.id;
            f.title = def.title;
            f.category = def.category;
            f.remediation = def.remediation;
            f.message = "This change turns off proofs that the target had.".to_string();
        }
        f.severity = rule_by_id(f.rule_id).severity;
    }
}

/// A file that wasn't read to its end can hide anything, so it has no score.
fn check_unread(kind: SourceKind, file: &str, raw: &str, findings: &mut Vec<Finding>) {
    // The lines of a `.bazelrc` are options for a shell, with no brackets to pair.
    if file.ends_with(".bazelrc") {
        return;
    }
    let (clean, open) = match kind {
        SourceKind::Rt => lex_rt(raw),
        SourceKind::Antt => lex_antt(raw),
        _ => lex_bazel(raw, true),
    };
    let Some((at, why)) = unread(open, &clean) else {
        return;
    };
    let before = raw.chars().take(at).filter(|c| *c == '\n').count();
    let start = raw
        .chars()
        .take(at)
        .collect::<Vec<_>>()
        .iter()
        .rposition(|c| *c == '\n')
        .map_or(0, |n| n + 1);
    let line = raw.lines().nth(before).unwrap_or("");
    push_finding(
        findings,
        UNREAD,
        file,
        before + 1,
        at - start + 1,
        line,
        why,
    );
}

#[derive(Default)]
struct Found {
    files: Vec<PathBuf>,
    /// Sources that a build could read and this scan doesn't, with the reason.
    skipped: Vec<(PathBuf, &'static str)>,
}

impl Found {
    fn skip(&mut self, path: &Path, why: &'static str) {
        self.skipped.push((path.to_path_buf(), why));
    }
}

/// Folders that hold tools' output. `target` counts only if Cargo made it.
pub fn is_output_dir(path: &Path, name: &str) -> bool {
    SKIP_DIRS.contains(&name) || (name == "target" && path.join("CACHEDIR.TAG").is_file())
}

fn collect_files(dir: &Path, depth: usize, is_all: bool, out: &mut Found) -> io::Result<()> {
    if depth > MAX_DEPTH {
        out.skip(dir, "it's nested too deeply");
        return Ok(());
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let path = entry.path();
        let file_name = entry.file_name();
        let name = file_name.to_string_lossy();

        if file_type.is_symlink() {
            // Bazel's own `bazel-bin` and the like are links too.
            let is_source = match fs::metadata(&path) {
                Ok(meta) if meta.is_dir() => is_all || !name.starts_with("bazel-"),
                Ok(_) => SourceKind::of(&path).is_some(),
                Err(_) => false,
            };
            if is_source {
                out.skip(&path, "it's a symbolic link");
            }
        } else if file_type.is_dir() {
            if is_all || !is_output_dir(&path, &name) {
                collect_files(&path, depth + 1, is_all, out)?;
            }
        } else if file_type.is_file() && SourceKind::of(&path).is_some() {
            if entry.metadata()?.len() > MAX_FILE_BYTES {
                out.skip(&path, "it's larger than 16 MB");
            } else {
                out.files.push(path);
            }
        }
    }
    Ok(())
}

/// Characters that change how text looks without changing what a reader sees.
pub fn hidden_char(ch: char) -> Option<&'static str> {
    match ch {
        '\u{202A}'..='\u{202E}'
        | '\u{2066}'..='\u{2069}'
        | '\u{061C}'
        | '\u{200E}'
        | '\u{200F}' => Some("a text-direction mark"),
        '\u{200B}'..='\u{200D}' | '\u{2060}' | '\u{FEFF}' | '\u{00AD}' => {
            Some("an invisible character")
        }
        '\u{E0000}'..='\u{E007F}' => Some("an invisible tag"),
        _ => None,
    }
}

/// Whether a byte here can start one of those, or a Cyrillic letter.
fn may_hide(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut all = bytes.iter().enumerate().filter(|(_, b)| **b >= 0xC2);
    all.any(|(i, b)| match b {
        0xC2 => bytes[i + 1] == 0xAD,
        0xE2 => bytes[i + 1] <= 0x81,
        b => matches!(b, 0xD0..=0xD4 | 0xD8 | 0xEF | 0xF3),
    })
}

fn is_cyrillic(ch: char) -> bool {
    matches!(ch, '\u{0400}'..='\u{052F}')
}

/// What looks like the start of an AnTT comment, and starts none.
const DASHES: [&str; 2] = ["\t-- ", "\u{a0}-- "];

fn check_speaks(file: &str, raw: &str, findings: &mut Vec<Finding>) {
    for (line, message) in speaks::check(raw) {
        let shown = raw.lines().nth(line - 1).unwrap_or("");
        push_finding(findings, "RG066", file, line, 1, shown, message);
    }
}

fn check_hidden_text(kind: SourceKind, file: &str, raw: &str, findings: &mut Vec<Finding>) {
    let raw = raw.strip_prefix('\u{FEFF}').unwrap_or(raw);
    if !(may_hide(raw)
        && raw
            .chars()
            .any(|c| hidden_char(c).is_some() || is_cyrillic(c)))
        && !DASHES.iter().any(|d| raw.contains(d))
    {
        return;
    }
    let clean = match kind {
        SourceKind::Rt => clean_rt(raw),
        SourceKind::Antt => clean_antt(raw),
        _ => clean_bazel(raw, true),
    };
    for (i, (line, code)) in raw.lines().zip(clean.lines()).enumerate() {
        // A direction mark can disguise code from inside a comment. The others
        // matter only in code: an emoji in a string or a comment may hold one.
        let hidden = line
            .chars()
            .find_map(|c| hidden_char(c).filter(|what| what.ends_with("mark")))
            .or_else(|| code.chars().find_map(hidden_char));
        let message = if let Some(what) = hidden {
            format!("This line has {what}, so it may not say what it shows.")
        } else if let Some(word) = code
            .split(|c| !is_ident_char(c))
            .find(|w| w.chars().any(is_cyrillic) && w.chars().any(|c| c.is_ascii_alphabetic()))
        {
            format!("The name `{word}` mixes Latin and Cyrillic letters, so it can pass for another name.")
        } else if DASHES.iter().any(|d| code.contains(d)) {
            "This `--` comes after a tab or a no-break space, so it starts no comment, and what follows it is code.".to_string()
        } else {
            continue;
        };
        push_finding(findings, "RG024", file, i + 1, 1, line, message);
    }
}

pub fn display_relative(base: &Path, full: &Path) -> String {
    let rel = full.strip_prefix(base).unwrap_or(full);
    let s = rel.to_string_lossy().replace('\\', "/");
    if s.is_empty() {
        full.file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| full.to_string_lossy().replace('\\', "/"))
    } else {
        s
    }
}

/// As much of a line as a finding holds. A file can be one line of many megabytes, with
/// thousands of findings.
const MAX_SNIPPET: usize = 2000;

pub fn push_finding(
    findings: &mut Vec<Finding>,
    rule_id: &'static str,
    file: &str,
    line: usize,
    column: usize,
    snippet: &str,
    message: String,
) {
    let def = rule_by_id(rule_id);
    findings.push(Finding {
        rule_id: def.id,
        severity: def.severity,
        category: def.category,
        title: def.title,
        file: file.to_string(),
        line,
        column,
        snippet: snippet.trim().chars().take(MAX_SNIPPET).collect(),
        message,
        remediation: def.remediation,
        count: 1,
        proved: None,
        allowed: None,
    });
}

/// Marks the findings that AnTT proved, and adds what it proved and no rule saw.
fn add_facts(
    facts: &[Fact],
    files: &std::collections::BTreeMap<String, String>,
    findings: &mut Vec<Finding>,
) {
    // Each of these says that a clause leaves every answer open.
    const VACUOUS: [&str; 3] = ["RG001", "RG014", "RG016"];
    for f in findings.iter_mut() {
        if VACUOUS.contains(&f.rule_id) || f.rule_id == "RG002" {
            f.proved = Some(false);
        }
    }
    for fact in facts {
        let rules: &[&str] = match fact.said {
            Said::AnyAnswer { .. } => &VACUOUS,
            Said::NoCall => &["RG002"],
            Said::NoAnswer => &["RG040"],
        };
        let mut is_known = false;
        for f in findings.iter_mut().filter(|f| f.file == fact.file) {
            if rules.contains(&f.rule_id) && fact.lines.contains(&f.line) {
                f.proved = Some(true);
                is_known = true;
            }
        }
        // One clause that says nothing does no harm beside one that says it all, and
        // nobody outside relies on a private function.
        if is_known || matches!(fact.said, Said::AnyAnswer { is_new: false }) {
            continue;
        }
        let (rule, message) = match fact.said {
            Said::AnyAnswer { .. } => (
                "RG001",
                format!(
                    "The contract of `{}` lets it return any answer, whatever the input.",
                    fact.name
                ),
            ),
            Said::NoCall => (
                "RG002",
                format!(
                    "No call meets `requires` of `{}`, so its proof says nothing.",
                    fact.name
                ),
            ),
            Said::NoAnswer => (
                "RG040",
                format!(
                    "No answer ever meets the contract of `{}`, so it can only loop or panic.",
                    fact.name
                ),
            ),
        };
        let line = *fact.lines.start();
        let text = files.get(&fact.file).and_then(|t| t.lines().nth(line - 1));
        let text = text.unwrap_or_default();
        let column = text.chars().take_while(|c| c.is_whitespace()).count() + 1;
        push_finding(findings, rule, &fact.file, line, column, text, message);
        if let Some(last) = findings.last_mut() {
            last.proved = Some(true);
            if is_test_path(&fact.file) {
                last.severity = Severity::Info;
            }
        }
    }
}

pub fn unsigned_type_max(ty: &str) -> Option<Option<u128>> {
    match ty.trim() {
        "u8" => Some(Some(u8::MAX as u128)),
        "u16" => Some(Some(u16::MAX as u128)),
        "u32" => Some(Some(u32::MAX as u128)),
        "u64" => Some(Some(u64::MAX as u128)),
        "u128" => Some(Some(u128::MAX)),
        "usize" => Some(None),
        _ => None,
    }
}

type UnsignedVars = Vec<(String, Option<u128>)>;

pub fn split_top_level_commas(s: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0usize;
    let mut depth = 0i32;
    for (i, ch) in s.char_indices() {
        match ch {
            '(' | '[' | '{' | '<' => depth += 1,
            ')' | ']' | '}' | '>' => depth = (depth - 1).max(0),
            ',' if depth == 0 => {
                parts.push(&s[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&s[start..]);
    parts
}

/// The parameters, and `result`, whose types are unsigned integers.
pub fn unsigned_vars(decl: &FnDecl) -> UnsignedVars {
    let mut vars = Vec::new();
    for param in split_top_level_commas(&decl.params) {
        let Some((lhs, rhs)) = param.split_once(':') else {
            continue;
        };
        let name = lhs.trim().trim_start_matches("mut ").trim();
        let ty = rhs.trim().trim_start_matches('&');
        if let (false, Some(max)) = (name.is_empty(), unsigned_type_max(ty)) {
            vars.push((name.to_string(), max));
        }
    }
    if let Some(max) = decl.return_type.as_deref().and_then(unsigned_type_max) {
        vars.push(("result".to_string(), max));
    }
    vars
}

/// Whether a clause always or never holds. One that only says what the type of
/// `result` does is left to RG016.
fn clause_truth(body: &str, vars: &UnsignedVars) -> Truth {
    let result = vars.iter().find(|(name, _)| name == "result");
    if result.is_some_and(|(_, max)| is_redundant_unsigned_bound(body, "result", *max)) {
        return Truth::Unknown;
    }
    eval_truth(body, vars)
}

/// The parameters that a function may change through `&mut`.
fn mut_params(decl: &FnDecl) -> Vec<String> {
    split_top_level_commas(&decl.params)
        .into_iter()
        .filter_map(|param| {
            let param = param.trim();
            let (name, ty) = match param.split_once(':') {
                Some((name, ty)) => (name.trim().trim_start_matches("mut ").trim(), ty.trim()),
                None => ("self", param),
            };
            let ty = ty.strip_prefix('&')?.trim_start();
            // `&'a mut T`
            let ty = match ty.strip_prefix('\'') {
                Some(rest) => rest.trim_start_matches(is_ident_char).trim_start(),
                None => ty,
            };
            let is_mut = ty
                .strip_prefix("mut")
                .is_some_and(|r| !r.starts_with(is_ident_char));
            let is_name =
                !name.is_empty() && !name.starts_with('_') && name.chars().all(is_ident_char);
            // `&mut F` for a type parameter is most often a closure to call.
            let is_closure = ty
                .strip_prefix("mut")
                .is_some_and(|t| t.trim().chars().count() == 1);
            (is_mut && is_name && !is_closure).then(|| name.to_string())
        })
        .collect()
}

/// Whether a clause says something of a `&mut` after the call: `x.new`, or `x`
/// as a whole, which has both of its values.
fn mentions_new(body: &str, param: &str) -> bool {
    let mut from = 0;
    while let Some(pos) = find_word(&body[from..], param) {
        from += pos + param.len();
        let before = body[..from - param.len()].chars().next_back();
        if before != Some('.') && !body[from..].starts_with(".old") {
            return true;
        }
    }
    false
}

/// `result ≡ x` where both are the same kind of cell.
fn opaque_equality(decl: &FnDecl) -> Option<(&'static str, String)> {
    let cell = opaque_type(decl.return_type.as_deref()?)?;
    let params = split_top_level_commas(&decl.params);
    decl.bodies("ensures")
        .iter()
        .flat_map(|c| split_conjuncts(&c.body))
        .find_map(|c| {
            let other = c
                .strip_prefix("result ≡ ")
                .or_else(|| c.strip_suffix(" ≡ result"))?;
            let is_cell = params.iter().any(|p| {
                p.split_once(':')
                    .is_some_and(|(name, ty)| name.trim() == other && opaque_type(ty) == Some(cell))
            });
            is_cell.then(|| (cell, other.to_string()))
        })
}

/// A type whose content clauses can't see, so equality says little about it.
pub fn opaque_type(ty: &str) -> Option<&'static str> {
    [
        "Cell",
        "RefCell",
        "OnceCell",
        "Mutex",
        "RwLock",
        "OnceLock",
        "LazyCell",
        "LazyLock",
        "TakeOnce",
        "Weak",
        "Waker",
        "AtomicBool",
        "AtomicU8",
        "AtomicU16",
        "AtomicU32",
        "AtomicU64",
        "AtomicUsize",
        "AtomicI32",
        "AtomicI64",
        "AtomicPtr",
        "MaybeUninit",
    ]
    .into_iter()
    .find(|t| find_word(ty, t).is_some())
    // Any two C function pointers are equal in a clause.
    .or_else(|| {
        let at = find_word(ty, "extern")?;
        find_word(&ty[at..], "fn").map(|_| "extern fn")
    })
}

pub fn file_is_total(clean: &str) -> bool {
    clean.contains("#![total]") && clean.lines().any(|l| l.trim().starts_with("#![total]"))
}

/// `#![total]` in a crate's root promises for each of its files that every call
/// ends without a panic, so one line can take that from all of them.
fn check_crate_marks(file: &str, old: &str, new: &str, findings: &mut Vec<Finding>) {
    let marks = |raw: &str| {
        let clean = clean_rt(raw);
        let is_total = file_is_total(&clean);
        let has_never = |l: &str| l.trim().starts_with("#![never_panics]");
        (is_total, is_total || clean.lines().any(has_never))
    };
    let (was, is) = (marks(old), marks(new));
    let lost = match (was, is) {
        ((true, _), (false, true)) => "`#![total]`, so its functions needn't end any more",
        ((true, _), (false, false)) => "`#![total]`, so its functions may panic or never end",
        ((false, true), (_, false)) => "`#![never_panics]`, so its functions may panic",
        _ => return,
    };
    // A file with nothing left has nothing to promise.
    if new.trim().is_empty() {
        return;
    }
    let message = format!("This change takes {lost}. If this is the crate's root, that goes for each file of the crate.");
    push_finding(
        findings,
        "RG015",
        file,
        1,
        1,
        new.lines().next().unwrap_or(""),
        message,
    );
}

fn pins_result(conjunct: &str) -> bool {
    find_word(conjunct, "result").is_some() && (conjunct.contains('≡') || conjunct.contains("=="))
}

/// Top-level definitions, as (name, line, text without comments). The text has
/// a line for the type and one for each equation.
pub fn spec_definitions(raw: &str) -> Vec<(String, usize, String)> {
    let clean = clean_antt(raw);
    let mut defs: Vec<(String, usize, String)> = Vec::new();
    let mut current: Option<usize> = None;
    for (i, line) in clean.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        if !line.starts_with(char::is_whitespace) {
            let name = line.split_whitespace().find(|w| {
                !matches!(
                    *w,
                    "pub" | "abbrev" | "axiom" | "opaque" | "instance" | "record" | "data"
                )
            });
            current = match name {
                None | Some("from" | "import" | "mod" | "infix" | "infixl" | "infixr" | "open") => {
                    None
                }
                Some(name) => Some(defs.iter().position(|d| d.0 == name).unwrap_or_else(|| {
                    defs.push((name.to_string(), i + 1, String::new()));
                    defs.len() - 1
                })),
            };
        }
        if let Some(at) = current {
            if !line.starts_with(char::is_whitespace) && !defs[at].2.is_empty() {
                defs[at].2.push('\n');
            }
            for word in line.split_whitespace() {
                defs[at].2.push_str(word);
                defs[at].2.push(' ');
            }
        }
    }
    defs
}

fn names_a_function(f: &Finding) -> bool {
    f.message.contains("unction `") || f.message.contains("ontract of `")
}

/// What a definition says, equation by equation, whatever the brackets and
/// order of the claims in each. One with a `=` of its own inside stays whole.
fn says(text: &str) -> Vec<Vec<String>> {
    let one = |equation: &str| match equation.split(" = ").collect::<Vec<_>>().as_slice() {
        [head, body] => {
            let mut parts: Vec<String> = claims(body).into_iter().map(|(key, _)| key).collect();
            parts.sort();
            parts.push(head.to_string());
            parts
        }
        _ => vec![equation.trim().to_string()],
    };
    text.lines().map(one).collect()
}

fn check_spec_changes(file: &str, old_raw: &str, new_raw: &str, findings: &mut Vec<Finding>) {
    if supply::is_table(file) {
        supply::compare(file, old_raw, new_raw, findings);
        return;
    }
    if !file.split('/').any(|seg| seg == "specs") {
        check_other_definitions(file, old_raw, new_raw, findings);
        return;
    }
    let old: HashMap<_, _> = spec_definitions(old_raw)
        .into_iter()
        .map(|(name, _, text)| (name, says(&text)))
        .collect();
    let lines: Vec<&str> = new_raw.lines().collect();
    for (name, line, text) in spec_definitions(new_raw) {
        if old.get(&name).is_some_and(|before| *before != says(&text)) {
            push_finding(
                findings,
                "RG028",
                file,
                line,
                1,
                lines.get(line - 1).copied().unwrap_or(""),
                format!("Spec `{name}` has a new definition, so each contract that cites it means something else, with no edit to that contract."),
            );
        }
    }
}

/// Outside of `specs/`, most definitions only help a proof, and change a lot. But
/// one that now holds for everything makes each statement that uses it say less.
/// And a statement about `main-guarantee` is what a program claims as a whole.
fn check_other_definitions(file: &str, old_raw: &str, new_raw: &str, findings: &mut Vec<Finding>) {
    let old: HashMap<_, _> = spec_definitions(old_raw)
        .into_iter()
        .map(|(name, _, text)| (name, text))
        .collect();
    let lines: Vec<&str> = new_raw.lines().collect();
    let bodies = |text: &str| -> Vec<bool> {
        text.lines()
            .filter_map(|l| l.split_once(" = "))
            .map(|(_, body)| matches!(body.trim(), "⊤" | "Unit" | "Unit {0}"))
            .collect()
    };
    let empty = |text: &str| bodies(text).into_iter().filter(|is| *is).count();
    for (name, line, text) in spec_definitions(new_raw) {
        let Some(before) = old.get(&name).filter(|before| **before != text) else {
            continue;
        };
        let message = if empty(&text) > empty(before) {
            format!("`{name}` now holds for everything, or for one more case, so each statement that uses it says less.")
        } else if text
            .lines()
            .next()
            .is_some_and(|head| head.contains("-guarantee"))
            && text.lines().next() != before.lines().next()
        {
            format!("`{name}` states what the program guarantees, and it says something else now.")
        } else {
            continue;
        };
        push_finding(
            findings,
            "RG028",
            file,
            line,
            1,
            lines.get(line - 1).copied().unwrap_or(""),
            message,
        );
    }
}

/// `const NAME: T = value;` items, as (name, line, raw text).
pub fn constants(raw: &str) -> Vec<(String, usize, String)> {
    let mut out = Vec::new();
    if !raw.contains("const") {
        return out;
    }
    let raw_chars: Vec<char> = raw.chars().collect();
    let clean = clean_rt(raw);
    let chars: Vec<char> = clean.chars().collect();
    let lines = LineIndex::new(&chars);
    let mut start = 0usize;
    for line in clean.split_inclusive('\n') {
        let at = start;
        start += line.chars().count();
        let Some(col) = find_word(line, "const") else {
            continue;
        };
        let Some((name, _)) = line[col + 5..].split_once(':') else {
            continue;
        };
        let name = name.trim();
        if name.is_empty() || !name.chars().all(is_ident_char) {
            continue;
        }
        let end = chars[at..]
            .iter()
            .position(|c| *c == ';')
            .map_or(chars.len(), |p| at + p);
        let text: String = raw_chars[at..end].iter().collect();
        out.push((
            name.to_string(),
            lines.locate(at).0,
            text.split_whitespace().collect::<Vec<_>>().join(" "),
        ));
    }
    out
}

fn check_constant_changes(file: &str, old_raw: &str, new_raw: &str, findings: &mut Vec<Finding>) {
    let old: HashMap<_, _> = constants(old_raw)
        .into_iter()
        .map(|(name, _, text)| (name, text))
        .collect();
    let changed: Vec<_> = constants(new_raw)
        .into_iter()
        .filter(|(name, _, text)| old.get(name).is_some_and(|before| before != text))
        .collect();
    if changed.is_empty() {
        return;
    }
    let clean: Vec<char> = clean_rt(new_raw).chars().collect();
    let clauses = find_clauses(&clean);
    let lines: Vec<&str> = new_raw.lines().collect();
    for (name, line, _) in changed {
        let cited = format!("types.{name}");
        if clauses.iter().any(|c| find_word(&c.body, &cited).is_some()) {
            push_finding(
                findings,
                "RG028",
                file,
                line,
                1,
                lines.get(line - 1).copied().unwrap_or(""),
                format!("Constant `{name}` has a new value, and contracts cite it as `{cited}`, so they now claim something else."),
            );
        }
    }
}

/// The patterns in a clause: what follows `let` up to `=`, and each case of an
/// `elim` up to its `↦`.
fn patterns(body: &str) -> Vec<(bool, &str)> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(pos) = find_word(&body[from..], "let") {
        let start = from + pos + 3;
        let end = body[start..].find(" =").map_or(body.len(), |e| start + e);
        out.push((true, body[start..end].trim()));
        from = end;
    }
    for (pos, _) in body.match_indices('↦') {
        // Back to the `[` or `|` before it. A list in the pattern has its own `[`.
        let mut depth = 0;
        let start = body[..pos].char_indices().rev().find(|(_, c)| match c {
            ']' => {
                depth += 1;
                false
            }
            '[' if depth > 0 => {
                depth -= 1;
                false
            }
            '[' | '|' | '↦' => depth == 0,
            _ => false,
        });
        let start = start.map_or(0, |(at, c)| at + c.len_utf8());
        out.push((false, body[start..pos].trim()));
    }
    out
}

/// A name in a pattern that reads like a test and is only a variable.
fn disguised_variable(body: &str) -> Option<String> {
    patterns(body).into_iter().find_map(|(is_let, pattern)| {
        let spaced = pattern.replace(['(', ')', ',', '[', ']'], " ");
        spaced.split_whitespace().find_map(|word| {
            let joined = word.contains('∷') && word.chars().count() > 1
                || word.split_once('+').is_some_and(|(a, b)| {
                    a.starts_with(|c: char| c.is_alphabetic()) && !b.is_empty()
                });
            let path = is_let && word.contains("::");
            (joined || path).then(|| word.to_string())
        })
    })
}

/// A `spec` of this form takes the place of the crate's `#![total]`.
fn spec_is_partial(decl: &FnDecl) -> bool {
    decl.bodies("spec").iter().any(|c| {
        let body = c.body.trim();
        find_word(body, "partial").is_some() && body.ends_with("requires run ensures")
    })
}

/// A parameter's name that a clause binds again, so that it no longer means the
/// parameter, or a variant that is matched behind a reference.
fn rebound_name(decl: &FnDecl, body: &str) -> Option<(String, bool)> {
    let params: Vec<&str> = split_top_level_commas(&decl.params)
        .into_iter()
        .filter_map(|p| p.split_once(':'))
        .map(|(name, _)| name.trim().trim_start_matches("mut ").trim())
        .collect();
    let by_reference = decl.return_type.as_deref().is_some_and(|t| t.contains('&'));
    let shown = body.split_whitespace().collect::<Vec<_>>().join(" ");
    patterns(body).into_iter().find_map(|(is_let, pattern)| {
        let spaced = pattern.replace(['(', ')', ','], " ");
        let words: Vec<&str> = spaced.split_whitespace().collect();
        // After a colon there is a type, as in `let n : ℕ = ..`.
        let names = words.split(|w| *w == ":").next().unwrap_or(&[]);
        // `elim x [ Some x ↦ .. ]` takes `x` apart, and names its content after it.
        let takes_apart = |w: &str| {
            !is_let
                && ["", ".now", ".old"]
                    .iter()
                    .any(|end| shown.contains(&format!("elim {w}{end} [")))
        };
        let again = names
            .iter()
            .find(|w| (params.contains(w) && !takes_apart(w)) || (is_let && **w == "result"));
        let variant = words.windows(2).find(|pair| {
            by_reference && matches!(pair[0], "Some" | "Ok" | "Err") && pair[1].contains("::")
        });
        let is_used = |w: &str| {
            // Both are parts of one text.
            let end = pattern.as_ptr() as usize - body.as_ptr() as usize + pattern.len();
            !is_let && find_word(arm(&body[end..]), w).is_some()
        };
        again
            .map(|w| (w.to_string(), is_used(w)))
            .or(variant.map(|pair| (pair[1].to_string(), false)))
    })
}

/// What an arm says, from its `↦` to the next `|` or the end of the `elim`.
fn arm(text: &str) -> &str {
    let mut depth = 0i32;
    let end = text.char_indices().find(|(_, c)| {
        let ends = depth == 0 && matches!(c, '|' | ']' | ')');
        depth += i32::from(matches!(c, '[' | '(')) - i32::from(matches!(c, ']' | ')'));
        ends
    });
    end.map_or(text, |(at, _)| &text[..at])
}

/// The patterns of each `elim .. [ A ↦ .. | B ↦ .. ]`, by the `elim` they are in.
fn elim_patterns(body: &str) -> Vec<Vec<&str>> {
    let mut out = Vec::new();
    // For each open bracket: whether it holds cases, where one starts, and those read.
    let mut open: Vec<(bool, Option<usize>, Vec<&str>)> = Vec::new();
    let mut is_elim = false;
    for (at, c) in body.char_indices() {
        if c == 'e'
            && body[at..].starts_with("elim")
            && !body[at + 4..].starts_with(is_ident_char)
            && !ends_in_name(&body[..at])
        {
            is_elim = true;
        }
        let next = at + c.len_utf8();
        match c {
            '(' | '[' => {
                let has_cases = c == '[' && std::mem::take(&mut is_elim);
                open.push((has_cases, has_cases.then_some(next), Vec::new()));
            }
            ')' | ']' => {
                if let Some((true, _, cases)) = open.pop() {
                    out.push(cases);
                }
            }
            '|' => {
                if let Some((true, start, _)) = open.last_mut() {
                    *start = Some(next);
                }
            }
            '↦' => {
                if let Some((true, start, cases)) = open.last_mut() {
                    if let Some(start) = start.take() {
                        cases.push(body[start..at].trim());
                    }
                }
            }
            _ => {}
        }
    }
    out
}

fn ends_in_name(text: &str) -> bool {
    text.chars().next_back().is_some_and(is_ident_char)
}

/// A capitalized name in a later case that is no constructor of the type that
/// the other cases are of, as in `[ Some n ↦ .. | Nome ↦ .. ]`.
/// With it come the constructors that have no case yet.
pub fn wrong_constructor(body: &str) -> Option<(String, Vec<&'static str>)> {
    elim_patterns(body).into_iter().find_map(|cases| {
        let heads = || cases.iter().filter_map(|c| c.split_whitespace().next());
        let known = [["Some", "None"], ["Ok", "Err"]]
            .into_iter()
            .find(|names| heads().any(|h| names.contains(&h)))?;
        let wrong = cases.iter().skip(1).find(|c| {
            c.starts_with(|c: char| c.is_ascii_uppercase())
                && c.chars().all(is_ident_char)
                && !known.contains(c)
        })?;
        let missing = known.into_iter().filter(|k| !heads().any(|h| h == *k));
        Some(((*wrong).to_string(), missing.collect()))
    })
}

/// A parameter's name that "for some" binds again, as in `(x : ℕ) × ..`. The
/// claim is then of some `x`, and not of the one given. "For every", as in
/// `(x : ℕ) → ..`, only says more.
fn quantified_again(decl: &FnDecl, body: &str) -> Option<(String, bool)> {
    let params = param_names(decl);
    // One pass, with the binder that each open bracket starts with.
    let mut open: Vec<Option<&str>> = Vec::new();
    for (at, c) in body.char_indices() {
        if c == '(' {
            let inside = &body[at + 1..];
            let end = inside.find(|c: char| !(is_ident_char(c) || c == ' '));
            let names = end
                .filter(|e| inside[*e..].starts_with(':'))
                .map(|e| &inside[..e]);
            open.push(names.and_then(|names| {
                let mut names = names.split_whitespace();
                names.find(|n| params.iter().any(|p| p == n))
            }));
        } else if c == ')' {
            if let Some(Some(name)) = open.pop() {
                let rest = &body[at + 1..];
                if rest.trim_start().starts_with('×') {
                    return Some((name.to_string(), find_word(rest, name).is_some()));
                }
            }
        }
    }
    None
}

fn param_names(decl: &FnDecl) -> Vec<String> {
    split_top_level_commas(&decl.params)
        .into_iter()
        .filter(|p| !p.trim().is_empty())
        .map(|p| match p.split_once(':') {
            Some((name, _)) => name.trim().trim_start_matches("mut ").trim().to_string(),
            None => "self".to_string(),
        })
        .collect()
}

/// `x.new` in a `requires`, for an `x` that the function may change. It is the
/// value after the call, so a caller can't meet it, and the body may assume it.
fn asks_for_later(decl: &FnDecl, body: &str) -> Option<String> {
    let plain = body.replace(['(', ')'], " ");
    let words: Vec<&str> = plain.split_whitespace().collect();
    mut_params(decl).into_iter().find(|p| {
        let whole = format!("{p}.new");
        words.iter().enumerate().any(|(i, w)| {
            let is_new = w
                .strip_prefix(whole.as_str())
                .is_some_and(|r| !r.starts_with(is_ident_char));
            // `(x).new`, once its brackets are gone.
            is_new
                || (w == p
                    && words
                        .get(i + 1)
                        .is_some_and(|n| *n == ".new" || n.starts_with(".new.")))
        })
    })
}

/// Whether the result is described, and never by any of what the function takes.
fn ignores_input(decl: &FnDecl, clauses: &[&crate::lexer::Clause]) -> bool {
    let names = param_names(decl);
    !names.is_empty()
        && !names.iter().all(|n| n.starts_with('_'))
        && !decl.has_mut_param()
        && !decl.has("spec")
        && clauses.iter().all(|c| {
            !c.io
                && find_word(&c.body, "result").is_some()
                && !split_conjuncts(&c.body).iter().any(|c| pins_result(c))
                && !names.iter().any(|n| find_word(&c.body, n).is_some())
        })
}

/// `Some Color::Red`, of an `Option<&Color>`. A variant's name only tests the
/// enum itself, and binds a variable where the value is a reference to one.
fn variant_of_reference(decl: &FnDecl, body: &str) -> Option<String> {
    if !decl.return_type.as_deref()?.contains("<&") {
        return None;
    }
    let at = body.find("result ≡ ")? + "result ≡ ".len();
    let mut words = body[at..].split_whitespace();
    let (ctor, arg) = (words.next()?, words.next()?);
    let is_variant = arg.contains("::") && arg.starts_with(|c: char| c.is_ascii_uppercase());
    (matches!(ctor, "Some" | "Ok" | "Err") && is_variant)
        .then(|| format!("{ctor} {}", arg.trim_matches(['(', ')', ','])))
}

/// The name of a constant of this file in a pattern, where it is only a new
/// variable, and whether that case uses it.
fn constant_in_pattern<'a>(constants: &HashSet<String>, body: &'a str) -> Option<(&'a str, bool)> {
    patterns(body).into_iter().find_map(|(is_let, pattern)| {
        let name = pattern
            // After a colon there is a type, as in `let n : ℕ = ..`.
            .split(':')
            .next()
            .unwrap_or_default()
            .split(|c: char| !is_ident_char(c) && !matches!(c, '.' | '-'))
            .find(|w| *w != "_" && constants.contains(*w))?;
        // Both are parts of one text.
        let end = pattern.as_ptr() as usize - body.as_ptr() as usize + pattern.len();
        let is_used = is_let || find_word(arm(&body[end..]), name).is_some();
        Some((name, is_used))
    })
}

/// A pattern that binds a variable where it looks like a constant. See
/// "Contracts that mislead" in Rattle's THREAT_MODEL_DETAILS.md.
fn misleading_pattern(body: &str) -> Option<String> {
    let spaced = body.replace(['(', ')', ','], " ");
    let words: Vec<&str> = spaced.split_whitespace().collect();
    words.windows(2).find_map(|pair| {
        let (ctor, arg) = (pair[0], pair[1]);
        if !matches!(ctor, "Some" | "Ok" | "Err") {
            return None;
        }
        let digits = arg.trim_start_matches('-');
        let signed = arg.starts_with('-') && digits.starts_with(|c: char| c.is_ascii_digit());
        let suffixed = digits.starts_with(|c: char| c.is_ascii_digit())
            && [
                "u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64", "i128",
                "isize",
            ]
            .iter()
            .any(|t| digits.ends_with(t));
        let quoted = arg.starts_with('\'');
        let constant = arg.len() > 1
            && arg.starts_with(|c: char| c.is_ascii_uppercase())
            && arg
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
        (signed || suffixed || quoted || constant).then(|| {
            if quoted {
                format!("{ctor} '…'")
            } else {
                format!("{ctor} {arg}")
            }
        })
    })
}

/// Where a line asks for more memory than there can be. Such a call never
/// returns, so it meets any contract.
fn endless_memory(line: &str) -> Option<usize> {
    if let Some(at) = find_word(line, "out_of_memory") {
        let is_call = line[at + 13..].trim_start().starts_with('(');
        // `Err(out_of_memory())` makes a value, so that is a function of their own.
        let is_value = ["Err(", "Some(", "Ok("]
            .iter()
            .any(|w| line[..at].ends_with(w));
        if is_call && !is_value && !line[..at].trim_end().ends_with("fn") {
            return Some(at);
        }
    }
    for name in ["from_elem", "with_capacity", "vec"] {
        let Some(at) = find_word(line, name) else {
            continue;
        };
        let rest = &line[at + name.len()..];
        let rest = rest.strip_prefix('!').unwrap_or(rest).trim_start();
        let Some(rest) = rest.strip_prefix(['(', '[']) else {
            continue;
        };
        let mut depth = 0i32;
        let Some(end) = rest.find(|c| {
            depth += i32::from(matches!(c, '(' | '[')) - i32::from(matches!(c, ')' | ']'));
            depth < 0
        }) else {
            continue;
        };
        let sign = if name == "vec" { ';' } else { ',' };
        let Some((_, last)) = rest[..end].rsplit_once(sign) else {
            continue;
        };
        if matches!(last.trim(), "!0" | "!0usize" | "usize::MAX") {
            return Some(at);
        }
    }
    None
}

/// Whether the clause at `offset` belongs to a closure: a `|` comes after the last
/// `fn`. What a closure doesn't say, the proof around it can't use.
fn is_closure_clause(chars: &[char], offset: usize) -> bool {
    let before: String = chars[offset.saturating_sub(2000)..offset].iter().collect();
    let mut from = 0;
    while let Some(at) = find_word(&before[from..], "fn") {
        from += at + 2;
    }
    from > 0 && before[from..].contains('|')
}

/// Whether a line is the last one of a branch.
fn is_end_of_branch(lines: &[&str], at: usize) -> bool {
    let indent = |l: &str| l.len() - l.trim_start_matches([' ', '\t']).len();
    let is_last = lines[at + 1..]
        .iter()
        .find(|l| !l.trim().is_empty())
        .is_some_and(|l| l.trim_start().starts_with('}'));
    // The line that opens the block that this one ends.
    let opener = lines[..at]
        .iter()
        .rev()
        .find(|l| !l.trim().is_empty() && indent(l) < indent(lines[at]));
    is_last && opener.is_some_and(|l| is_branch(l))
}

/// Lowers the finding that was just added.
fn lower(findings: &mut [Finding]) {
    if let Some(last) = findings.last_mut() {
        last.severity = last.severity.min(Severity::Low);
    }
}

/// Whether a function that gives nothing back panics by a line of its own, or is
/// named as an assertion.
fn is_there_to_panic(chars: &[char], decl: &FnDecl) -> bool {
    if decl.name.starts_with("assert") {
        return true;
    }
    let mut depth = 0;
    let body: String = chars[decl.header_end.min(chars.len())..]
        .iter()
        .take_while(|c| {
            match c {
                '{' => depth += 1,
                '}' => depth -= 1,
                _ => {}
            }
            depth > 0
        })
        .collect();
    body.contains("panic!")
}

/// Whether a line opens an `if`, an `else` or an arm of a `match`.
fn is_branch(line: &str) -> bool {
    let line = line.trim();
    line.ends_with('{')
        && (line.starts_with("if ")
            || line.ends_with("else {")
            || line.ends_with("=> {")
            || find_word(line, "else if").is_some())
}

/// What a line says that puts its code under rules other than plain Rattle's.
fn other_rules(line: &str) -> Option<String> {
    let line = line.trim();
    let joined: String = line.split_whitespace().collect();
    if joined.starts_with("#![dialect(Rust)]") {
        return Some("This module is in the Rust dialect, so overflow and bad indices may panic, and a function may do IO unless a clause says no.".to_string());
    }
    let at = find_word(line, "asm")?;
    let name = line[at + 3..].trim_start().strip_prefix("fn ")?;
    let name: String = name
        .trim_start()
        .chars()
        .take_while(|c| is_ident_char(*c))
        .collect();
    (!name.is_empty()).then(|| format!("`{name}` is an `asm fn`, so what runs is its machine code, and only the contract ties that to the body."))
}

/// `let Some(n) = count.checked_add(1) else { out_of_memory() };`
fn is_overflow_guard(line: &str) -> bool {
    let Some((before, _)) = line.split_once("out_of_memory") else {
        return false;
    };
    ["checked_add(", "checked_mul("]
        .iter()
        .any(|c| before.contains(c))
        && find_word(before, "else").is_some()
        && !line.contains("MAX")
        && !line.contains("!0")
}

/// Whether a `cfg` holds for every build, for none, or it depends. It has no spaces left.
fn cfg_truth(of: &str, depth: u32) -> Option<bool> {
    let args = |name: &str| of.strip_prefix(name)?.strip_prefix('(')?.strip_suffix(')');
    let each = |list: &str| -> Vec<Option<bool>> {
        split_top_level_commas(list)
            .into_iter()
            .filter(|part| !part.is_empty())
            .map(|part| cfg_truth(part, depth + 1))
            .collect()
    };
    if depth > 8 {
        return None;
    }
    if let Some(list) = args("all") {
        let all = each(list);
        // Nothing is both a thing and not that thing. The text after a `=` was blanked.
        let parts = split_top_level_commas(list);
        let is_named = |p: &&&str| !p.is_empty() && !p.contains('=');
        let clashes = parts
            .iter()
            .filter(is_named)
            .any(|p| parts.contains(&format!("not({p})").as_str()));
        return if clashes || all.contains(&Some(false)) {
            Some(false)
        } else {
            all.iter().all(|t| *t == Some(true)).then_some(true)
        };
    }
    if let Some(list) = args("any") {
        let all = each(list);
        return if all.contains(&Some(true)) {
            Some(true)
        } else {
            all.iter().all(|t| *t == Some(false)).then_some(false)
        };
    }
    if let Some(inner) = args("not") {
        return cfg_truth(inner, depth + 1).map(|t| !t);
    }
    match of {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

/// What an attribute does so that nothing checks its item, if it does.
fn unchecked_by(file: &str, clean: &str, raw: &str) -> Option<&'static str> {
    let line: String = clean.split_whitespace().collect();
    let of = line.strip_prefix("#[cfg(").and_then(|l| l.split_once(")]"));
    if of.is_some_and(|(of, _)| cfg_truth(of, 0) == Some(false)) {
        return Some("This `cfg` is never true, so nothing checks or proves the item under it.");
    }
    if !line.starts_with("#[path=") {
        return None;
    }
    let (path, _) = raw.split_once('"')?.1.split_once('"')?;
    supply::leaves(file, path).then_some(
        "This module is a file outside of the folder of this scan, which doesn't read it.",
    )
}

/// The text inside each foreign block, from its `{` to its `}`.
pub fn foreign_blocks(chars: &[char], raw: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let clean: String = chars.iter().collect();
    if find_word(&clean, "extern").is_none() {
        return out;
    }
    let raw: Vec<char> = raw.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let is_word = chars[i..].starts_with(&['e', 'x', 't', 'e', 'r', 'n'])
            && (i == 0 || !is_ident_char(chars[i - 1]))
            && !chars.get(i + 6).copied().is_some_and(is_ident_char);
        if !is_word {
            i += 1;
            continue;
        }
        let mut at = i + 6;
        while chars.get(at).is_some_and(|c| c.is_whitespace()) {
            at += 1;
        }
        let abi: String = raw.get(i..at).unwrap_or(&[]).iter().collect();
        if chars.get(at) != Some(&'{') || abi.contains("\"Rattle\"") {
            i += 6;
            continue;
        }
        let start = at;
        let mut depth = 0i32;
        while at < chars.len() {
            depth += i32::from(chars[at] == '{') - i32::from(chars[at] == '}');
            if depth == 0 {
                break;
            }
            at += 1;
        }
        out.push((start, at));
        i = at + 1;
    }
    out
}

/// Folders with one of these words in their name hold code that is wrong on
/// purpose, as a lesson, a benchmark or a check of the checker.
const WRONG_ON_PURPOSE: [&str; 21] = [
    "unsound",
    "weak",
    "bad",
    "broken",
    "buggy",
    "cheat",
    "cheats",
    "counterexample",
    "counterexamples",
    "exercise",
    "exercises",
    "exploit",
    "misleading",
    "mutant",
    "mutants",
    "refused",
    "rejected",
    "vacuous",
    "vuln",
    "vulnerable",
    "wrong",
];

/// The most C files to read, and the most of each.
const MAX_C_FILES: usize = 2_000;
const MAX_C_BYTES: u64 = 1 << 20;

/// The C files of a project that calls C, by their path there.
fn c_files(
    target: &Path,
    files: &BTreeMap<String, String>,
    opts: &ScanOptions,
) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    if !target.is_dir()
        || !files
            .iter()
            .any(|(f, t)| f.ends_with(".rt") && t.contains("extern \"C\""))
    {
        return out;
    }
    let mut folders = vec![(target.to_path_buf(), String::new(), 0)];
    let mut found = Vec::new();
    while let Some((folder, rel, depth)) = folders.pop() {
        for entry in fs::read_dir(&folder).into_iter().flatten().flatten() {
            let (Ok(kind), Ok(name)) = (entry.file_type(), entry.file_name().into_string()) else {
                continue;
            };
            let path = format!("{rel}{name}");
            if kind.is_dir()
                && !SKIP_DIRS.contains(&name.as_str())
                && name != "target"
                && depth < MAX_DEPTH
            {
                folders.push((entry.path(), format!("{path}/"), depth + 1));
            } else if kind.is_file()
                && (name.ends_with(".h") || name.ends_with(".c"))
                && !opts.is_ignored(&path)
                && !is_test_path(&path)
            {
                found.push((path, entry.path()));
            }
        }
    }
    found.sort();
    for (rel, path) in found.into_iter().take(MAX_C_FILES) {
        if fs::metadata(&path).is_ok_and(|m| m.len() <= MAX_C_BYTES) {
            if let Ok(text) = read_text_lossy(&path) {
                out.insert(rel, text);
            }
        }
    }
    out
}

/// Whether a file is only for tests or wrong on purpose, going by the folders
/// that it is in, or for an example by its own name too. What a change does to
/// one still counts.
pub fn is_test_path(file: &str) -> bool {
    let mut folders = file.split('/').collect::<Vec<_>>();
    let name = folders.pop().unwrap_or_default();
    let is_wrong = |seg: &str| seg.split(['_', '-']).any(|w| WRONG_ON_PURPOSE.contains(&w));
    let stem = name.split('.').next().unwrap_or_default();
    (folders.contains(&"examples") && is_wrong(stem))
        || folders.iter().any(|seg| {
            matches!(*seg, "negative" | "negatives" | "negative-control") || is_wrong(seg)
        })
        || folders
            .iter()
            .chain([&name])
            .any(|seg| matches!(*seg, "tests" | "test" | "fixtures" | "testdata"))
}

/// Whether a name says itself that it allows anything.
fn says_any(name: &str) -> bool {
    let rest = name
        .strip_prefix("Any")
        .or_else(|| name.strip_prefix("any"))
        .map(|r| {
            r.strip_prefix("thing")
                .or(r.strip_prefix("where"))
                .unwrap_or(r)
        });
    rest.is_some_and(|r| !r.starts_with(|c: char| c.is_ascii_lowercase()))
}

/// Whether `Fits_reshape` stands beside a `Fits_split` that does say something.
fn is_one_case(clean: &str, name: &str) -> bool {
    name.rsplit_once('_').is_some_and(|(family, _)| {
        clean.lines().any(|l| {
            let other = l
                .split_once(" = ")
                .filter(|(left, _)| !left.contains(" : "));
            let of = |left: &str| left.split_whitespace().next().unwrap_or("").to_string();
            other.is_some_and(|(left, right)| {
                let of = of(left);
                of != name
                    && of.rsplit_once('_').is_some_and(|(f, _)| f == family)
                    && !matches!(right.trim(), "⊤" | "Unit" | "Unit {0}")
            })
        })
    })
}

/// Whether a path names a lesson or a task that somebody is meant to finish.
fn is_task(file: &str) -> bool {
    const WORDS: [&str; 23] = [
        "e2e",
        "experiment",
        "experiments",
        "goal",
        "goals",
        "puzzle",
        "puzzles",
        "research",
        "scratch",
        "tutorial",
        "tutorials",
        "hole",
        "holes",
        "lesson",
        "lessons",
        "quiz",
        "starter",
        "stub",
        "stubs",
        "task",
        "tasks",
        "violation",
        "violations",
    ];
    let path = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
    path.split(['/', '_', '-']).any(|w| WORDS.contains(&w))
}

fn analyze_rt(
    file: &str,
    raw: &str,
    specs: Option<&Specs>,
    metrics: &mut CrateMetrics,
    findings: &mut Vec<Finding>,
) {
    metrics.rt_files += 1;
    let raw_lines: Vec<&str> = raw.lines().collect();
    metrics.rt_lines += raw_lines.len();
    let raw_line = |line: usize| raw_lines.get(line - 1).copied().unwrap_or("");

    for (i, text) in raw_lines.iter().enumerate() {
        let trimmed = text.trim();
        if let Some(comment) = trimmed.strip_prefix("//") {
            let c = comment.trim_start();
            let is_clause = ["requires", "ensures"].iter().any(|k| {
                c.strip_prefix(k)
                    .is_some_and(|rest| !rest.starts_with(is_ident_char) && rest.contains('{'))
            });
            if is_clause {
                push_finding(
                    findings,
                    "RG012",
                    file,
                    i + 1,
                    1,
                    text,
                    "Commented-out contract clause found; verify whether a formal specification was disabled.".to_string(),
                );
            }
        }
        if trimmed.contains("rattle-guard:ignore") || trimmed.contains("allow(unverified)") {
            push_finding(
                findings,
                "RG012",
                file,
                i + 1,
                1,
                text,
                "Explicit audit suppression directive detected.".to_string(),
            );
        }
    }

    let clean = clean_rt(&macros::text(raw));
    let chars: Vec<char> = clean.chars().collect();
    let lines = LineIndex::new(&chars);
    let all_total = file_is_total(&clean) || specs.is_some_and(|s| s.is_total);
    let decls = parse_fns(&chars);
    let fields = Fields::read(&chars);
    let constants: HashSet<String> = constants(&clean).into_iter().map(|(n, ..)| n).collect();
    metrics.fn_count += decls.len();

    for clause in find_clauses(&chars) {
        let owner = decls[..decls.partition_point(|d| d.offset < clause.offset)]
            .last()
            .filter(|d| clause.offset < d.header_end);
        let vars = owner.map(unsigned_vars).unwrap_or_default();
        let never_returns = owner.is_some_and(FnDecl::never_returns);
        let truth = clause_truth(&clause.body, &vars);
        let body = &clause.body;
        let (line, column) = lines.locate(clause.offset);

        let found = match (clause.keyword, truth) {
            ("ensures", Truth::AlwaysTrue) => Some((
                "RG001",
                format!("Vacuous postcondition `ensures {{ {body} }}` guarantees nothing about function behavior."),
            )),
            ("ensures", _) if !clause.io && specs.is_some() => specs
                .and_then(|s| s.always_true(body))
                .map(|name| {
                    (
                        "RG001",
                        format!("Postcondition `ensures {{ {body} }}` is always true, since `{name}` is `⊤` whatever it is given."),
                    )
                }),
            // `unreachable_unchecked() -> !` is meant to be uncallable, and
            // `abort() -> !` is meant to panic.
            ("requires", Truth::AlwaysFalse) if !never_returns => Some((
                "RG002",
                format!("Contradictory precondition `requires {{ {body} }}` makes the function vacuously proved."),
            )),
            // A closure keeps its crate's `#![never_panics]` unless it says this, and
            // a test has to be able to fail. A private function promises nothing.
            ("panics_only_if", Truth::AlwaysTrue)
                if !never_returns && owner.is_some_and(FnDecl::is_shared) => Some((
                "RG013",
                format!("Vacuous `panics_only_if {{ {body} }}` effectively waives panic freedom."),
            )),
            _ => None,
        };
        if let Some((rule, message)) = found {
            push_finding(findings, rule, file, line, column, raw_line(line), message);
            // It is there to panic, as `assert_eq` is, and gives nothing back.
            if rule == "RG013"
                && owner.is_some_and(|d| d.return_type.is_none() && is_there_to_panic(&chars, d))
            {
                lower(findings);
            }
            let is_harmless = owner.map_or_else(
                || is_closure_clause(&chars, clause.offset),
                FnDecl::has_no_effect,
            );
            if rule == "RG001" && is_harmless {
                if let Some(last) = findings.last_mut() {
                    last.severity = Severity::Info;
                }
            }
        }

        let counts = ["bytes_in", "bytes_out"]
            .into_iter()
            .find(|w| clause.io && find_word(body, w).is_some());
        if let Some(name) = counts {
            push_finding(
                findings,
                "RG034",
                file,
                line,
                column,
                raw_line(line),
                format!("`{name}` misses calls such as `pwrite64` and a file that is opened again, so this clause may allow more than it seems to."),
            );
        }

        if clause.keyword == "requires" {
            if let Some(param) = owner.and_then(|d| asks_for_later(d, body)) {
                push_finding(
                    findings,
                    "RG030",
                    file,
                    line,
                    column,
                    raw_line(line),
                    format!("`requires {{ {body} }}` is about `{param}.new`, the value after the call. No caller can promise that, and the proof may assume it."),
                );
            }
        }

        if clause.keyword == "ensures" {
            if let Some((name, is_used)) = owner.and_then(|d| quantified_again(d, body)) {
                push_finding(
                    findings,
                    "RG021",
                    file,
                    line,
                    column,
                    raw_line(line),
                    format!("`({name} : ..) ×` means \"for some `{name}`\", so what follows isn't about the parameter `{name}`."),
                );
                // A clause that uses the new one most often means it.
                if is_used {
                    lower(findings);
                }
            }
        }

        // An arm that uses the name that its pattern binds most often means that one.
        let mut is_meant = false;
        if let Some(pattern) = misleading_pattern(body)
            .or_else(|| owner.and_then(|d| variant_of_reference(d, body)))
            .or_else(|| disguised_variable(body))
            .or_else(|| {
                rebound_name(owner?, body).map(|(name, is_used)| {
                    is_meant = is_used;
                    name
                })
            })
            .or_else(|| wrong_constructor(body).map(|(name, _)| name))
            .filter(|_| !is_meant)
        {
            push_finding(
                findings,
                "RG021",
                file,
                line,
                column,
                raw_line(line),
                format!("In a pattern, `{pattern}` binds a new variable and matches any value, so this clause may say less than it seems to."),
            );
        } else if let Some((name, is_used)) = constant_in_pattern(&constants, body) {
            push_finding(
                findings,
                "RG021",
                file,
                line,
                column,
                raw_line(line),
                format!("In a pattern, `{name}` isn't the constant of that name. It binds a new variable and matches any value, so this clause may say less than it seems to."),
            );
            if is_used {
                lower(findings);
            }
        }
    }

    let clean_lines: Vec<&str> = clean.lines().collect();
    let has_any = ["unsafe", "extern", "todo!", "unimplemented!"]
        .iter()
        .any(|w| clean.contains(w));
    for (i, line) in clean_lines.iter().enumerate().filter(|_| has_any) {
        let line_no = i + 1;
        if let Some(col) = find_word(line, "unsafe") {
            metrics.unsafe_count += 1;
            let has_reason = says_why(&raw_lines, i);
            push_finding(
                findings,
                "RG008",
                file,
                line_no,
                line[..col].chars().count() + 1,
                raw_line(line_no),
                if has_reason {
                    "Uses `unsafe`, with a reason in a comment. Nothing checks that reason, so read it.".to_string()
                } else {
                    "Uses `unsafe`, and no `SAFETY:` comment says why it is fine. Somebody has to check it against the memory model.".to_string()
                },
            );
            if has_reason {
                lower(findings);
            }
        }
        // A foreign block. `extern "C" fn f() { .. }` has a proved body.
        if let Some(col) = find_word(line, "extern") {
            let after: String = clean_lines[i..(i + 3).min(clean_lines.len())]
                .join(" ")
                .chars()
                .skip(line[..col].chars().count() + "extern".len())
                .collect();
            // Rattle proves the body of an `extern "Rattle"` function elsewhere.
            let is_foreign = !raw_line(line_no).contains("extern \"Rattle\"");
            let is_empty = after
                .trim_start()
                .strip_prefix('{')
                .is_some_and(|rest| rest.trim_start().starts_with('}'));
            if is_foreign && !is_empty && after.trim_start().starts_with('{') {
                metrics.extern_count += 1;
                push_finding(
                    findings,
                    "RG004",
                    file,
                    line_no,
                    line[..col].chars().count() + 1,
                    raw_line(line_no),
                    "Foreign `extern` boundary detected; its contract becomes an unverified axiom and downgrades verification to MIR.".to_string(),
                );
            }
        }
        if let Some(col) = line.find("todo!").or_else(|| line.find("unimplemented!")) {
            metrics.hole_count += 1;
            push_finding(
                findings,
                "RG006",
                file,
                line_no,
                line[..col].chars().count() + 1,
                raw_line(line_no),
                "Unfinished implementation macro (`todo!` / `unimplemented!`) leaves a runtime panic or proof hole.".to_string(),
            );
        }
    }

    let has_contract = decls.iter().any(|d| d.has("ensures"));
    let mut before = "";
    for (i, line) in clean_lines.iter().enumerate() {
        // The dialect only matters to a reader where something is promised.
        if let Some(what) =
            other_rules(line).filter(|w| has_contract || !w.starts_with("This module"))
        {
            push_finding(findings, "RG042", file, i + 1, 1, raw_line(i + 1), what);
        }
        let is_branch = is_branch(before);
        if !line.trim().is_empty() {
            before = line;
        }
        if let Some(col) = endless_memory(line) {
            push_finding(
                findings,
                "RG032",
                file,
                i + 1,
                line[..col].chars().count() + 1,
                raw_line(i + 1),
                "If this runs, it asks for more memory than there can be and never returns. The contract then holds, whatever the answer should have been.".to_string(),
            );
            // A guard on a counter that can't get that far is no trick, and giving up
            // in one branch is often meant.
            let gives_up = is_branch || line.contains("=> ") || is_end_of_branch(&clean_lines, i);
            // Where nothing is promised, this makes no contract true. A `!` is a promise.
            let here = decls.iter().rfind(|d| lines.locate(d.offset).0 <= i + 1);
            let is_free = here.is_some_and(|d| d.clauses.is_empty() && !d.never_returns());
            let is_meant = (gives_up || is_free) && line.trim_start().contains("out_of_memory");
            if is_overflow_guard(line) || is_meant {
                if let Some(last) = findings.last_mut() {
                    last.severity = Severity::Low;
                }
            }
        }
        if let Some((col, why)) = traps::trap(line, &clean_lines[i..]) {
            push_finding(
                findings,
                "RG054",
                file,
                i + 1,
                line[..col].chars().count() + 1,
                raw_line(i + 1),
                why,
            );
        }
        if let Some((col, bytes)) = stack::large_array(line) {
            push_finding(
                findings,
                "RG053",
                file,
                i + 1,
                line[..col].chars().count() + 1,
                raw_line(i + 1),
                format!("This array takes {} MiB of the stack, and a proof allows a program to stop when that runs out.", bytes >> 20),
            );
            if !stack::is_too_large(bytes) {
                lower(findings);
            }
        }
        if line.trim_start().starts_with('#') {
            if let Some(why) = unchecked_by(file, line, raw_line(i + 1)) {
                push_finding(
                    findings,
                    "RG037",
                    file,
                    i + 1,
                    1,
                    raw_line(i + 1),
                    why.to_string(),
                );
            }
        }
    }

    for t in tricks::check(&chars, &decls, all_total) {
        let (line, column) = lines.locate(t.at);
        let is_known = |f: &Finding| f.rule_id == "RG001" && f.file == file && f.line == line;
        if t.rule == "RG001" && findings.iter().any(is_known) {
            continue;
        }
        push_finding(
            findings,
            t.rule,
            file,
            line,
            column,
            raw_line(line),
            t.message,
        );
        if let (Some(severity), Some(last)) = (t.severity, findings.last_mut()) {
            last.severity = severity;
        }
    }

    let foreign = foreign_blocks(&chars, raw);
    for decl in &decls {
        let (line, column) = lines.locate(decl.offset);
        let name = &decl.name;
        let mut push = |rule: &'static str, message: String| {
            push_finding(findings, rule, file, line, column, raw_line(line), message);
        };
        let has_word = |w: &str| find_word(&decl.prefix, w).is_some();
        if let Some(at) = stack::deep_recursion(&chars, decl) {
            push("RG053", format!("`{name}` calls itself once for each step of its input, on line {}. A large input can use up the stack, and a proof allows a program to stop there.", lines.locate(at).0));
            if let Some(last) = findings.last_mut() {
                last.severity = Severity::Low;
            }
        }
        let mut push = |rule: &'static str, message: String| {
            push_finding(findings, rule, file, line, column, raw_line(line), message);
        };
        if has_word("const") && decl.is_shared() && decl.has("requires") {
            push("RG033", format!("`{name}` is a `const fn`, so its `requires` doesn't bind a constant that calls it."));
        }
        if !foreign
            .iter()
            .any(|(a, b)| *a < decl.offset && decl.offset < *b)
        {
            continue;
        }
        let is_starred = decl
            .clauses
            .iter()
            .any(|c| chars.get(c.offset + c.keyword.len()) == Some(&'*'));
        let params = foreign::without_functions(&decl.params);
        if params.contains("*mut ") || params.contains("*const ") {
            if !is_starred && (has_word("safe") || !decl.clauses.is_empty()) {
                push("RG036", format!("Foreign function `{name}` takes a raw pointer and has no starred clause, so Rattle assumes that it touches nothing there."));
            } else if let Some((buffer, length)) = foreign::loose_length(decl) {
                push("RG036", format!("Foreign function `{name}` has a contract about `{buffer}` that never mentions `{length}`, so nothing says how far it may go."));
                if let Some(last) = findings.last_mut() {
                    last.severity = Severity::Medium;
                }
            }
        } else if has_word("safe") && decl.clauses.is_empty() {
            push("RG036", format!("Foreign function `{name}` is `safe` with no contract, so Rattle assumes that any call to it is safe."));
            // With numbers and references alone, that is mostly true.
            if let Some(last) = findings.last_mut() {
                last.severity = Severity::Low;
            }
        }
    }

    for decl in &decls {
        let (line, column) = lines.locate(decl.offset);
        let name = &decl.name;
        let has_contract = decl.has("ensures") || decl.has("spec");

        if !decl.is_pub {
            if name == "main" && !has_contract && !decl.has("always") && !is_test_path(file) {
                push_finding(
                    findings,
                    "RG009",
                    file,
                    line,
                    column,
                    raw_line(line),
                    "`main` has no `ensures`, `always` or `spec`, so a verified build promises nothing about what this program does.".to_string(),
                );
            }
            continue;
        }

        metrics.pub_fn_count += 1;
        if decl.is_total || (all_total && !decl.is_partial() && !spec_is_partial(decl)) {
            metrics.total_count += 1;
        } else {
            push_finding(
                findings,
                "RG010",
                file,
                line,
                column,
                raw_line(line),
                format!("Public function `{name}` omits `#[total]`; termination and panic freedom are not guaranteed."),
            );
        }

        if !has_contract {
            push_finding(
                findings,
                "RG009",
                file,
                line,
                column,
                raw_line(line),
                format!(
                    "Public function `{name}` omits an `ensures {{ ... }}` postcondition contract."
                ),
            );
            continue;
        }
        metrics.ensures_count += 1;
        if decl.has("spec") {
            continue;
        }

        let free_io = decl.prefix.contains("#[unconfined]") || decl.clauses.iter().any(|c| c.io);
        // This says that it does none.
        let is_silent = decl.clauses.iter().any(|c| {
            let words: Vec<&str> = c.body.split_whitespace().collect();
            c.io && c.keyword == "ensures" && words == ["io.new", "≡", "io.old"]
        });
        if free_io && !is_silent && !decl.has("always") && !decl.never_returns() {
            // A claim about `io.new` covers every call that it made, but only once it has returned.
            let is_limited_after = decl.clauses.iter().any(|c| {
                c.io && c.keyword == "ensures"
                    && c.body.contains("io.new")
                    && clause_truth(&c.body, &unsigned_vars(decl)) != Truth::AlwaysTrue
            });
            let is_unconfined = decl.prefix.contains("#[unconfined]");
            push_finding(
                findings,
                "RG026",
                file,
                line,
                column,
                raw_line(line),
                if is_limited_after && is_unconfined {
                    format!("Public function `{name}` limits its IO only in `ensures io`, which counts once it has returned. It is `#[unconfined]`, so until then it may do any IO, and exit.")
                } else if is_limited_after {
                    format!("Public function `{name}` limits its IO only in `ensures io`, which counts once it has returned. With no `always io`, nothing limits a call that never returns.")
                } else {
                    format!("Public function `{name}` may do IO and has no `always io` or limit, so its contract allows any IO.")
                },
            );
            if is_limited_after && !is_unconfined {
                lower(findings);
            }
        }
        if decl.never_returns() {
            continue;
        }

        let ensures = decl.bodies("ensures");
        let silent: Vec<String> = mut_params(decl)
            .into_iter()
            .filter(|p| !ensures.iter().any(|c| mentions_new(&c.body, p)))
            .collect();
        if !silent.is_empty() {
            push_finding(
                findings,
                "RG025",
                file,
                line,
                column,
                raw_line(line),
                format!(
                    "Public function `{name}` can change `{}`, but no `ensures` says what `{}.new` is.",
                    silent.join("`, `"),
                    silent[0]
                ),
            );
        }
        for param in mut_params(decl) {
            let open = fields.open(decl, &param);
            if open.is_empty() {
                continue;
            }
            let more = if open.len() > 4 {
                format!(" and {} more", open.len() - 4)
            } else {
                String::new()
            };
            push_finding(
                findings,
                "RG044",
                file,
                line,
                column,
                raw_line(line),
                format!(
                    "The contract of `{name}` says what some fields of `{param}` are after the call, but not `{}`{more}.",
                    open[..open.len().min(4)].join("`, `")
                ),
            );
        }
        if let Some((cell, param)) = opaque_equality(decl) {
            push_finding(
                findings,
                "RG027",
                file,
                line,
                column,
                raw_line(line),
                if cell == "MaybeUninit" {
                    format!("`result ≡ {param}` compares two `MaybeUninit`s. Any two that a clause sees as `None` are equal, whatever bytes they hold, so `{name}` may return another one.")
                } else {
                    format!("`result ≡ {param}` compares two `{cell}`s, and a clause sees nothing inside one, so `{name}` may return any `{cell}`.")
                },
            );
        }

        let vars = unsigned_vars(decl);
        let solid: Vec<_> = decl
            .bodies("ensures")
            .into_iter()
            .filter(|c| clause_truth(&c.body, &vars) != Truth::AlwaysTrue)
            .collect();
        let (Some(first), Some(ret)) = (solid.first(), decl.return_type.as_deref()) else {
            continue;
        };
        // `{ |r| .. }` names the result itself.
        let mentions_result = solid
            .iter()
            .any(|c| find_word(&c.body, "result").is_some() || c.body.trim().starts_with('|'));
        // `ensures*` describes memory, and can say more than its text shows.
        let is_plain = !solid
            .iter()
            .any(|c| chars.get(c.offset + c.keyword.len()) == Some(&'*'));
        if ret != "()" && !decl.has_mut_param() && !mentions_result && is_plain {
            let is_all_io = solid.iter().all(|c| c.io);
            let (line, column) = lines.locate(first.offset);
            push_finding(
                findings,
                "RG014",
                file,
                line,
                column,
                raw_line(line),
                if is_all_io {
                    format!("The contract of `{name}` is about its IO only, so nothing says what the `{ret}` that it returns means.")
                } else {
                    format!("Public function `{name}` returns `{ret}`, but its `ensures` contract never references `result`.")
                },
            );
            if is_all_io {
                lower(findings);
            }
        }
        if ret != "()"
            && ret != "bool"
            && unsigned_type_max(ret).is_none()
            && ignores_input(decl, &solid)
            // `ensures*` describes memory, and can say more than its text shows.
            && !solid.iter().any(|c| chars.get(c.offset + "ensures".len()) == Some(&'*'))
        {
            let (line, column) = lines.locate(first.offset);
            push_finding(
                findings,
                "RG031",
                file,
                line,
                column,
                raw_line(line),
                format!("The contract of `{name}` describes `result` without a word about its input, so an answer that ignores the input can pass."),
            );
        }
        if let Some(max) = unsigned_type_max(ret) {
            let is_redundant =
                |c: &crate::lexer::Clause| is_redundant_unsigned_bound(&c.body, "result", max);
            let has_more = solid
                .iter()
                .any(|c| !is_redundant(c) && find_word(&c.body, "result").is_some());
            for clause in &solid {
                if is_redundant(clause) {
                    let (line, column) = lines.locate(clause.offset);
                    push_finding(
                        findings,
                        "RG016",
                        file,
                        line,
                        column,
                        raw_line(line),
                        format!("Postcondition `ensures {{ {} }}` only states bounds already guaranteed by unsigned return type.", clause.body),
                    );
                    // Another clause says what the answer is.
                    if has_more {
                        lower(findings);
                    }
                }
            }
        }
    }
}

/// Whether each `main` of a crate says itself which calls the program may make. Then an entry for
/// it in the table is only a second copy.
fn limits_main(files: &BTreeMap<String, String>, home: &str) -> bool {
    let mut found = files
        .iter()
        .filter(|(file, text)| {
            file.ends_with(".rt")
                && crate_of(file) == home
                && !is_test_path(file)
                && text.contains("fn main")
        })
        .flat_map(|(_, text)| {
            let clean: Vec<char> = clean_rt(text).chars().collect();
            parse_fns(&clean).into_iter().filter(|d| d.name == "main")
        })
        .map(|main| {
            main.clauses.iter().any(|c| match c.keyword {
                "always" => c.io && c.body.contains("io.log"),
                "spec" => c.body.contains("limited_to"),
                _ => false,
            })
        })
        .peekable();
    found.peek().is_some() && found.all(|limits| limits)
}

/// Whether a comment on this line, right above it or right below it says why something is safe.
pub fn says_why(lines: &[&str], at: usize) -> bool {
    let has = |l: &str| {
        let said = l.find("//").or_else(|| {
            l.find("/*")
                .or(l.trim_start().starts_with('*').then_some(0))
        });
        said.is_some_and(|c| {
            let l = l[c..].to_ascii_lowercase();
            l.contains("safety:") || l.contains("# safety")
        })
    };
    let is_above = |l: &&&str| {
        let l = l.trim_start();
        ["//", "/*", "*", "#["].iter().any(|s| l.starts_with(s))
    };
    let below = lines.get(at + 1).filter(is_above);
    let above = lines[..at.min(lines.len())]
        .iter()
        .rev()
        .take_while(is_above);
    lines
        .get(at)
        .into_iter()
        .chain(below)
        .chain(above)
        .any(|l| has(l))
}

fn analyze_antt(
    file: &str,
    raw: &str,
    specs: Option<&Specs>,
    metrics: &mut CrateMetrics,
    findings: &mut Vec<Finding>,
) {
    let raw_lines: Vec<&str> = raw.lines().collect();
    let is_spec = file.split('/').any(|seg| seg == "specs");
    if is_spec {
        metrics.antt_spec_files += 1;
        metrics.antt_spec_lines += raw_lines.len();
    } else {
        metrics.antt_proof_files += 1;
        metrics.antt_proof_lines += raw_lines.len();
    }

    let clean = clean_antt(raw);
    let limits = is_spec && file.ends_with("/Allows.antt") || file == "Allows.antt";
    // Most files have none of these, and a look at the whole is quicker than at each line.
    let has = |words: &[&str]| words.iter().any(|w| clean.contains(w));
    let has_axiom = has(&["axiom", "postulate"]);
    let has_hole = has(&["?", "{!", "sorry", "admit"]);
    for (i, line) in clean.lines().enumerate() {
        let line_no = i + 1;
        let raw_line = raw_lines.get(i).copied().unwrap_or("");
        if limits && line.trim_start().starts_with('(') {
            let entry = raw_line.trim_start().strip_prefix("(\"main\",");
            if entry.is_some_and(|rest| !rest.trim_start().starts_with("unrestricted")) {
                push_finding(
                    findings,
                    "RG039",
                    file,
                    line_no,
                    raw_line.chars().take_while(|c| c.is_whitespace()).count() + 1,
                    raw_line,
                    "This entry doesn't limit `main`, so the program may make other calls too."
                        .to_string(),
                );
            }
        }

        let first = has_axiom
            .then(|| line.split_whitespace().find(|w| *w != "pub"))
            .flatten()
            .unwrap_or_default();
        if matches!(first, "axiom" | "postulate") {
            metrics.axiom_count += 1;
            push_finding(
                findings,
                "RG005",
                file,
                line_no,
                line[..find_word(line, first).unwrap_or(0)].chars().count() + 1,
                raw_line,
                format!("AnTT file introduces an unproved `{first}` declaration into the TCB."),
            );
        }

        if let Some((col, hole)) = has_hole.then(|| find_antt_hole(line)).flatten() {
            metrics.hole_count += 1;
            push_finding(
                findings,
                "RG006",
                file,
                line_no,
                line[..col].chars().count() + 1,
                raw_line,
                format!("Incomplete AnTT proof hole (`{hole}`) detected."),
            );
        }
    }

    if is_spec {
        for (line_no, body) in spec_blocks(&clean) {
            // An uppercase name may be a constructor here, unless `src/` has it as
            // a constant.
            let is_wrong = |found: &String| {
                let name = found.rsplit(' ').next().unwrap_or_default();
                !name.starts_with(|c: char| c.is_ascii_uppercase())
                    || specs.is_some_and(|s| s.constant(&format!("types.{name}")).is_some())
            };
            let pattern = patterns(&body)
                .into_iter()
                .filter_map(|(_, pattern)| misleading_pattern(pattern))
                .find(is_wrong)
                .or_else(|| disguised_variable(&body).filter(|w| !w.contains('◌')));
            if let Some(pattern) = pattern {
                push_finding(
                    findings,
                    "RG021",
                    file,
                    line_no,
                    1,
                    raw_lines.get(line_no - 1).copied().unwrap_or(""),
                    format!("In a pattern, `{pattern}` binds a new variable and matches any value, so this definition may say less than it seems to."),
                );
            }
        }
        for (line_no, name) in trivial_definitions(&clean) {
            // As a default for another definition, it says nothing by itself.
            // One that is named `Any` says so to its reader, and so does a case with no limits.
            let is_said = says_any(&name) || is_one_case(&clean, &name);
            if is_said || specs.is_some_and(|s| s.is_only_passed(&name)) {
                continue;
            }
            push_finding(
                findings,
                "RG020",
                file,
                line_no,
                1,
                raw_lines.get(line_no - 1).copied().unwrap_or(""),
                format!("Spec `{name}` is always `⊤`, so a contract that cites it says nothing."),
            );
            // No contract does today.
            if specs.is_some_and(|s| !s.is_in_a_clause(&name)) {
                lower(findings);
            }
        }
    }
}

/// AnTT's holes are `?`, `?name` and the probe `{! e !}`. `sorry` and `admit`
/// aren't AnTT, but agents carry them over from Lean and Rocq. AnTT names can
/// hold dashes and primes, so `?number-digit` is one hole.
fn find_antt_hole(line: &str) -> Option<(usize, String)> {
    if let Some(pos) = line.find("{!") {
        return Some((pos, "{! … !}".to_string()));
    }
    for (pos, _) in line.match_indices('?') {
        let before = line[..pos].chars().next_back();
        let name: String = line[pos + 1..]
            .chars()
            .take_while(|c| is_ident_char(*c) || matches!(c, '-' | '\''))
            .collect();
        let after = line[pos + 1 + name.len()..].chars().next();
        let starts = before.is_none_or(|c| c.is_whitespace() || matches!(c, '(' | '{' | '[' | ','));
        let ends =
            after.is_none_or(|c| c.is_whitespace() || matches!(c, ')' | '}' | ']' | ',' | ';'));
        if starts && ends {
            return Some((pos, format!("?{name}")));
        }
    }
    for kw in ["sorry", "admit"] {
        let Some(pos) = find_word(line, kw) else {
            continue;
        };
        let before = line[..pos].trim_end();
        let after = line[pos + kw.len()..].trim_start();
        let starts = before.is_empty()
            || before.ends_with('=')
            || before.ends_with(';')
            || find_word(before, "by").is_some_and(|p| p + 2 == before.len());
        if starts && (after.is_empty() || after.starts_with([';', '}'])) {
            return Some((pos, kw.to_string()));
        }
    }
    None
}

/// The body of each equation at the top level of a spec, with its first line.
fn spec_blocks(clean: &str) -> Vec<(usize, String)> {
    let mut out: Vec<(usize, String)> = Vec::new();
    let mut is_equation = false;
    for (i, line) in clean.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        if !line.starts_with(char::is_whitespace) {
            let body = line.split_once(" = ").map(|(_, body)| body);
            is_equation = body.is_some() || line.ends_with(" =");
            out.push((i + 1, body.unwrap_or_default().to_string()));
        } else if let Some((_, body)) = out.last_mut().filter(|_| is_equation) {
            body.push(' ');
            body.push_str(line.trim());
        }
    }
    out
}

/// Top-level spec definitions whose every equation is `⊤`. Ones that match on a
/// constructor are fine when another equation says more.
pub fn trivial_definitions(clean: &str) -> Vec<(usize, String)> {
    let lines: Vec<&str> = clean.lines().collect();
    let mut defs: Vec<(String, usize, bool)> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let Some((lhs, rhs)) = line
            .split_once(" = ")
            .or_else(|| line.strip_suffix(" =").map(|l| (l, "")))
        else {
            continue;
        };
        if line.starts_with(char::is_whitespace) || lhs.contains(" : ") {
            continue;
        }
        // `a =< b = ..` defines an operator.
        let words: Vec<&str> = lhs.split_whitespace().collect();
        let is_sign = |w: &str| !w.chars().any(|c| is_ident_char(c) || "([{⦃_".contains(c));
        let sign;
        let name = match words[..] {
            [_, op, _] if is_sign(op) => {
                sign = format!("◌{op}◌");
                sign.as_str()
            }
            [name, ..] => name,
            [] => continue,
        };
        let mut value = rhs.trim().to_string();
        for more in lines[i + 1..]
            .iter()
            .take_while(|l| l.starts_with(char::is_whitespace) || l.trim().is_empty())
        {
            value.push(' ');
            value.push_str(more.trim());
        }
        let trivial = matches!(value.trim(), "⊤" | "Unit" | "Unit {0}");
        match defs.iter_mut().find(|d| d.0 == name) {
            Some(def) => def.2 &= trivial,
            None => defs.push((name.to_string(), i + 1, trivial)),
        }
    }
    defs.into_iter()
        .filter(|d| d.2)
        .map(|d| (d.1, d.0))
        .collect()
}

/// The text of `name = value` settings, each with the offset of its name.
pub fn bazel_settings<'a>(code: &'a str, name: &str) -> Vec<(usize, &'a str)> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(pos) = find_word(&code[from..], name) {
        let at = from + pos;
        from = at + name.len();
        let Some(value) = code[from..].trim_start().strip_prefix('=') else {
            continue;
        };
        if value.starts_with('=') {
            continue;
        }
        let value = value.trim_start();
        let mut depth = 0i32;
        let end = value
            .char_indices()
            .find(|(_, c)| {
                match c {
                    '(' | '[' | '{' => depth += 1,
                    ')' | ']' | '}' => depth -= 1,
                    _ => {}
                }
                depth < 0 || (depth == 0 && matches!(c, ',' | '\n'))
            })
            .map_or(value.len(), |(i, _)| i);
        out.push((at, value[..end].trim()));
    }
    out
}

/// What a finding says of a test that is built without proofs.
pub const IS_UNPROVED_TEST: &str = "Test target disables proof checking (`proved = False`); verify production targets remain proved.";

/// Gives the line of an offset in this text, in bytes.
pub fn lines_of(text: &str) -> impl Fn(usize) -> usize {
    let breaks: Vec<usize> = text.match_indices('\n').map(|(at, _)| at).collect();
    move |at| breaks.partition_point(|b| *b < at) + 1
}

/// Follows a value that is only a name to that name's assignment in this file.
pub struct Names<'a> {
    code: &'a str,
    /// What was looked up. A file can use one name in each of its targets.
    known: RefCell<HashMap<&'a str, &'a str>>,
}

impl<'a> Names<'a> {
    pub fn of(code: &'a str) -> Names<'a> {
        Names {
            code,
            known: RefCell::default(),
        }
    }

    pub fn resolve(&self, value: &'a str) -> &'a str {
        let is_name = !value.is_empty() && value.chars().all(is_ident_char);
        if !is_name || matches!(value, "True" | "False" | "None") {
            return value;
        }
        self.known.borrow_mut().entry(value).or_insert_with(|| {
            bazel_settings(self.code, value)
                .first()
                .map_or(value, |(_, v)| *v)
        })
    }
}

pub fn is_nonempty_list(value: &str) -> bool {
    value.contains('[') && value.contains(['"', '\''])
}

/// Whether a value for `proved` is `False`, or something that comes out as it.
fn is_off(value: &str) -> bool {
    let plain = value.trim_matches(['(', ')', ' ']);
    find_word(value, "False").is_some()
        || find_word(value, "not")
            .is_some_and(|at| !value[at + 3..].trim_start().starts_with("in "))
        || ["0", "None", "[]", "{}", "\"\"", "''", "bool(0", "bool("].contains(&plain)
        || (value.contains("==") || value.contains("!=")) && find_word(value, "True").is_none()
}

/// The values of a key in quotes, as in `{"proved": False}`, with their places.
fn entries_of<'a>(text: &'a str, key: &str) -> Vec<(usize, &'a str)> {
    let mut out = Vec::new();
    for quote in ['"', '\''] {
        for (at, found) in text.match_indices(&format!("{quote}{key}{quote}")) {
            let rest = text[at + found.len()..].trim_start();
            if let Some(value) = rest.strip_prefix(':') {
                let end = value.find([',', '}', '\n']).unwrap_or(value.len());
                out.push((at, value[..end].trim()));
            }
        }
    }
    out
}

/// The lines of a file, from 0. In a `.bazelrc`, a line goes on after a backslash.
fn joined(text: &str, is_options: bool) -> Vec<(usize, String)> {
    let mut out: Vec<(usize, String)> = Vec::new();
    let mut goes_on = false;
    for (i, line) in text.lines().enumerate() {
        let next = is_options && line.ends_with('\\');
        let line = if next { &line[..line.len() - 1] } else { line };
        match out.last_mut().filter(|_| goes_on) {
            Some((_, whole)) => {
                // Only the new part, or a file of such lines would take quadratic time.
                for word in line.split_whitespace() {
                    whole.push(' ');
                    whole.push_str(word);
                }
            }
            None if next => {
                let words: Vec<&str> = line.split_whitespace().collect();
                out.push((i, words.join(" ")));
            }
            None => out.push((i, line.to_string())),
        }
        goes_on = next;
    }
    out
}

/// `select({":fast": False, "//conditions:default": True})`
fn is_true_by_default(value: &str) -> bool {
    value.trim_start().starts_with("select(")
        && value
            .split_once("//conditions:default")
            .is_some_and(|(_, rest)| {
                rest.trim_start_matches(['"', '\'', ' ', ':'])
                    .starts_with("True")
            })
}

/// `unproved = LIST`, where another file has the list.
fn is_from_elsewhere(file: &str, given: &str) -> bool {
    let is_name = !given.is_empty() && given.chars().all(is_ident_char);
    is_name && given != "None" && !file.ends_with(".bzl")
}

fn analyze_bazel(file: &str, raw: &str, metrics: &mut CrateMetrics, findings: &mut Vec<Finding>) {
    metrics.bazel_files += 1;
    let targets = bazel::Targets::read(raw);
    let from = findings.len();
    let raw_lines: Vec<&str> = raw.lines().collect();
    let code = clean_bazel(raw, true);
    let line_of = lines_of(&code);
    let names = Names::of(&code);
    if file.ends_with(".bazelrc") {
        supply::check_options(file, raw, findings);
    } else {
        for (rule, line, level, message) in chain::build(raw) {
            let shown = raw_lines.get(line - 1).copied().unwrap_or("");
            push_finding(findings, rule, file, line, 1, shown, message);
            if let (Some(level), Some(last)) = (level, findings.last_mut()) {
                last.severity = level;
            }
        }
    }
    for (at, value) in bazel_settings(&code, "unproved") {
        let given = names.resolve(value);
        if is_from_elsewhere(file, given) {
            let line = line_of(at);
            let shown = raw_lines.get(line - 1).copied().unwrap_or("");
            let message =
                format!("What isn't proved here is up to `{given}`, which another file has.");
            push_finding(findings, "RG019", file, line, 1, shown, message);
            lower(findings);
        }
    }
    let mut push = |rule: &'static str, line: usize, message: String| {
        let snippet = raw_lines.get(line - 1).copied().unwrap_or("");
        push_finding(findings, rule, file, line, 1, snippet, message);
    };

    let settings = bazel_settings(&code, "proved");
    // The same with what is in quotes, to see what a `select` has by default.
    let with_text = clean_bazel(raw, false);
    let quoted = bazel_settings(&with_text, "proved");
    let mut by_choice = Vec::new();
    let mut unproved: Vec<usize> = Vec::new();
    for (i, (at, value)) in settings.iter().enumerate() {
        if !is_off(names.resolve(value)) {
            continue;
        }
        let is_default = quoted.len() == settings.len() && is_true_by_default(quoted[i].1);
        let line = line_of(*at);
        if is_default {
            by_choice.push(line);
        }
        unproved.push(line);
    }
    // `**{"proved": False}`
    for (at, value) in entries_of(&with_text, "proved") {
        let line = lines_of(&with_text)(at);
        if is_off(value) && !unproved.contains(&line) {
            unproved.push(line);
        }
    }
    for (i, line) in joined(&with_text, file.ends_with(".bazelrc")) {
        let flag = line.contains("--output_groups=code")
            || line.contains("--output_groups code")
            || line
                .match_indices("--unproved")
                .any(|(p, w)| !line[p + w.len()..].starts_with(['-', '_']));
        if flag && !unproved.contains(&(i + 1)) {
            unproved.push(i + 1);
        }
    }
    let mut said_for_tests = Vec::new();
    for line in unproved {
        let target = targets.at(line);
        let twin = target.and_then(|t| targets.proved_twin(t));
        if targets.is_for_tests(file, line) {
            push("RG012", line, IS_UNPROVED_TEST.to_string());
        } else if let (Some(target), Some(twin)) = (target, twin) {
            push(
                "RG012",
                line,
                format!(
                    "`{}` is built without its proofs, and `{}` is the same target with them.",
                    target.name, twin.name
                ),
            );
        } else if by_choice.contains(&line) {
            let name = target.map_or("This target".to_string(), |t| format!("`{}`", t.name));
            push(
                "RG012",
                line,
                format!("{name} is built without its proofs only under a setting, and with them by default."),
            );
        } else if let Some(target) = target
            .filter(|t| t.is_program && (bazel::is_for_show(file) || bazel::is_show_name(&t.name)))
        {
            push(
                "RG012",
                line,
                format!(
                    "`{}` only shows or tries something, going by its name, and is built without its proofs.",
                    target.name
                ),
            );
        } else {
            metrics.unproved_targets += 1;
            let what = target.map_or("Bazel target or flag".to_string(), |t| {
                format!("Bazel target `{}`", t.name)
            });
            push(
                "RG003",
                line,
                format!("{what} disables formal proof checking (`proved = False` / `--unproved`)."),
            );
            if target
                .is_some_and(|t| t.is_program && bazel::is_said_for_tests(&raw_lines, t.lines.0))
            {
                said_for_tests.push(line);
            }
        }
    }

    for (at, value) in bazel_settings(&code, "unproved") {
        let given = names.resolve(value);
        if is_from_elsewhere(file, given) {
            continue;
        }
        if !is_nonempty_list(given) {
            continue;
        }
        if targets.is_for_tests(file, line_of(at)) {
            push(
                "RG012",
                line_of(at),
                "Test target leaves some modules unproved (`unproved = [...]`).".to_string(),
            );
        } else {
            metrics.unproved_targets += 1;
            push(
                "RG019",
                line_of(at),
                "Library lists modules that aren't proved (`unproved = [...]`), so their contracts are only claims.".to_string(),
            );
        }
    }

    for (at, value) in bazel_settings(&code, "axioms") {
        if is_nonempty_list(names.resolve(value)) {
            metrics.axiom_count += 1;
            push(
                "RG005",
                line_of(at),
                "Bazel target opts into non-empty proof axioms (`axioms = [...]`).".to_string(),
            );
        }
    }

    for (at, value) in bazel_settings(&code, "proves_on_build") {
        if find_word(names.resolve(value), "False").is_some() {
            push(
                "RG035",
                line_of(at),
                "A build of this target doesn't check its proofs (`proves_on_build = False`). Only a `theorem_test` or a verdict does.".to_string(),
            );
        }
    }
    // In a `.bazelrc`, where it holds for every build.
    for (i, line) in clean_bazel(raw, false).lines().enumerate() {
        let is_off = |w: &str| {
            let w = w.trim_matches(['"', '\'']);
            w.contains("run_validations") && settings::proofs_off(w, "")
        };
        if line.split_whitespace().any(is_off) {
            push(
                "RG035",
                i + 1,
                "This skips Bazel's validations, and those are what checks the proofs, so a build can pass without them.".to_string(),
            );
        }
    }
    for (at, value) in bazel_settings(&code, "unproved_tests") {
        if is_nonempty_list(names.resolve(value)) {
            push(
                "RG035",
                line_of(at),
                "This target leaves some tests unproved (`unproved_tests = [...]`).".to_string(),
            );
        }
    }

    for (i, line) in code.lines().enumerate() {
        let is_join = line
            .trim_start()
            .strip_prefix("rattle_join")
            .is_some_and(|rest| rest.trim_start().starts_with('('));
        let is_shown = bazel::is_for_show(file)
            || targets
                .at(i + 1)
                .is_some_and(|t| bazel::is_show_name(&t.name));
        if is_join && !is_shown && !targets.is_for_tests(file, i + 1) {
            push(
                "RG035",
                i + 1,
                "`rattle_join` checks no proof, so what it builds has no guarantee.".to_string(),
            );
        }
        if line.contains("prechecked_proofs") {
            push(
                "RG011",
                i + 1,
                "Build rule consumes `prechecked_proofs`, trusting external proof generation artifacts.".to_string(),
            );
        }
    }
    // What a test takes on trust, nothing else does. And a `theorem_test` beside a
    // target checks what its build leaves out.
    for f in &mut findings[from..] {
        // A comment can say anything, so this stays in the report.
        if f.rule_id == "RG003" && said_for_tests.contains(&f.line) {
            f.severity = Severity::Low;
        }
        let is_checked = f.message.contains("`proves_on_build")
            && targets.at(f.line).is_some_and(|t| targets.is_checked(t));
        let is_trust = matches!(f.rule_id, "RG005" | "RG035");
        // `unproved_tests` leaves out tests alone, and a test that fails has to panic.
        let is_checked = is_checked || f.message.contains("`unproved_tests");
        if is_trust && (is_checked || targets.is_for_tests(file, f.line)) {
            f.severity = Severity::Info;
        }
    }
}

fn analyze_verdict_axioms(
    file: &str,
    raw: &str,
    metrics: &mut CrateMetrics,
    findings: &mut Vec<Finding>,
) {
    metrics.verdict_axiom_files += 1;
    // Rattle writes `axiom path::name, of the symbol ..` and the contract below
    // it. A list with a name on each line has no such word.
    let names = |line: &str| line.strip_prefix("axiom ").map(str::to_string);
    let is_told = raw.lines().any(|line| names(line).is_some());
    for (i, line) in raw.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with("//") {
            continue;
        }
        let trimmed = match names(line) {
            Some(rest) => rest
                .split(',')
                .next()
                .unwrap_or_default()
                .trim()
                .to_string(),
            None if is_told => continue,
            None => trimmed.to_string(),
        };
        metrics.axiom_count += 1;
        push_finding(
            findings,
            "RG007",
            file,
            i + 1,
            1,
            line,
            format!("Active axiom recorded in verdict artifact: `{trimmed}`."),
        );
    }
}
