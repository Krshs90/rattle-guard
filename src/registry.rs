//! `rattle-guard registry`: one verdict on code that a stranger sent, for a site or a package
//! registry that has to decide by itself. The code's own settings and comments have no say,
//! and there is always an answer in time.

use std::fmt::Write as _;
use std::fs;
use std::panic;
use std::path::Path;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use crate::hash;
use crate::model::{AuditReport, Finding, Severity};
use crate::output::json::escape_json;
use crate::output::text::visible;
use crate::scanner::{scan_path_with_options, source_files, ScanOptions, TOOL_VERSION};
use crate::signoff;
use crate::sure::Sure;

/// Far above the largest public project that we know of.
const MOST_FILES: usize = 20_000;
const MOST_BYTES: u64 = 256 * 1024 * 1024;
const SECONDS: u64 = 30;
/// How many reasons to list. `scan` has them all.
const SHOWN: usize = 20;

const USAGE: &str = "usage: rattle-guard registry [PATH] [--seconds N]";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Decision {
    Pass,
    Review,
    Block,
}

impl Decision {
    fn as_str(self) -> &'static str {
        match self {
            Self::Pass => "pass",
            Self::Review => "review",
            Self::Block => "block",
        }
    }
}

/// What was read, so that a verdict belongs to these files and no others.
struct Files {
    count: usize,
    bytes: u64,
    sha256: String,
}

fn verdict(decision: Decision, reasons: &[String], rest: &str, started: Instant) -> String {
    format!(
        "{{\"tool\":\"rattle-guard\",\"version\":\"{TOOL_VERSION}\",\"decision\":\"{}\",\"reasons\":[{}],{rest}\"seconds\":{:.2},\
         \"means\":\"This reads text and proves nothing. A pass says that no sign of a hollow or skipped proof was found.\"}}\n",
        decision.as_str(),
        reasons.join(","),
        started.elapsed().as_secs_f64()
    )
}

fn plain(message: &str) -> String {
    format!("{{\"message\":\"{}\"}}", escape_json(&visible(message)))
}

/// Critical blocks, unless the rule itself is a guess or it is only foreign code. High, or a file that wasn't read, is
/// for a person.
fn judged(report: &AuditReport) -> (Decision, Vec<String>, usize) {
    // Foreign code is a fact to look at, and no fault.
    let is_block = |f: &&Finding| {
        f.severity == Severity::Critical && f.sure() != Sure::Check && f.rule_id != "RG004"
    };
    let is_review = |f: &&Finding| {
        !is_block(f)
            && (f.severity >= Severity::High || matches!(f.rule_id, "RG023" | "RG038"))
            && !f.is_test_only()
    };
    let blocks = report.findings.iter().filter(is_block);
    let found: Vec<&Finding> = blocks
        .chain(report.findings.iter().filter(is_review))
        .collect();
    let mut reasons: Vec<String> = found
        .iter()
        .take(SHOWN)
        .map(|f| {
            format!(
                "{{\"rule\":\"{}\",\"severity\":\"{}\",\"confidence\":\"{}\",\"file\":\"{}\",\"line\":{},\"message\":\"{}\"}}",
                f.rule_id,
                f.severity.as_str(),
                f.sure().as_str(),
                escape_json(&visible(&f.file)),
                f.line,
                escape_json(&visible(&f.message))
            )
        })
        .collect();
    let decision = match found.first() {
        Some(f) if is_block(f) => Decision::Block,
        Some(_) => Decision::Review,
        None if !report.scored => {
            reasons.push(plain(
                "There is nothing to judge: no function here has a contract.",
            ));
            Decision::Review
        }
        None => Decision::Pass,
    };
    (decision, reasons, found.len().saturating_sub(SHOWN))
}

fn read_files(target: &Path, opts: &ScanOptions) -> Result<Files, String> {
    let list = source_files(target, opts).map_err(|e| e.to_string())?;
    if list.len() > MOST_FILES {
        return Err(format!(
            "It has {} files, and the limit is {MOST_FILES}.",
            list.len()
        ));
    }
    let (mut bytes, mut names) = (0, String::new());
    for (path, rel) in &list {
        bytes += fs::metadata(path).map_err(|e| e.to_string())?.len();
        if bytes > MOST_BYTES {
            return Err(format!("Its files have over {} MB.", MOST_BYTES >> 20));
        }
        let content = fs::read(path).map_err(|e| e.to_string())?;
        let _ = writeln!(names, "{}  {}", hash::sha256(&content), visible(rel));
    }
    Ok(Files {
        count: list.len(),
        bytes,
        sha256: hash::sha256(names.as_bytes()),
    })
}

fn judge(target: &Path, started: Instant) -> (Decision, String) {
    let opts = ScanOptions {
        is_from_stranger: true,
        ..ScanOptions::default()
    };
    let read = read_files(target, &opts);
    let files = match read {
        Ok(files) => files,
        Err(why) => {
            return (
                Decision::Review,
                verdict(Decision::Review, &[plain(&why)], "", started),
            )
        }
    };
    let report = match scan_path_with_options(target, &opts) {
        Ok(report) => report,
        Err(e) => {
            let why = plain(&e.to_string());
            return (
                Decision::Review,
                verdict(Decision::Review, &[why], "", started),
            );
        }
    };
    let (decision, reasons, more) = judged(&report);
    let c = &report.counts;
    let or_null = |n: Option<u32>| n.map_or("null".to_string(), |n| n.to_string());
    // Set aside, and worth a look: nobody needs them for code that is fine.
    let settings: Vec<String> = [crate::config::FILE, signoff::FILE, crate::refused::FILE]
        .iter()
        .filter(|name| fs::symlink_metadata(target.join(name)).is_ok())
        .map(|name| format!("\"{name}\""))
        .collect();
    let rest = format!(
        "\"more_reasons\":{more},\"score\":{},\"covered_pct\":{},\"findings\":{{\"critical\":{},\"high\":{},\"medium\":{},\"low\":{},\"info\":{}}},\
         \"files\":{},\"bytes\":{},\"files_sha256\":\"{}\",\"in_tests\":{},\"settings_set_aside\":[{}],",
        or_null(report.scored.then_some(report.trust_score)),
        or_null(report.metrics.covered()),
        c.critical,
        c.high,
        c.medium,
        c.low,
        c.info,
        files.count,
        files.bytes,
        files.sha256,
        report.findings.iter().filter(|f| f.is_test_only()).count(),
        settings.join(",")
    );
    (decision, verdict(decision, &reasons, &rest, started))
}

pub fn run(args: &[String]) -> Result<ExitCode, String> {
    let mut target = None;
    let mut seconds = SECONDS;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--seconds" => {
                let given = args.next().and_then(|n| n.parse().ok());
                seconds = given.filter(|n| (1..=3600).contains(n)).ok_or(USAGE)?;
            }
            "--help" | "-h" => {
                println!("{USAGE}");
                return Ok(ExitCode::SUCCESS);
            }
            a if a.starts_with('-') || target.is_some() => return Err(USAGE.into()),
            a => target = Some(a.to_string()),
        }
    }
    let target = target.unwrap_or_else(|| ".".into());
    let target = Path::new(&target);
    if !target.exists() {
        return Err("no such file or folder".into());
    }

    let started = Instant::now();
    // Whoever is first prints. Exactly one answer comes out.
    static IS_TOLD: AtomicBool = AtomicBool::new(false);
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(seconds));
        if !IS_TOLD.swap(true, Ordering::SeqCst) {
            let why = plain(&format!(
                "It wasn't done after {seconds} s, which is the limit."
            ));
            print!("{}", verdict(Decision::Review, &[why], "", started));
            std::process::exit(1);
        }
    });
    let found = panic::catch_unwind(|| judge(target, started));
    let (decision, text) = found.unwrap_or_else(|_| {
        let why = plain("The scan broke off, which is a bug in rattle-guard. Please report it.");
        (
            Decision::Review,
            verdict(Decision::Review, &[why], "", started),
        )
    });
    if IS_TOLD.swap(true, Ordering::SeqCst) {
        // The other thread is about to end the program.
        thread::sleep(Duration::from_secs(5));
    }
    print!("{text}");
    Ok(match decision {
        Decision::Pass => ExitCode::SUCCESS,
        _ => ExitCode::FAILURE,
    })
}
