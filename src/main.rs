mod allow;
mod allows;
mod always;
mod baseline;
mod bazel;
mod cdecl;
mod chain;
mod changed;
mod changes;
mod cheat;
mod ci;
mod config;
mod deps;
mod digest;
mod doctor;
mod eval;
mod expr;
mod fields;
mod fix;
mod foreign;
mod git;
mod hash;
mod history;
mod holes;
mod hook;
mod implies;
mod intent;
mod json;
mod label;
mod left_out;
mod lexer;
mod lock;
mod lsp;
mod macros;
mod marks;
mod mcp;
mod model;
mod mutate;
mod output;
mod own;
mod own_file;
mod owners;
mod passes;
mod prove;
mod refused;
mod registry;
mod repair;
mod review;
mod rules;
mod says;
mod scanner;
mod scoring;
mod settings;
mod setup;
mod signoff;
mod speaks;
mod specs;
mod stack;
mod strength;
mod suggest;
mod supply;
mod sure;
mod tested;
mod traps;
mod tricks;
mod verify;

use std::env;
use std::fs;
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use baseline::Baseline;
use config::Config;
use model::Severity;
use output::text::visible;
use review::write_file;
use rules::{RULES, RULES_URL};
use scanner::{scan_path_with_options, ScanOptions};

fn main() -> ExitCode {
    // Windows gives the main thread 1 MB, which a long clause could use up.
    std::thread::Builder::new()
        .stack_size(scanner::STACK)
        .spawn(run)
        .ok()
        .and_then(|thread| thread.join().ok())
        .unwrap_or(ExitCode::from(2))
}

fn run() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        print_help();
        return ExitCode::SUCCESS;
    }

    match args[0].as_str() {
        "--help" | "-h" | "help" => {
            print_help();
            ExitCode::SUCCESS
        }
        "--version" | "-V" | "version" => {
            println!("rattle-guard {}", scanner::TOOL_VERSION);
            ExitCode::SUCCESS
        }
        "rules" => {
            print_rules();
            ExitCode::SUCCESS
        }
        "explain" => cmd_explain(&args[1..]),
        "review" => cmd_review(&args[1..]),
        "passes" => cmd_passes(&args[1..]),
        "fix" => cmd_fix(&args[1..]),
        "strength" => cmd_strength(&args[1..]),
        // Some agents add options of their own.
        "hook" => hook::run(),
        "history" => cmd_history(&args[1..]),
        "says" => cmd_says(&args[1..]),
        "suggest" => cmd_suggest(&args[1..]),
        "cheat" => cmd_cheat(&args[1..]),
        "comment" => cmd_comment(&args[1..]),
        "deps" => cmd_deps(&args[1..]),
        "mutate" => cmd_mutate(&args[1..]),
        "prove" => cmd_prove(&args[1..]),
        "mcp" => cmd_mcp(&args[1..]),
        // Editors add options of their own, such as `--stdio`.
        "lsp" => ExitCode::from(u8::from(!lsp::serve())),
        "init" => cmd_init(&args[1..]),
        "refuse" => cmd_refuse(&args[1..]),
        "repair" => cmd_repair(&args[1..]),
        "allows" => cmd_allows(&args[1..]),
        "badge" => cmd_badge(&args[1..]),
        "label" => cmd_label(&args[1..]),
        "verify" => cmd_verify(&args[1..]),
        "scan" => cmd_scan(&args[1..]),
        "doctor" => cmd_doctor(&args[1..]),
        "allowed" => cmd_allowed(&args[1..]),
        "registry" => registry::run(&args[1..]).unwrap_or_else(|e| {
            eprintln!("error: {e}");
            ExitCode::from(2)
        }),
        other => {
            eprintln!("error: unknown command '{other}'\n");
            print_help();
            ExitCode::from(2)
        }
    }
}

fn cmd_init(args: &[String]) -> ExitCode {
    let mut target = None;
    let mut settings = setup::Settings::default();
    for arg in args {
        match arg.as_str() {
            "--force" | "-f" => settings.force = true,
            "--badge" => settings.badge = true,
            "--dry-run" => settings.dry_run = true,
            "--help" | "-h" => {
                print_help();
                return ExitCode::SUCCESS;
            }
            flag if flag.starts_with('-') => {
                eprintln!("error: unknown option '{}'", visible(flag));
                return ExitCode::from(2);
            }
            pos => {
                if let Err(e) = set_target(&mut target, pos) {
                    eprintln!("error: {e}");
                    return ExitCode::from(2);
                }
            }
        }
    }
    settings.target = target.unwrap_or_else(|| ".".to_string()).into();
    match setup::run(&settings) {
        Ok(text) => {
            emit(&text);
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(2)
        }
    }
}

/// Prints to stdout. A reader that stops early, such as `head`, is no error.
fn emit(text: &str) {
    let mut out = std::io::stdout().lock();
    let _ = out.write_all(text.as_bytes()).and_then(|()| out.flush());
}

const FORMATS: &str = "pretty|json|sarif|markdown|github|gitlab|short|csv";

#[derive(Debug)]
struct ScanArgs {
    target: String,
    format: String,
    html: Option<String>,
    map: Option<String>,
    watch: bool,
    config: Option<String>,
    diff: Option<String>,
    new_only: bool,
    links: Option<String>,
    /// The commit that a review is for, and a file with the comments that are there.
    at: Option<String>,
    known: Option<String>,
    antt: Option<String>,
    prove: bool,
    max: Option<usize>,
    only: Option<String>,
    since: Option<String>,
    answers: Vec<String>,
    function: Option<String>,
    examples: Vec<suggest::Example>,
    outside: Option<deps::Follow>,
    /// The project that an agent works in.
    project: Option<PathBuf>,
    receipt: Option<String>,
    baseline: Option<String>,
    write_baseline: Option<String>,
    min_score: Option<u32>,
    min_covered: Option<u32>,
    min_strength: Option<u32>,
    fail_on: Option<Severity>,
    write: bool,
    approve: bool,
    allow_dirty: bool,
    contracts: bool,
    /// Whether `fix` prints hidden characters as they are.
    exact: bool,
    strict: bool,
    no_color: bool,
    all: bool,
    help: bool,
}

impl ScanArgs {
    fn parse(args: &[String]) -> Result<Self, String> {
        let mut out = ScanArgs {
            target: ".".into(),
            format: "pretty".into(),
            html: None,
            map: None,
            watch: false,
            config: None,
            diff: None,
            new_only: false,
            links: None,
            at: None,
            known: None,
            antt: None,
            prove: false,
            max: None,
            only: None,
            since: None,
            answers: Vec::new(),
            function: None,
            examples: Vec::new(),
            outside: None,
            project: None,
            receipt: None,
            baseline: None,
            write_baseline: None,
            min_score: None,
            min_covered: None,
            min_strength: None,
            fail_on: None,
            write: false,
            approve: false,
            allow_dirty: false,
            contracts: false,
            exact: false,
            strict: false,
            no_color: env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty()),
            all: false,
            help: false,
        };
        let mut target = None;
        let mut only_paths = false;
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            // `--name=value` is the same as `--name value`.
            let (name, inline) = match arg.split_once('=') {
                Some((n, v)) if n.starts_with("--") && !only_paths => (n, Some(v.to_string())),
                _ => (arg.as_str(), None),
            };
            let mut has_inline = inline.is_some();
            let mut inline = inline;
            let mut value = |what: &str| {
                has_inline = false;
                inline
                    .take()
                    .or_else(|| args.next().cloned())
                    .ok_or_else(|| format!("{name} requires {what}"))
            };
            match name {
                _ if only_paths => set_target(&mut target, arg)?,
                "--" => only_paths = true,
                "--format" | "-f" => {
                    let format = value(&format!("a value ({FORMATS})"))?.to_ascii_lowercase();
                    let is_other = matches!(format.as_str(), "md" | "cyclonedx" | "review");
                    if !is_other && !FORMATS.split('|').any(|f| f == format) {
                        return Err(format!(
                            "unknown format '{}'; expected {FORMATS}",
                            visible(&format)
                        ));
                    }
                    out.format = format;
                }
                "--html" => out.html = Some(value("an output file path")?),
                "--map" => out.map = Some(value("an output file path")?),
                "--watch" => out.watch = true,
                "--config" | "-c" => out.config = Some(value("a path to rattle-guard.toml")?),
                "--diff" => out.diff = Some(value("a git base ref (e.g. origin/main)")?),
                "--new-only" => out.new_only = true,
                "--prove" => out.prove = true,
                "--antt" => out.antt = Some(value("the path of AnTT's program")?),
                "--max" => {
                    let text = value("how many to try")?;
                    let max = text.parse().ok().filter(|n| *n > 0);
                    out.max =
                        Some(max.ok_or_else(|| format!("invalid --max '{}'", visible(&text)))?);
                }
                "--only" => out.only = Some(value("a file or folder")?),
                "--since" => out.since = Some(value("a git ref (e.g. v1.0)")?),
                "--answer" => out
                    .answers
                    .push(value("a call and its answer, as in \"larger(1, 2) = 2\"")?),
                "--function" => out.function = Some(value("the name of a function")?),
                "--example" => {
                    let text = value("a call and its answer, as in \"larger(1, 2) = 2\"")?;
                    out.examples
                        .push(suggest::Example::read(&text).ok_or_else(|| {
                            format!(
                                "can't read --example '{}'; write it as in \"larger(1, 2) = 2\"",
                                visible(&text)
                            )
                        })?);
                }
                "--outside" => {
                    out.outside.get_or_insert_with(Default::default);
                }
                "--external" => {
                    let dir = value("the folder of modules that Bazel fetched")?;
                    out.outside = Some(deps::Follow {
                        external: Some(dir.into()),
                    });
                }
                "--links" => out.links = Some(value("the URL of a commit's files")?),
                "--at" => out.at = Some(value("a commit")?),
                "--known" => out.known = Some(value("a file with comments")?),
                "--receipt" => out.receipt = Some(value("a file from verify --receipt")?),
                "--baseline" => out.baseline = Some(value("a baseline file path")?),
                "--write-baseline" => out.write_baseline = Some(value("an output file path")?),
                "--min-score" => {
                    let text = value("a number between 0 and 100")?;
                    out.min_score = match text.parse::<u32>() {
                        Ok(v) if v <= 100 => Some(v),
                        _ => {
                            return Err(format!(
                                "invalid --min-score '{}'; expected 0..=100",
                                visible(&text)
                            ))
                        }
                    };
                }
                "--min-covered" => {
                    let text = value("a number between 0 and 100")?;
                    out.min_covered = match text.parse::<u32>() {
                        Ok(v) if v <= 100 => Some(v),
                        _ => {
                            return Err(format!(
                                "invalid --min-covered '{}'; expected 0..=100",
                                visible(&text)
                            ))
                        }
                    };
                }
                "--min-strength" => {
                    let text = value("a number between 1 and 100")?;
                    out.min_strength = match text.parse::<u32>() {
                        Ok(v) if (1..=100).contains(&v) => Some(v),
                        _ => {
                            return Err(format!(
                                "invalid --min-strength '{}'; expected 1..=100",
                                visible(&text)
                            ))
                        }
                    };
                }
                "--fail-on" => {
                    let text = value("a severity (critical|high|medium|low|info)")?;
                    out.fail_on = Some(
                        Severity::parse(&text)
                            .ok_or_else(|| format!("invalid --fail-on '{}'", visible(&text)))?,
                    );
                }
                "--write" => out.write = true,
                "--approve" => out.approve = true,
                "--allow-dirty" => out.allow_dirty = true,
                "--contracts" => out.contracts = true,
                "--exact" => out.exact = true,
                "--strict" => out.strict = true,
                "--no-color" => out.no_color = true,
                "--all" => out.all = true,
                "--help" | "-h" => out.help = true,
                flag if flag.starts_with('-') && flag != "-" => {
                    return Err(format!("unknown option '{}'", visible(flag)));
                }
                _ => set_target(&mut target, arg)?,
            }
            if has_inline {
                return Err(format!("{name} takes no value"));
            }
        }
        if out.new_only && out.diff.is_none() {
            return Err("--new-only needs --diff".into());
        }
        out.target = target.unwrap_or(out.target);
        Ok(out)
    }

    /// The settings from the config file, with this command line on top.
    fn options(&mut self) -> Result<ScanOptions, String> {
        let target = Path::new(&self.target);
        let cfg = match &self.config {
            Some(path) => Config::load_file(Path::new(path))?,
            None => {
                let dir = if target.is_dir() {
                    target
                } else {
                    target.parent().unwrap_or_else(|| Path::new("."))
                };
                // The top of the project comes first, wherever in it the scan starts.
                let top = match &self.project {
                    Some(top) => Config::of_project(top)?,
                    None => None,
                };
                match top {
                    Some(found) => found,
                    None => Config::of_project(dir)?.unwrap_or_default(),
                }
            }
        };
        self.min_score = self.min_score.or(cfg.min_score);
        self.min_covered = self.min_covered.or(cfg.min_covered);
        self.fail_on = self.fail_on.or(cfg.fail_on);
        let only_files = match &self.diff {
            Some(base) => Some(git::changed_files(target, base, scanner::is_scanned)?),
            None => None,
        };
        let baseline = match &self.baseline {
            Some(path) => {
                let text = fs::read_to_string(path)
                    .map_err(|e| format!("failed to read baseline '{}': {e}", visible(path)))?;
                Some(
                    Baseline::parse(&text)
                        .map_err(|e| format!("baseline '{}': {e}", visible(path)))?,
                )
            }
            None => None,
        };
        Ok(ScanOptions {
            ignore_prefixes: cfg.ignore,
            disable_rules: cfg.disable_rules,
            only_files,
            diff_base: self.diff.clone(),
            new_only: self.new_only,
            baseline,
            facts: None,
            own_rules: cfg.rules,
            locked: cfg.locked,
            settings: self.config.as_ref().and_then(|path| {
                let file = Path::new(path).canonicalize().ok()?;
                let dir = if target.is_dir() {
                    target
                } else {
                    target.parent()?
                };
                let rel = file.strip_prefix(dir.canonicalize().ok()?).ok()?;
                Some(rel.to_string_lossy().replace('\\', "/"))
            }),
            reviewed: signoff::Reviewed::load(target)?,
            refused: refused::Refused::load(target)?.map(std::sync::Arc::new),
            is_from_stranger: false,
        })
    }
}

fn set_target(target: &mut Option<String>, path: &str) -> Result<(), String> {
    match target {
        Some(first) => Err(format!(
            "expected one path, got '{}' and '{}'",
            visible(first),
            visible(path)
        )),
        None => {
            *target = Some(path.to_string());
            Ok(())
        }
    }
}

/// The files that a scan reads, with their sizes and times.
fn state_of(target: &Path) -> Vec<(PathBuf, u64, Option<std::time::SystemTime>)> {
    let mut found = Vec::new();
    let mut folders = vec![(target.to_path_buf(), 0)];
    while let Some((path, depth)) = folders.pop() {
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.is_dir() && depth < 64 {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if depth > 0 && (name.starts_with('.') || matches!(name, "target" | "node_modules")) {
                continue;
            }
            let entries = fs::read_dir(&path).into_iter().flatten().flatten();
            folders.extend(entries.map(|e| (e.path(), depth + 1)));
        } else if meta.is_file() && (depth == 0 || scanner::is_scanned(&path)) {
            found.push((path, meta.len(), meta.modified().ok()));
        }
    }
    found.sort();
    found
}

/// Scans again after each change, until it is stopped.
fn watch(args: &[String]) -> ExitCode {
    let args: Vec<String> = args.iter().filter(|a| *a != "--watch").cloned().collect();
    let target = match ScanArgs::parse(&args) {
        Ok(parsed) => PathBuf::from(parsed.target),
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    if !target.exists() {
        eprintln!(
            "error: path not found: {}",
            visible(&target.to_string_lossy())
        );
        return ExitCode::from(2);
    }
    let mut seen = None;
    loop {
        let now = state_of(&target);
        if seen.as_ref() != Some(&now) {
            if std::io::stdout().is_terminal() {
                emit("\x1b[2J\x1b[H");
            }
            if let Err(e) = run_scan(&args) {
                // A half-saved settings file is no reason to stop.
                eprintln!("error: {e}");
            }
            emit("\nWatching for changes. Ctrl+C stops it.\n");
            seen = Some(now);
        }
        std::thread::sleep(std::time::Duration::from_millis(400));
    }
}

fn cmd_scan(args: &[String]) -> ExitCode {
    if args
        .iter()
        .take_while(|a| *a != "--")
        .any(|a| a == "--watch")
    {
        return watch(args);
    }
    match run_scan(args) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(2)
        }
    }
}

fn run_scan(args: &[String]) -> Result<ExitCode, String> {
    let mut args = ScanArgs::parse(args)?;
    if args.help {
        print_help();
        return Ok(ExitCode::SUCCESS);
    }
    if args.min_strength.is_some() {
        return Err("--min-strength is for `rattle-guard strength`".into());
    }
    if args.format == "cyclonedx" {
        return Err("--format cyclonedx is for `rattle-guard deps`".into());
    }
    let mut opts = args.options()?;
    if args.prove || args.antt.is_some() {
        let prover = prove::Prover::find(args.antt.as_deref())?;
        opts.facts = Some(prove::facts(Path::new(&args.target), &opts, &prover)?);
    }
    let mut report = scan_path_with_options(Path::new(&args.target), &opts)
        .map_err(|e| visible(&e.to_string()))?;

    if let Some(path) = &args.write_baseline {
        let known = Baseline::from_findings(&report.findings);
        write_file(Path::new(path), &known.render())
            .map_err(|e| format!("failed to write baseline '{}': {e}", visible(path)))?;
        emit(&format!(
            "Wrote {} known finding(s) to {}\n",
            known.len(),
            visible(path)
        ));
        return Ok(ExitCode::SUCCESS);
    }
    if matches!(args.format.as_str(), "json" | "sarif") {
        report.fixes = suggest::all_fixes(Path::new(&args.target), &opts, &report.findings)
            .map_err(|e| visible(&e.to_string()))?;
    }
    // What the code accepts with a reason is in the report, and stops no build.
    let is_open = |f: &&model::Finding| f.allowed.is_none();
    let worst = report
        .findings
        .iter()
        .filter(is_open)
        .map(|f| f.severity)
        .max();
    if !args.all {
        digest::group(&mut report);
    }
    if let Some(path) = &args.html {
        write_file(Path::new(path), &output::html::render(&report))
            .map_err(|e| format!("failed to write HTML report '{}': {e}", visible(path)))?;
    }

    emit(&match args.format.as_str() {
        "json" => output::json::render(&report),
        "sarif" => output::sarif::render(&report),
        "markdown" | "md" => output::markdown::render(&report),
        "github" => output::github::render(&report),
        "gitlab" => output::gitlab::render(&report),
        "short" => output::short::render(&report),
        "csv" => output::csv::render(&report),
        _ => {
            let color = !args.no_color && std::io::stdout().is_terminal();
            output::pretty::render(&report, color, args.all)
        }
    });

    let reaches = |least: Severity| worst.is_some_and(|w| w >= least);
    let mut failed = args.strict && reaches(Severity::Low);
    failed |= args.fail_on.is_some_and(reaches);
    let not_parsed = report.not_parsed().len();
    if not_parsed > 0 {
        // What wasn't read can't pass, whatever the gate asks for.
        let has_gate = args.min_score.is_some() || args.min_covered.is_some();
        if args.strict || args.fail_on.is_some() || has_gate {
            eprintln!(
                "error: {} (RG038)",
                report
                    .unread_lines()
                    .iter()
                    .map(|l| visible(l))
                    .collect::<Vec<_>>()
                    .join("\n  ")
            );
            failed = true;
        }
    } else if let Some(min) = args.min_score {
        if report.scored {
            failed |= report.trust_score < min;
        } else if args.diff.is_none() {
            // An empty scan must not pass a gate. A diff with no Rattle code may.
            eprintln!(
                "error: nothing to score in '{}': no function here has a contract",
                visible(&args.target)
            );
            failed = true;
        }
    }
    // Without a public function, there is nothing that has to be covered.
    if let (Some(min), Some(covered)) = (args.min_covered, report.metrics.covered()) {
        if covered < min {
            eprintln!("error: {covered}% of the public functions have a contract, and --min-covered asks for {min}%");
            failed = true;
        }
    }
    Ok(if failed {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    })
}

fn cmd_review(args: &[String]) -> ExitCode {
    let run = || -> Result<String, String> {
        let mut args = ScanArgs::parse(args)?;
        if args.help {
            print_help();
            return Ok(String::new());
        }
        let opts = args.options()?;
        let target = Path::new(&args.target);
        if args.approve {
            return signoff::approve(target, &opts, args.function.as_deref());
        }
        review::render(target, &opts).map_err(|e| visible(&e.to_string()))
    };
    match run() {
        Ok(text) => {
            emit(&text);
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(2)
        }
    }
}

fn cmd_passes(args: &[String]) -> ExitCode {
    let run = || -> Result<ExitCode, String> {
        let mut args = ScanArgs::parse(args)?;
        if args.help {
            print_help();
            return Ok(ExitCode::SUCCESS);
        }
        let opts = args.options()?;
        let found =
            passes::run(Path::new(&args.target), &opts).map_err(|e| visible(&e.to_string()))?;
        emit(&match args.format.as_str() {
            "json" => found.json(),
            "pretty" => found.text(&args.target, args.all),
            _ => return Err("`passes` prints pretty or json".into()),
        });
        let opened = found.opened.is_some_and(|o| !o.is_empty());
        Ok(ExitCode::from(u8::from(args.strict && opened)))
    };
    run().unwrap_or_else(|e| {
        eprintln!("error: {e}");
        ExitCode::from(2)
    })
}

fn cmd_fix(args: &[String]) -> ExitCode {
    let run = || -> Result<ExitCode, String> {
        let mut args = ScanArgs::parse(args)?;
        if args.help {
            print_help();
            return Ok(ExitCode::SUCCESS);
        }
        let opts = args.options()?;
        let target = Path::new(&args.target);
        let found =
            fix::find(target, &opts, args.contracts).map_err(|e| visible(&e.to_string()))?;
        if args.write {
            found.write(target, &opts, args.allow_dirty)?;
        }
        match args.format.as_str() {
            "json" => emit(&found.json(args.write)),
            "review" => {
                let (Some(base), Some(at)) = (&args.diff, &args.at) else {
                    return Err("a review needs --diff REF and --at COMMIT".into());
                };
                git::check_ref(at)?;
                if args.write || !target.is_dir() {
                    return Err("a review is of a folder, and writes nothing in it".into());
                }
                let known = match &args.known {
                    Some(file) => fs::read_to_string(file)
                        .map_err(|e| format!("can't read '{}': {e}", visible(file)))?,
                    None => String::new(),
                };
                emit(&found.review(target, base, at, &known));
            }
            "pretty" => {
                if !args.write {
                    let dir = if target.is_dir() {
                        target
                    } else {
                        target.parent().unwrap_or(target)
                    };
                    let is_terminal = std::io::stdout().is_terminal();
                    emit(&found.patch(&git::prefix(dir), is_terminal, !args.no_color, args.exact));
                }
                eprint!("{}", found.summary(args.write));
            }
            _ => return Err("`fix` prints pretty, json or review".into()),
        }
        Ok(ExitCode::from(u8::from(
            args.strict && !args.write && !found.is_empty(),
        )))
    };
    run().unwrap_or_else(|e| {
        eprintln!("error: {e}");
        ExitCode::from(2)
    })
}

fn cmd_strength(args: &[String]) -> ExitCode {
    let run = || -> Result<ExitCode, String> {
        let mut args = ScanArgs::parse(args)?;
        if args.help {
            print_help();
            return Ok(ExitCode::SUCCESS);
        }
        let opts = args.options()?;
        // Only what the contracts of the changed files say now.
        let now = ScanOptions {
            diff_base: None,
            ..opts
        };
        let found =
            passes::run(Path::new(&args.target), &now).map_err(|e| visible(&e.to_string()))?;
        let rated = strength::of(&found);
        emit(&match args.format.as_str() {
            "json" => rated.json(),
            "pretty" => rated.text(&args.target, args.all),
            _ => return Err("`strength` prints pretty or json".into()),
        });
        let too_weak = args.min_strength.map_or(0, |least| rated.below(least));
        if too_weak > 0 {
            eprintln!("error: {too_weak} contract(s) refuse less than --min-strength asks for");
        }
        Ok(ExitCode::from(u8::from(too_weak > 0)))
    };
    run().unwrap_or_else(|e| {
        eprintln!("error: {e}");
        ExitCode::from(2)
    })
}

fn cmd_repair(args: &[String]) -> ExitCode {
    let run = || -> Result<ExitCode, String> {
        let mut args = ScanArgs::parse(args)?;
        if args.help {
            print_help();
            return Ok(ExitCode::SUCCESS);
        }
        let opts = args.options()?;
        let found = repair::run(Path::new(&args.target), &opts, args.function.as_deref())
            .map_err(|e| visible(&e.to_string()))?;
        match args.format.as_str() {
            "json" => emit(&repair::json(&found)),
            "pretty" => emit(&repair::text(&found, &args.target)),
            _ => return Err("`repair` prints pretty or json".into()),
        }
        Ok(ExitCode::from(u8::from(args.strict && !found.is_empty())))
    };
    run().unwrap_or_else(|e| {
        eprintln!("error: {e}");
        ExitCode::from(2)
    })
}

fn cmd_refuse(args: &[String]) -> ExitCode {
    let run = || -> Result<String, String> {
        let is_dry = args.iter().any(|a| a == "--dry-run");
        let args: Vec<String> = args.iter().filter(|a| *a != "--dry-run").cloned().collect();
        let mut args = ScanArgs::parse(&args)?;
        if args.help {
            print_help();
            return Ok(String::new());
        }
        let opts = args.options()?;
        let target = Path::new(&args.target);
        refused::write(
            target,
            &opts,
            args.function.as_deref(),
            &args.answers,
            is_dry,
        )
    };
    match run() {
        Ok(text) => {
            emit(&text);
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(2)
        }
    }
}

fn cmd_allows(args: &[String]) -> ExitCode {
    let run = || -> Result<ExitCode, String> {
        let mut args = ScanArgs::parse(args)?;
        if args.help {
            print_help();
            return Ok(ExitCode::SUCCESS);
        }
        // `-` reads one a line, for a script that has many.
        let mut texts = Vec::new();
        for answer in &args.answers {
            if answer == "-" {
                let text = std::io::read_to_string(std::io::stdin())
                    .map_err(|e| format!("can't read stdin: {e}"))?;
                let lines = text.lines().filter(|l| !l.trim().is_empty());
                texts.extend(lines.map(str::to_string));
            } else {
                texts.push(answer.clone());
            }
        }
        if texts.is_empty() {
            return Err("give a call and its answer, as in: rattle-guard allows . --answer \"larger(1, 2) = 2\"".into());
        }
        let asked: Result<Vec<_>, _> = texts.iter().map(|t| allows::Asked::read(t)).collect();
        let opts = args.options()?;
        let found = allows::run(Path::new(&args.target), &opts, &asked?)?;
        emit(&match args.format.as_str() {
            "json" => found.json(),
            "pretty" => found.text(),
            _ => return Err("`allows` prints pretty or json".into()),
        });
        Ok(ExitCode::from(u8::from(found.has_refused())))
    };
    run().unwrap_or_else(|e| {
        eprintln!("error: {e}");
        ExitCode::from(2)
    })
}

fn cmd_history(args: &[String]) -> ExitCode {
    let run = || -> Result<ExitCode, String> {
        let mut args = ScanArgs::parse(args)?;
        if args.help {
            print_help();
            return Ok(ExitCode::SUCCESS);
        }
        let opts = args.options()?;
        let asked = history::Asked {
            since: args.since.as_deref(),
            most: args.max.unwrap_or(2_000),
            function: args.function.as_deref(),
            all: args.all,
        };
        let found = history::run(Path::new(&args.target), &opts, &asked)?;
        emit(&match args.format.as_str() {
            "json" => found.json(),
            "pretty" => found.text(&args.target),
            _ => return Err("`history` prints pretty or json".into()),
        });
        Ok(ExitCode::from(u8::from(args.strict && found.has_open())))
    };
    run().unwrap_or_else(|e| {
        eprintln!("error: {e}");
        ExitCode::from(2)
    })
}

fn cmd_says(args: &[String]) -> ExitCode {
    let run = || -> Result<ExitCode, String> {
        let mut args = ScanArgs::parse(args)?;
        if args.help {
            print_help();
            return Ok(ExitCode::SUCCESS);
        }
        let opts = args.options()?;
        let found =
            says::run(Path::new(&args.target), &opts).map_err(|e| visible(&e.to_string()))?;
        emit(&match args.format.as_str() {
            "json" => says::json(&found),
            "pretty" => says::text(&found, &args.target),
            _ => return Err("`says` prints pretty or json".into()),
        });
        Ok(ExitCode::SUCCESS)
    };
    run().unwrap_or_else(|e| {
        eprintln!("error: {e}");
        ExitCode::from(2)
    })
}

fn cmd_suggest(args: &[String]) -> ExitCode {
    let run = || -> Result<ExitCode, String> {
        let mut args = ScanArgs::parse(args)?;
        if args.help {
            print_help();
            return Ok(ExitCode::SUCCESS);
        }
        let opts = args.options()?;
        let found = suggest::run(Path::new(&args.target), &opts, &args.examples)
            .map_err(|e| visible(&e.to_string()))?;
        emit(&match args.format.as_str() {
            "json" => suggest::json(&found),
            "pretty" => suggest::text(&found, &args.target),
            _ => return Err("`suggest` prints pretty or json".into()),
        });
        Ok(ExitCode::SUCCESS)
    };
    run().unwrap_or_else(|e| {
        eprintln!("error: {e}");
        ExitCode::from(2)
    })
}

/// `cheat --rattle`, whose options after `--` belong to Bazel.
fn ask_rattle(args: &[String]) -> Result<ExitCode, String> {
    let cut = args.iter().position(|a| a == "--").unwrap_or(args.len());
    let mut settings = verify::Settings {
        bazel: None,
        targets: Vec::new(),
        options: args.get(cut + 1..).unwrap_or_default().to_vec(),
        limit: Duration::from_secs(4 * 3600),
        fresh: false,
    };
    let mut is_run = false;
    let mut own = Vec::new();
    let mut rest = args[..cut].iter();
    while let Some(arg) = rest.next() {
        let mut value = || {
            rest.next()
                .cloned()
                .ok_or_else(|| format!("'{}' needs a value", visible(arg)))
        };
        match arg.as_str() {
            "--rattle" => {}
            "--run" => is_run = true,
            "--bazel" => settings.bazel = Some(value()?.into()),
            "--minutes" => settings.limit = minutes(&value()?)?,
            _ => own.push(arg.clone()),
        }
    }
    let mut args = ScanArgs::parse(&own)?;
    let opts = args.options()?;
    let path = Path::new(&args.target);
    if !is_run {
        emit(&holes::plan(path, &opts)?);
        return Ok(ExitCode::from(3));
    }
    let say = |line: &str| eprint!("{line}");
    let (found, tried) = holes::run(path, &opts, &settings, args.max.unwrap_or(50), say)?;
    let color = !args.no_color && std::io::stdout().is_terminal();
    emit(&match args.format.as_str() {
        "json" => cheat::json(&found),
        "pretty" => cheat::text(&found, tried, &args.target, color),
        _ => return Err("`cheat` prints pretty or json".into()),
    });
    Ok(ExitCode::from(u8::from(args.strict && !found.is_empty())))
}

fn minutes(text: &str) -> Result<Duration, String> {
    let given = text.parse().ok().filter(|n: &u64| (1..=10_000).contains(n));
    let minutes = given.ok_or("'--minutes' needs a number from 1 to 10000")?;
    Ok(Duration::from_secs(minutes * 60))
}

fn cmd_cheat(args: &[String]) -> ExitCode {
    let run = || -> Result<ExitCode, String> {
        if args
            .iter()
            .take_while(|a| *a != "--")
            .any(|a| a == "--rattle")
        {
            return ask_rattle(args);
        }
        let mut args = ScanArgs::parse(args)?;
        if args.help {
            print_help();
            return Ok(ExitCode::SUCCESS);
        }
        let opts = args.options()?;
        let prover = if args.prove || args.antt.is_some() {
            Some(prove::Prover::find(args.antt.as_deref())?)
        } else {
            None
        };
        let (found, tried) = cheat::run(Path::new(&args.target), &opts, prover.as_ref())?;
        let color = !args.no_color && std::io::stdout().is_terminal();
        emit(&match args.format.as_str() {
            "json" => cheat::json(&found),
            "pretty" => cheat::text(&found, tried, &args.target, color),
            _ => return Err("`cheat` prints pretty or json".into()),
        });
        Ok(ExitCode::from(u8::from(args.strict && !found.is_empty())))
    };
    run().unwrap_or_else(|e| {
        eprintln!("error: {e}");
        ExitCode::from(2)
    })
}

fn cmd_prove(args: &[String]) -> ExitCode {
    let run = || -> Result<ExitCode, String> {
        let mut args = ScanArgs::parse(args)?;
        if args.help {
            print_help();
            return Ok(ExitCode::SUCCESS);
        }
        let opts = args.options()?;
        let prover = prove::Prover::find(args.antt.as_deref())?;
        let found = prove::run(Path::new(&args.target), &opts, &prover)?;
        emit(&match args.format.as_str() {
            "json" => found.json(),
            "pretty" => {
                let text = found.text(&args.target);
                if args.no_color || !std::io::stdout().is_terminal() {
                    text
                } else {
                    text.replace("\n    PROVED", "\n    \x1b[1;32mPROVED\x1b[0m")
                        .replace("\n    Not proved", "\n    \x1b[1;33mNot proved\x1b[0m")
                }
            }
            _ => return Err("`prove` prints pretty or json".into()),
        });
        Ok(ExitCode::from(u8::from(args.strict && found.has_bad())))
    };
    run().unwrap_or_else(|e| {
        eprintln!("error: {e}");
        ExitCode::from(2)
    })
}

fn cmd_mutate(args: &[String]) -> ExitCode {
    let run = || -> Result<ExitCode, String> {
        // The rest belongs to the command, whatever it looks like.
        let cut = args.iter().position(|a| a == "--").unwrap_or(args.len());
        let mut own = ScanArgs::parse(&args[..cut])?;
        if own.help {
            print_help();
            return Ok(ExitCode::SUCCESS);
        }
        let command = args.get(cut + 1..).unwrap_or_default().to_vec();
        if command.is_empty() {
            return Err("give the command that checks your code, as in: rattle-guard mutate . -- bazel build //:my_crate".into());
        }
        let opts = own.options()?;
        let settings = mutate::Settings {
            most: own.max.unwrap_or(20),
            only: own.only.clone(),
            command,
        };
        let found = mutate::run(Path::new(&own.target), &opts, &settings, |line| {
            eprint!("{line}")
        })?;
        emit(&match own.format.as_str() {
            "json" => found.json(),
            "pretty" => found.text(),
            _ => return Err("`mutate` prints pretty or json".into()),
        });
        Ok(ExitCode::from(u8::from(own.strict && found.has_accepted())))
    };
    run().unwrap_or_else(|e| {
        eprintln!("error: {e}");
        ExitCode::from(2)
    })
}

fn cmd_verify(args: &[String]) -> ExitCode {
    let run = || -> Result<ExitCode, String> {
        // The rest belongs to Bazel, whatever it looks like.
        let cut = args.iter().position(|a| a == "--").unwrap_or(args.len());
        let mut settings = verify::Settings {
            bazel: None,
            targets: Vec::new(),
            options: args.get(cut + 1..).unwrap_or_default().to_vec(),
            limit: Duration::from_secs(4 * 3600),
            fresh: false,
        };
        let (mut target, mut receipt, mut checked) = (None, None, None);
        let (mut is_run, mut is_json, mut is_all, mut is_strict) = (false, false, false, false);
        let mut rest = args[..cut].iter();
        while let Some(arg) = rest.next() {
            let mut value = || {
                rest.next()
                    .cloned()
                    .ok_or_else(|| format!("'{}' needs a value", visible(arg)))
            };
            match arg.as_str() {
                "-h" | "--help" => {
                    print_help();
                    return Ok(ExitCode::SUCCESS);
                }
                "--run" => is_run = true,
                "--fresh" => settings.fresh = true,
                "--all" => is_all = true,
                "--strict" => is_strict = true,
                "--bazel" => settings.bazel = Some(value()?.into()),
                "--target" => settings.targets.push(value()?),
                "--receipt" => receipt = Some(value()?),
                "--check" => checked = Some(value()?),
                "--minutes" => settings.limit = minutes(&value()?)?,
                "--format" => match value()?.as_str() {
                    "json" => is_json = true,
                    "pretty" => is_json = false,
                    _ => return Err("`verify` prints pretty or json".into()),
                },
                flag if flag.starts_with('-') => {
                    return Err(format!("unknown option '{}'", visible(flag)));
                }
                pos => set_target(&mut target, pos)?,
            }
        }
        let target = target.unwrap_or_else(|| ".".to_string());
        let path = Path::new(&target);
        let opts = ScanArgs::parse(&["--".to_string(), target.clone()])?.options()?;
        if let Some(file) = checked {
            let text = fs::read_to_string(&file)
                .map_err(|e| format!("can't read '{}': {e}", visible(&file)))?;
            let found = verify::check(&text, path, &opts)?;
            emit(&found.text());
            return Ok(ExitCode::from(u8::from(!found.is_same())));
        }
        if !is_run {
            emit(&verify::plan(path, &opts, &settings)?);
            return Ok(ExitCode::from(3));
        }
        let found = verify::run(path, &opts, &settings)?;
        if let Some(file) = &receipt {
            verify::save(Path::new(file), &found.receipt())?;
        }
        emit(&if is_json {
            found.json() + "\n"
        } else {
            found.text(is_all)
        });
        let is_fine = if is_strict {
            found.is_strong()
        } else {
            found.is_proved()
        };
        Ok(ExitCode::from(u8::from(!is_fine)))
    };
    run().unwrap_or_else(|e| {
        eprintln!("error: {e}");
        ExitCode::from(2)
    })
}

fn cmd_deps(args: &[String]) -> ExitCode {
    let run = || -> Result<ExitCode, String> {
        let mut args = ScanArgs::parse(args)?;
        if args.help {
            print_help();
            return Ok(ExitCode::SUCCESS);
        }
        // `--diff` compares the whole of it, and not only the files that changed.
        let base = args.diff.take();
        let opts = args.options()?;
        let found = deps::run(Path::new(&args.target), &opts, args.outside.as_ref())
            .map_err(|e| visible(&e.to_string()))?;
        if let Some(base) = &base {
            if args.outside.is_some() || args.map.is_some() {
                return Err("`deps --diff` goes without --outside and --map".into());
            }
            let old = deps::at(Path::new(&args.target), base, &opts).map_err(|e| visible(&e))?;
            let change = found.since(&old);
            emit(&match args.format.as_str() {
                "json" => change.json(),
                "pretty" => change.text(base),
                _ => return Err("`deps --diff` prints pretty or json".into()),
            });
            return Ok(ExitCode::from(u8::from(args.strict && change.is_more())));
        }
        if let Some(path) = &args.map {
            let name = fs::canonicalize(&args.target)
                .ok()
                .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()));
            let page = found.map(&name.unwrap_or_else(|| args.target.clone()));
            write_file(Path::new(path), &page)
                .map_err(|e| format!("failed to write the map '{}': {e}", visible(path)))?;
        }
        emit(&match args.format.as_str() {
            "json" => found.json(),
            "cyclonedx" => found.bom(),
            "pretty" => found.text(&args.target, args.all),
            _ => return Err("`deps` prints pretty, json or cyclonedx".into()),
        });
        Ok(ExitCode::from(u8::from(args.strict && found.has_trust())))
    };
    run().unwrap_or_else(|e| {
        eprintln!("error: {e}");
        ExitCode::from(2)
    })
}

fn cmd_allowed(args: &[String]) -> ExitCode {
    let run = || -> Result<ExitCode, String> {
        let mut args = ScanArgs::parse(args)?;
        if args.help {
            print_help();
            return Ok(ExitCode::SUCCESS);
        }
        let opts = args.options()?;
        let all =
            allow::list(Path::new(&args.target), &opts).map_err(|e| visible(&e.to_string()))?;
        emit(&match args.format.as_str() {
            "json" => allow::json(&all),
            "pretty" => allow::text(&all),
            _ => return Err("`allowed` prints pretty or json".into()),
        });
        Ok(ExitCode::from(u8::from(
            args.strict && allow::has_idle(&all),
        )))
    };
    run().unwrap_or_else(|e| {
        eprintln!("error: {e}");
        ExitCode::from(2)
    })
}

fn cmd_doctor(args: &[String]) -> ExitCode {
    let run = || -> Result<ExitCode, String> {
        let mut args = ScanArgs::parse(args)?;
        if args.help {
            print_help();
            return Ok(ExitCode::SUCCESS);
        }
        let target = args.target.clone();
        // Settings that can't be read are one of the things to tell.
        let opts = args.options();
        let found = doctor::run(Path::new(&target), opts).map_err(|e| visible(&e.to_string()))?;
        emit(&found.text());
        Ok(ExitCode::from(u8::from(found.is_broken())))
    };
    run().unwrap_or_else(|e| {
        eprintln!("error: {e}");
        ExitCode::from(2)
    })
}

fn cmd_comment(args: &[String]) -> ExitCode {
    let run = || -> Result<(), String> {
        let mut args = ScanArgs::parse(args)?;
        if args.help {
            print_help();
            return Ok(());
        }
        if args.diff.is_none() {
            return Err("`comment` needs --diff REF".into());
        }
        args.new_only = true;
        let opts = args.options()?;
        let target = Path::new(&args.target);
        let failed = |e: std::io::Error| visible(&e.to_string());
        let mut report = scan_path_with_options(target, &opts).map_err(failed)?;
        digest::group(&mut report);
        let opened = passes::run(target, &opts).map_err(failed)?.opened;
        // For all crates, and not only those that changed. A commit that can't be read is no reason
        // to say nothing at all.
        let all = ScanOptions {
            ignore_prefixes: opts.ignore_prefixes.clone(),
            disable_rules: opts.disable_rules.clone(),
            ..ScanOptions::default()
        };
        let base = opts.diff_base.as_deref().unwrap_or_default();
        let reach = match (deps::run(target, &all, None), deps::at(target, base, &all)) {
            (Ok(now), Ok(old)) => now.since(&old).reach(),
            _ => String::new(),
        };
        let proofs = match &args.receipt {
            None => output::comment::Proofs::NotAsked,
            Some(file) => match fs::read_to_string(file) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    output::comment::Proofs::Failed
                }
                Err(e) => return Err(format!("can't read '{}': {e}", visible(file))),
                // For the whole workspace, as `verify` does.
                Ok(text) => {
                    let all =
                        ScanArgs::parse(&["--".to_string(), args.target.clone()])?.options()?;
                    output::comment::Proofs::Checked(verify::check(&text, target, &all)?)
                }
            },
        };
        emit(&output::comment::render(
            &report,
            &opened.unwrap_or_default(),
            &proofs,
            &reach,
            args.links.as_deref(),
        ));
        Ok(())
    };
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(2)
        }
    }
}

fn cmd_explain(args: &[String]) -> ExitCode {
    let (id, is_json) = match args {
        [id] => (id, false),
        [id, f, json] | [f, json, id] if f == "--format" && json == "json" => (id, true),
        _ => {
            eprintln!("error: expected one rule, as in `rattle-guard explain RG001`");
            return ExitCode::from(2);
        }
    };
    if is_json {
        if let Some(r) = RULES.iter().find(|r| r.id.eq_ignore_ascii_case(id)) {
            let field = |name: &str, value: &str| {
                format!("\"{name}\":\"{}\"", output::json::escape_json(value))
            };
            let all = [
                field("id", r.id),
                field("title", r.title),
                field("severity", r.severity.as_str()),
                field("category", r.category.as_str()),
                field("confidence", sure::of(r.id).as_str()),
                field("summary", r.summary),
                field("fix", r.remediation),
                field("url", &format!("{RULES_URL}{}/", r.id.to_lowercase())),
            ];
            emit(&format!("{{{}}}\n", all.join(",")));
            return ExitCode::SUCCESS;
        }
    }
    let Some(text) = explain(id) else {
        eprintln!(
            "error: no rule '{}'; `rattle-guard rules` lists them",
            visible(id)
        );
        return ExitCode::from(2);
    };
    emit(&text);
    ExitCode::SUCCESS
}

/// What `rattle-guard explain` prints for a rule.
fn explain(id: &str) -> Option<String> {
    let r = RULES.iter().find(|r| r.id.eq_ignore_ascii_case(id))?;
    Some(format!(
        "{} {} ({}, {})\n\n{}\n\n{}\n\nFix: {}\n\nFrom Rattle's {}\nMore: {RULES_URL}{}/\n",
        r.id,
        r.title,
        r.severity.as_str(),
        r.category.as_str(),
        r.summary,
        sure::explain(r.id),
        r.remediation,
        r.threat_model_ref,
        r.id.to_lowercase()
    ))
}

fn cmd_mcp(args: &[String]) -> ExitCode {
    let root = match args {
        [] => ".",
        [dir] if !dir.starts_with('-') => dir,
        _ => {
            eprintln!("error: expected at most one folder, as in `rattle-guard mcp .`");
            return ExitCode::from(2);
        }
    };
    match mcp::serve(root) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(2)
        }
    }
}

fn cmd_badge(args: &[String]) -> ExitCode {
    let mut target = None;
    let mut svg = false;

    for arg in args {
        match arg.as_str() {
            "--svg" => svg = true,
            flag if flag.starts_with('-') => {
                eprintln!("error: unknown option '{flag}'");
                return ExitCode::from(2);
            }
            pos => {
                if let Err(e) = set_target(&mut target, pos) {
                    eprintln!("error: {e}");
                    return ExitCode::from(2);
                }
            }
        }
    }

    let target = target.unwrap_or_else(|| ".".to_string());
    let report = ScanArgs::parse(&["--".to_string(), target.clone()])
        .and_then(|mut args| args.options())
        .and_then(|opts| {
            scan_path_with_options(Path::new(&target), &opts).map_err(|e| visible(&e.to_string()))
        });
    let report = match report {
        Ok(r) => r,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };

    if svg {
        println!("{}", output::markdown::render_svg_badge(&report));
    } else {
        let url = output::markdown::dated_badge_url(&report);
        let link = setup::audit_link(Path::new(&target));
        println!("[![rattle-guard]({url})]({link})");
    }
    ExitCode::SUCCESS
}

fn cmd_label(args: &[String]) -> ExitCode {
    let mut target = None;
    let mut name = None;
    let mut receipt = None;
    let mut is_svg = false;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--svg" => is_svg = true,
            "--receipt" => match rest.next() {
                Some(file) => receipt = Some(file.clone()),
                None => {
                    eprintln!("error: '--receipt' needs a file");
                    return ExitCode::from(2);
                }
            },
            "--name" => match rest.next() {
                Some(given) => name = Some(given.clone()),
                None => {
                    eprintln!("error: '--name' needs a name");
                    return ExitCode::from(2);
                }
            },
            flag if flag.starts_with('-') => {
                eprintln!("error: unknown option '{}'", visible(flag));
                return ExitCode::from(2);
            }
            pos => {
                if let Err(e) = set_target(&mut target, pos) {
                    eprintln!("error: {e}");
                    return ExitCode::from(2);
                }
            }
        }
    }
    let target = target.unwrap_or_else(|| ".".to_string());
    let path = Path::new(&target);
    let found = ScanArgs::parse(&["--".to_string(), target.clone()])
        .and_then(|mut args| args.options())
        .and_then(|opts| {
            let read = || -> std::io::Result<_> {
                let compiler = label::compiler(path, &opts)?;
                Ok((scan_path_with_options(path, &opts)?, compiler))
            };
            let claim = match &receipt {
                Some(file) => {
                    let text = fs::read_to_string(file)
                        .map_err(|e| format!("can't read '{}': {e}", visible(file)))?;
                    Some(verify::check(&text, path, &opts)?.claim())
                }
                None => None,
            };
            let (report, compiler) = read().map_err(|e| visible(&e.to_string()))?;
            Ok((report, compiler, claim))
        });
    let (report, compiler, claim) = match found {
        Ok(found) => found,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    let name = name.unwrap_or_else(|| {
        std::fs::canonicalize(path)
            .ok()
            .and_then(|p| Some(p.file_name()?.to_string_lossy().into_owned()))
            .unwrap_or_else(|| target.clone())
    });
    let (name, compiler) = (visible(&name), visible(&compiler));
    if is_svg {
        print!("{}", label::svg(&report, &name, &compiler, claim.as_ref()));
    } else {
        print!("{}", label::text(&report, &name, &compiler, claim.as_ref()));
    }
    ExitCode::SUCCESS
}

fn print_rules() {
    let mut out = format!("rattle-guard {} — rules\n\n", scanner::TOOL_VERSION);
    for r in RULES {
        out.push_str(&format!(
            "{}  [{:<8}]  {:<18}  {}\n      {}\n      ref: {}\n\n",
            r.id,
            r.severity.upper_str(),
            r.category.as_str(),
            r.title,
            r.summary,
            r.threat_model_ref
        ));
    }
    emit(&out);
}

fn print_help() {
    emit(&format!(
        "\
rattle-guard {version} — static contract auditor for Rattle

USAGE:
    rattle-guard <COMMAND> [OPTIONS]

COMMANDS:
    scan [PATH]      Audit a crate, a folder of crates or one file (default: .)
    review [PATH]    Print the contracts and definitions that a person must read.
                     --approve writes down that you have, in rattle-guard.reviewed,
                     and a scan then says which ones changed since. --function NAME
                     approves only that one
    passes [PATH]    Show answers that a contract lets a function return.
                     With --diff REF, only what a change newly lets through,
                     and --strict exits 1 if there is any
    allows [PATH]    Say if a contract allows an answer: --answer \"larger(1, 2) = 2\",
                     or --answer - for one a line on stdin. Exits 1 if it refuses one
    refuse [PATH]    Write down wrong answers that the contracts refuse today, in
                     rattle-guard.refused. A scan then fails if a contract lets
                     one through again. With --diff REF, the ones that a fix
                     closed. --function NAME, --answer \"larger(1, 2) = 1\" for
                     your own, and --dry-run only shows them
    says [PATH]      Put each contract in plain words, and look up what it cites
    suggest [PATH]   Suggest a contract that leaves one answer, from the body,
                     the contract or --example \"larger(1, 2) = 2\"
    strength [PATH]  How much of what is wrong each contract refuses, as a number.
                     --min-strength N exits 1 if one refuses less than N of 100
    repair [PATH]    All of that at once for each weak contract: wrong code that it
                     accepts, a stronger one with the exact edit, and the wrong
                     answers to keep. Made for agents. --function NAME, --format
                     json, and --strict exits 1 if there is any
    fix [PATH]       Show the changes that need no judgement, as a patch: slips in
                     names, and characters that nobody can see. --write makes them.
                     A patch shows hidden characters as \\u{{..}} unless --exact.
                     With --contracts, also full contracts taken from the code.
                     --strict exits 1 if there is anything to fix. --format
                     review, with --diff REF and --at COMMIT, writes them as
                     suggestions for a pull request
    history [PATH]   Find the commits that made a contract promise less, and say if
                     that promise is back today. --function NAME, --since REF,
                     --max N commits (default 2000), --all for unclear rewrites
    cheat [PATH]     Write wrong code that a contract would still accept. With
                     --prove, AnTT proves that it does. --strict exits 1 if
                     there is any. With --rattle, Rattle itself builds the wrong
                     code with its proofs, in a copy of the project. Without --run
                     too, it only shows what it would build. --max N functions
                     (default 50), --bazel PATH, --minutes N, and options for
                     Bazel after --
    explain <RULE>   Explain a rule and its fix. With --format json, for scripts
    rules            List all rules
    mcp [PATH]       Serve these checks to a coding agent (MCP, over stdio)
    hook             Stop a coding agent whose edit makes a contract promise less.
                     Claude Code, Codex or Gemini runs it, with a message on stdin
    lsp              Show findings and answers in your editor (language server)
    doctor [PATH]    See what is set up here and what is missing: the tools, the
                     settings, CI and the guard for agents. It runs nothing
    allowed [PATH]   List what comments allow, with the reason, who and when.
                     --strict exits 1 if one of them does nothing any more
    init [PATH]      Set up a project in one go: a workflow, today's findings as
                     known, and with --badge a badge. --dry-run only shows it
    prove [PATH]     Have AnTT prove what contracts say of every input. With
                     --diff REF, that a rewritten contract isn't weaker.
                     Needs AnTT: --antt PATH, or $ANTT, or antt on the PATH
    verify [PATH]    Have Rattle build it with its proofs, and say of each function
                     if it is proved and if its contract says enough. Without
                     --run, it only shows what it would build. --receipt FILE
                     writes down the result, and --check FILE compares one with
                     the files. --target //a:b, --bazel PATH, --minutes N,
                     --strict also fails on a weak contract, and --fresh takes
                     no proof from a cache. Options for Bazel go after --
    mutate [PATH] -- COMMAND
                     Make small mistakes in a copy of the code, and show the ones
                     that COMMAND, such as your build, still accepts.
                     --max N (default 20), --only FILE
    deps [PATH]      Show what each crate trusts without proof, through the
                     crates below it. --strict exits 1 if there is any.
                     --outside also follows modules outside the folder, from
                     local paths and what Bazel fetched (--external DIR).
                     --diff REF shows only what a change adds or takes away.
                     --map FILE draws it all as one page, and --format cyclonedx
                     writes it as a bill of materials
    comment [PATH]   Print what a change does, as Markdown for its pull request.
                     Needs --diff REF. --links URL makes the places links,
                     and --receipt FILE adds what `verify` proved
    registry [PATH]  One verdict in JSON on code that a stranger sent: pass, review or
                     block. Its own settings and comments have no say, and an
                     answer comes within --seconds N (default 30)
    badge [PATH]     Print a Markdown badge that links to a check of the
                     repository in the browser (or --svg)
    label [PATH]     The proof facts of a project on one card: contracts, axioms,
                     foreign code and which compiler. --svg for a picture, --name NAME

SCAN OPTIONS:
    -f, --format <FMT>           {FORMATS} (default: pretty)
        --html <FILE>            Also write a one-file HTML report
    -c, --config <FILE>          Settings file (default: rattle-guard.toml in PATH)
        --diff <REF>             Only files changed since REF, and what got weaker
        --new-only               With --diff, leave out findings that REF already had
        --write-baseline <FILE>  Save today's findings as known
        --baseline <FILE>        Leave out known findings
        --min-score <N>          Exit 1 if the score is below N (0..=100)
        --min-covered <N>        Exit 1 if under N of 100 public functions have a contract
        --fail-on <SEV>          Exit 1 at SEV or worse (critical|high|medium|low|info)
        --strict                 Exit 1 on any finding of low or worse
        --prove                  Have AnTT prove findings about what contracts mean, and
                                 find more. Needs AnTT, as `prove` does
        --watch                  Scan again whenever a file changes, until Ctrl+C
        --all                    Print every finding, those in tests too, not the first
                                 10 of each rule
        --no-color               No colors

EXIT CODES: 0 passed, 1 a gate failed, 2 couldn't run
",
        version = scanner::TOOL_VERSION
    ));
}
