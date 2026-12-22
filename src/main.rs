mod model;
mod output;
mod rules;
mod scanner;
mod scoring;

use std::env;
use std::fs;
use std::io::IsTerminal;
use std::path::Path;
use std::process::ExitCode;

use model::Severity;
use rules::RULES;
use scanner::scan_path;

fn main() -> ExitCode {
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
        "badge" => cmd_badge(&args[1..]),
        "scan" => cmd_scan(&args[1..]),
        other => {
            eprintln!("error: unknown command '{other}'\n");
            print_help();
            ExitCode::from(2)
        }
    }
}

fn cmd_scan(args: &[String]) -> ExitCode {
    let mut target = ".".to_string();
    let mut format = "pretty".to_string();
    let mut html_out: Option<String> = None;
    let mut min_score: Option<u32> = None;
    let mut fail_on: Option<Severity> = None;
    let mut strict = false;
    let mut no_color = env::var_os("NO_COLOR").is_some();

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--format" | "-f" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("error: --format requires a value (pretty|json|sarif|markdown)");
                    return ExitCode::from(2);
                }
                format = args[i].to_ascii_lowercase();
            }
            "--html" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("error: --html requires an output file path");
                    return ExitCode::from(2);
                }
                html_out = Some(args[i].clone());
            }
            "--min-score" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("error: --min-score requires a number between 0 and 100");
                    return ExitCode::from(2);
                }
                match args[i].parse::<u32>() {
                    Ok(v) if v <= 100 => min_score = Some(v),
                    _ => {
                        eprintln!("error: invalid --min-score '{}'; expected 0..=100", args[i]);
                        return ExitCode::from(2);
                    }
                }
            }
            "--fail-on" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("error: --fail-on requires a severity (critical|high|medium|low)");
                    return ExitCode::from(2);
                }
                match Severity::parse(&args[i]) {
                    Some(sev) => fail_on = Some(sev),
                    None => {
                        eprintln!("error: invalid --fail-on '{}'", args[i]);
                        return ExitCode::from(2);
                    }
                }
            }
            "--strict" => strict = true,
            "--no-color" => no_color = true,
            "--help" | "-h" => {
                print_help();
                return ExitCode::SUCCESS;
            }
            flag if flag.starts_with('-') => {
                eprintln!("error: unknown option '{flag}'");
                return ExitCode::from(2);
            }
            pos => target = pos.to_string(),
        }
        i += 1;
    }

    let report = match scan_path(Path::new(&target)) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };

    if let Some(html_path) = html_out {
        let html = output::html::render(&report);
        if let Err(e) = fs::write(&html_path, html) {
            eprintln!("error: failed to write HTML report '{html_path}': {e}");
            return ExitCode::from(2);
        }
    }

    let rendered = match format.as_str() {
        "pretty" => {
            let color = !no_color && std::io::stdout().is_terminal();
            output::pretty::render(&report, color)
        }
        "json" => output::json::render(&report),
        "sarif" => output::sarif::render(&report),
        "markdown" | "md" => output::markdown::render(&report),
        other => {
            eprintln!("error: unknown format '{other}'; expected pretty|json|sarif|markdown");
            return ExitCode::from(2);
        }
    };
    print!("{rendered}");

    // Gate evaluation
    let mut failed = false;
    if strict && report.findings.iter().any(|f| f.severity >= Severity::Low) {
        failed = true;
    }
    if let Some(min) = min_score {
        if report.trust_score < min {
            failed = true;
        }
    }
    if let Some(threshold) = fail_on {
        if report.findings.iter().any(|f| f.severity >= threshold) {
            failed = true;
        }
    }

    if failed {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

fn cmd_badge(args: &[String]) -> ExitCode {
    let mut target = ".".to_string();
    let mut svg = false;

    for arg in args {
        match arg.as_str() {
            "--svg" => svg = true,
            flag if flag.starts_with('-') => {
                eprintln!("error: unknown option '{flag}'");
                return ExitCode::from(2);
            }
            pos => target = pos.to_string(),
        }
    }

    let report = match scan_path(Path::new(&target)) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };

    if svg {
        println!("{}", output::markdown::render_svg_badge(&report));
    } else {
        let url = output::markdown::badge_url(&report);
        println!("![rattle-guard]({url})");
    }
    ExitCode::SUCCESS
}

fn print_rules() {
    println!(
        "rattle-guard {} — Rule Registry (mapped to anthropics/rattle THREAT_MODEL.md)\n",
        scanner::TOOL_VERSION
    );
    for r in RULES {
        println!(
            "{}  [{:<8}]  {:<18}  {}",
            r.id,
            r.severity.upper_str(),
            r.category.as_str(),
            r.title
        );
        println!("      {}", r.summary);
        println!("      ref: {}\n", r.threat_model_ref);
    }
}

fn print_help() {
    println!(
        "\
rattle-guard {version} — Formal verification & TCB auditor for Anthropic's Rattle

USAGE:
    rattle-guard <COMMAND> [OPTIONS]

COMMANDS:
    scan [PATH]    Audit a Rattle crate directory or single file (default: .)
    rules          List all audit rules mapped to THREAT_MODEL.md
    badge [PATH]   Print a Markdown shields.io badge (or --svg for inline SVG)
    help           Show this help message
    version        Show version information

SCAN OPTIONS:
    -f, --format <FMT>     Output format: pretty, json, sarif, markdown (default: pretty)
        --html <FILE>      Write a self-contained interactive HTML TCB Dashboard
        --min-score <N>    Exit 1 if trust score is below N (0..=100)
        --fail-on <SEV>    Exit 1 if any finding >= SEV (critical|high|medium|low|info)
        --strict           Exit 1 if any finding of severity low or higher is found
        --no-color         Disable ANSI color output",
        version = scanner::TOOL_VERSION
    );
}
