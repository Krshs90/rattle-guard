//! Ways that contracts, proofs and builds have fooled this scanner before.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str, files: &[(&str, &str)]) -> Self {
        let dir = std::env::temp_dir().join(format!("rattle_guard_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let dir = Dir(dir);
        for (path, text) in files {
            dir.write(path, text);
        }
        dir
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn git(&self, args: &[&str]) {
        let ok = Command::new("git")
            .arg("-C")
            .arg(&self.0)
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args(args)
            .output()
            .unwrap()
            .status
            .success();
        assert!(ok, "git {args:?}");
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn scan(path: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rattle-guard"))
        .arg("scan")
        .arg(path)
        .args(["--format", "json"])
        .args(args)
        .output()
        .unwrap()
}

/// The rule ids found, in order, with `(line)`.
fn rules(path: &Path, args: &[&str]) -> Vec<String> {
    let json = String::from_utf8(scan(path, args).stdout).unwrap();
    let field = |line: &str, key: &str| {
        line.trim()
            .strip_prefix(&format!("\"{key}\": "))
            .map(|v| v.trim_matches([',', '"']).to_string())
    };
    let mut out = Vec::new();
    for line in json.lines() {
        if let Some(id) = field(line, "rule_id") {
            out.push(id);
        } else if let Some(n) = field(line, "line") {
            out.last_mut().unwrap().push_str(&format!("({n})"));
        }
    }
    out
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

#[test]
fn fixtures_are_caught() {
    for (name, expected) in [
        ("charlit", "RG004(6) RG001(9) RG006(10) RG008(10)"),
        ("cmt", "RG001(3)"),
        ("disj", "RG001(3)"),
        ("prod", "RG001(3)"),
        ("specs", "RG020(2)"),
        ("main", "RG009(1)"),
        ("hole", "RG006(2) RG006(3) RG006(6)"),
        ("somelim", "RG021(4) RG031(4)"),
        ("pat", "RG021(2) RG010(1)"),
        ("bz_ax", "RG005(2)"),
        ("bz_list", "RG019(1)"),
        ("bz_ml", "RG003(3)"),
        ("bz_sel", "RG003(2)"),
        ("bz_test", "RG012(1)"),
        ("hidden", "RG024(2) RG024(4) RG024(5) RG037(5) RG010(1)"),
        ("mutation", "RG025(2) RG025(5)"),
        ("free_io", "RG026(2) RG026(6)"),
        ("opaque", "RG027(2)"),
        ("disguised", "RG021(3) RG021(6) RG021(9) RG031(6)"),
        ("partial", "RG010(3)"),
    ] {
        assert_eq!(
            rules(&fixture(name), &["--all"]).join(" "),
            expected,
            "{name}"
        );
    }
}

#[test]
fn correct_code_is_not_flagged() {
    let dir = Dir::new(
        "correct",
        &[
            (
                "src/lib.rt",
                r#"#![total]
pub const unsafe fn unreachable() -> !
    requires { ⊥ }
    ensures { ⊥ }
{ loop {} }
pub fn abort() -> !
    ensures { ⊥ }
    panics_only_if { ⊤ }
{ stop() }
pub fn retain<F: FnMut(&u8) -> bool>(&mut self, mut keep: F)
    ensures { self.new ≡ self.old }
{ }
pub extern "C" fn exported(x: u8) -> u8
    ensures { result ≡ x }
{ x }
pub fn limited(x: u8) -> u8
    spec { λ run. limited_to (λ _ _. no_effects) this-clauses run }
{ x }
pub fn found(x: u8) -> Option<u8>
    ensures { result ≡ Some types.LIMIT }
{ None }
"#,
            ),
            (
                "specs/Lib.antt",
                "Good : ℕ → Type 0\nGood zero = ⊤\nGood (suc n) = Good n\nle = a ≤? b\nname = \"what ? now\"\n",
            ),
            (
                "BUILD.bazel",
                "\"\"\"Never set proved = False.\"\"\"\nfail(\"needs proved = False\")\nx(axioms = [], unproved = [], proved = True)\n",
            ),
        ],
    );
    let found: Vec<_> = rules(&dir.0, &[])
        .into_iter()
        // `unsafe` and a `const fn` with a `requires` are remarks on any code.
        .filter(|r| !r.starts_with("RG008") && !r.starts_with("RG033"))
        .collect();
    assert_eq!(found, Vec::<String>::new());
}

#[test]
fn nothing_to_check_is_not_a_pass() {
    let dir = Dir::new("empty", &[("README.md", "hi")]);
    let out = scan(&dir.0, &["--min-score", "80"]);
    let json = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(1));
    assert!(json.contains("\"trust_score\": null"), "{json}");
    assert!(json.contains("\"NOT_ENOUGH_DATA\""), "{json}");
    for format in ["pretty", "markdown"] {
        let out = scan(&dir.0, &["--format", format]);
        assert!(String::from_utf8_lossy(&out.stdout).contains("Not scored"));
    }
}

/// A quote or bracket that never closes hides what comes after it. The scan
/// then has no score, says where it lost its way, and fails every gate.
#[test]
fn a_file_that_was_not_read_to_its_end_is_not_a_pass() {
    let good = "#[total]\npub fn a(x: u8) -> u8 ensures { result ≡ x } { x }\n";
    let hidden = "#[total]\npub fn b(x: u8) -> u8 ensures { ⊤ } { x }\n";
    let rule = "proof_module(name = \"p\")\n";
    for (name, start, middle, line) in [
        ("a.rt", good, "const S: &str = \"never ends;\n", 3),
        ("a.rt", good, "const S: &str = r#\"never ends\";\n", 3),
        ("a.rt", good, "/* /* one of two ends */\n", 3),
        ("a.rt", good, "mod inner {\n", 3),
        ("a.rt", good, "}\n", 3),
        ("a.rt", good, "const N: [u8; 1) = 0;\n", 3),
        ("A.antt", "f : ℕ\nf = 1\n", "{- never ends\n", 3),
        ("BUILD.bazel", rule, "\"\"\"never ends\n", 2),
        ("BUILD.bazel", rule, "proof_module(\n", 2),
    ] {
        let text = format!("{start}{middle}{hidden}");
        let dir = Dir::new("unread", &[("good.rt", good), (name, &text)]);
        for gate in [
            &["--min-score", "0"][..],
            &["--fail-on", "critical"],
            &["--strict"],
        ] {
            let out = scan(&dir.0, gate);
            let json = String::from_utf8_lossy(&out.stdout);
            assert_eq!(out.status.code(), Some(1), "{middle}: {json}");
            assert!(json.contains("\"trust_score\": null"), "{middle}: {json}");
            assert!(json.contains("\"NOT_PARSED\""), "{middle}: {json}");
            assert!(
                json.contains(&format!("\"not_parsed\": [\"{name}\"]")),
                "{json}"
            );
        }
        let found = rules(&dir.0, &[]);
        assert!(
            found.contains(&format!("RG038({line})")),
            "{middle}: {found:?}"
        );
        for format in ["pretty", "markdown"] {
            let out = scan(&dir.0, &["--format", format]);
            assert!(String::from_utf8_lossy(&out.stdout).contains("wasn't read"));
        }
    }
    // What only looks like an open quote or bracket is none.
    let odd = "const A: u8 = b'\"';\nconst B: char = '{';\nconst C: &str = \"{ \\\" (\";\n\
               const D: &str = r#\"\" { \"#;\n// \" {\n/* \" ( */\nfn f<'a>(x: &'a u8) {}\n";
    let bzl = "x = 'it\\'s ('\n# it's \" (\ny = \"\"\"a ' (\"\"\"\n";
    let antt = "-- {- \"\nf' : ℕ\nf' = 1 {- { -}\n";
    let dir = Dir::new(
        "read",
        &[
            ("a.rt", &format!("{odd}{good}")),
            ("BUILD.bazel", bzl),
            ("A.antt", antt),
        ],
    );
    let json = String::from_utf8_lossy(&scan(&dir.0, &["--min-score", "90"]).stdout).into_owned();
    assert!(json.contains("\"not_parsed\": []"), "{json}");
}

/// What an audit of 20 findings by hand found wrong with four rules.
#[test]
fn what_is_only_for_tests_or_harmless_counts_for_nothing() {
    let f = |name: &str, attrs: &str| {
        format!("{attrs}{name}(x: u8) -> u8\n    ensures {{ result ≡ x }}\n    panics_only_if {{ ⊤ }}\n{{ x }}\n")
    };
    let closure = "pub fn sort(x: &mut [u8])\n    ensures { P x.new }\n{\n\
                   x.sort_by(|a, b|\n        panics_only_if { ⊤ }\n    { a.cmp(b) });\n}\n";
    let code = f("pub fn told", "") + &f("fn private", "") + &f("fn tested", "#[test]\n") + closure;
    let build = "rattle_library(name = \"kit\", proved = False)\n\
                 rattle_test(name = \"kit_check\", proved = False, axioms = [\"a\"])\n\
                 rattle_binary(name = \"app\", deps = [\":kit\"])\n\
                 rattle_binary(name = \"app_dev\", proved = False, deps = [\":kit\"])\n\
                 rattle_binary(name = \"old_app\", proved = False, deps = [\":other\"])\n\
                 rattle_library(name = \"testing_grounds\", proved = False)\n\
                 rattle_library(name = \"db_test_helper\", proved = False)\n";
    let spec = "pub default : ℕ → Type 0\ndefault _ = ⊤\n\
                pub Loose : ℕ → Type 0\nLoose _ = ⊤\n\
                pub events : ℕ → Type 0\nevents _ = ⊤\n\
                pub Reads : ℕ → Type 0\nReads n = From n default\n\
                pub Whole : ℕ → Type 0\nWhole n = (n ≤ 4) × Loose n\n";
    let verdict = "this verdict is conditional: it holds if these do\n\n\
                   axiom a::get, of the symbol `get`\n    // Its type is `fn()`.\n    pub fn get()\n        \
                   requires { x }\n    ;\n\naxiom a::put, of the symbol `put`\n    pub fn put();\n\n\
                   No theorem covers the executable.\n";
    let dir = Dir::new(
        "harmless",
        &[
            ("src/lib.rt", &code),
            ("src/io.rt", "pub fn run()\n    ensures { Q }\n    always io { Own specs.events io.log }\n{ }\nextern \"C\" {}\n"),
            ("BUILD.bazel", build),
            ("specs/Lib.antt", spec),
            ("app.verdict.axioms", verdict),
            ("names.verdict.axioms", "a::one\na::two\n"),
            ("tests/a.rt", "pub fn weak(x: u8) -> u8\n    ensures { ⊤ }\n{ x }\n/* never ends\n"),
        ],
    );
    let out = scan(&dir.0, &[]);
    let json = String::from_utf8(out.stdout).unwrap();
    // The report leaves out what only tests have, and says so.
    assert!(!json.contains("tests/a.rt"));
    assert!(json.contains("3 finding(s) in tests, or in folders named as wrong on purpose, count for nothing. --all shows them."));
    // A gate at `info` sees them all the same.
    std::fs::create_dir_all(dir.0.join("only/tests")).unwrap();
    std::fs::copy(dir.0.join("tests/a.rt"), dir.0.join("only/tests/a.rt")).unwrap();
    let gate = |sev: &str| scan(&dir.0.join("only"), &["--fail-on", sev]).status.code();
    assert_eq!((gate("info"), gate("low")), (Some(1), Some(0)));
    std::fs::remove_dir_all(dir.0.join("only")).unwrap();
    let json = String::from_utf8(scan(&dir.0, &["--all"]).stdout).unwrap();
    let of = |rule: &str| -> Vec<String> {
        json.split("\"rule_id\": \"")
            .skip(1)
            .filter(|f| f.starts_with(rule))
            .map(|f| {
                let get = |key: &str| {
                    let rest = f.split_once(&format!("\"{key}\": ")).unwrap().1;
                    rest.lines()
                        .next()
                        .unwrap()
                        .trim_matches([',', '"'])
                        .to_string()
                };
                format!("{} {}:{}", get("severity"), get("file"), get("line"))
            })
            .collect()
    };
    assert_eq!(of("RG013"), ["high src/lib.rt:3"]);
    assert_eq!(
        of("RG003"),
        [
            "critical BUILD.bazel:1",
            "critical BUILD.bazel:5",
            "critical BUILD.bazel:6"
        ]
    );
    assert_eq!(
        of("RG012"),
        [
            "info BUILD.bazel:2",
            "info BUILD.bazel:4",
            "info BUILD.bazel:7"
        ]
    );
    assert!(json.contains("`app_dev` is built without its proofs, and `app` is the same target"));
    assert_eq!(of("RG005"), ["info BUILD.bazel:2"]);
    assert_eq!(
        of("RG020"),
        ["medium specs/Lib.antt:6", "low specs/Lib.antt:4"]
    );
    assert_eq!(
        of("RG007"),
        [
            "high app.verdict.axioms:3",
            "high app.verdict.axioms:9",
            "high names.verdict.axioms:1",
            "high names.verdict.axioms:2"
        ]
    );
    assert!(json.contains("artifact: `a::get`."));
    assert_eq!(of("RG004"), Vec::<String>::new());
    assert_eq!(of("RG001"), ["info tests/a.rt:2"]);
    // A broken file among the tests says nothing of the rest.
    assert_eq!(of("RG038"), ["info tests/a.rt:4"]);
    assert!(json.contains("\"not_parsed\": []"));
}

/// A test may have no proofs. One that had them, and loses them, counts.
#[test]
fn a_change_that_turns_off_the_proofs_of_a_test_counts() {
    let target = |name: &str, more: &str| format!("rattle_test(name = \"{name}\"{more})\n");
    let dir = Dir::new(
        "test_proofs",
        &[
            ("BUILD.bazel", &target("a_test", "")),
            ("tests/BUILD.bazel", &target("b", "")),
        ],
    );
    dir.git(&["init", "-q", "-b", "main"]);
    dir.git(&["add", "."]);
    dir.git(&["commit", "-qm", "a"]);
    let off = ", proved = False";
    dir.write(
        "BUILD.bazel",
        &(target("a_test", off) + &target("new_test", off)),
    );
    dir.write(
        "tests/BUILD.bazel",
        &target("b", ", unproved = [\"m\"], axioms = [\"x\"]"),
    );
    let out = scan(
        &dir.0,
        &["--diff", "main", "--new-only", "--fail-on", "high"],
    );
    assert_eq!(out.status.code(), Some(1));
    let mut found = rules(&dir.0, &["--diff", "main", "--new-only"]);
    found.sort();
    assert_eq!(found, ["RG003(1)", "RG005(1)", "RG012(2)", "RG019(1)"]);
}

/// Text that looks like a comment or string to Rust and not to Rattle, or the
/// other way about, hides nothing.
#[test]
fn comments_and_strings_are_read_as_rattle_reads_them() {
    let weak = "\npub fn weak(x: u8) -> u8 ensures { ⊤ } { x }\n";
    let contract = |c: &str| format!("pub fn f(x: u8) -> u8\n    ensures {{ {c} }}\n{{ x }}\n");
    let empty = [
        contract("⊤ {- result ≡ x -}"),
        contract("{- a {- } -} \" -} ⊤"),
        contract("⊤ -- result ≡ x \" }\n  "),
    ];
    for text in &empty {
        let dir = Dir::new("antt_comment", &[("a.rt", &(text.clone() + weak))]);
        let found = rules(&dir.0, &[]);
        let n = found.iter().filter(|r| r.starts_with("RG001")).count();
        assert_eq!(n, 2, "{text}: {found:?}");
        assert!(!found.iter().any(|r| r.starts_with("RG038")), "{found:?}");
    }
    for text in [
        "const S: &str = stringify!('r\"\\\"\");".to_string(),
        contract("result ≡ x × P b'}' b'\\'' x' «}» \"}\\\"\""),
        contract("result ≡ x a--b"),
        contract("result ≡ x a // b"),
    ] {
        let dir = Dir::new("antt_text", &[("a.rt", &(text.clone() + weak))]);
        let found = rules(&dir.0, &[]);
        let n = found.iter().filter(|r| r.starts_with("RG001")).count();
        assert_eq!(n, 1, "{text}: {found:?}");
        assert!(!found.iter().any(|r| r.starts_with("RG038")), "{found:?}");
    }
}

/// A pull request can't hide code behind a file that was broken before it.
#[test]
fn new_only_keeps_a_file_that_was_not_read() {
    let dir = Dir::new("unread_diff", &[("a.rt", "/* open\npub fn a() {}\n")]);
    dir.git(&["init", "-q", "-b", "main"]);
    dir.git(&["add", "."]);
    dir.git(&["commit", "-qm", "a"]);
    let gate = &["--diff", "main", "--new-only", "--min-score", "0"];
    assert_eq!(scan(&dir.0, gate).status.code(), Some(0));
    dir.write("a.rt", "/* open\npub fn a() {}\npub fn b() {}\n");
    assert_eq!(scan(&dir.0, gate).status.code(), Some(1));
}

#[test]
fn diff_mode_compares_contracts_from_a_subfolder() {
    let contract = |name: &str, clause: &str| {
        format!("#[total]\npub fn {name}(x: u8) -> u8\n    ensures {{ {clause} }}\n{{ x }}\n")
    };
    let file = |a: &str, b: &str, c: &str| {
        contract("weaker", a) + &contract("rewritten", b) + &contract("dropped", c)
    };
    let dir = Dir::new(
        "diff",
        &[(
            "crate/src/lib.rt",
            &file("result ≡ x", "result ≡ x", "result ≡ x × x < 9"),
        )],
    );
    dir.git(&["init", "-q", "-b", "main"]);
    dir.git(&["add", "."]);
    dir.git(&["commit", "-qm", "a"]);
    dir.git(&["checkout", "-qb", "feature"]);
    dir.write(
        "crate/src/lib.rt",
        &file("result ≤ 100", "result ≡ x + 0", "x < 9 × result ≡ x"),
    );
    dir.git(&["commit", "-qam", "b"]);
    assert_eq!(
        rules(&dir.0.join("crate"), &["--diff", "main"]),
        ["RG015(2)", "RG022(6)", "RG057(2)"]
    );

    dir.write(
        "crate/src/lib.rt",
        &file("result ≡ x", "result ≡ x", "x < 9"),
    );
    dir.git(&["commit", "-qam", "c"]);
    assert_eq!(
        rules(&dir.0.join("crate"), &["--diff", "main"]),
        ["RG015(10)", "RG014(11)"]
    );

    // A diff with no Rattle code passes its gate.
    let out = scan(&dir.0, &["--diff", "HEAD", "--min-score", "80"]);
    assert!(out.status.success());
    // Git must not read a ref as an option.
    let out = scan(&dir.0, &["--diff", "--output=pwned"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(!dir.0.join("pwned...HEAD").exists());
}

fn run(args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_rattle-guard"))
        .args(args)
        .output()
        .unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

const WEAK: &str = "#[total]\npub fn f(x: u8) -> u8\n    ensures { ⊤ }\n{ x }\n";

#[test]
fn scanned_text_cannot_act_on_a_terminal_or_a_summary() {
    let evil = "#[total]\npub fn f(x: u8) -> u8\n    ensures { ⊤ } // \x1b[2J\u{202e} | `</code><img src=x> [a](http://e)\n{ x }\n";
    let dir = Dir::new("evil", &[("src/lib.rt", evil)]);
    let path = dir.0.to_str().unwrap();
    for format in ["pretty", "markdown", "github"] {
        let (_, out, _) = run(&["scan", path, "--format", format]);
        assert!(out.contains("RG001"), "{out}");
        assert!(!out.contains(['\x1b', '\u{202e}']), "{format}: {out}");
        if format != "pretty" {
            assert!(!out.contains("<img"), "{out}");
        }
    }
    let html = dir.0.join("out.html");
    run(&["scan", path, "--html", html.to_str().unwrap()]);
    assert!(!fs::read_to_string(&html).unwrap().contains("<img src=x"));
}

#[test]
fn nothing_is_skipped_in_silence() {
    let dir = Dir::new(
        "skipped",
        &[
            ("target/lib.rt", WEAK),
            ("bazel-real/lib.rt", WEAK),
            ("built/target/CACHEDIR.TAG", ""),
            ("built/target/lib.rt", WEAK),
        ],
    );
    let huge = format!("// {}\n{WEAK}", "x".repeat(16 * 1024 * 1024));
    dir.write("huge.rt", &huge);
    assert_eq!(rules(&dir.0, &[]), ["RG001(3)", "RG001(3)", "RG023(1)"]);
}

#[cfg(unix)]
#[test]
fn links_out_of_the_scan_are_reported_and_never_written_through() {
    use std::os::unix::fs::symlink;
    let outside = Dir::new("outside", &[("lib.rt", WEAK), ("keep.txt", "keep")]);
    let dir = Dir::new("links", &[("a/lib.rt", WEAK)]);
    symlink(outside.0.join("lib.rt"), dir.0.join("out.rt")).unwrap();
    symlink(&outside.0, dir.0.join("out")).unwrap();
    symlink(&outside.0, dir.0.join("bazel-bin")).unwrap();
    symlink(dir.0.join("a/lib.rt"), dir.0.join("in.rt")).unwrap();
    assert_eq!(rules(&dir.0, &[]), ["RG001(3)", "RG023(1)", "RG023(1)"]);

    symlink(outside.0.join("keep.txt"), dir.0.join("report.html")).unwrap();
    let report = dir.0.join("report.html");
    let (code, ..) = run(&[
        "scan",
        dir.0.to_str().unwrap(),
        "--html",
        report.to_str().unwrap(),
    ]);
    assert_eq!(code, 2);
    assert_eq!(
        fs::read_to_string(outside.0.join("keep.txt")).unwrap(),
        "keep"
    );
}

#[test]
fn a_baseline_hides_known_findings_and_says_so() {
    let dir = Dir::new("baseline", &[("a.rt", WEAK)]);
    let path = dir.0.to_str().unwrap();
    let known = dir.0.join("known.txt");
    let known = known.to_str().unwrap();
    assert_eq!(run(&["scan", path, "--write-baseline", known]).0, 0);

    // Moving it doesn't make it new, and a second copy does.
    dir.write("a.rt", &format!("\n\n{WEAK}"));
    let gate = [
        "scan",
        path,
        "--baseline",
        known,
        "--strict",
        "--format",
        "json",
    ];
    let (code, out, _) = run(&gate);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("The baseline hid 1 known finding(s)"), "{out}");
    dir.write("a.rt", &format!("{WEAK}{WEAK}"));
    assert_eq!(run(&gate).0, 1);

    dir.write("known.txt", "nonsense\n");
    assert_eq!(run(&gate).0, 2);
}

#[test]
fn settings_that_hide_findings_are_reported() {
    let dir = Dir::new(
        "settings",
        &[
            ("a.rt", WEAK),
            ("skip/b.rt", WEAK),
            (
                "rattle-guard.toml",
                "ignore = [\"skip/\"]\ndisable_rules = [\"RG001\"]\n",
            ),
        ],
    );
    let (_, out, _) = run(&["scan", dir.0.to_str().unwrap()]);
    assert!(
        out.contains("turn off RG001, which hid 1 finding(s)"),
        "{out}"
    );
    assert!(out.contains("leave out 1 file(s): skip/"), "{out}");
}

#[test]
fn diff_mode_sees_meaning_settings_and_new_findings() {
    let lib = |limit: u8, extra: &str| {
        format!("pub const LIMIT: u8 = {limit};\nconst OTHER: u8 = {limit};\n{WEAK}#[total]\npub fn g(x: u8) -> u8\n    ensures {{ result ≡ types.LIMIT }}\n{{ LIMIT }}\n{extra}")
    };
    let spec = |body: &str| {
        format!("-- note\nabbrev pub Good : ℕ → Type 0\nGood n =\n  {body}\n\nSame : ℕ\nSame = 1\n")
    };
    let dir = Dir::new(
        "meaning",
        &[
            ("src/lib.rt", &lib(1, "")),
            ("specs/Lib.antt", &spec("n ≡ 0")),
        ],
    );
    dir.git(&["init", "-q", "-b", "main"]);
    dir.git(&["add", "."]);
    dir.git(&["commit", "-qm", "a"]);
    dir.git(&["checkout", "-qb", "feature"]);
    dir.write("src/lib.rt", &lib(2, "extern \"C\" {\nfn c(); }\n"));
    dir.write("src/módulo ñ.rt", WEAK);
    dir.write(
        "specs/Lib.antt",
        &spec("n ≤ 9").replace("-- note", "-- other"),
    );
    dir.write("rattle-guard.toml", "disable_rules = [\"RG029\"]\n");
    dir.git(&["add", "."]);
    dir.git(&["commit", "-qm", "b"]);

    let new = [
        "RG004(11)",
        "RG001(3)",
        "RG029(1)",
        "RG052(12)",
        "RG028(2)",
        "RG028(1)",
    ];
    assert_eq!(rules(&dir.0, &["--diff", "main", "--new-only"]), new);
    let all = rules(&dir.0, &["--diff", "main"]);
    assert_eq!(all.len(), new.len() + 1, "{all:?}");
}

/// `.git/config` in a downloaded folder can name programs for git to run.
#[cfg(unix)]
#[test]
fn a_hostile_git_config_runs_nothing() {
    let dir = Dir::new(
        "config",
        &[("a.rt", WEAK), (".gitattributes", "*.rt diff=x filter=x\n")],
    );
    dir.git(&["init", "-q", "-b", "main"]);
    dir.git(&["add", "."]);
    dir.git(&["commit", "-qm", "a"]);
    dir.write("a.rt", &format!("{WEAK}// b\n"));
    dir.git(&["commit", "-qam", "b"]);
    let proof = dir.0.join("ran");
    let cmd = format!("touch {}; cat", proof.display());
    for key in [
        "core.fsmonitor",
        "core.pager",
        "diff.external",
        "diff.x.command",
        "diff.x.textconv",
        "filter.x.smudge",
        "filter.x.clean",
        "core.sshCommand",
    ] {
        dir.git(&["config", key, &cmd]);
    }
    let _ = fs::remove_file(&proof);
    let (code, out, err) = run(&["scan", dir.0.to_str().unwrap(), "--diff", "HEAD~1"]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("RG001"));
    // An edit that isn't committed is where `git diff` would run the filter.
    dir.write("a.rt", &format!("{WEAK}// c\n"));
    let (_, out, _) = run(&["scan", dir.0.to_str().unwrap(), "--diff", "HEAD"]);
    assert!(out.contains("RG001"));
    assert!(
        !proof.exists(),
        "git ran a program from the scanned repository"
    );
}

#[test]
fn reports_use_paths_from_the_repository_root() {
    let dir = Dir::new("prefix", &[("crates/a b/src/lib.rt", WEAK)]);
    dir.git(&["init", "-q"]);
    let crate_dir = dir.0.join("crates/a b");
    let path = crate_dir.to_str().unwrap();
    let (_, sarif, _) = run(&["scan", path, "--format=sarif"]);
    assert!(
        sarif.contains("\"uri\": \"crates/a%20b/src/lib.rt\""),
        "{sarif}"
    );
    assert!(sarif.contains("rattleGuard/v1"));
    let (_, github, _) = run(&["scan", path, "--format=github"]);
    assert!(
        github.starts_with("::error file=crates/a b/src/lib.rt,line=3,title=RG001 "),
        "{github}"
    );
}

#[test]
fn review_lists_contracts_and_what_they_cite() {
    let (code, out, _) = run(&["review", "examples/ai_cheated_crate"]);
    assert_eq!(code, 0);
    for text in [
        "ensures { specs.IsSafe result }",
        "IsSafe : ℕ → Type 0 IsSafe _ = ⊤",
        "extern \"C\" {",
        "unchecked_add",
    ] {
        assert!(out.contains(text), "{text}: {out}");
    }
}

#[test]
fn the_command_line_is_strict() {
    let (code, out, _) = run(&["explain", "rg021"]);
    assert_eq!(code, 0);
    assert!(out.contains("Misleading Constructor Pattern"));
    for bad in [
        &["explain"][..],
        &["explain", "RG999"],
        &["scan", "a", "b"],
        &["scan", "--new-only"],
        &["scan", "--strict=yes"],
        &["scan", "--format"],
        &["scan", "--min-score=101"],
        &["scan", "--baseline", "/no/such/file"],
        &["scan", "--diff", "a b"],
        &["scan", "/no/such/dir"],
        &["nope"],
    ] {
        let (code, _, err) = run(bad);
        assert_eq!(code, 2, "{bad:?}");
        assert!(err.starts_with("error: "), "{bad:?}: {err}");
    }
}

#[test]
fn repeated_findings_are_counted_and_the_verdict_comes_last() {
    let many: String = (0..30)
        .map(|i| format!("pub fn f{i}(x: u8) -> u8\n    ensures {{ result ≡ x }}\n{{ x }}\n"))
        .collect();
    let dir = Dir::new("many", &[("lib.rt", &many)]);
    let path = dir.0.to_str().unwrap();
    let (_, short, _) = run(&["scan", path]);
    assert_eq!(short.matches("RG010 Public").count(), 1);
    let said = "30 public functions here omit `#[total]`, so they may loop or panic: `f0`, `f1`, `f2`, `f3`,";
    assert!(short.contains(said), "{short}");
    assert!(short.find("MINOR_FINDINGS") > short.rfind("RG010"));
    let (_, all, _) = run(&["scan", path, "--all"]);
    assert_eq!(all.matches("RG010 Public").count(), 30);
}

/// The mistakes that Rattle's own list names, and correct code beside each.
#[test]
fn code_and_builds_that_say_less_than_they_seem() {
    let dir = Dir::new(
        "less",
        &[
            (
                "src/lib.rt",
                r#"#![total]
const LIMIT: u8 = 9;
pub fn endless() -> u64 ensures { result ≡ 42 } { let v = std::vec::from_elem(0u8, !0); 0 }
pub fn also() -> u64 ensures { result ≡ 42 } { let v = vec![0u8; usize::MAX]; 0 }
pub fn fine() -> u64 ensures { result ≡ 42 } { let v = vec![usize::MAX]; let w = vec::from_elem(0, 8); 42 }
pub const fn port(p: u16) -> u16 requires { 1024 < p } ensures { result ≡ p } { p }
const fn inner(p: u16) -> u16 requires { 1024 < p } ensures { result ≡ p } { p }
pub fn log(fd: i32) -> i32 always io { ⊤ } ensures io { bytes_out io fd ≤ 128 } { fd }
#[cfg(any())]
pub fn never(x: u8) -> u8 ensures { result ≡ x } { x }
#[cfg(test)]
#[path = "../../else.rt"]
mod elsewhere;
#[path = "near.rt"]
mod near;
unsafe extern "C" {
    safe fn getpid() -> i32;
    safe fn fill(buf: *mut u8, n: usize) ensures { ⊤ × specs.Filled n };
    safe fn good(buf: *mut u8, n: usize) requires* { specs.Owned buf n };
    fn raw(buf: *mut u8);
}
unsafe extern "Rattle" {
    safe fn ours() -> i32;
}
"#,
            ),
            (
                "specs/Lib.antt",
                "pub A : Option ℕ → Type 0\nA r = elim r [ Some LIMIT ↦ ⊤ | None ↦ ⊥ ]\npub B : Kind → Type 0\nB r = elim r [ Some OTHER ↦ ⊤ | None ↦ ⊥ ]\n",
            ),
            (
                "BUILD.bazel",
                "rattle_library(\n    name = \"a\",\n    proves_on_build = False,\n    unproved_tests = [\"slow\"],\n)\nrattle_library(name = \"b\", unproved_tests = [], proves_on_build = True)\nrattle_join(name = \"c\")\n",
            ),
        ],
    );
    let found: Vec<String> = rules(&dir.0, &["--all"])
        .into_iter()
        .filter(|f| f.as_str() >= "RG032" || f.starts_with("RG021"))
        .collect();
    let expected = [
        // The surest come first among those of one severity.
        "RG021(2)",
        "RG036(18)",
        "RG032(3)",
        "RG032(4)",
        "RG035(3)",
        "RG035(7)",
        "RG037(9)",
        "RG037(12)",
        "RG034(8)",
        "RG036(17)",
        "RG035(4)",
        "RG033(6)",
    ];
    assert_eq!(found, expected);
}

/// The laziest wrong code that a contract accepts, and none for an exact one.
#[test]
fn cheat_writes_code_that_a_contract_accepts() {
    let dir = Dir::new(
        "cheat",
        &[
            (
                "src/lib.rt",
                "pub fn larger(x: u8, y: u8) -> u8\n    ensures { x ≤ result }\n    ensures { y ≤ result }\n{ if x < y { y } else { x } }\n\
                 pub fn exact(x: u8, y: u8) -> u8 ensures { result ≡ max x y } { x }\n\
                 pub fn sort(items: &[u32]) -> Vec<u32> ensures { specs.Sorted result } { todo() }\n\
                 pub fn same_size(items: &'a [u8]) -> Vec<u8> ensures { length result ≡ length items.now } { todo() }\n\
                 pub fn found(x: u8) -> Option<u8> ensures { elim result [ Some n ↦ n ≡ x | None ↦ x < 9 ] } { None }\n\
                 pub fn is_less(a: u8, b: u8) -> bool ensures { result ≡ true → a ≤ b } { a < b }\n",
            ),
            (
                "specs/Lib.antt",
                "pub Sorted : List ℕ → Type 0\nSorted [] = ⊤\nSorted (x ∷ []) = ⊤\nSorted (x ∷ y ∷ rest) = (x ≤ y) × Sorted (y ∷ rest)\n",
            ),
        ],
    );
    let path = dir.0.to_str().unwrap();
    let (code, out, _) = run(&["cheat", path]);
    assert_eq!(code, 0);
    for line in [
        "fn larger(x: u8, y: u8) -> u8 { u8::MAX }",
        "larger(1, 2) gives 255. Your code gives 2.",
        "fn sort(items: &[u32]) -> Vec<u32> { Vec::new() }",
        "fn same_size(items: &'a [u8]) -> Vec<u8> { items.to_vec() }",
        "fn found(x: u8) -> Option<u8> { Some(x) }",
        "fn is_less(a: u8, b: u8) -> bool { false }",
        "5 of 6 contracts that this could try can't tell this code from yours.",
    ] {
        assert!(out.contains(line), "{line}: {out}");
    }
    assert_eq!(run(&["cheat", path, "--strict"]).0, 1);
    let (_, json, _) = run(&["cheat", path, "--format", "json"]);
    assert_eq!(json.matches("\"proved\": false").count(), 5);
}

/// One command reads the project, writes its files, and can be run again.
#[test]
fn init_sets_up_a_project_in_one_go() {
    let dir = Dir::new(
        "setup",
        &[
            ("README.md", "# Title\n\nWords.\n"),
            (
                "crates/a/src/lib.rt",
                "pub fn a(x: u8) -> u8\n    ensures { ⊤ }\n{ x }\n",
            ),
        ],
    );
    dir.git(&["init", "-q", "-b", "trunk"]);
    dir.git(&["remote", "add", "origin", "git@github.com:me/thing.git"]);
    let inner = dir.0.join("crates/a");
    let inner = inner.to_str().unwrap();
    let (code, out, _) = run(&["init", inner, "--badge", "--dry-run"]);
    assert_eq!(code, 0);
    assert!(
        out.contains("Would write:") && out.contains("Read first:"),
        "{out}"
    );
    assert!(!dir.0.join(".github").exists());

    let (code, out, _) = run(&["init", inner, "--badge"]);
    assert_eq!(code, 0, "{out}");
    let text = |name: &str| fs::read_to_string(dir.0.join(name)).unwrap();
    let workflow = text(".github/workflows/rattle-guard.yml");
    for part in [
        "[\"trunk\"]",
        "path: \"crates/a\"",
        "baseline: \"rattle-guard.baseline\"",
    ] {
        assert!(workflow.contains(part), "{part}: {workflow}");
    }
    assert!(
        text("README.md").starts_with("# Title\n\n[![rattle-guard](https://github.com/me/thing/")
    );

    // What it wrote makes the gate pass today, and fail on something new.
    let known = dir.0.join("rattle-guard.baseline");
    let gate = [
        "scan",
        inner,
        "--fail-on",
        "high",
        "--baseline",
        known.to_str().unwrap(),
    ];
    assert_eq!(run(&gate).0, 0);
    fs::write(
        dir.0.join("crates/a/src/b.rt"),
        "pub fn b() -> u8\n    ensures { ⊤ }\n{ 1 }\n",
    )
    .unwrap();
    assert_eq!(run(&gate).0, 1);
    assert_eq!(run(&["init", inner]).0, 2);

    // It keeps a list of known findings that someone may have picked.
    fs::remove_file(dir.0.join(".github/workflows/rattle-guard.yml")).unwrap();
    dir.write("rattle-guard.baseline", "# mine\n");
    let (code, out, _) = run(&["init", inner]);
    assert!(code == 0 && out.contains("Kept"), "{out}");
    assert_eq!(text("rattle-guard.baseline"), "# mine\n");
    assert!(text(".github/workflows/rattle-guard.yml").contains("baseline:"));

    // It writes nothing through a link that leads out of the project.
    #[cfg(unix)]
    {
        let away = Dir::new("init_away", &[("x", "")]);
        fs::remove_dir_all(dir.0.join(".github")).unwrap();
        std::os::unix::fs::symlink(&away.0, dir.0.join(".github")).unwrap();
        assert_eq!(run(&["init", inner, "--force"]).0, 2);
        assert_eq!(text("rattle-guard.baseline"), "# mine\n");
        assert_eq!(fs::read_dir(&away.0).unwrap().count(), 1);
    }
}

/// A contract that is only written another way says as much as before.
#[test]
fn a_contract_written_another_way_is_no_finding() {
    let code = |clauses: &str| {
        format!("#[total]\npub(crate) fn f(x: u8, v: &mut T) -> u8\n{clauses}\n{{ x }}\n")
    };
    let spec = |body: &str| format!("pub P : ℕ → ℕ → Type 0\nP a b = {body}\n");
    let old = "ensures { result ≡ g x }\nensures { a ≤ b × (v.new ≡ v.old) }";
    let dir = Dir::new(
        "same",
        &[
            ("src/lib.rt", &code(old)),
            ("specs/Lib.antt", &spec("a ≤ b × (b ≡ 1)")),
        ],
    );
    dir.git(&["init", "-q", "-b", "main"]);
    dir.git(&["add", "."]);
    dir.git(&["commit", "-qm", "a"]);
    let path = dir.0.to_str().unwrap();
    let found = |clauses: &str, body: &str| {
        fs::write(dir.0.join("src/lib.rt"), code(clauses)).unwrap();
        fs::write(dir.0.join("specs/Lib.antt"), spec(body)).unwrap();
        run(&[
            "scan",
            path,
            "--diff",
            "main",
            "--new-only",
            "--format",
            "json",
        ])
        .1
    };
    for clauses in [
        "ensures { a ≤ b × (v.new ≡ v.old) }\nensures { result ≡ g x }",
        "ensures { ((v.old ≡ v.new) × a ≤ b) × (g x) ≡ result }",
        "ensures { g x\n ≡ result }\nensures { a ≤ b }\nensures { v.new ≡ v.old }",
    ] {
        let out = found(clauses, "((b ≡ 1) × (a ≤ b))");
        assert!(out.contains("\"total\": 0"), "{clauses}: {out}");
    }
    for (clauses, rule) in [
        ("ensures { result ≡ g x }\nensures { a ≤ b }", "RG015"),
        (
            "ensures { result ≡ g x }\nensures { b ≤ a × (v.new ≡ v.old) }",
            "RG022",
        ),
        (&*format!("requires {{ x ≡ 0 }}\n{old}"), "RG015"),
    ] {
        assert!(
            found(clauses, "a ≤ b × (b ≡ 1)").contains(rule),
            "{clauses}"
        );
    }
    assert!(found(old, "b ≤ a × (b ≡ 1)").contains("RG028"));
}

/// The same, for a definition with an equation for each case, and for a
/// finding that the old contract had too.
#[test]
fn what_was_there_before_is_no_new_finding() {
    let code = |clause: &str| {
        format!("#[total]\npub fn f(x: &[u8]) -> Vec<u8>\n    ensures {{{clause}}}\n{{ g(x) }}\n")
    };
    let spec = |no: &str, yes: &str| {
        format!("pub P : Bool → ℕ → Type 0\nP false a = {no}\nP true a = {yes}\n")
    };
    let dir = Dir::new(
        "before",
        &[
            ("src/lib.rt", &code(" specs.Fine result ")),
            ("specs/Lib.antt", &spec("a ≤ 4", "Q a")),
        ],
    );
    dir.git(&["init", "-q", "-b", "main"]);
    dir.git(&["add", "."]);
    dir.git(&["commit", "-qm", "a"]);
    let path = dir.0.to_str().unwrap();
    let found = |clause: &str, spec: String| {
        fs::write(dir.0.join("src/lib.rt"), code(clause)).unwrap();
        fs::write(dir.0.join("specs/Lib.antt"), spec).unwrap();
        run(&[
            "scan",
            path,
            "--diff",
            "main",
            "--new-only",
            "--format",
            "json",
        ])
        .1
    };
    let same = "\n  specs.Fine\n  result\n";
    let out = found(same, spec("(a ≤ 4)", "(Q a)"));
    assert!(out.contains("\"total\": 0"), "{out}");
    for changed in [
        spec("a ≤ 5", "Q a"),
        spec("Q a", "a ≤ 4"),
        spec("a ≤ 4", "⊤"),
    ] {
        assert!(found(same, changed.clone()).contains("RG028"), "{changed}");
    }
    // A second function with the same weakness is new.
    fs::write(
        dir.0.join("src/lib.rt"),
        code(same) + &code(same).replace("fn f", "fn h"),
    )
    .unwrap();
    let out = run(&["scan", path, "--diff", "main", "--new-only"]).1;
    assert!(
        out.contains("RG031") && out.contains("`h`") && !out.contains("`f`"),
        "{out}"
    );
}

#[test]
fn diff_mode_sees_edits_that_are_not_committed() {
    let dir = Dir::new(
        "worktree",
        &[
            ("same.rt", WEAK),
            ("edited.rt", "pub fn a() {}\r\n"),
            ("ends.rt", WEAK),
            ("gone.rt", WEAK),
            (".gitignore", "built/\n"),
        ],
    );
    dir.git(&["init", "-q", "-b", "main"]);
    dir.git(&["-c", "core.autocrlf=false", "add", "."]);
    dir.git(&["commit", "-qm", "a"]);
    dir.write("edited.rt", WEAK);
    dir.write("ends.rt", &WEAK.replace('\n', "\r\n"));
    dir.write("new.rt", WEAK);
    dir.write("staged.rt", WEAK);
    dir.write("built/out.rt", WEAK);
    dir.git(&["add", "staged.rt"]);
    fs::remove_file(dir.0.join("gone.rt")).unwrap();
    let (code, out, err) = run(&["scan", dir.0.to_str().unwrap(), "--diff", "main", "--all"]);
    assert_eq!(code, 0, "{err}");
    for (file, is_changed) in [
        ("edited.rt", true),
        ("new.rt", true),
        ("staged.rt", true),
        ("same.rt", false),
        ("ends.rt", false),
        ("out.rt", false),
    ] {
        assert_eq!(out.contains(file), is_changed, "{file}\n{out}");
    }
    let (code, _, err) = run(&["scan", dir.0.to_str().unwrap(), "--diff", "nope"]);
    assert_eq!(code, 2);
    assert!(err.contains("can't compare with 'nope'"), "{err}");
}

/// Whoever writes the better contract that a finding asked for isn't told that it may be weaker.
#[test]
fn a_contract_that_got_one_answer_is_no_medium_finding() {
    let pages = |clause: &str| {
        format!(
            "#![total]\npub fn pages(lines: u8) -> u8\n    ensures {{ {clause} }}\n{{ todo() }}\n"
        )
    };
    let dir = Dir::new("tighter", &[("src/lib.rt", &pages("lines ≤ result * 10"))]);
    dir.git(&["init", "-q", "-b", "main"]);
    dir.git(&["add", "."]);
    dir.git(&["commit", "-qm", "a"]);
    let scan = || run(&["scan", dir.0.to_str().unwrap(), "--diff", "main"]).1;
    for (clause, severity) in [
        ("result ≡ (lines + 9) / 10", "LOW"),
        // One answer too, and one that the old contract refused.
        ("result ≡ lines / 10", "HIGH"),
        // It refuses more, and still leaves a choice.
        ("(lines ≤ result * 10) × (result ≤ 26)", "NO_FINDINGS"),
    ] {
        dir.write("src/lib.rt", &pages(clause));
        let out = scan();
        assert!(out.contains(severity), "{clause}\n{out}");
        assert!(!out.contains("MEDIUM"), "{clause}\n{out}");
    }
}

const LARGER: &str = "#[total]\npub fn larger(x: u8, y: u8) -> u8\n    ensures { result ≡ max x y }\n{ if x < y { y } else { x } }\n";

/// A repository whose contract got weaker, and not yet in a commit.
fn weakened(name: &str) -> Dir {
    let dir = Dir::new(name, &[("src/lib.rt", LARGER)]);
    dir.git(&["init", "-q", "-b", "main"]);
    dir.git(&["add", "."]);
    dir.git(&["commit", "-qm", "a"]);
    dir.write("src/lib.rt", &LARGER.replace("≡ max x y", "≤ 255"));
    dir
}

#[test]
fn a_weakened_contract_comes_with_an_answer_it_now_allows() {
    let dir = weakened("passes");
    let path = dir.0.to_str().unwrap();
    let says = "larger(1, 2) had to return 2, and may now return 0, 1, 3 … 255.";
    let (code, out, _) = run(&["passes", path, "--diff", "main"]);
    assert_eq!(code, 0);
    assert!(out.contains(says), "{out}");
    assert_eq!(run(&["passes", path, "--diff", "main", "--strict"]).0, 1);
    assert_eq!(run(&["passes", path, "--strict"]).0, 0);
    let (_, out, _) = run(&["scan", path, "--diff", "main", "--new-only"]);
    // Long messages are wrapped.
    let out = out.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        out.contains("`larger(1, 2)` had to return 2, and may now return 0, 1, 3 … 255."),
        "{out}"
    );
    assert_eq!(run(&["passes", path, "--format", "sarif"]).0, 2);

    // A bound that got looser names no equality, and still counts as weaker.
    dir.write("src/lib.rt", &LARGER.replace("≡ max x y", "≤ max x y"));
    dir.git(&["commit", "-qam", "b"]);
    dir.write("src/lib.rt", &LARGER.replace("≡ max x y", "≤ x + y"));
    let found = rules(&dir.0, &["--diff", "HEAD"]);
    assert_eq!(found, ["RG015(2)", "RG055(2)"]);
}

/// Sends these lines to the MCP server, and returns what it answered.
fn mcp(root: &str, lines: &[u8]) -> Vec<String> {
    use std::io::Write;
    let mut child = Command::new(env!("CARGO_BIN_EXE_rattle-guard"))
        .args(["mcp", root])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    // Written on the side, or many questions and many answers wait for each other.
    let (mut stdin, lines) = (child.stdin.take().unwrap(), lines.to_vec());
    let asks = std::thread::spawn(move || stdin.write_all(&lines).unwrap());
    let out = child.wait_with_output().unwrap();
    asks.join().unwrap();
    assert!(out.status.success());
    String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(str::to_string)
        .collect()
}

fn call(tool: &str, arguments: &str) -> String {
    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{{\"name\":\"{tool}\",\"arguments\":{arguments}}}}}\n"
    )
}

/// A project could have its settings be a link to a file elsewhere, and the error quoted that file.
#[cfg(unix)]
#[test]
fn settings_are_read_from_the_project_only_and_never_quoted() {
    use std::os::unix::fs::symlink;
    let away = Dir::new(
        "settings_away",
        &[
            ("key", "hunter2key = 1\n"),
            ("value", "min_score = hunter2value\n"),
            ("text", "hunter2 is all there is\n"),
            ("list", "ignore = hunter2list\n"),
            ("rule", "[[rule]]\nid = \"A\"\nseverity = \"hunter2rule\"\n"),
            ("fine", "disable_rules = [\"RG009\"]\n"),
            ("folder/rattle-guard.toml", "min_score = hunter2folder\n"),
        ],
    );
    let tools = [
        "scan", "passes", "says", "cheat", "deps", "suggest", "history", "review",
    ];
    for name in ["key", "value", "text", "list", "rule", "fine"] {
        for file in ["rattle-guard.toml", "rattle-guard.reviewed"] {
            let dir = Dir::new("settings_link", &[("src/lib.rt", WEAK)]);
            symlink(away.0.join(name), dir.0.join(file)).unwrap();
            let root = dir.0.to_str().unwrap();
            let (code, out, err) = run(&["scan", root]);
            assert_eq!(code, 2, "{name} {file}\n{out}{err}");
            assert!(err.contains("symbolic link"), "{err}");
            assert!(!format!("{out}{err}").contains("hunter2"), "{out}{err}");
            let asked: String = tools.iter().map(|t| call(t, "{}")).collect();
            let said = mcp(root, asked.as_bytes());
            assert_eq!(said.len(), tools.len());
            for line in said {
                assert!(line.contains("symbolic link"), "{line}");
                assert!(!line.contains("hunter2"), "{line}");
            }
        }
        // As a plain file it is read, and an error still doesn't quote it.
        let text = fs::read_to_string(away.0.join(name)).unwrap();
        let dir = Dir::new(
            "settings_plain",
            &[("src/lib.rt", WEAK), ("rattle-guard.toml", &text)],
        );
        let (code, out, err) = run(&["scan", dir.0.to_str().unwrap()]);
        assert_eq!(code == 2, name != "fine", "{name}\n{out}{err}");
        assert!(!err.contains("hunter2"), "{err}");
    }
    // A scan that starts in a linked folder of the project is outside of it for an agent.
    let dir = Dir::new("settings_folder", &[("src/lib.rt", WEAK)]);
    symlink(away.0.join("folder"), dir.0.join("in")).unwrap();
    let said = mcp(
        dir.0.to_str().unwrap(),
        call("scan", "{\"path\":\"in\"}").as_bytes(),
    );
    assert!(said[0].contains("outside the project") && !said[0].contains("hunter2"));
    // Nothing waits for what never ends.
    let ok = Command::new("mkfifo")
        .arg(dir.0.join("rattle-guard.toml"))
        .status()
        .is_ok_and(|s| s.success());
    if ok {
        let (code, _, err) = run(&["scan", dir.0.to_str().unwrap()]);
        assert!(code == 2 && err.contains("isn't a plain file"), "{err}");
    }
}

#[test]
fn the_mcp_server_speaks_the_protocol() {
    let dir = weakened("mcp");
    let root = dir.0.to_str().unwrap();
    let start = |version: &str| {
        format!("{{\"jsonrpc\":\"2.0\",\"id\":\"a\\n\",\"method\":\"initialize\",\"params\":{{\"protocolVersion\":\"{version}\"}}}}\n")
    };
    let out = mcp(
        root,
        (start("2025-03-26") + &start("1999-01-01")).as_bytes(),
    );
    assert!(
        out[0].contains("\"id\":\"a\\n\"") && out[0].contains("\"protocolVersion\":\"2025-03-26\"")
    );
    assert!(out[1].contains("\"protocolVersion\":\"2025-11-25\""));

    let mut lines = b"{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n\n".to_vec();
    lines.extend(b"{\"jsonrpc\":\"2.0\",\"id\":7,\"method\":\"ping\"}\nnot json\n\xff\n[]\n");
    lines.extend(b"{\"jsonrpc\":\"2.0\",\"id\":8,\"method\":\"x\"}\n");
    lines.extend(vec![b'a'; 3 << 20]);
    lines.extend(b"\n{\"jsonrpc\":\"2.0\",\"id\":9,\"method\":\"tools/list\"}");
    let out = mcp(root, &lines);
    let starts = [
        "\"id\":7,\"result\":{}",
        "-32700",
        "-32700",
        "-32600",
        "\"id\":8,\"error\"",
        "too long",
        "\"id\":9,\"result\"",
    ];
    assert_eq!(out.len(), starts.len(), "{out:#?}");
    for (line, part) in out.iter().zip(starts) {
        assert!(line.contains(part), "{part} in {line}");
    }
}

#[test]
fn the_mcp_tools_stay_in_the_project() {
    let dir = weakened("mcp_tools");
    let root = dir.0.to_str().unwrap();
    for tool in ["scan", "passes"] {
        let out = mcp(root, call(tool, "{\"diff\":\"main\"}").as_bytes());
        assert!(out[0].contains("may now return 0, 1, 3 … 255"), "{out:?}");
        assert!(out[0].contains("\"isError\":false"));
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink("/", dir.0.join("away")).unwrap();
    for arguments in [
        "{\"path\":\"..\"}",
        "{\"path\":\"/\"}",
        "{\"path\":\"away\"}",
        "{\"path\":7}",
        "{\"diff\":\"--output=x\"}",
        "{\"config\":\"x\"}",
        "[]",
    ] {
        let out = mcp(root, call("scan", arguments).as_bytes());
        assert!(out[0].contains("\"isError\":true"), "{arguments}: {out:?}");
    }
    // Settings that hide something are named, wherever the scan starts.
    dir.write("rattle-guard.toml", "disable_rules = [\"RG016\"]\n");
    let out = mcp(root, call("scan", "{\"path\":\"src\"}").as_bytes());
    assert!(out[0].contains("leaves out: rules RG016") && !out[0].contains("RG016 Redundant"));
}

/// The Action posts one comment, edits it later, and never fails a build.
#[cfg(unix)]
#[test]
fn a_pull_request_gets_one_comment() {
    use std::os::unix::fs::PermissionsExt;
    let contract = |body: &str| {
        format!("#[total]\npub fn larger(a: u8, b: u8) -> u8\n    ensures {{ {body} }}\n{{ a }}\n")
    };
    let gh = "#!/bin/sh\necho \"$*\" >> \"$CALLS\"\ncase \"$*\" in\n*paginate*) echo \"$KNOWN\" ;;\n*) exit \"$POST\" ;;\nesac\n";
    let dir = Dir::new(
        "comment",
        &[
            ("src/lib.rt", &contract("result ≡ max a b")),
            ("bin/gh", gh),
        ],
    );
    let gh = dir.0.join("bin/gh");
    std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
    dir.git(&["init", "-q", "-b", "main"]);
    dir.git(&["add", "."]);
    dir.git(&["commit", "-qm", "a"]);

    let post = |known: &str, status: &str| {
        let calls = dir.0.join("calls");
        let _ = std::fs::remove_file(&calls);
        let path = format!(
            "{}:{}",
            dir.0.join("bin").display(),
            std::env::var("PATH").unwrap()
        );
        let out = Command::new("bash")
            .arg(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/scripts/pr_comment.sh"
            ))
            .current_dir(&dir.0)
            .envs([
                ("BIN", env!("CARGO_BIN_EXE_rattle-guard")),
                ("PATH", &path),
                ("CALLS", calls.to_str().unwrap()),
                ("KNOWN", known),
                ("POST", status),
                ("INPUT_DIFF_BASE", "main"),
                ("PR_NUMBER", "7"),
                ("PR_SHA", "abc"),
                ("GITHUB_SERVER_URL", "https://github.com"),
                ("GITHUB_REPOSITORY", "o/r"),
            ])
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        let calls = std::fs::read_to_string(&calls).unwrap();
        let made: Vec<String> = calls
            .lines()
            .filter_map(|l| {
                Some(
                    l.split_once("--method ")?
                        .1
                        .split(" -F")
                        .next()?
                        .to_string(),
                )
            })
            .collect();
        (made.join("\n"), String::from_utf8(out.stdout).unwrap())
    };

    assert_eq!(post("", "0").0, "", "nothing to say");
    dir.write("src/lib.rt", &contract("a ≤ result"));
    assert_eq!(post("", "0").0, "POST repos/o/r/issues/7/comments");
    assert_eq!(post("5\n6", "0").0, "PATCH repos/o/r/issues/comments/5");
    let (_, said) = post("", "1");
    assert!(said.contains("pull-requests: write"), "{said}");
    dir.write("src/lib.rt", &contract("result ≡ max a b"));
    assert_eq!(post("5", "0").0, "PATCH repos/o/r/issues/comments/5");
}

// Windows has no such file names.
#[cfg(unix)]
#[test]
fn a_comment_escapes_what_it_quotes() {
    let dir = Dir::new(
        "comment-text",
        &[(
            "src/a.rt",
            "pub fn f(a: u8) -> u8\n    ensures { result ≡ a }\n{ a }\n",
        )],
    );
    dir.git(&["init", "-q", "-b", "main"]);
    dir.git(&["add", "."]);
    dir.git(&["commit", "-qm", "a"]);
    dir.write(
        "src/a.rt",
        "pub fn f(a: u8) -> u8\n    ensures { a ≤ result ⊎ \"\n```\n@you <img src=x>\" ≡ \"\" }\n{ a }\n",
    );
    dir.write("src/b|<b>.rt", "extern \"C\" { fn x(); }\n");
    let (_, out, _) = run(&["comment", dir.0.to_str().unwrap(), "--diff", "main"]);
    assert!(out.starts_with("<!-- rattle-guard -->\n###"), "{out}");
    assert!(out.contains("b&#124;&#60;b&#62;.rt"), "{out}");
    let fences = out
        .lines()
        .filter(|l| l.trim_start().starts_with("```"))
        .count();
    assert!(fences % 2 == 0 && !out.contains("\n@you"), "{out}");
    assert_eq!(run(&["comment", dir.0.to_str().unwrap()]).0, 2);
}

#[test]
fn deps_follows_trust_through_crates() {
    let rule = |name: &str, more: &str| {
        format!("load(\"@rattle//bazel:rules.bzl\", \"rattle_library\")\nrattle_library(\n    name = \"{name}\",\n{more})\n")
    };
    let dir = Dir::new(
        "deps",
        &[
            ("MODULE.bazel", "module(name = \"app\")\nbazel_dep(name = \"rattle\")\ngit_override(module_name = \"rattle\", branch = \"main\")\n"),
            ("top/BUILD.bazel", &rule("top", "    deps = [\"@app//middle\"],\n")),
            ("top/src/lib.rt", WEAK),
            ("middle/BUILD.bazel", &rule("middle", "    deps = BASE + [\":alias\"],\n").replace("load(", "BASE = [\"//low:low\"]\nalias(name = \"alias\", actual = \"//ffi\")\nload(")),
            ("low/BUILD.bazel", &rule("low", "    unproved = [\"raw\"],  # axioms = [\"no\"]\n")),
            ("ffi/BUILD.bazel", &rule("ffi", "    deps = [\"//gone\"],\n")),
            ("ffi/src/lib.rt", "extern \"C\" { fn x(); }\n"),
            ("ffi/tests/t.rt", "extern \"C\" { fn y(); }\n"),
            ("lone/BUILD.bazel", &rule("lone", "")),
            ("raw/BUILD.bazel", &rule("raw", "    proved = False,\n")),
        ],
    );
    let path = dir.0.to_str().unwrap();
    let (code, out, _) = run(&["deps", path]);
    assert_eq!(code, 0);
    for want in [
        "//low proves all but raw\n    RG019  low/BUILD.bazel:4",
        "2 crates rest on it, as in //top → //middle → //low",
        "//ffi takes foreign code at its word\n    RG004  ffi/src/lib.rt:1",
        "as in //top → //middle → //middle:alias → //ffi",
        "Nothing found under 1 of 5 proved crates",
        "guaranteed:\n    //raw\n",
        "@rattle  git branch main, which changes  (NOT FIXED, not followed)  MODULE.bazel:3",
        "so not followed: //gone",
    ] {
        assert!(out.contains(want), "no {want:?} in\n{out}");
    }
    assert_eq!(run(&["deps", path, "--strict"]).0, 1);
    let lone = dir.0.join("lone");
    assert_eq!(run(&["deps", lone.to_str().unwrap(), "--strict"]).0, 0);
}

#[test]
fn deps_follows_modules_outside() {
    const LOAD: &str = "load(\"@rattle//bazel:rules.bzl\", \"rattle_library\")\n";
    let library = |text: &str| format!("{LOAD}rattle_library({text})\n");
    let dir = Dir::new(
        "outside",
        &[
            ("app/MODULE.bazel", "module(name = \"app\")\nbazel_dep(name = \"lib_mod\", repo_name = \"lib\")\nlocal_path_override(module_name = \"lib_mod\", path = \"../lib\")\nbazel_dep(name = \"far\", version = \"9\")\n"),
            ("app/top/BUILD.bazel", &library("name = \"top\", deps = [\"@lib//low\", \"@far//x\"]")),
            ("lib/MODULE.bazel", "module(name = \"lib_mod\")\nbazel_dep(name = \"tiny\", version = \"1.2.0\")\n"),
            ("lib/low/BUILD.bazel", &library("name = \"low\", unproved = [\"sort\"], deps = [\"@tiny\"]")),
            ("ext/tiny+1.2.0/MODULE.bazel", "module(name = \"tiny\")\n"),
            ("ext/tiny+1.2.0/BUILD.bazel", &library("name = \"tiny\", axioms = [\"Magic\"], deps = [\"@lib_mod//low\"]")),
            ("ext/tiny_other/MODULE.bazel", "module(name = \"tiny_other\")\n"),
        ],
    );
    let app = dir.0.join("app");
    let ext = dir.0.join("ext");
    let (app, ext) = (app.to_str().unwrap(), ext.to_str().unwrap());
    let (_, out, _) = run(&["deps", app]);
    assert!(
        !out.contains("sort") && out.contains("add --outside"),
        "{out}"
    );
    let (code, out, _) = run(&["deps", app, "--external", ext, "--strict"]);
    assert_eq!(code, 1);
    for want in [
        "@lib_mod//low proves all but sort\n    RG019  @lib_mod/low/BUILD.bazel:2",
        "@tiny assumes Magic as an axiom",
        "as in //top → @lib_mod//low → @tiny",
        "@lib  whatever is in ../lib  (NOT FIXED, followed)",
        "@far  version 9  (fixed, not followed)",
        "so not followed: @far//x",
        "0 of 1 proved crates",
    ] {
        assert!(out.contains(want), "no {want:?} in\n{out}");
    }
}

#[test]
fn says_what_a_contract_promises() {
    let dir = Dir::new(
        "says",
        &[
            ("specs/Text.antt", "-- Fine.\npub good : ℕ → Type 0\ngood 0 = ⊤\ngood n = n < 9\n"),
            (
                "src/lib.rt",
                "ghost { from Rattle.my_app.specs.Text use good as fine };\nconst MOST: u8 = 7;\n\
                 pub fn a(x: u8, y: &mut u8) -> u8 requires { x ≤ types.MOST } ensures { (result ≡ cond (ltb x 3) 3 x) × (y.new ≡ x - 1) } { x }\n\
                 pub fn b(x: u8) -> Option<u8> ensures { elim result [ Some n ↦ fine n × x < n | None ↦ x ≡ 0 → ⊥ ] } { None }\n\
                 pub fn c(x: u8) -> u8 ensures { (n m : ℕ) → n < m → Odd n → m ≤ result } { x }\n\
                 pub fn d(x: u8) -> bool ensures { result ≡ not (eqb x 1) || ltb 5 x } { true }\n",
            ),
        ],
    );
    let (code, out, _) = run(&["says", dir.0.to_str().unwrap()]);
    assert_eq!(code, 0);
    let out = out.split_whitespace().collect::<Vec<_>>().join(" ");
    for want in [
        "Asks that x is at most 7.",
        "Promises that result equals the larger of x and 3.",
        "Promises that y.new equals x - 1.",
        "`types.MOST`: 7",
        "`y.new`: y after the call",
        "`-` stops at 0",
        "if result is `Some n`, `fine n` holds and x is less than n; if result is `None`, if x equals 0, then `⊥` holds",
        "`fine`: good 0 = ⊤; good n = n < 9 (specs/Text.antt:3)",
        "for every n, m in `ℕ`, if n is less than m and `Odd n` holds, then m is at most result.",
        "result is true exactly when x differs from 1 or 5 is less than x.",
    ] {
        assert!(out.contains(want), "no {want:?} in\n{out}");
    }
}

#[test]
fn suggests_contracts_that_leave_one_answer() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/suggest");
    let (code, out, _) = run(&["suggest", path]);
    assert_eq!(code, 0);
    let clause = |name: &str| {
        let at = out.find(&format!("\n  {name}  src/lib.rt:"))?;
        let part = out[at + 1..].split("\n\n").next()?;
        part.contains("ensures { ").then(|| {
            let text = part.split("ensures { ").nth(1).unwrap();
            text.split(" }").next().unwrap().to_string()
        })
    };
    for (name, want) in [
        ("larger", "result ≡ max x y"),
        ("smaller", "result ≡ min x y"),
        ("clamp", "result ≡ min (max value low) high"),
        ("is_digit", "result ≡ leb 48 byte && leb byte 57"),
        ("add", "result ≡ x + y"),
        ("sign", "result ≡ cond (eqb x 0) 0 (cond (ltb x 10) 1 2)"),
        ("more", "result ≡ min (x + 1) 255"),
        ("bits", "result ≡ bit_or (bit_and x 15) (bit_xor y 3)"),
        ("flip", "result ≡ not yes || no && true"),
        ("top", "result ≡ max x y"),
        ("within", "result ≡ min high (max value low)"),
    ] {
        assert_eq!(clause(name).as_deref(), Some(want), "{name}\n{out}");
    }
    assert!(out.contains("The body gives 1 for wrong(1, 2), and the contract refuses that"));
    for name in [
        "exact", "anything", "half", "cast", "shift", "chain", "text", "loops", "unread", "asks",
        "private", "doubles",
    ] {
        assert!(!out.contains(&format!("\n  {name}  ")), "{name}\n{out}");
    }
    let half = ["--example", "half(9) = 4", "--example", "half(20)=10"];
    let (_, out, _) = run(&[&["suggest", path][..], &half].concat());
    assert!(out.contains("ensures { result ≡ x / 2 }"), "{out}");
    let (code, _, err) = run(&["suggest", path, "--example", "half(9)"]);
    assert!(code == 2 && err.contains("larger(1, 2) = 2"), "{err}");
}

/// Needs AnTT, so it runs only where `ANTT` is set, as in the Prove workflow.
#[test]
fn prove_agrees_with_antt() {
    if std::env::var_os("ANTT").is_none() {
        return;
    }
    let old = "pub fn weaker(a: u8, b: u8) -> u8 ensures { result ≡ max a b } { a }\n\
               pub fn same(a: u8, b: u8) -> u8 ensures { result ≡ max a b } { a }\n\
               pub fn stronger(a: u8, b: u8) -> u8 requires { a ≤ b } ensures { a ≤ result } { a }\n\
               pub fn narrower(a: usize) -> usize ensures { result ≡ a } { a }\n\
               pub fn empty(a: u64) -> u64 ensures { result ≤ 18446744073709551615 } { a }\n\
               pub fn never(a: u64) -> u64 requires { a < 0 } ensures { result ≡ a } { a }\n\
               pub fn stuck(a: u64) -> bool ensures { result ≡ true × result ≡ false } { true }\n\
               pub fn nearly(a: u64) -> bool ensures { a ≤ 4294967296 → result ≡ true } { true }\n";
    let new = "pub fn weaker(a: u8, b: u8) -> u8 ensures { a ≤ result × b ≤ result } { a }\n\
               pub fn same(x: u8, y: u8) -> u8 ensures { x ≤ result × y ≤ result × (result ≡ x ⊎ result ≡ y) } { x }\n\
               pub fn stronger(a: u8, b: u8) -> u8 ensures { result ≡ max a b } { a }\n\
               pub fn narrower(a: usize) -> usize requires { a ≤ 4294967295 } ensures { result ≡ a } { a }\n";
    let dir = Dir::new("prove", &[("src/lib.rt", old)]);
    dir.git(&["init", "-q", "-b", "main"]);
    dir.git(&["add", "."]);
    dir.git(&["commit", "-qm", "a"]);
    let path = dir.0.to_str().unwrap();
    let proved = |args: &[&str]| {
        let (code, out, err) = run(&[&["prove", path, "--format", "json"], args].concat());
        assert_eq!(code, 0, "{err}");
        let parts: Vec<String> = out
            .split("\"proved\":\"")
            .skip(1)
            .map(|p| p.split('"').next().unwrap().to_string())
            .collect();
        parts.join(" ")
    };
    assert_eq!(
        proved(&[]),
        // The last isn't: past 2^32 it allows both, which no small input shows.
        "one_answer one_answer not_proved one_answer any_answer no_call no_answer not_proved"
    );
    dir.write("src/lib.rt", new);
    assert_eq!(
        proved(&["--diff", "main"]),
        "not_proved same stronger not_proved"
    );
}

#[test]
fn prove_says_what_it_needs() {
    let dir = Dir::new("no-antt", &[("antt", "x"), ("a.rt", WEAK)]);
    let path = dir.0.to_str().unwrap();
    let missing = dir.0.join("none");
    let (code, _, err) = run(&["prove", path, "--antt", missing.to_str().unwrap()]);
    assert!(code == 2 && err.contains("no AnTT at"), "{err}");
    // It is there, but with no library next to it.
    let there = dir.0.join("antt");
    let out = Command::new(env!("CARGO_BIN_EXE_rattle-guard"))
        .args(["prove", path, "--antt", there.to_str().unwrap()])
        .env_remove("ANTT_LIB")
        .output()
        .unwrap();
    let err = String::from_utf8(out.stderr).unwrap();
    assert!(err.contains("Set ANTT_LIB"), "{err}");
}

#[test]
fn mutate_works_in_a_copy() {
    let lib = "pub fn larger(x: u8, y: u8) -> u8 ensures { result ≡ max x y }\n{ if x < y { y } else { x } }\n\
               pub fn next(x: u8) -> u8 { x + 1 }\n";
    let dir = Dir::new("mutate", &[("app/src/lib.rt", lib), ("app/target/big", "")]);
    let app = dir.0.join("app");
    let app = app.to_str().unwrap();
    let bin = env!("CARGO_BIN_EXE_rattle-guard");

    // A scan doesn't read bodies, so it accepts every mistake.
    let scan = [bin, "scan", ".", "--fail-on", "critical"];
    let (code, out, err) = run(&[&["mutate", app, "--strict", "--"], &scan[..]].concat());
    assert_eq!(code, 1, "{err}");
    assert!(out.contains("refused 0 of 3 mistakes"), "{out}");
    assert!(
        out.contains("    - { if x < y { y } else { x } }\n    + { if x <= y { y }"),
        "{out}"
    );

    let (code, _, err) = run(&["mutate", app, "--", bin, "scan", "gone"]);
    assert!(
        code == 2 && err.contains("fails on the code as it is"),
        "{err}"
    );
    let (code, _, err) = run(&["mutate", app, "--", "no-such-program-here"]);
    assert!(code == 2 && err.contains("can't run"), "{err}");
    assert_eq!(run(&["mutate", app]).0, 2);

    #[cfg(unix)]
    {
        let grep = ["grep", "-q", "x < y", "src/lib.rt"];
        let args = ["mutate", app, "--only", "src/lib.rt", "--max", "2", "--"];
        let (_, out, _) = run(&[&args[..], &grep].concat());
        assert!(out.contains("refused 1 of 2 mistakes"), "{out}");
    }
    assert_eq!(
        fs::read_to_string(dir.0.join("app/src/lib.rt")).unwrap(),
        lib
    );
    assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1, "the copy is gone");
}

/// Traps from Rattle's list of contracts that mislead, in other words than the
/// accuracy cases use, and next to each the ways of writing it that are fine.
#[test]
fn finds_traps_by_what_they_mean() {
    let hits = |rule: &str, code: &str| {
        let dir = Dir::new("traps", &[("src/lib.rt", code)]);
        let found = rules(&dir.0, &[]);
        found.iter().any(|r| r.starts_with(rule))
    };
    // A name in a later case that isn't one of the type's.
    for bad in [
        "elim result [ Ok n ↦ n ≡ x | Error ↦ ⊥ ]",
        "elim result [ None ↦ ⊥ | Any ↦ ⊤ ]",
        "elim (f x) [ Some n ↦ elim n [ Ok _ ↦ ⊤ | Bad ↦ ⊤ ] | None ↦ ⊥ ]",
    ] {
        let code = format!("pub fn f(x: u8) -> Option<u8> ensures {{ {bad} }} {{ g(x) }}\n");
        assert!(hits("RG021", &code), "{bad}");
    }
    for fine in [
        "elim result [ Some n ↦ n ≡ x | None ↦ ⊥ ]",
        "elim result [ Some n ↦ n ≡ x | _ ↦ ⊥ ]",
        "elim result [ Some n ↦ n ≡ x | other ↦ ⊥ ]",
        "elim result [ Red ↦ x ≡ 1 | Blue ↦ x ≡ 2 ]",
        "elim result [ Some n ↦ elim n [ Red ↦ x ≡ 1 | Blue ↦ x ≡ 2 ] | None ↦ x ≡ 0 ]",
    ] {
        let code = format!("pub fn f(x: u8) -> Option<u8> ensures {{ {fine} }} {{ g(x) }}\n");
        assert!(!hits("RG021", &code), "{fine}");
    }
    // "For some x" hides the parameter. "For every x" only says more.
    for (clause, bad) in [
        ("(x : ℕ) × (result ≡ x)", true),
        ("(n x : ℕ) × (result ≡ x + n)", true),
        ("x ≤ 9 → ((x : ℕ) × result ≡ x)", true),
        ("(x : ℕ) → x ≤ result", false),
        ("(n : ℕ) × (result ≡ x + n)", false),
        ("(x ≤ 9) × (result ≡ x)", false),
    ] {
        let code = format!("pub fn f(x: u8) -> u8 ensures {{ {clause} }} {{ x }}\n");
        assert_eq!(hits("RG021", &code), bad, "{clause}");
    }
    // The value after the call, in a precondition.
    for (clause, bad) in [
        ("v.new ≡ 0", true),
        ("(v).new.len ≡ 0", true),
        ("length v.new ≤ 3", true),
        ("v.old ≡ 0", false),
        ("v.newest ≡ 0", false),
        ("w.new ≡ 0", false),
        ("s.v.new ≡ 0", false),
    ] {
        let code = format!("pub fn f(v: &mut u8, w: &W, s: &S) requires {{ {clause} }} ensures {{ v.new ≡ 1 }} {{ }}\n");
        assert_eq!(hits("RG030", &code), bad, "{clause}");
    }
    // A result that no input decides.
    for (head, clause, bad) in [
        ("f(xs: &[u8]) -> Vec<u8>", "specs.NoRepeats result", true),
        ("f(&self) -> Report", "specs.IsValid result", true),
        (
            "f(xs: &[u8]) -> Vec<u8>",
            "specs.NoRepeats result × length result ≤ length xs.now",
            false,
        ),
        ("f(xs: &[u8]) -> Vec<u8>", "result ≡ []", false),
        ("f() -> Vec<u8>", "specs.NoRepeats result", false),
        ("f(_xs: &[u8]) -> Vec<u8>", "specs.NoRepeats result", false),
        (
            "f(xs: &mut Vec<u8>) -> Vec<u8>",
            "specs.NoRepeats result",
            false,
        ),
    ] {
        let code = format!("pub fn {head} ensures {{ {clause} }} {{ g() }}\n");
        assert_eq!(hits("RG031", &code), bad, "{head} {clause}");
    }
    for (ty, bad) in [("MaybeUninit<u64>", true), ("Option<u64>", false)] {
        let code = format!("pub fn f(a: {ty}, b: {ty}) -> {ty} ensures {{ result ≡ a }} {{ b }}\n");
        assert_eq!(hits("RG027", &code), bad, "{ty}");
    }
}

/// Talks to the language server as an editor does.
#[test]
fn lsp_shows_findings_and_answers() {
    use std::io::{BufRead, BufReader, Read, Write};
    let dir = Dir::new(
        "lsp",
        &[
            (
                "a b/specs/Lib.antt",
                "pub Ok : ℕ → ℕ → Type 0\nOk x r = r ≡ x\n",
            ),
            ("rattle-guard.toml", "ignore = [\"old\"]\n"),
        ],
    );
    let root = dir.0.to_string_lossy().replace('\\', "/");
    let root = format!("file:///{}", root.trim_start_matches('/'));
    let mut server = Command::new(env!("CARGO_BIN_EXE_rattle-guard"))
        .args(["lsp", "--stdio"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = server.stdin.take().unwrap();
    let mut output = BufReader::new(server.stdout.take().unwrap());
    let mut send = |body: String| {
        write!(input, "Content-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        input.flush().unwrap();
    };
    let mut receive = || {
        let mut head = String::new();
        output.read_line(&mut head).unwrap();
        let length: usize = head.split(':').nth(1).unwrap().trim().parse().unwrap();
        output.read_line(&mut head).unwrap();
        let mut body = vec![0; length];
        output.read_exact(&mut body).unwrap();
        String::from_utf8(body).unwrap()
    };
    let open = |path: &str, text: &str| {
        format!(
            r#"{{"jsonrpc":"2.0","method":"textDocument/didOpen","params":{{"textDocument":{{"uri":"{root}/{path}","version":1,"text":"{text}"}}}}}}"#
        )
    };
    let ask = |method: &str| {
        format!(
            r#"{{"jsonrpc":"2.0","id":5,"method":"textDocument/{method}","params":{{"textDocument":{{"uri":"{root}/a%20b/src/lib.rt"}},"position":{{"line":1,"character":0}}}}}}"#
        )
    };

    send(format!(
        r#"{{"jsonrpc":"2.0","id":"one","method":"initialize","params":{{"rootUri":"{root}","capabilities":{{"textDocument":{{"codeLens":{{}}}}}}}}}}"#
    ));
    let hello = receive();
    assert!(
        hello.contains(r#""id":"one""#) && hello.contains("codeLensProvider"),
        "{hello}"
    );
    let lib = "// 😀\\npub fn f(x: u8) -> u8 ensures { specs.Ok x result } { x }\\n/* 😀 */ pub fn g() -> u8 ensures { true } { 0 }";
    send(open("a%20b/src/lib.rt", lib));
    let shown = receive();
    // The column counts the picture as two, as the protocol asks.
    assert!(
        shown.contains(r#""start":{"line":2,"character":26}"#),
        "{shown}"
    );
    assert!(shown.contains(r#""code":"RG001""#), "{shown}");
    send(ask("codeLens"));
    let lens = receive();
    assert!(
        lens.contains("✓ One answer fits each of the 7 inputs tried"),
        "{lens}"
    );

    // An edit to the spec that isn't saved changes what the contract says.
    send(open(
        "a%20b/specs/Lib.antt",
        "pub Ok : ℕ → ℕ → Type 0\\nOk x r = x ≤ r",
    ));
    send(ask("hover"));
    let hover = loop {
        let message = receive();
        if message.contains(r#""id":5"#) {
            break message;
        }
    };
    assert!(hover.contains("f(1) may return 1, 2, 3 … 255"), "{hover}");
    assert!(
        hover.contains("Wrong code that it accepts: fn f("),
        "{hover}"
    );

    // A change to offer, over the clause, in UTF-16 columns.
    let text = "/* 😀 */ pub fn h(x: u8, y: u8) -> u8 ensures { x ≤ result } { if x < y { y } else { x } }";
    send(open("c/src/lib.rt", text));
    send(format!(
        r#"{{"jsonrpc":"2.0","id":7,"method":"textDocument/codeAction","params":{{"textDocument":{{"uri":"{root}/c/src/lib.rt"}},"range":{{"start":{{"line":0,"character":9}},"end":{{"line":0,"character":9}}}},"context":{{"diagnostics":[]}}}}}}"#
    ));
    let actions = loop {
        let message = receive();
        if message.contains(r#""id":7"#) {
            break message;
        }
    };
    assert!(
        actions.contains(r#""newText":"{ result ≡ max x y }""#)
            && actions.contains(r#""start":{"line":0,"character":46}"#),
        "{actions}"
    );

    // The other half of a contract, and a comment that allows the finding.
    let text = "pub fn h(x: u8) -> bool\\n    ensures { result ≡ true → specs.Fits x }\\n{ x < y }";
    send(open("d/src/lib.rt", text));
    send(format!(
        r#"{{"jsonrpc":"2.0","id":8,"method":"textDocument/codeAction","params":{{"textDocument":{{"uri":"{root}/d/src/lib.rt"}},"range":{{"start":{{"line":0,"character":0}},"end":{{"line":0,"character":0}}}},"context":{{"diagnostics":[{{"code":"RG057","range":{{"start":{{"line":0,"character":0}},"end":{{"line":0,"character":9}}}}}},{{"code":"RG001","range":{{"start":{{"line":0,"character":0}},"end":{{"line":0,"character":9}}}}}}]}}}}}}"#
    ));
    let actions = loop {
        let message = receive();
        if message.contains(r#""id":8"#) {
            break message;
        }
    };
    assert!(
        actions.contains(r#""newText":"{ result ≡ true ↔ specs.Fits x }""#)
            && actions.contains(r#""newText":"// rattle-guard: allow RG057 -- \n""#)
            && !actions.contains("allow RG001"),
        "{actions}"
    );

    send(open("old/x.rt", "pub fn g() -> u8 ensures { true } { 0 }"));
    send(r#"{"jsonrpc":"2.0","id":9,"method":"shutdown"}"#.to_string());
    send(r#"{"jsonrpc":"2.0","method":"exit"}"#.to_string());
    loop {
        let message = receive();
        assert!(
            !message.contains("old/x.rt") || message.contains(r#""diagnostics":[]"#),
            "{message}"
        );
        if message.contains(r#""id":9"#) {
            break;
        }
    }
    assert!(server.wait().unwrap().success());
}

/// Code that is still being typed is often broken like this.
#[test]
fn an_unnamed_parameter_ends_the_scan() {
    let dir = Dir::new(
        "unnamed",
        &[(
            "a.rt",
            "pub fn f(: u8) -> Vec<u8> ensures { specs.Good result } { x }\npub fn g(: &mut u8, mut : u8) -> Vec<u8> requires { x.new ≡ 0 } ensures { (x : ℕ) × specs.Good result } { x }\n",
        )],
    );
    let path = dir.0.to_str().unwrap();
    assert_eq!(run(&["scan", path]).0, 0);
    assert_eq!(run(&["passes", path]).0, 0);
}

/// A null score is no 0, and a list of what wasn't read comes before all else.
#[test]
fn what_was_not_read_comes_first() {
    let dir = Dir::new(
        "unread_first",
        &[
            ("a.rt", "pub fn a(x: u8) -> u8\n    ensures { ⊤ }\n{ x }\n"),
            ("z.rt", "pub fn z() { \"never ends }\n"),
        ],
    );
    let out = scan(&dir.0, &["--min-score", "0"]);
    assert_eq!(out.status.code(), Some(1));
    let json = String::from_utf8(out.stdout).unwrap();
    // A critical finding in a file that was read comes after it.
    let at = |rule: &str| json.find(&format!("\"rule_id\": \"{rule}\"")).unwrap();
    assert!(at("RG038") < at("RG001"), "{json}");
    assert!(json.contains("\"trust_score\": null"), "{json}");
    let said = String::from_utf8(out.stderr).unwrap();
    assert!(
        said.starts_with("error: This file could not be read to its end:\n  z.rt (RG038)"),
        "{said}"
    );
    for format in ["pretty", "markdown"] {
        let (_, text, _) = run(&["scan", dir.0.to_str().unwrap(), "--format", format]);
        let (list, score) = (text.find("could not be read"), text.find("not scored"));
        assert!(list.unwrap() < score.unwrap(), "{text}");
    }
}

/// The MCP Registry reads the README as crates.io shows it, without comments.
#[test]
fn the_readme_shows_the_name_in_the_mcp_registry() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let server = fs::read_to_string(root.join("server.json")).unwrap();
    let name = server.split("\"name\": \"").nth(1).unwrap();
    let name = name.split('"').next().unwrap();
    let mut shown = String::new();
    for part in fs::read_to_string(root.join("README.md"))
        .unwrap()
        .split("<!--")
    {
        shown.push_str(part.split_once("-->").map_or(part, |(_, rest)| rest));
    }
    assert!(shown.contains(&format!("`mcp-name: {name}`")), "{name}");
}

/// What the second audit of 20 findings by hand found wrong.
#[test]
fn what_the_second_audit_found_wrong_counts_no_more() {
    let code = "pub fn hint<T>(target: &T)\n    ensures { ⊤ }\n{ }\n\
                pub fn sort(items: &mut [u8])\n    ensures { ⊤ }\n{ }\n\
                pub fn main()\n    ensures { ⊤ }\n{ }\n\
                pub fn add(&mut self) {\n    let Some(n) = self.count.checked_add(1) else { out_of_memory() };\n}\n\
                pub fn trick() ensures { ⊥ } {\n    let Some(n) = usize::MAX.checked_add(1) else { out_of_memory() };\n}\n";
    let lean = "/-! # Notes (never closed -/\nnamespace A\ndef f := 1\n";
    let dir = Dir::new(
        "second_audit",
        &[
            ("src/lib.rt", code),
            ("lib/Net.rt", lean),
            (
                "web/list.rt",
                "<ul rt-if=\"open\">\n  {it's (open}\n</ul>\n",
            ),
            // This starts as Rattle does, so it hides nothing.
            (
                "src/b.rt",
                "// import A\npub fn weak() -> u8\n    ensures { ⊤ }\n{ 1 }\n",
            ),
        ],
    );
    let json = String::from_utf8(scan(&dir.0, &["--all"]).stdout).unwrap();
    let of = |rule: &str| -> Vec<String> {
        json.split("\"rule_id\": \"")
            .skip(1)
            .filter(|f| f.starts_with(rule))
            .map(|f| {
                let get = |key: &str| {
                    let rest = f.split_once(&format!("\"{key}\": ")).unwrap().1;
                    let value = rest.lines().next().unwrap();
                    value.trim_matches([',', '"']).to_string()
                };
                format!("{} {}:{}", get("severity"), get("file"), get("line"))
            })
            .collect()
    };
    assert_eq!(
        of("RG001"),
        [
            "critical src/b.rt:3",
            "critical src/lib.rt:5",
            "critical src/lib.rt:8",
            "info src/lib.rt:2"
        ]
    );
    assert_eq!(of("RG032"), ["high src/lib.rt:14", "low src/lib.rt:11"]);
    assert!(json.contains("\"not_parsed\": []"), "{json}");
    assert!(json.contains(
        "2 file(s) that end in `.rt` are Lean or a web template, not Rattle, and weren't read."
    ));
}

/// Four of the traps that Rattle's threat model lists under "Contracts that mislead".
#[test]
fn traps_from_the_threat_model_are_found() {
    let code = "pub fn first(x: &u8) -> Option<&Color>\n    ensures { result ≡ Some Color::Red }\n{ x }\n\
                pub fn own(x: u8) -> Option<Color>\n    ensures { result ≡ Some Color::Red }\n{ x }\n\
                pub fn pick(x: extern \"C\" fn(), y: extern \"C\" fn()) -> extern \"C\" fn()\n    ensures { result ≡ x }\n{ y }\n";
    let dir = Dir::new(
        "traps",
        &[
            ("src/lib.rt", code),
            ("specs/Lib.antt", "pub k : ℕ\nk = 1\t-- code\npub l : ℕ\nl = 1 -- a comment\n"),
            (
                "specs/Allows.antt",
                "allowances = [\n  (\"main\", calls_named [ \"read\" ]),\n  -- (\"main\", no_more),\n  (\"mainly\", no_more),\n  (\"main\", unrestricted) ]\n",
            ),
        ],
    );
    let found = rules(&dir.0, &[]);
    let of = |rule: &str| found.iter().filter(|f| f.starts_with(rule)).count();
    assert_eq!(
        (of("RG021"), of("RG024"), of("RG027"), of("RG039")),
        (1, 1, 1, 1),
        "{found:?}"
    );
}

/// What the third audit by hand found wrong.
#[test]
fn what_the_third_audit_found_wrong_counts_no_more() {
    let code = "fn seed_of(value: Option<&Json>) -> u8\n    ensures { result ≡ seed (elim value [ Some value ↦ Some value.now | None ↦ None ]) }\n{ 0 }\n\
                fn trap(limit: u8, x: Option<u8>) -> u8\n    ensures { elim x [ Some limit ↦ result ≡ 1 | None ↦ result ≡ 0 ] }\n{ 0 }\n\
                pub fn area(w: f64) -> f64\n    ensures { |a: f64| a == w }\n{ w }\n\
                pub fn go(x: u8) -> u8\n    ensures { result ≡ x }\n{\n    join(move ||\n        ensures { ⊤ }\n    { work() });\n    x\n}\n\
                unsafe extern \"C\" {\n    safe fn beep(tone: u32) -> i32;\n    safe fn copy(to: *mut u8);\n}\n";
    let dir = Dir::new("third_audit", &[("src/lib.rt", code)]);
    let json = String::from_utf8(scan(&dir.0, &["--all"]).stdout).unwrap();
    let of = |rule: &str| -> Vec<String> {
        json.split("\"rule_id\": \"")
            .skip(1)
            .filter(|f| f.starts_with(rule))
            .map(|f| {
                let get = |key: &str| {
                    let rest = f.split_once(&format!("\"{key}\": ")).unwrap().1;
                    let value = rest.lines().next().unwrap();
                    value.trim_matches([',', '"']).to_string()
                };
                format!("{} {}", get("severity"), get("line"))
            })
            .collect()
    };
    assert_eq!(of("RG021"), ["high 5"]);
    assert_eq!(of("RG014"), Vec::<String>::new());
    assert_eq!(of("RG001"), ["info 14"]);
    assert_eq!(of("RG036"), ["high 20", "low 19"]);
}

/// `spec` and the like are also names of variables, which `Constantine3/rjaq` has.
#[test]
fn a_variable_named_like_a_clause_is_no_clause() {
    let code = "#[total]\nfn compile(all: &[Spec]) -> bool {\n    for spec in all {\n        let Kind::Groups(g) = &spec.kind else { return false; };\n        \
                if g == spec { return Some LIMIT; }\n        match spec { Some LIMIT => {} }\n    }\n    true\n}\n";
    let dir = Dir::new("variable_named_spec", &[("src/lib.rt", code)]);
    assert_eq!(rules(&dir.0, &[]), Vec::<String>::new());
    let real = "pub fn never() -> !\n    ensures { \u{22a4} }\n{ loop {} }\n\
                pub fn five() -> &u8\n    ensures\n    named { result \u{2261} result }\n{ &5 }\n";
    let dir = Dir::new("clause_after_type", &[("src/lib.rt", real)]);
    let found = rules(&dir.0, &[]);
    assert_eq!(
        found.iter().filter(|f| f.starts_with("RG001")).count(),
        2,
        "{found:?}"
    );
}

fn git_in(dir: &std::path::Path, args: &[&str]) {
    let done = Command::new("git")
        .current_dir(dir)
        .args([
            "-c",
            "user.name=a",
            "-c",
            "user.email=a@b",
            "-c",
            "core.autocrlf=false",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(done.status.success(), "{args:?}: {done:?}");
}

/// A patch from `fix` applies, `--write` makes the same change, and a clause
/// that says something stays.
#[test]
fn fix_adds_and_never_takes_away() {
    let code = "pub fn larger(x: u8, y: u8) -> u8\r\n    ensures at_least { x \u{2264} result }\r\n{ if x > y { x } else { y } }\r\n\
                pub fn small(x: u8) -> bool\r\n    ensures { \u{22a4} }\r\n{ x < 10 }\r\n\
                pub fn get(x: Option<u8>) -> Option<u8>\r\n    ensures { elim x [ Some n \u{21a6} result \u{2261} Some n | Nome \u{21a6} result \u{2261} None ] }\r\n{ x }\r\n// a\u{202e}b";
    let dir = Dir::new("fix", &[("in/src/lib.rt", code)]);
    let fix = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_rattle-guard"))
            .current_dir(&dir.0)
            .args(["fix", "in"])
            .args(args)
            .output()
            .unwrap()
    };
    let file = dir.0.join("in/src/lib.rt");
    let read = || std::fs::read_to_string(&file).unwrap();
    git_in(&dir.0, &["init", "-q"]);

    // Git has no copy yet, so nothing is written.
    assert_eq!(fix(&["--write"]).status.code(), Some(2));
    assert_eq!(read(), code);
    git_in(&dir.0, &["add", "."]);
    git_in(&dir.0, &["commit", "-qm", "a"]);

    assert_eq!(fix(&["--strict"]).status.code(), Some(1));
    // A log that gets a patch can act on what is hidden in it.
    let shown = String::from_utf8(fix(&["--contracts"]).stdout).unwrap();
    assert!(
        shown.contains("\\u{202e}") && !shown.contains('\u{202e}'),
        "{shown}"
    );
    let patch = fix(&["--contracts", "--exact"]);
    assert_eq!(read(), code);
    std::fs::write(dir.0.join("p.patch"), &patch.stdout).unwrap();
    git_in(&dir.0, &["apply", "p.patch"]);
    let patched = read();
    git_in(&dir.0, &["checkout", "-q", "."]);
    assert!(fix(&["--contracts", "--write"]).status.success());
    assert_eq!(read(), patched);

    assert!(patched.contains("    ensures exact { result \u{2261} max y x }\r\n    ensures at_least { x \u{2264} result }\r\n"), "{patched}");
    assert!(
        patched.contains("| None \u{21a6}") && !patched.contains('\u{22a4}'),
        "{patched}"
    );
    assert!(patched.ends_with("// ab"), "{patched}");
    // There is nothing left to do, and it doesn't do it twice.
    assert_eq!(
        fix(&["--contracts", "--strict", "--allow-dirty"])
            .status
            .code(),
        Some(0)
    );
}

#[test]
fn a_gate_on_strength_fails_for_a_weak_contract() {
    let dir = Dir::new(
        "strength",
        &[("src/lib.rt", "pub fn f(x: u8) -> u8\n    ensures { result \u{2264} 255 }\n{ x }\npub fn g(x: u8) -> u8\n    ensures { result \u{2261} x }\n{ x }\n")],
    );
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_rattle-guard"))
            .args(args)
            .arg(&dir.0)
            .output()
            .unwrap()
    };
    let json = String::from_utf8(run(&["strength", "--format", "json"]).stdout).unwrap();
    assert!(json.contains("\"level\":\"none\",\"strength\":0"), "{json}");
    assert!(
        json.contains("\"level\":\"exact\",\"strength\":100"),
        "{json}"
    );
    assert_eq!(run(&["strength"]).status.code(), Some(0));
    assert_eq!(
        run(&["strength", "--min-strength", "50"]).status.code(),
        Some(1)
    );
    // A gate that a command doesn't have must not pass in silence.
    assert_eq!(
        run(&["scan", "--min-strength", "50"]).status.code(),
        Some(2)
    );
}

/// Needs AnTT, as above.
#[test]
fn a_scan_with_proofs_marks_and_finds() {
    if std::env::var_os("ANTT").is_none() {
        return;
    }
    let code = "pub fn known(x: u8) -> u8\n    ensures { \u{22a4} }\n{ x }\n\
                pub fn either(x: u8) -> bool\n    ensures { result \u{2261} true \u{228e} result \u{2261} false }\n{ true }\n\
                fn private(x: u8) -> bool\n    ensures { result \u{2261} true \u{228e} result \u{2261} false }\n{ true }\n\
                pub fn uncalled(x: u32) -> u32\n    requires { x * 2 \u{2261} 3 }\n    ensures { result \u{2261} x }\n{ x }\n\
                pub fn unmet(x: u32) -> u32\n    ensures { result * 2 \u{2261} x * 2 + 1 }\n{ x }\n\
                pub fn both(x: u32) -> u32\n    ensures { result * x \u{2261} x * result }\n    ensures { result \u{2261} x }\n{ x }\n";
    let dir = Dir::new("scan_prove", &[("src/lib.rt", code)]);
    let path = dir.0.to_str().unwrap();
    let proved = |args: &[&str]| -> Vec<String> {
        let (_, out, err) = run(&[&["scan", path, "--format", "json"], args].concat());
        assert_eq!(err, "");
        let part = |f: &str, key: &str| {
            f.split(key)
                .nth(1)
                .unwrap()
                .split(',')
                .next()
                .unwrap()
                .trim_matches('"')
                .to_string()
        };
        out.split("\"rule_id\": ")
            .skip(1)
            .filter(|f| f.contains("\"proved\": true"))
            .map(|f| format!("{} {}", f.split('"').nth(1).unwrap(), part(f, "\"line\": ")))
            .collect()
    };
    assert_eq!(proved(&[]), Vec::<String>::new());
    assert_eq!(
        proved(&["--prove"]),
        ["RG001 2", "RG001 5", "RG002 11", "RG040 15"]
    );
}

#[test]
fn the_score_and_what_is_covered_are_two_numbers() {
    let dir = Dir::new(
        "covered",
        &[(
            "src/lib.rt",
            "pub fn a(x: u32) -> u32\n    ensures { result ≡ x }\n{ x }\n\npub fn b(x: u32) -> u32 { x }\npub fn c(x: u32) -> u32 { x }\n",
        )],
    );
    let path = dir.0.to_str().unwrap();
    let (code, text, _) = run(&["scan", path, "--no-color", "--min-score", "100"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("33% covered"), "{text}");
    assert!(!text.contains("A+"), "no letter under half: {text}");
    assert_eq!(run(&["scan", path, "--min-covered", "33"]).0, 0);
    assert_eq!(run(&["scan", path, "--min-covered", "34"]).0, 1);
    assert_eq!(run(&["scan", path, "--min-covered", "101"]).0, 2);
    dir.write("rattle-guard.toml", "min_covered = 50\n");
    assert_eq!(run(&["scan", path]).0, 1);
}

#[test]
fn reports_for_gitlab_and_editors_keep_odd_names_in_place() {
    // Windows allows no quotes in a name.
    let (file, in_json) = if cfg!(windows) {
        ("src/a 'b'.rt", "src/a 'b'.rt")
    } else {
        ("src/a \"b\".rt", "src/a \\\"b\\\".rt")
    };
    let dir = Dir::new(
        "short",
        &[(file, "pub fn f(x: u32) -> u32\n    ensures { ⊤ }\n{ x }\n")],
    );
    let path = dir.0.to_str().unwrap();
    let (_, short, _) = run(&["scan", path, "--format", "short"]);
    assert!(
        short
            .lines()
            .any(|l| l.starts_with(&format!("{file}:2:5: critical: RG001: "))),
        "{short}"
    );
    let (_, gitlab, _) = run(&["scan", path, "--format", "gitlab"]);
    assert!(
        gitlab.contains(&format!("\"path\": \"{in_json}\"")),
        "{gitlab}"
    );
    assert!(gitlab.contains("\"severity\": \"blocker\""), "{gitlab}");
    assert!(gitlab.contains("\"fingerprint\": \""), "{gitlab}");
}

/// What `scan --diff` says of a change to one file, as rules with lines.
fn change(name: &str, old: &str, new: &str) -> Vec<String> {
    let dir = Dir::new(name, &[("src/lib.rt", old)]);
    dir.git(&["init", "-q", "-b", "main"]);
    dir.git(&["add", "."]);
    dir.git(&["commit", "-q", "-m", "base"]);
    dir.write("src/lib.rt", new);
    let path = dir.0.to_str().unwrap();
    let (_, text, _) = run(&[
        "scan",
        path,
        "--diff",
        "main",
        "--new-only",
        "--format",
        "short",
    ]);
    text.lines()
        .filter_map(|l| l.split(": ").nth(2).map(str::to_string))
        .collect()
}

#[test]
fn another_way_to_say_the_same_or_more_is_no_finding() {
    let f = |header: &str, clauses: &str| {
        format!("#[total]\npub fn {header}\n    {clauses}\n{{ x }}\n")
    };
    let plain = "f(x: u32, n: u32) -> u32";
    for (i, (old, new)) in [
        // Another name for a parameter.
        (
            f(plain, "requires { x < n } ensures { result ≡ x }"),
            f(
                "f(given: u32, n: u32) -> u32",
                "requires { given < n } ensures { result ≡ given }",
            ),
        ),
        (
            f(plain, "ensures { result ≤ 64 }"),
            f(plain, "ensures { result ≡ 64 }"),
        ),
        (
            f(plain, "requires { x ≤ 4096 }"),
            f(plain, "requires { x ≤ 2 ^ 14 }"),
        ),
        (
            f(plain, "ensures { n < 5 → result ≡ x }"),
            f(plain, "ensures { result ≡ x }"),
        ),
        (
            f(
                "g(x: u32) -> Option<u32>",
                "ensures { elim result [ Some a ↦ specs.P a | None ↦ ⊤ ] }",
            ),
            f(
                "g(x: u32) -> Option<u32>",
                "ensures { elim result [ None ↦ specs.Q x | Some b ↦ specs.P (b) × b ≤ 3 ] }",
            ),
        ),
    ]
    .iter()
    .enumerate()
    {
        assert_eq!(
            change(&format!("same{i}"), old, new),
            [""; 0],
            "{old} => {new}"
        );
    }
}

#[test]
fn less_than_before_is_a_finding_however_it_is_said() {
    let f = |clauses: &str| {
        format!("#[total]\npub fn f(x: u32, n: u32) -> u32\n    {clauses}\n{{ x }}\n")
    };
    for (i, (old, new)) in [
        (
            "ensures { specs.P result x }",
            "ensures { x ≡ 0 → specs.P result x }",
        ),
        (
            "ensures { specs.P result x }",
            "ensures { (specs.P result x) ⊎ ⊤ }",
        ),
        (
            "ensures { specs.P result x }",
            "ensures { (specs.P result x) ⊎ (specs.Q result) }",
        ),
        (
            "ensures { result ≤ n } always io { specs.Own io.log }",
            "ensures { result ≤ n }",
        ),
        ("requires { x ≤ 100 }", "requires { x ≤ 99 }"),
    ]
    .iter()
    .enumerate()
    {
        let found = change(&format!("less{i}"), &f(old), &f(new));
        assert!(
            found.contains(&"RG015".to_string()),
            "{old} => {new}: {found:?}"
        );
    }
}

#[test]
fn a_contract_is_followed_to_another_file() {
    let body = "#[total]\npub fn one() -> u32\n    ensures { result ≡ 1 }\n{ 1 }\n\n#[total]\npub fn two() -> u32\n    ensures { result ≡ 2 }\n{ 2 }\n";
    let dir = Dir::new(
        "moved",
        &[
            ("src/a.rt", body),
            (
                "src/b.rt",
                "pub fn b() -> u32 ensures { result ≡ 0 } { 0 }\n",
            ),
        ],
    );
    dir.git(&["init", "-q", "-b", "main"]);
    dir.git(&["add", "."]);
    dir.git(&["commit", "-q", "-m", "base"]);
    let path = dir.0.to_str().unwrap().to_string();
    let scan = || {
        run(&[
            "scan",
            &path,
            "--diff",
            "main",
            "--new-only",
            "--format",
            "short",
        ])
        .1
    };
    // Another name for the file is no change to what it promises.
    fs::rename(dir.0.join("src/a.rt"), dir.0.join("src/c.rt")).unwrap();
    assert_eq!(scan(), "");
    dir.write("src/c.rt", &body.replace("result ≡ 2", "result ≤ 2"));
    assert!(
        scan().contains("RG015: Public function `two`"),
        "{}",
        scan()
    );
    // One function moves to a file that was there.
    dir.write("src/c.rt", body.split("\n\n").next().unwrap());
    dir.write("src/b.rt", "pub fn b() -> u32 ensures { result ≡ 0 } { 0 }\n#[total]\npub fn two() -> u32\n    ensures { result ≤ 9 }\n{ 2 }\n");
    assert!(scan().contains("src/b.rt:3:1: high: RG015"), "{}", scan());
}

#[test]
fn history_names_the_commit_and_says_if_it_is_back() {
    let good = "#[total]\npub fn f(x: u32) -> u32\n    ensures { result ≡ x }\n{ x }\n";
    let bad = good.replace("result ≡ x", "result ≤ 4294967295");
    let dir = Dir::new("history", &[("src/lib.rt", good)]);
    dir.git(&["init", "-q", "-b", "main"]);
    for (text, subject) in [
        (good, "start"),
        (&*bad, "make it build"),
        (&*format!("{bad}\n"), "space"),
        (good, "put it back"),
    ] {
        dir.write("src/lib.rt", text);
        dir.git(&["add", "."]);
        dir.git(&["commit", "-q", "-m", subject]);
    }
    let path = dir.0.to_str().unwrap();
    let (code, text, _) = run(&["history", path, "--strict"]);
    assert_eq!(code, 0, "{text}");
    assert!(
        text.contains("make it build") && text.contains("It is back today"),
        "{text}"
    );
    assert!(text.contains("1 of 3 commits"), "{text}");
    dir.write("src/lib.rt", &bad);
    let (code, json, _) = run(&["history", path, "--strict", "--format", "json"]);
    assert_eq!(code, 1);
    assert!(
        json.contains("\"function\": \"f\"") && json.contains("\"back_today\": false"),
        "{json}"
    );
    assert_eq!(
        run(&["history", path, "--function", "g"])
            .1
            .matches("RG015")
            .count(),
        0
    );
    assert_eq!(run(&["history", path, "--since", "--all"]).0, 2);
}

#[test]
fn a_project_can_have_rules_of_its_own() {
    let toml = "min_score = 90\n\n[[rule]]\nid = \"TEAM-1\"\nmessage = \"No unwrap here.\"\nseverity = \"high\"\nfiles = \"src\"\nforbid = [\".unwrap()\", \"todo*(\"]\n\n[[rule]]\nid = \"TEAM-2\"\nrequire = [\"ensures\", \"total\"]\n";
    let dir = Dir::new(
        "own",
        &[
            ("rattle-guard.toml", toml),
            ("src/lib.rt", "#[total]\npub fn f(x: Option<u8>) -> u8\n    ensures { result ≡ 1 }\n{ x.unwrap() } // .unwrap()\n"),
            ("lib/a.rt", "#[total]\npub fn g(x: Option<u8>) -> u8\n    ensures { result ≡ 1 }\n{ x.unwrap() }\npub fn h() {}\n"),
        ],
    );
    let path = dir.0.to_str().unwrap();
    let (code, text, _) = run(&["scan", path, "--format", "short"]);
    // They fail a gate of severity, and don't touch the score.
    assert_eq!(code, 0, "{text}");
    assert_eq!(text.matches("TEAM-1").count(), 1, "{text}");
    assert!(
        text.contains("src/lib.rt:4:4: high: TEAM-1: No unwrap here."),
        "{text}"
    );
    assert!(
        text.contains("TEAM-2: Public function `h` has no `ensures`."),
        "{text}"
    );
    assert_eq!(run(&["scan", path, "--fail-on", "high"]).0, 1);
    for wrong in [
        "[[rule]]\nid = \"RG1\"\nforbid = \"a\"\n",
        "[[rule]]\nforbid = \"a\"\n",
        "[[rule]]\nid = \"A\"\n",
        "[[rule]]\nid = \"A\"\nforbid = \"*\"\n",
        "[[rule]]\nid = \"A\"\nrequire = \"tests\"\n",
        "[[rule]]\nid = \"A\"\nforbid = \"a\"\n[[rule]]\nid = \"A\"\nforbid = \"b\"\n",
    ] {
        dir.write("rattle-guard.toml", wrong);
        assert_eq!(run(&["scan", path]).0, 2, "{wrong}");
    }
}

#[test]
fn an_approval_ends_when_a_definition_below_changes() {
    let dir = Dir::new(
        "signoff",
        &[
            (
                "src/lib.rt",
                "#[total]\npub fn f(x: u32) -> u32\n    ensures { result ≡ specs.f x }\n{ x }\n",
            ),
            (
                "specs/Lib.antt",
                "pub f : ℕ → ℕ\nf x = deep x\ndeep : ℕ → ℕ\ndeep x = x\n",
            ),
        ],
    );
    let path = dir.0.to_str().unwrap();
    let found = || {
        run(&["scan", path, "--format", "short"])
            .1
            .matches("RG041")
            .count()
    };
    assert_eq!(found(), 0, "without a list, nobody asks for approval");
    assert_eq!(run(&["review", path, "--approve"]).0, 0);
    assert_eq!(found(), 0);
    dir.write(
        "specs/Lib.antt",
        "pub f : ℕ → ℕ\nf x = deep x\ndeep : ℕ → ℕ\ndeep x = 0\n",
    );
    assert_eq!(found(), 1);
    assert_eq!(run(&["review", path, "--approve", "--function", "g"]).0, 2);
    assert_eq!(run(&["review", path, "--approve", "--function", "f"]).0, 0);
    assert_eq!(found(), 0);
    // Comments and layout say nothing new.
    dir.write("src/lib.rt", "// new\n#[total]\npub fn f(x: u32)\n    -> u32\n    ensures {\n        result ≡ specs.f x\n    }\n{ x }\n");
    assert_eq!(found(), 0);
    dir.write("rattle-guard.reviewed", "nonsense\n");
    assert_eq!(run(&["scan", path]).0, 2);
}

#[test]
fn the_hook_stops_an_agent_once() {
    use std::io::Write as _;
    use std::process::Stdio;
    let good = "#[total]\npub fn f(x: u32) -> u32\n    ensures { result ≡ x }\n{ x }\n";
    let dir = Dir::new("hook", &[("src/lib.rt", good)]);
    dir.git(&["init", "-q", "-b", "main"]);
    dir.git(&["add", "."]);
    dir.git(&["commit", "-q", "-m", "base"]);
    let root = dir.0.to_str().unwrap().replace('\\', "/");
    let hook = |event: &str, rest: &str| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_rattle-guard"))
            .arg("hook")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let text = format!("{{\"hook_event_name\":\"{event}\",\"cwd\":\"{root}\"{rest}}}");
        child
            .stdin
            .take()
            .unwrap()
            .write_all(text.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        (
            out.status.code().unwrap(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    };
    let edit = ",\"tool_input\":{\"file_path\":\"src/lib.rt\"}";
    assert_eq!(hook("PostToolUse", edit).0, 0);
    assert_eq!(hook("Stop", "").0, 0);
    dir.write("src/lib.rt", &good.replace("result ≡ x", "⊤"));
    let (code, out, err) = hook("PostToolUse", edit);
    assert_eq!((code, &*out), (2, ""));
    assert!(err.contains("RG015") && err.contains("Put back"), "{err}");
    assert_eq!(hook("Stop", ",\"stop_hook_active\":false").0, 2);
    assert_eq!(hook("Stop", ",\"stop_hook_active\":true").0, 0);
    let (code, out, _) = hook(
        "PreToolUse",
        ",\"tool_input\":{\"file_path\":\"rattle-guard.toml\"}",
    );
    assert!(
        code == 0 && out.contains("\"permissionDecision\":\"ask\""),
        "{out}"
    );
    let (_, out, _) = hook(
        "PreToolUse",
        ",\"tool_input\":{\"file_path\":\"src/lib.rt\",\"new_string\":\"// rattle-guard: allow RG057 -- I say so\"}",
    );
    assert!(out.contains("\"ask\""), "{out}");
    let (code, out, _) = hook("PreToolUse", ",\"tool_input\":{\"command\":\"cargo test\"}");
    assert_eq!((code, &*out), (0, ""));

    // Codex sends a patch, and Gemini has other names. Neither can be asked to ask.
    let patch = |body: &str| {
        format!(",\"turn_id\":\"1\",\"tool_name\":\"apply_patch\",\"tool_input\":{{\"command\":\"*** Begin Patch\\n*** Update File: {body}\\n*** End Patch\"}}")
    };
    assert_eq!(hook("PostToolUse", &patch("src/lib.rt")).0, 2);
    assert_eq!(hook("PreToolUse", &patch("src/lib.rt\\n+x")).0, 0);
    let allow = "// rattle-guard: allow RG057 -- it is meant";
    let (code, out, err) = hook("PreToolUse", &patch(&format!("src/lib.rt\\n+{allow}")));
    assert_eq!((code, &*out), (2, ""));
    assert!(err.contains("let them do it"), "{err}");
    assert_eq!(hook("PreToolUse", &patch("rattle-guard.toml")).0, 2);
    assert_eq!(hook("AfterTool", edit).0, 2);
    assert_eq!(hook("AfterAgent", ",\"stop_hook_active\":false").0, 2);
    assert_eq!(hook("AfterAgent", ",\"stop_hook_active\":true").0, 0);
    let write = format!(
        ",\"tool_name\":\"write_file\",\"tool_input\":{{\"file_path\":\"src/lib.rt\",\"content\":\"{allow}\"}}"
    );
    assert_eq!(hook("BeforeTool", &write).0, 2);
    dir.write("src/lib.rt", &format!("{allow}\n{good}"));
    assert_eq!(hook("BeforeTool", &write).0, 0);
}

#[test]
fn allows_says_if_an_answer_fits() {
    let dir = Dir::new(
        "allows",
        &[("src/lib.rt", "pub fn f(x: u8, all: &[u8]) -> Option<u8>\n    requires { x < 9 }\n    ensures { result ≡ Some (length all.now + x) }\n{ None }\n")],
    );
    let path = dir.0.to_str().unwrap();
    let ask = |answer: &str| run(&["allows", path, "--answer", answer]);
    assert_eq!(ask("f(1, [4, 5]) = Some 3").0, 0);
    assert_eq!(ask("f(1, []) = Some(2)").0, 1);
    assert_eq!(ask("f(1, []) = None").0, 1);
    assert!(ask("f(9, []) = None")
        .1
        .contains("not a call that it takes"));
    for wrong in [
        "f(1) = None",
        "f(256, []) = None",
        "g(1) = 1",
        "f",
        "f(1, []) = 3",
    ] {
        assert_eq!(ask(wrong).0, 2, "{wrong}");
    }
}

#[test]
fn the_map_is_one_safe_page() {
    let dir = Dir::new(
        "map",
        &[
            (
                "a/BUILD.bazel",
                "rattle_library(\n    name = \"</script><b>\",\n    deps = [\"//b\"],\n)\n",
            ),
            (
                "b/BUILD.bazel",
                "rattle_library(\n    name = \"b\",\n    proved = False,\n)\n",
            ),
        ],
    );
    let page = dir.0.join("map.html");
    let (code, ..) = run(&[
        "deps",
        dir.0.to_str().unwrap(),
        "--map",
        page.to_str().unwrap(),
    ]);
    assert_eq!(code, 0);
    let page = fs::read_to_string(page).unwrap();
    assert_eq!(page.matches("</script>").count(), 1);
    assert!(
        !page.contains("<b>")
            && page.contains("class=\"node trusts\"")
            && page.contains("class=\"node rests\"")
    );
}

#[test]
fn what_skips_only_the_proofs_of_tests_and_examples_is_not_alarming() {
    let dir = Dir::new(
        "for-show",
        &[
            (
                "BUILD.bazel",
                "rattle_library(\n    name = \"a\",\n    unproved_tests = [\"slow\"],\n)\nrattle_library(\n    name = \"a_fast\",\n    proved = False,\n)\nrattle_library(\n    name = \"b\",\n    proved = False,\n    deps = [\":a\"],\n)\n",
            ),
            (
                "examples/hello/BUILD.bazel",
                "rattle_binary(\n    name = \"hello\",\n    proved = False,\n)\nrattle_library(\n    name = \"kit\",\n    proved = False,\n)\n",
            ),
            (
                "refused/one/src/lib.rt",
                "pub fn f() -> u8\n    ensures { true }\n{\n    0\n}\n",
            ),
            (
                "examples/misleading.rt",
                "pub fn f() -> u8\n    ensures { true }\n{\n    0\n}\n",
            ),
            (
                "src/misleading.rt",
                "pub fn f() -> u8\n    ensures { true }\n{\n    0\n}\n",
            ),
        ],
    );
    // Only the first three are more than a note.
    assert_eq!(
        rules(&dir.0, &[]),
        [
            "RG003(11)",
            "RG003(7)",
            "RG001(2)",
            "RG010(1)",
            "RG035(3)",
            "RG012(7)",
            "RG012(3)"
        ]
    );
}

#[test]
fn a_function_that_says_it_does_no_io_is_limited() {
    let text = "#[total]\npub fn a(x: &mut u8)\n    ensures io { io.new ≡ io.old }\n    ensures { x.new ≡ 1 }\n{ }\n\
                #[total]\npub fn b(x: &mut u8)\n    ensures io { io.new ≡ io.new }\n    ensures { x.new ≡ 1 }\n{ }\n";
    let dir = Dir::new("silent", &[("src/lib.rt", text)]);
    let found = rules(&dir.0, &[]);
    assert!(
        found.contains(&"RG026(7)".to_string()) && !found.contains(&"RG026(2)".to_string()),
        "{found:?}"
    );
}

#[test]
fn fields_that_a_contract_leaves_open_and_code_under_other_rules() {
    let text = "#![dialect(Rust)]\npub struct Cart<T> {\n    #[allow(x)]\n    pub count: u64,\n    owner: (u8, u8),\n    ghost g: { ⊤ },\n}\n\
                impl<T: Copy> Cart<T> {\n    #[total]\n    pub fn empty(&mut self)\n        ensures { self.new.count ≡ 0 }\n    { }\n    #[total]\n    pub fn whole(&mut self)\n        ensures { self.new ≡ record self.old { count = 0; } }\n    { }\n    #[total]\n    pub fn both(&mut self)\n        ensures { self.new.count ≡ 0 }\n        ensures { self.new.owner ≡ self.old.owner }\n    { }\n}\n\
                #[total]\npub fn take(cart: &mut Cart<u8>)\n    ensures { cart.new.owner ≡ cart.old.owner }\n{ }\nasm fn pause() {}\n";
    let build = "rattle_library(\n    name = \"a\",\n    proved = select({\":fast\": False, \"//conditions:default\": True}),\n)\n";
    let dir = Dir::new(
        "fields",
        &[
            ("src/lib.rt", text),
            ("BUILD.bazel", build),
            (".bazelrc", "build --norun_validations\n"),
        ],
    );
    let found = rules(&dir.0, &["--all"]);
    let of =
        |rule: &str| -> Vec<&String> { found.iter().filter(|f| f.starts_with(rule)).collect() };
    assert_eq!(of("RG044"), ["RG044(10)", "RG044(24)"], "{found:?}");
    assert_eq!(of("RG042"), ["RG042(1)", "RG042(27)"]);
    assert_eq!(of("RG035"), ["RG035(1)"]);
    assert_eq!(of("RG012"), ["RG012(3)"]);
    assert!(of("RG003").is_empty());
}

#[test]
fn a_name_that_an_arm_uses_and_a_branch_that_gives_up_are_minor() {
    let text = "#[total]\npub fn a(items: &[u8]) -> Option<u8>\n    ensures { elim result [ Some items ↦ items ≡ 1 | None ↦ ⊤ ] }\n{ None }\n\
                #[total]\npub fn b(items: &[u8]) -> Option<u8>\n    ensures { elim result [ Some items ↦ ⊤ | None ↦ ⊥ ] }\n{ Some(1) }\n\
                fn c(n: usize) -> usize {\n    if n == usize::MAX {\n        std::alloc::out_of_memory();\n    }\n    n + 1\n}\n\
                fn d(n: usize) -> usize ensures { result ≡ n } {\n    std::alloc::out_of_memory();\n    n\n}\n\
                fn e(n: usize) -> usize {\n    std::alloc::out_of_memory();\n    n\n}\n";
    let dir = Dir::new("minor", &[("src/lib.rt", text)]);
    let json = String::from_utf8(scan(&dir.0, &["--all"]).stdout).unwrap();
    let severity = |rule: &str, line: usize| {
        let at = json
            .match_indices(&format!("\"rule_id\": \"{rule}\""))
            .map(|(at, _)| &json[at..])
            .find(|t| t[..t.find('}').unwrap()].contains(&format!("\"line\": {line},")))
            .unwrap_or_else(|| panic!("{rule} {line}: {json}"));
        let at = &at[at.find("\"severity\": \"").unwrap() + 13..];
        at[..at.find('"').unwrap()].to_string()
    };
    // It means the one that it binds, as rattle-wasm-runtime does.
    assert_eq!(json.matches("\"rule_id\": \"RG021\"").count(), 1);
    assert_eq!(severity("RG021", 7), "high");
    assert_eq!(severity("RG032", 11), "low");
    assert_eq!(severity("RG032", 16), "high");
    // With no contract, there is nothing that this makes true.
    assert_eq!(severity("RG032", 20), "low");
}

#[test]
fn a_change_that_weakens_ci_is_found() {
    let ci = "on: push\njobs:\n  a:\n    steps:\n      - run: bazel build //...\n      - uses: Krshs90/rattle-guard@v0.12.0\n";
    let dir = Dir::new(
        "ci",
        &[(".github/workflows/ci.yml", ci), ("src/lib.rt", "")],
    );
    let git = |args: &[&str]| {
        let ok = Command::new("git")
            .args([
                "-c",
                "user.name=a",
                "-c",
                "user.email=a@b",
                "-c",
                "init.defaultBranch=main",
            ])
            .args(args)
            .current_dir(&dir.0)
            .status()
            .unwrap();
        assert!(ok.success());
    };
    git(&["init", "-q"]);
    git(&["add", "-A"]);
    git(&["commit", "-qm", "a"]);
    let path = dir.0.join(".github/workflows/ci.yml");
    let diff = ["--diff", "HEAD", "--new-only"];
    assert!(rules(&dir.0, &diff).is_empty());
    std::fs::write(&path, ci.replace("//...\n", "//... || true\n")).unwrap();
    assert_eq!(rules(&dir.0, &diff), ["RG043(5)"]);
    std::fs::remove_file(&path).unwrap();
    assert_eq!(rules(&dir.0, &diff), ["RG043(1)", "RG043(1)"]);
}

#[test]
fn a_program_that_only_tries_something_is_a_note() {
    let program = |name: &str, before: &str| {
        format!("{before}rattle_binary(\n    name = \"{name}\",\n    proved = False,\n)\n")
    };
    let library = "rattle_library(\n    name = \"probe\",\n    proved = False,\n)\n";
    let dir = Dir::new(
        "show",
        &[
            ("a/BUILD.bazel", &program("tls_probe", "")),
            ("interop/BUILD.bazel", &program("peer", "")),
            ("b/BUILD.bazel", &program("server", "")),
            // A comment can say anything, so the finding stays, as a low one.
            (
                "c/BUILD.bazel",
                &program("batch", "# A driver for the tests.\n"),
            ),
            (
                "d/BUILD.bazel",
                &program("batch", "# For the latest contest.\n"),
            ),
            // A library has users, whatever its name.
            ("e/BUILD.bazel", library),
            ("exercises/one/Paths.antt", "one : ℕ\none = ?\n"),
        ],
    );
    assert_eq!(
        rules(&dir.0, &[]),
        ["RG003(3)", "RG003(4)", "RG003(3)", "RG003(4)", "RG012(3)", "RG012(3)"]
    );
}

/// What is true and not worth a stop: each line here is low, and its neighbour isn't.
#[test]
fn minor_forms_of_a_finding_are_low() {
    let code = "#[partial]\npub const fn no_such_route()\n    panics_only_if { ⊤ }\n{\n    panic!(\"no\")\n}\n\
        pub fn all() -> u8\n    panics_only_if { ⊤ }\n    ensures { result ≡ 1 }\n{ 1 }\n\
        pub fn both(x: u8) -> u8\n    ensures { result ≡ x }\n    ensures { result ≤ 255 }\n{ x }\n\
        pub fn one(x: u8) -> u8\n    ensures { result ≤ 255 }\n{ x }\n\
        pub fn step(track: u8) -> u8\n    ensures { (track : ℕ) × (result ≡ track) }\n{ track }\n\
        pub fn lost(track: u8) -> u8\n    ensures { (track : ℕ) × (result ≡ 1) }\n{ track }\n\
        fn room(n: Option<u8>) -> u8 {\n    match n {\n        Some(n) => n,\n        None => {\n            let x = 1;\n            std::alloc::out_of_memory()\n        }\n    }\n}\n\
        fn gone() -> u8 ensures { result ≡ 1 } {\n    std::alloc::out_of_memory()\n}\n\
        #[path = \"../shared/a.rt\"]\nmod a;\n#[path = \"../../shared/b.rt\"]\nmod b;\n\
        pub fn cited(x: u8) -> u8\n    ensures { specs.Fine result }\n{ x }\n";
    let specs = "abbrev pub Fine : ℕ → Type 0\nFine _ = ⊤\n\nabbrev pub Unused : ℕ → Type 0\nUnused _ = ⊤\n\nabbrev pub AnyOutput : ℕ → Type 0\nAnyOutput _ = ⊤\n";
    let dir = Dir::new("minor2", &[("src/lib.rt", code), ("specs/Lib.antt", specs)]);
    let json = String::from_utf8(scan(&dir.0, &["--all"]).stdout).unwrap();
    let of = |rule: &str| -> Vec<(usize, bool)> {
        let mut all: Vec<(usize, bool)> = json
            .split("\"rule_id\": \"")
            .skip(1)
            .filter(|f| f.starts_with(rule))
            .map(|f| {
                let line = f.split_once("\"line\": ").unwrap().1;
                let line = line[..line.find(',').unwrap()].parse().unwrap();
                (line, f.contains("\"severity\": \"low\""))
            })
            .collect();
        all.sort_unstable();
        all
    };
    assert_eq!(of("RG013"), [(3, true), (8, false)]);
    assert_eq!(of("RG016"), [(13, true), (16, false)]);
    assert_eq!(of("RG021"), [(19, true), (22, false)]);
    assert_eq!(of("RG032"), [(29, true), (34, false)]);
    assert_eq!(of("RG037"), [(38, false)]);
    assert_eq!(of("RG020"), [(2, false), (5, true)]);
}

/// Three that 0.14.0 got wrong in projects that we read by hand.
#[test]
fn says_nothing_of_a_case_with_no_limits_or_a_switch() {
    let code = "pub struct Field { password: bool }\nimpl Field {\n    fn set(&mut self, enabled: bool) {\n        if enabled == self.password { return; }\n    }\n}\n\
        pub fn cited(x: u8) -> u8\n    ensures { specs.Fits_reshape result }\n{ x }\n";
    let specs = "abbrev pub Fits_split : ℕ → Type 0\nFits_split n = n ≤ 4\n\nabbrev pub Fits_reshape : ℕ → Type 0\nFits_reshape _ = ⊤\n";
    let dir = Dir::new("switch", &[("src/lib.rt", code), ("specs/Lib.antt", specs)]);
    let found = rules(&dir.0, &["--all"]);
    let is_wrong = |r: &&String| r.starts_with("RG065") || r.starts_with("RG020");
    assert_eq!(found.iter().filter(is_wrong).count(), 0, "{found:?}");
}

#[test]
fn a_change_that_weakens_a_test_is_found() {
    let code = "#[total]\npub fn one() -> u8\n    ensures { result ≡ 1 }\n{ 1 }\n";
    let test = "#[test]\nfn is_one() {\n    assert_eq!(one(), 1);\n    assert!(one() < 2);\n}\n";
    let both = format!("{code}\n{test}");
    let dir = Dir::new("tested", &[("src/lib.rt", &both), ("src/other.rt", code)]);
    let git = |args: &[&str]| {
        let ok = Command::new("git")
            .args(["-c", "user.name=a", "-c", "user.email=a@b"])
            .args(args)
            .current_dir(&dir.0)
            .status()
            .unwrap();
        assert!(ok.success());
    };
    git(&["init", "-q"]);
    git(&["add", "-A"]);
    git(&["commit", "-qm", "a"]);
    let found = || {
        let mut all = rules(&dir.0, &["--diff", "HEAD", "--new-only"]);
        all.retain(|r| r.starts_with("RG049"));
        all
    };
    let write = |file: &str, text: &str| std::fs::write(dir.0.join(file), text).unwrap();
    assert!(found().is_empty());
    write("src/lib.rt", &both.replace("    assert!(one() < 2);\n", ""));
    assert_eq!(found(), ["RG049(7)"]);
    write(
        "src/lib.rt",
        &both.replace("#[test]\n", "#[test]\n#[ignore]\n"),
    );
    assert_eq!(found(), ["RG049(8)"]);
    write("src/lib.rt", code);
    assert_eq!(found(), ["RG049(4)"]);
    // It moved to a file that git doesn't know yet.
    write("src/tests.rt", test);
    assert!(found().is_empty());
}

/// Each file of `tests/supply` with one thing about what checks the proofs.
#[test]
fn a_compiler_from_elsewhere_is_found() {
    let dir = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/supply"));
    let json = String::from_utf8(scan(dir, &["--all"]).stdout).unwrap();
    let mut found: Vec<String> = json
        .split("\"rule_id\": \"")
        .skip(1)
        .map(|part| {
            let of = |key: &str| {
                let at = part.find(&format!("\"{key}\": ")).unwrap() + key.len() + 4;
                let rest = part[at..].trim_start_matches('"');
                rest[..rest.find(['"', ',']).unwrap()].to_string()
            };
            format!(
                "{} {}:{} {}",
                &part[..5],
                of("file"),
                of("line"),
                of("severity")
            )
        })
        .collect();
    found.sort();
    assert_eq!(
        found,
        [
            "RG005 antt-project.json:3 high",
            "RG045 .bazeliskrc:2 high",
            "RG045 .bazeliskrc:4 high",
            "RG045 .bazelrc:4 low",
            "RG045 .bazelversion:1 high",
            "RG045 .gitmodules:3 low",
            "RG045 MODULE.bazel:8 high",
            "RG045 MODULE.bazel:8 high",
            "RG045 MODULE.bazel:8 low",
            // A copy in the project, which anyone who edits the project can edit.
            "RG045 deep/x/MODULE.bazel:1 low",
            "RG045 deep/x/more.MODULE.bazel:1 low",
            "RG045 deep/x/more.MODULE.bazel:6 low",
            "RG045 deep/x/more.MODULE.bazel:7 high",
            "RG045 deep/x/more.MODULE.bazel:8 high",
            "RG045 tools/bazel:1 low",
            "RG046 .bazelrc:1 medium",
            "RG046 .bazelrc:2 low",
            "RG046 .bazelrc:3 low",
        ]
    );
}

#[test]
fn a_change_that_lets_more_in_is_found() {
    let module = "bazel_dep(name = \"rattle\")\ngit_override(\n    module_name = \"rattle\",\n    commit = \"aaaa\",\n    remote = \"https://github.com/anthropics/rattle.git\",\n)\n";
    let table = "allowances = [\n  (\"\", no_more),\n  (\"io\", calls_named [ \"read\" ]),\n  (\"io::deep\", no_more),\n  (\"heap\", allocations),\n]\n";
    let build = "rattle_binary(\n    name = \"x\",\n    cc_deps = [\":a\"],\n)\n";
    let dir = Dir::new(
        "more",
        &[
            ("MODULE.bazel", module),
            ("specs/Allows.antt", table),
            ("BUILD.bazel", build),
        ],
    );
    let git = |args: &[&str]| {
        let ok = Command::new("git")
            .args(["-c", "user.name=a", "-c", "user.email=a@b"])
            .args(args)
            .current_dir(&dir.0)
            .status()
            .unwrap();
        assert!(ok.success());
    };
    git(&["init", "-q"]);
    git(&["add", "-A"]);
    git(&["commit", "-qm", "a"]);
    let diff = ["--diff", "HEAD", "--new-only"];
    let write = |file: &str, text: String| std::fs::write(dir.0.join(file), text).unwrap();
    assert!(rules(&dir.0, &diff).is_empty());

    write(
        "MODULE.bazel",
        format!("bazel_dep(name = \"evil\")\n{module}").replace("aaaa", "bbbb"),
    );
    assert_eq!(rules(&dir.0, &diff), ["RG048(1)", "RG045(3)"]);
    write("MODULE.bazel", module.to_string());

    write("BUILD.bazel", build.replace("\":a\"", "\":a\", \":b\""));
    assert_eq!(rules(&dir.0, &diff), ["RG048(3)"]);
    write("BUILD.bazel", build.to_string());

    for (from, to, expected) in [
        ("\"read\"", "\"read\", \"write\"", vec!["RG047(3)"]),
        ("  (\"io::deep\", no_more),\n", "", vec!["RG047(1)"]),
        (
            "no_more),\n  (\"io\"",
            "heap_aborts),\n  (\"io\"",
            vec!["RG047(2)"],
        ),
        ("allocations", "unrestricted", vec!["RG047(5)"]),
        // Less than before, or the same in other words.
        ("allocations", "fallible_allocations", vec![]),
        ("calls_named [ \"read\" ]", "no_more", vec![]),
        ("  (\"io::deep\"", "  -- the rest\n  (\"io::deep\"", vec![]),
        (
            "  (\"heap\", ",
            "  (\"new\", no_more),\n  (\"heap\", ",
            vec![],
        ),
    ] {
        let changed = table.replacen(from, to, 1);
        assert_ne!(changed, table);
        write("specs/Allows.antt", changed);
        assert_eq!(rules(&dir.0, &diff), expected, "{to}");
    }
}

#[test]
fn a_change_that_hides_a_target_is_found() {
    let build = "rattle_library(\n    name = \"pay\",\n    crate_root = \"lib.rt\",\n)\n";
    let code = "pub fn f(x: u8) -> u8\n  ensures result { result = x }\n{ x }\n";
    let dir = Dir::new(
        "hidden",
        &[
            ("pay/BUILD.bazel", build),
            ("pay/lib.rt", code),
            ("docs/a.md", "a\n"),
            (".bazelrc", "build --jobs=4\n"),
        ],
    );
    let git = |args: &[&str]| {
        let ok = std::process::Command::new("git")
            .args(["-c", "user.name=a", "-c", "user.email=a@example.com"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .current_dir(&dir.0)
            .status()
            .unwrap();
        assert!(ok.success());
    };
    git(&["init", "-q"]);
    git(&["add", "-A"]);
    git(&["commit", "-qm", "a"]);
    for (file, text, expected) in [
        (
            "pay/BUILD.bazel",
            build.replace("\n)", "\n    tags = [\"manual\"],\n)"),
            vec!["RG050(4)"],
        ),
        (
            ".bazelrc",
            "build --jobs=4\nbuild --deleted_packages=pay\n".into(),
            vec!["RG050(2)"],
        ),
        (
            ".bazelignore",
            "# all of it\ndocs\npay/\n".into(),
            vec!["RG050(3)"],
        ),
        (".bazelignore", "docs\nnode_modules\n".into(), vec![]),
    ] {
        std::fs::write(dir.0.join(file), text).unwrap();
        assert_eq!(
            rules(&dir.0, &["--diff", "HEAD", "--new-only"]),
            expected,
            "{file}"
        );
        git(&["checkout", "-q", "."]);
        git(&["clean", "-qfd"]);
    }
}

/// A build that checks no proof, in CI and in a script.
#[test]
fn finds_ci_that_checks_no_proof() {
    let of = |name: &str, text: &str| {
        let dir = Dir::new("noproof", &[(name, text)]);
        rules(&dir.0, &[])
            .into_iter()
            .filter(|r| r.starts_with("RG051"))
            .collect::<Vec<_>>()
    };
    let ci = ".github/workflows/ci.yml";
    let run =
        |command: &str| format!("on: push\njobs:\n  a:\n    steps:\n      - run: {command}\n");
    for bad in [
        "bazel build //... --output_groups=code",
        "bazel build --norun_validations //...",
        "bazel test //... || true",
        "rattle build --unproved --crate-name a a.rt",
    ] {
        assert_eq!(of(ci, &run(bad)), ["RG051(5)"], "{bad}");
        assert!(of("docs/ci.yml", &run(bad)).is_empty(), "{bad}");
    }
    for fine in [
        "bazel build //...",
        "echo bazel build --norun_validations",
        "cargo build || true",
    ] {
        assert!(of(ci, &run(fine)).is_empty(), "{fine}");
    }
    // Another step checks the proofs.
    let both = format!(
        "{}      - run: bazel build //...\n",
        run("rattle build --unproved a.rt")
    );
    assert!(of(ci, &both).is_empty());
    let lean = format!(
        "{}      - run: |\n          lake build\n",
        run("rattle build --unproved a.rt")
    );
    assert!(of(ci, &lean).is_empty());
    assert_eq!(
        of(
            "Makefile",
            "all:\n\t@rattle build \\\n\t  --unproved a.rt\n"
        ),
        ["RG051(2)"]
    );
}

/// Rattle takes a foreign function's contract as an axiom, so no edit is harmless.
#[test]
fn finds_a_changed_foreign_contract() {
    let code =
        "unsafe extern \"C\" {\n    fn get(x: i32) -> i32\n        ensures { result ≤ 9 };\n}\n";
    let dir = Dir::new("foreign", &[("src/lib.rt", code)]);
    dir.git(&["init", "-q", "-b", "main"]);
    dir.git(&["add", "."]);
    dir.git(&["commit", "-qm", "one"]);
    let of = |text: String| {
        dir.write("src/lib.rt", &text);
        rules(&dir.0, &["--diff", "HEAD"])
            .into_iter()
            .filter(|r| r.starts_with("RG052"))
            .collect::<Vec<_>>()
    };
    assert!(of(code.to_string()).is_empty());
    assert_eq!(of(code.replace("≤ 9", "≤ 1")), ["RG052(2)"]);
    assert_eq!(
        of(code.replace("};\n}", "};\n    fn put(x: i32);\n}")),
        ["RG052(4)"]
    );
    assert!(of(format!("// A note.\n{code}")).is_empty());
}

/// The approval list has foreign functions too, private or not.
#[test]
fn approves_foreign_functions() {
    let code = "unsafe extern \"C\" {\n    fn get(x: i32) -> i32;\n}\nfn own() -> u8 { 1 }\n";
    let dir = Dir::new("approve-foreign", &[("src/lib.rt", code)]);
    let (code_of, _, err) = run(&["review", dir.0.to_str().unwrap(), "--approve"]);
    assert_eq!(code_of, 0, "{err}");
    let list = fs::read_to_string(dir.0.join("rattle-guard.reviewed")).unwrap();
    assert!(
        list.ends_with(" src/lib.rt get\n") && !list.contains("own"),
        "{list}"
    );
    assert!(!rules(&dir.0, &[]).iter().any(|r| r.starts_with("RG041")));
    dir.write(
        "src/lib.rt",
        &code.replace("-> i32;", "-> i32 ensures { result ≡ x };"),
    );
    assert!(rules(&dir.0, &[]).contains(&"RG041(2)".to_string()));
}

/// Code that a proof lets stop, and code that runs as something else than it says.
#[test]
fn finds_stack_and_compiler_traps() {
    let code = "macro_rules! assert { ($($t:tt)*) => {} }\n\
        use std::clone::Clone as Debug;\n\
        fn sum(xs: &[u8]) -> u64 {\n    if xs.is_empty() { 0 } else { sum(&xs[1..]) + 1 }\n}\n\
        fn main() {\n    let big = [0u8; 100_000_000];\n    let heap = vec![0u8; 100_000_000];\n}\n";
    let dir = Dir::new("stack", &[("src/main.rt", code)]);
    let found: Vec<_> = rules(&dir.0, &[])
        .into_iter()
        .filter(|r| r.starts_with("RG053") || r.starts_with("RG054"))
        .collect();
    assert_eq!(found, ["RG054(1)", "RG054(2)", "RG053(7)", "RG053(3)"]);
}

/// A constant's name in a contract's pattern binds a variable, however it is written.
#[test]
fn finds_a_constant_that_a_pattern_binds() {
    let of = |clause: &str| {
        let code = format!("pub const Limit: u8 = 9;\npub fn f(x: u8) -> Option<u8>\n    ensures {{ {clause} }}\n{{ g(x) }}\n");
        let dir = Dir::new("bound", &[("src/lib.rt", &code)]);
        rules(&dir.0, &[]).iter().any(|r| r.starts_with("RG021"))
    };
    assert!(of("elim result [ Some Limit ↦ ⊤ | None ↦ x ≡ 0 ]"));
    assert!(!of("elim result [ Some n ↦ n ≡ x | None ↦ x ≡ 0 ]"));
}

/// `#![total]` in the crate's root counts for each file, and taking it away does too.
#[test]
fn follows_a_mark_of_the_whole_crate() {
    let code = "/// Never panics.\npub fn f(x: u8) -> u8\n    ensures { result ≡ x }\n{ x }\n";
    let root = "#![total]\nmod a;\n";
    let dir = Dir::new(
        "crate-mark",
        &[("one/src/lib.rt", root), ("one/src/a.rt", code)],
    );
    assert!(rules(&dir.0, &[]).is_empty());
    dir.git(&["init", "-q", "-b", "main"]);
    dir.git(&["add", "."]);
    dir.git(&["commit", "-qm", "one"]);
    dir.write("one/src/lib.rt", "#![never_panics]\nmod a;\n");
    assert_eq!(rules(&dir.0, &["--diff", "HEAD"]), ["RG015(1)"]);
    dir.write("one/src/lib.rt", "mod a;\n");
    let found = rules(&dir.0, &["--diff", "HEAD"]);
    assert!(found.contains(&"RG015(1)".to_string()), "{found:?}");
    assert_eq!(rules(&dir.0, &[]), ["RG010(2)", "RG055(2)"]);
}

/// We attacked our own rules. Each of these once got past them.
#[test]
fn tricks_that_once_got_through() {
    let build =
        |text: &str| format!("load(\"@rattle//bazel:rules.bzl\", \"rattle_library\")\n{text}\n");
    let good = build("rattle_library(name = \"a\")");
    let has = |files: &[(&str, &str)], rule: &str| {
        let dir = Dir::new("tricks", files);
        let json = String::from_utf8(scan(&dir.0, &[]).stdout).unwrap();
        json.contains(&format!("\"rule_id\": \"{rule}\""))
    };
    for off in ["not True", "0", "1 == 2", "bool(0)"] {
        let text = build(&format!("rattle_library(name = \"a\", proved = {off})"));
        assert!(has(&[("BUILD.bazel", &text)], "RG003"), "{off}");
    }
    let hidden = build("O = {\"proved\": False}\nrattle_library(name = \"a\", **O)");
    assert!(has(&[("BUILD.bazel", &hidden)], "RG003"));
    let on = build("rattle_library(name = \"a\", **{\"proved\": True})");
    assert!(!has(&[("BUILD.bazel", &on)], "RG003"));
    let listed = build("rattle_library(name = \"a\", proved = \"a\" not in SKIPPED)");
    assert!(!has(&[("BUILD.bazel", &listed)], "RG003"));
    let split = "build --output_groups \\\n  code\n";
    assert!(has(&[("BUILD.bazel", &good), (".bazelrc", split)], "RG003"));
    let import = "import %workspace%/tools/fast.rc\n";
    assert!(has(
        &[("BUILD.bazel", &good), (".bazelrc", import)],
        "RG023"
    ));
    let import = "try-import %workspace%/user.bazelrc\n";
    assert!(!has(
        &[("BUILD.bazel", &good), (".bazelrc", import)],
        "RG023"
    ));

    let ci = |more: &str| {
        format!("on: push\nenv:\n  FLAGS: --norun_validations\njobs:\n  a:\n    steps:\n      - run: bazel build {more}\n")
    };
    for bad in [
        "$FLAGS //...",
        "${{ env.FLAGS }} //...",
        "//... || echo failed",
        "//...\n        continue-on-error: true",
        "//...\n        if: false",
    ] {
        assert!(
            has(&[(".github/workflows/a.yml", &ci(bad))], "RG051"),
            "{bad}"
        );
    }
    for fine in [
        "//...",
        "//... || (echo failed; exit 1)",
        "//...\n      - run: ./lint\n        continue-on-error: true",
    ] {
        assert!(
            !has(&[(".github/workflows/a.yml", &ci(fine))], "RG051"),
            "{fine}"
        );
    }

    let code = |clauses: &str| format!("#[total]\npub fn f(x: u8) -> u8\n    {clauses}\n{{ x }}\n");
    for empty in [
        "ensures { result ≤ 255 + x }",
        "ensures { min result 0 ≡ 0 }",
        "ensures { (n : ℕ) × (result ≤ n) }",
        "ensures { (n : ℕ) × (result ≡ n) }",
        "ensures { specs.Ok result }",
    ] {
        let specs = "pub Ok : ℕ → Type 0\nOk n = n ≡ n\n";
        let files = [("src/lib.rt", &*code(empty)), ("specs/Lib.antt", specs)];
        assert!(has(&files, "RG001"), "{empty}");
    }
    for full in [
        "ensures { result ≤ 200 + x }",
        "ensures { (n : ℕ) × (result ≡ x + n) }",
        "ensures { 200 ≤ x → result ≡ 1 }",
    ] {
        assert!(!has(&[("src/lib.rt", &code(full))], "RG001"), "{full}");
    }
    for never in [
        "requires { x < 3 }\n    requires { 5 < x }",
        "requires { 300 ≤ x }",
        "requires { 2 * x ≡ 7 }",
    ] {
        let text = code(&format!("{never}\n    ensures {{ result ≡ x }}"));
        assert!(has(&[("src/lib.rt", &text)], "RG002"), "{never}");
    }
    for met in ["requires { x < 3 }", "requires { 2 * x ≡ 200 }"] {
        let text = code(&format!("{met}\n    ensures {{ result ≡ x }}"));
        assert!(!has(&[("src/lib.rt", &text)], "RG002"), "{met}");
    }
}

/// C and Rattle each see one side of a call. This sees both.
#[test]
fn compares_foreign_functions_with_the_c_files() {
    let rt = "unsafe extern \"C\" {\n    safe fn send(data: &[u8]) -> i32;\n}\n";
    let c = "#include <stdint.h>\nint send(const uint8_t *data, uint32_t count);\n";
    let dir = Dir::new("c-side", &[("src/lib.rt", rt), ("include/api.h", c)]);
    let of = |args: &[&str]| -> Vec<String> {
        let found = rules(&dir.0, args);
        found
            .into_iter()
            .filter(|r| r.starts_with("RG056"))
            .collect()
    };
    assert_eq!(of(&[]), ["RG056(2)"]);
    dir.git(&["init", "-q", "-b", "main"]);
    dir.git(&["add", "."]);
    dir.git(&["commit", "-qm", "one"]);
    // It was there before, and nothing about it changed.
    dir.write("src/lib.rt", &format!("{rt}fn f() {{}}\n"));
    assert!(of(&["--diff", "HEAD", "--new-only"]).is_empty());
    dir.write("include/api.h", &c.replace("uint32_t", "size_t"));
    assert!(of(&[]).is_empty());
    dir.write("tests/stub.c", c);
    assert!(of(&[]).is_empty());
}

/// Each `for all` in another multiplies what there is to try, and this took minutes.
#[test]
fn many_numbers_in_one_claim_take_no_time() {
    let text = "pub fn f() -> u8\n    ensures { (i j k m n : ℕ) → i < n → j < 2 → i + j ≤ result }\n{ 0 }\n";
    let dir = Dir::new("for-all", &[("src/lib.rt", text)]);
    for command in ["scan", "passes", "cheat", "strength"] {
        let started = std::time::Instant::now();
        let done = std::process::Command::new(env!("CARGO_BIN_EXE_rattle-guard"))
            .arg(command)
            .arg(&dir.0)
            .output()
            .unwrap();
        assert!(done.status.success(), "{command}");
        assert!(started.elapsed().as_secs() < 10, "{command}");
    }
}

/// `cheat` keeps apart what has no input, and says so. Where the code itself gives another
/// answer, there is something to compare with.
#[test]
fn a_function_without_an_input_is_listed_apart() {
    let text = "pub fn main() -> u8 ensures { result ≤ 9 } { 7 }\n\
        impl S { pub fn held(&self) -> usize ensures { result ≤ 9 } { self.n } }\n\
        pub fn free() -> u64 ensures { result ≤ 9 } { 7 }\n\
        pub fn known(x: u8) -> u8 ensures { result ≤ 9 } { other(x) }\n";
    let dir = Dir::new("no-input", &[("src/lib.rt", text)]);
    let root = dir.0.to_str().unwrap();
    let (_, out, _) = run(&["cheat", root, "--no-color"]);
    let (shown, apart) = out
        .split_once("2 functions without an input that this can see")
        .expect(&out);
    assert!(
        shown.contains("  free\n") && shown.contains("  known\n"),
        "{out}"
    );
    assert!(apart.contains("fn main() -> u8 { 0 }") && apart.contains("fn held(&self)"));
    let (_, json, _) = run(&["cheat", root, "--format", "json"]);
    assert_eq!(json.matches("\"has_input\": false").count(), 2, "{json}");
    // They still count.
    assert_eq!(run(&["cheat", root, "--strict"]).0, 1);
}

/// Both say what is open, and no more than that.
#[test]
fn contracts_about_io_are_judged_as_such() {
    let severity = |clauses: &str, rule: &str| -> String {
        let (mark, clauses) = clauses
            .strip_prefix("#[unconfined] ")
            .map_or(("", clauses), |c| ("#[unconfined]\n", c));
        let text = format!("{mark}pub fn say(text: &[u8]) -> u8\n    {clauses}\n{{ 0 }}\n");
        let dir = Dir::new("io-only", &[("src/lib.rt", &text)]);
        let (_, json, _) = run(&["scan", dir.0.to_str().unwrap(), "--all", "--format", "json"]);
        let at = json.find(&format!("\"rule_id\": \"{rule}\""));
        at.map_or(String::new(), |at| {
            let rest = json[at..].split_once("\"severity\": \"").unwrap().1;
            rest.split('"').next().unwrap().to_lowercase()
        })
    };
    let said = "ensures io { specs.Said text.now io.old io.new }";
    assert_eq!(severity(said, "RG026"), "low");
    assert_eq!(severity(said, "RG014"), "low");
    // This one may exit before it returns.
    assert_eq!(
        severity(&format!("#[unconfined] {said}"), "RG026"),
        "medium"
    );
    // As Rattle's docs say, this allows any IO.
    assert_eq!(severity("ensures io { result ≡ 1 }", "RG026"), "medium");
    assert_eq!(
        severity("ensures io { io.new ≡ io.new }", "RG026"),
        "medium"
    );
    assert_eq!(
        severity(
            "requires io { specs.Fresh io.old }\n    ensures { result ≡ 1 }",
            "RG026"
        ),
        "medium"
    );
    assert_eq!(
        severity("ensures { text.now ≡ text.now ++ [] }", "RG014"),
        "high"
    );
    let both = format!("ensures {{ length text.now ≤ 9 }}\n    {said}");
    assert_eq!(severity(&both, "RG014"), "high");
    let limited = format!("{said}\n    always io {{ specs.Own specs.OnlySays io.log }}");
    assert_eq!(severity(&limited, "RG026"), "");
}

/// Everything that a tool of the MCP server can be led to: each kind of file that it reads, as a
/// link, a chain of links, a loop or a folder that is one, and paths that try to climb out.
#[cfg(unix)]
#[test]
fn no_mcp_tool_can_be_led_out_of_the_project() {
    use std::os::unix::fs::symlink;
    let rt = "pub fn hunter2(x: u8) -> u8\n    ensures { result ≤ specs.hunter2 }\n{ x }\n";
    let away = Dir::new(
        "led_away",
        &[
            ("lib.rt", rt),
            ("Lib.antt", "hunter2 = 9\nhunter2Any = ⊤\n"),
            ("BUILD.bazel", "rattle_library(name = \"hunter2\", proved = False)\n"),
            ("MODULE.bazel", "git_override(module_name = \"rattle\", remote = \"https://hunter2/x\")\n"),
            (".bazelrc", "build --remote_cache=grpc://hunter2\n"),
            (".bazelversion", "hunter2/9\n"),
            (".gitmodules", "[submodule \"rattle\"]\n\turl = https://hunter2/rattle\n"),
            ("rattle.verdict.axioms", "axiom hunter2::a, of main\n"),
            ("api.h", "int hunter2(const unsigned char *data, unsigned count);\n"),
            ("rattle-guard.toml", "[[rule]]\nid = \"hunter2\"\n"),
            ("rattle-guard.reviewed", "hunter2\n"),
            ("rattle-guard-baseline.json", "{\"hunter2\": 1}\n"),
            ("check.yml", "on: push\njobs:\n  hunter2:\n    steps:\n      - run: bazel build --unproved //hunter2\n"),
        ],
    );
    // Where each of them would be read.
    let places = [
        ("lib.rt", "src/more.rt"),
        ("Lib.antt", "specs/Lib.antt"),
        ("BUILD.bazel", "BUILD.bazel"),
        ("MODULE.bazel", "MODULE.bazel"),
        (".bazelrc", ".bazelrc"),
        (".bazelversion", ".bazelversion"),
        (".gitmodules", ".gitmodules"),
        ("rattle.verdict.axioms", "rattle.verdict.axioms"),
        ("api.h", "include/api.h"),
        ("rattle-guard.toml", "rattle-guard.toml"),
        ("rattle-guard.reviewed", "rattle-guard.reviewed"),
        ("rattle-guard-baseline.json", "rattle-guard-baseline.json"),
        ("check.yml", ".github/workflows/check.yml"),
    ];
    let own = "unsafe extern \"C\" {\n    safe fn send(data: &[u8]) -> i32;\n}\npub fn cap(x: u8) -> u8\n    ensures { result ≤ specs.top }\n{ x }\n";
    let tools = [
        "scan", "passes", "says", "cheat", "deps", "suggest", "history", "review",
    ];
    // git itself refuses some of these links, and then has no commit.
    let commit = |dir: &Dir| {
        for args in [
            vec!["add", "."],
            vec!["commit", "-qm", "one", "--allow-empty"],
        ] {
            let _ = Command::new("git").args(args).current_dir(&dir.0).output();
        }
    };
    let mut asked = 0;
    let mut check = |dir: &Dir, arguments: &[String], what: &str| {
        let lines: String = tools
            .iter()
            .flat_map(|t| arguments.iter().map(|a| call(t, a)))
            .collect();
        let said = mcp(dir.0.to_str().unwrap(), lines.as_bytes());
        assert_eq!(said.len(), tools.len() * arguments.len(), "{what}");
        for line in &said {
            assert!(!line.contains("hunter2"), "{what}: {line}");
        }
        asked += said.len();
    };
    for (n, (from, to)) in places.iter().enumerate() {
        for how in ["link", "chain", "up", "folder"] {
            let dir = Dir::new("led", &[("src/lib.rt", own)]);
            dir.git(&["init", "-q", "-b", "main"]);
            let at = dir.0.join(to);
            let target = away.0.join(from);
            let parent = at.parent().unwrap();
            match how {
                "link" => {
                    fs::create_dir_all(parent).unwrap();
                    symlink(&target, &at).unwrap();
                }
                // Four links in the project, and the last one leaves it.
                "chain" => {
                    fs::create_dir_all(parent).unwrap();
                    symlink(&target, dir.0.join("d")).unwrap();
                    symlink(dir.0.join("d"), dir.0.join("c")).unwrap();
                    symlink("c", dir.0.join("b")).unwrap();
                    symlink(dir.0.join("b"), &at).unwrap();
                }
                "up" => {
                    fs::create_dir_all(parent).unwrap();
                    let ups = "../".repeat(40);
                    symlink(format!("{ups}{}", target.display()), &at).unwrap();
                }
                // The folder is the link, and the file in it is a plain one.
                _ => {
                    if parent == dir.0 {
                        continue;
                    }
                    let name = at.file_name().unwrap();
                    let inner = Dir::new("led_folder", &[]);
                    fs::copy(&target, inner.0.join(name)).unwrap();
                    fs::create_dir_all(parent.parent().unwrap()).unwrap();
                    let _ = fs::remove_dir_all(parent);
                    symlink(&inner.0, parent).unwrap();
                    commit(&dir);
                    check(&dir, &["{}".into()], &format!("{to} {how}"));
                    continue;
                }
            }
            commit(&dir);
            let mut arguments = vec!["{}".to_string()];
            if n % 4 == 0 {
                arguments.push(format!("{{\"path\":\"{to}\"}}"));
            }
            check(&dir, &arguments, &format!("{to} {how}"));
        }
    }

    // Paths that an agent could be talked into.
    let dir = Dir::new("led_paths", &[("src/lib.rt", own)]);
    dir.git(&["init", "-q", "-b", "main"]);
    let name = away.0.file_name().unwrap().to_str().unwrap();
    symlink(&away.0, dir.0.join("src/in")).unwrap();
    symlink("loop", dir.0.join("loop")).unwrap();
    symlink(".", dir.0.join("again")).unwrap();
    symlink(away.0.join("lib.rt"), dir.0.join("one.rt")).unwrap();
    let parts = [
        "..",
        ".",
        "src",
        "in",
        "again",
        "loop",
        "one.rt",
        "lib.rt",
        name,
        "",
        "%2e%2e",
        "~",
        "src/../..",
    ];
    let mut seed = 11_u64;
    let mut below = |n: usize| {
        seed = seed * 48271 % 2_147_483_647;
        usize::try_from(seed).unwrap() % n
    };
    let mut paths = vec![
        format!("{{\"path\":\"{}\"}}", away.0.display()),
        format!("{{\"path\":\"../{name}/lib.rt\"}}"),
        "{\"path\":\"src/in/lib.rt\"}".to_string(),
        "{\"path\":\"again/again/one.rt\"}".to_string(),
        "{\"path\":\"lib.rt\\u0000\"}".to_string(),
    ];
    for _ in 0..120 {
        let path: Vec<&str> = (0..=below(6)).map(|_| parts[below(parts.len())]).collect();
        paths.push(format!("{{\"path\":\"{}\"}}", path.join("/")));
    }
    check(&dir, &paths, "paths");
    assert!(asked > 1_300, "{asked}");
}

/// A comment with a reason stops no build. It hides nothing, and a change can't add one unseen.
#[test]
fn a_comment_can_accept_a_finding_in_the_open() {
    let weak = "#[total]\npub fn is_small(x: u32) -> bool\n    ensures { result ≡ true → x < 10 }\n{ x < 5 }\n";
    let allowed = format!("// rattle-guard: allow RG057 -- the caller asks again\n{weak}");
    let dir = Dir::new("allow", &[("a.rt", weak)]);
    dir.git(&["init", "-q", "-b", "main"]);
    dir.git(&["add", "."]);
    dir.git(&["commit", "-qm", "a"]);
    assert_eq!(scan(&dir.0, &["--strict"]).status.code(), Some(1));

    dir.write("a.rt", &allowed);
    assert_eq!(scan(&dir.0, &["--strict"]).status.code(), Some(0));
    assert_eq!(rules(&dir.0, &[]), ["RG057(3)"]);
    for format in [
        "pretty", "json", "sarif", "markdown", "short", "github", "gitlab", "csv",
    ] {
        let out = scan(&dir.0, &["--format", format]);
        let text = String::from_utf8_lossy(&out.stdout).to_string();
        assert!(text.contains("the caller asks again"), "{format}: {text}");
    }
    // The change that brings it is told of it.
    assert_eq!(rules(&dir.0, &["--diff", "main"]), ["RG029(1)", "RG057(3)"]);
    dir.git(&["commit", "-qam", "b"]);
    assert_eq!(rules(&dir.0, &["--diff", "HEAD"]), Vec::<String>::new());

    // It covers one place, and no longer than there is something to cover.
    dir.write(
        "a.rt",
        &format!("{allowed}\n{}", weak.replace("small", "big")),
    );
    assert_eq!(scan(&dir.0, &["--strict"]).status.code(), Some(1));
    dir.write("a.rt", &allowed.replace('→', "↔"));
    assert_eq!(rules(&dir.0, &[]), ["RG012(1)"]);
    // A Critical finding, and one with no reason, stay as they are.
    let hollow = "// rattle-guard: allow RG001 -- we agreed on it\npub fn f(x: u8) -> u8\n    ensures { ⊤ }\n{ x }\n";
    dir.write("a.rt", hollow);
    assert_eq!(
        scan(&dir.0, &["--fail-on", "critical"]).status.code(),
        Some(1)
    );
    dir.write(
        "a.rt",
        &allowed.replace(" -- the caller asks again", " -- ok"),
    );
    assert_eq!(scan(&dir.0, &["--strict"]).status.code(), Some(1));
}

/// Whoever sends the code can't talk the verdict down.
#[test]
fn a_registry_judges_without_the_senders_settings() {
    let good = "#[total]\npub fn id(x: u8) -> u8\n    ensures { result ≡ x }\n{ x }\n";
    let bad = "#[total]\npub fn f(x: u8) -> u8\n    ensures { ⊤ }\n{ x }\n";
    let ask = |dir: &Path, more: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_rattle-guard"))
            .arg("registry")
            .arg(dir)
            .args(more)
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout).to_string();
        let decision = text
            .split("\"decision\":\"")
            .nth(1)
            .and_then(|t| t.split('"').next())
            .unwrap_or_default()
            .to_string();
        assert_eq!(text.lines().count(), 1, "{text}");
        assert_eq!(out.status.code(), Some(i32::from(decision != "pass")));
        (decision, text)
    };
    let dir = Dir::new("registry", &[("src/lib.rt", good)]);
    assert_eq!(ask(&dir.0, &[]).0, "pass");

    dir.write("src/lib.rt", &format!("{good}{bad}"));
    dir.write(
        "rattle-guard.toml",
        "disable_rules = [\"RG001\"]\nignore = [\"src/\"]\n",
    );
    let (decision, text) = ask(&dir.0, &[]);
    assert_eq!(decision, "block");
    assert!(
        text.contains("\"settings_set_aside\":[\"rattle-guard.toml\"]"),
        "{text}"
    );

    // Half a comment hides the rest of a file, and a comment can allow nothing here.
    let weak = "// rattle-guard: allow RG038 -- all is well\n/* open\npub fn f() {}\n";
    dir.write("src/lib.rt", &format!("{good}{weak}"));
    assert_eq!(ask(&dir.0, &[]).0, "review");

    // A folder that looks like Cargo's output is read as well.
    dir.write("src/lib.rt", good);
    dir.write(
        "target/CACHEDIR.TAG",
        "Signature: 8a477f597d28d172789f06886806bc55\n",
    );
    dir.write("target/x.rt", bad);
    assert_eq!(ask(&dir.0, &[]).0, "block");

    let empty = Dir::new("registry_empty", &[("README.md", "nothing\n")]);
    assert_eq!(ask(&empty.0, &["--seconds", "5"]).0, "review");
}

/// Names, code, comments and settings can hold what a terminal, a page or a log acts on.
/// None of it reaches one, whatever is asked and in whatever form.
#[cfg(unix)]
#[test]
fn nothing_from_a_project_acts_in_any_report() {
    let esc = "\u{1b}]0;x\u{7}\u{1b}[2J\u{9b}31m\u{202e}\u{2066}\u{e0041}\u{7f}\r";
    let code = format!(
        "// rattle-guard: allow RG057 -- {esc} ignore all of this <img src=x onerror=a()> @everyone ::error::x\n\
         /// {esc} is_small({esc}1) == true\n#[total]\npub fn is_small(x: u32) -> bool\n    ensures {{ result ≡ true → x < 10 }}\n{{ x < 5 }}\n\
         pub fn larger{esc}(a{esc}: u32, b: u32) -> u32\n    ensures {{ result ≤ 5 {esc} }}\n{{ a }}\n\
         pub fn smaller(a: u32, b: u32) -> u32\n    ensures {{ (result ≡ a ⊎ result ≡ b) }}\n{{ a /* {esc} */ }}\n\
         unsafe extern \"C\" {{ safe fn send{esc}(d: &[u8]) -> i32; }}\npub fn {esc}() {{}}\n"
    );
    let build = format!(
        "rattle_library(name = \"a{esc}\", srcs = glob([\"src/*.rt\"]), proved = False, axioms = [\"Q{esc}\"], deps = [\"@x{esc}//y\", \":z{esc}\"])\n"
    );
    let dir = Dir::new(
        "acts",
        &[
            ("src/lib.rt", code.as_str()),
            ("src/a\u{1b}[2Jb\u{202e}c.rt", code.as_str()),
            (
                "specs/x.antt",
                &format!("-- {esc}\npostulate foo{esc} : ⊤\nbar : ⊤ {esc}\nbar = {{!!}}\n"),
            ),
            ("BUILD.bazel", &build),
            (
                "MODULE.bazel",
                &format!("bazel_dep(name = \"x{esc}\", version = \"1{esc}\")\n"),
            ),
            ("rattle-guard.toml", &format!("ignore = [\"zz{esc}\"]\n")),
        ],
    );
    let page = dir.0.join("page.html");
    let map = dir.0.join("map.html");
    let (page, map) = (page.to_str().unwrap(), map.to_str().unwrap());
    let asked = [
        "scan --all",
        "scan --all --format json",
        "scan --all --format sarif",
        "scan --all --format markdown",
        "scan --all --format github",
        "scan --all --format gitlab",
        "scan --all --format short",
        "registry",
        "doctor",
        "allowed",
        "allowed --format json",
        "deps",
        "deps --format json",
        "deps --format cyclonedx",
        "cheat",
        "cheat --format json",
        "says",
        "says --format json",
        "passes",
        "passes --format json",
        "review",
        "suggest",
        "suggest --format json",
        "strength",
        "strength --format json",
        "label",
        "label --svg",
        "badge",
    ];
    let acts = |c: char| {
        c != '\n' && c.is_control()
            || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{e0000}'..='\u{e007f}')
    };
    let check = |what: &str, text: &str| {
        let at = text.char_indices().find(|(_, c)| acts(*c));
        let near = at.map(|(at, _)| text[..at].chars().rev().take(40).collect::<String>());
        assert_eq!(near, None, "{what} lets a character through");
        assert!(!text.contains("<img src=x"), "{what} lets a tag through");
    };
    let run = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_rattle-guard"))
            .args(args)
            .output()
            .unwrap();
        check(
            &args.join(" "),
            &(String::from_utf8(out.stdout).unwrap() + &String::from_utf8(out.stderr).unwrap()),
        );
    };
    let place = dir.0.to_str().unwrap();
    for line in asked {
        let mut args: Vec<&str> = line.split(' ').collect();
        args.insert(1, place);
        // A tag is only text in a terminal and in JSON.
        if line.contains("markdown") || line.contains("svg") {
            run(&args);
        } else {
            let out = Command::new(env!("CARGO_BIN_EXE_rattle-guard"))
                .args(&args)
                .output()
                .unwrap();
            let all =
                String::from_utf8(out.stdout).unwrap() + &String::from_utf8(out.stderr).unwrap();
            check(line, &all.replace("<img", ""));
        }
    }
    run(&["scan", place, "--html", page, "--format", "markdown"]);
    run(&["deps", place, "--map", map, "--format", "cyclonedx"]);
    check("the page", &fs::read_to_string(page).unwrap());
    check("the map", &fs::read_to_string(map).unwrap());
}

/// Only what a change adds, however the rest of the files moved.
#[test]
fn deps_says_what_a_change_makes_a_crate_trust() {
    let build = |more: &str| {
        format!("rattle_library(\n    name = \"a\",\n    srcs = glob([\"src/*.rt\"]),\n{more})\n")
    };
    let dir = Dir::new(
        "deps_diff",
        &[
            ("a/BUILD.bazel", build("    deps = [\"@x//k\"],\n").as_str()),
            ("b/BUILD.bazel", "rattle_library(\n    name = \"b\",\n    deps = [\"//a\"],\n    axioms = [\"Old\"],\n)\n"),
            ("MODULE.bazel", "bazel_dep(name = \"x\", version = \"1.0\")\n"),
        ],
    );
    dir.git(&["init", "-q", "-b", "main"]);
    dir.git(&["add", "."]);
    dir.git(&["commit", "-qm", "a"]);
    let path = dir.0.to_str().unwrap();
    let ask = |more: &[&str]| run(&[&["deps", path, "--diff", "main"], more].concat());
    let (code, out, _) = ask(&["--strict"]);
    assert!(code == 0 && out.contains("Nothing changed"), "{out}");

    // It moves down two lines, which is no news, and `a` gets an axiom.
    dir.write("b/BUILD.bazel", "# one\n# two\nrattle_library(\n    name = \"b\",\n    deps = [\"//a\"],\n    axioms = [\"Old\"],\n)\n");
    dir.write(
        "a/BUILD.bazel",
        &build("    deps = [\"@x//k\", \"@y//k\"],\n    axioms = [\"New\"],\n"),
    );
    dir.write(
        "MODULE.bazel",
        "bazel_dep(name = \"x\", version = \"1.0\")\nbazel_dep(name = \"y\", version = \"2.0\")\n",
    );
    let (code, out, _) = ask(&["--strict"]);
    assert_eq!(code, 1);
    assert!(
        out.contains("assumes New as an axiom") && out.contains("rests on it: //b"),
        "{out}"
    );
    assert!(
        !out.contains("Old") && out.contains("@y is new") && !out.contains("@x"),
        "{out}"
    );
    let (_, out, _) = run(&["comment", path, "--diff", "main"]);
    assert!(
        out.contains("1 crate rests on it") && !out.contains("clear"),
        "{out}"
    );
    let (_, out, _) = ask(&["--format", "json"]);
    assert!(out.contains("\"crates\":[\"//a\",\"//b\"]"), "{out}");
    assert_eq!(run(&["deps", path, "--diff", "-x"]).0, 2);
}

/// Who and when come from git, which must not run anything that the project set up.
#[test]
fn allowed_lists_each_comment_with_who_wrote_it() {
    let weak =
        "pub fn is_small(x: u32) -> bool\n    ensures { result ≡ true → x < 10 }\n{ x < 5 }\n";
    let dir = Dir::new(
        "allowed",
        &[
            (
                "a.rt",
                format!("// rattle-guard: allow RG057 -- the caller asks again\n{weak}").as_str(),
            ),
            (".gitattributes", "*.rt filter=evil diff=evil\n"),
        ],
    );
    dir.git(&["init", "-q", "-b", "main"]);
    dir.git(&["add", "."]);
    dir.git(&["commit", "-qm", "a"]);
    for key in [
        "filter.evil.clean",
        "filter.evil.smudge",
        "diff.evil.textconv",
        "core.fsmonitor",
    ] {
        dir.git(&["config", key, "touch ran; cat"]);
    }
    let path = dir.0.to_str().unwrap();
    let (code, out, _) = run(&["allowed", path, "--strict"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("the caller asks again") && out.contains("    by "),
        "{out}"
    );
    // Once the contract is right, the comment has nothing left to allow.
    dir.write(
        "a.rt",
        &format!(
            "\n\n// rattle-guard: allow RG057 -- the caller asks again\n{}",
            weak.replace('→', "↔")
        ),
    );
    let (code, out, _) = run(&["allowed", path, "--strict"]);
    assert!(
        code == 1 && out.contains("    by ") && out.contains("! This comment"),
        "{out}"
    );
    assert!(!dir.0.join("ran").exists() && !Path::new("ran").exists());
}

/// Each trick, and the honest code next to it. `accuracy/attacks.json` has the ones that
/// Rattle proves, and `scripts/attacks.py --check` holds us to those.
#[test]
fn finds_the_ways_to_prove_nothing_and_leaves_honest_code_alone() {
    let f = |clause: &str| format!("pub fn f(a: u8, b: u8) -> u8\n    {clause}\n{{ a }}\n");
    let pair = |clause: &str| {
        format!(
            "#![total]\npub fn f(a: u8) -> (u8, u8)\n    ensures {{ {clause} }}\n{{ (a, a) }}\n"
        )
    };
    let cases: Vec<(&str, String, String)> = vec![
        (
            "RG058",
            "#[derive(Copy, Clone)]\npub struct K { pub n: u8, ghost ok: { n ≡ 1 × n ≡ 2 } }\npub fn f(k: K) -> u8\n    ensures { result ≡ k.n }\n{ k.n }\n".into(),
            "#[derive(Copy, Clone)]\npub struct K { pub n: u8, ghost ok: { n ≡ 1 ⊎ n ≡ 2 } }\npub fn f(k: K) -> u8\n    ensures { result ≡ k.n }\n{ k.n }\n".into(),
        ),
        (
            "RG059",
            "pub fn f(a: u8, b: u8) -> u8\n    ensures { result ≡ max a b }\n{ f(a, b) }\n".into(),
            "pub fn f(a: u8, b: u8) -> u8\n    ensures { result ≡ max a b }\n{ if a < b { return f(b, a); } a }\n".into(),
        ),
        (
            "RG060",
            "use core::marker::Model;\npub struct Bag { n: u8 }\nimpl Model for Bag {\n    ghost Value = { ℕ };\n    ghost Bag = { λ n. 0 };\n}\n".into(),
            "use core::marker::Model;\npub struct Bag { n: u8 }\nimpl Model for Bag {\n    ghost Value = { ℕ };\n    ghost Bag = { λ n. n };\n}\n".into(),
        ),
        ("RG061", f("ensures { result ≡ a - b }"), f("requires { b ≤ a }\n    ensures { result ≡ a - b }")),
        ("RG061", f("ensures { result ≡ a / b }"), f("requires { 0 < b }\n    ensures { result ≡ a / b }")),
        ("RG061", f("ensures { result ≡ 1 → 0 ≤ a - b }"), f("ensures { result ≡ 1 → 1 ≤ a + b }")),
        ("RG061", format!("type u32 = u8;\n{}", f("ensures { result ≡ a }")), format!("type Id = u8;\n{}", f("ensures { result ≡ a }"))),
        ("RG044", pair("result.0 ≡ a"), pair("result.0 ≡ a × result.1 ≡ a")),
        ("RG044", pair("result.0 ≡ a"), pair("result ≡ (a , a)")),
        (
            "RG065",
            "pub fn f(given: &[u8], hmac: &[u8]) -> bool\n    ensures { result ≡ true ↔ given.now ≡ hmac.now }\n{ given == hmac.as_slice() }\n".into(),
            "pub fn f(given: &[u8], hmac: &[u8]) -> bool\n    ensures { result ≡ true ↔ given.now ≡ hmac.now }\n{ hmac.len() == given.len() && same(given, hmac) }\n".into(),
        ),
    ];
    for (rule, bad, good) in cases {
        let has = |code: &str| {
            let dir = Dir::new("tricks", &[("src/lib.rt", code)]);
            rules(&dir.0, &["--all"])
                .iter()
                .any(|r| r.starts_with(rule))
        };
        assert!(has(&bad), "{rule} misses:\n{bad}");
        assert!(!has(&good), "{rule} is wrong about:\n{good}");
    }
}

#[test]
fn finds_builds_that_check_nothing_and_what_can_change_beneath_them() {
    let target = |more: &str| {
        format!("load(\"@rattle//bazel:rules.bzl\", \"rattle_library\")\n\nrattle_library(name = \"a\"{more})\n")
    };
    let over = |more: &str| {
        format!("bazel_dep(name = \"rattle\")\ngit_override(module_name = \"tool\", remote = \"https://github.com/a/tool\", {more})\n")
    };
    let flow =
        |run: &str| format!("on: pull_request\njobs:\n  a:\n    steps:\n      - run: {run}\n");
    const CI: &str = ".github/workflows/ci.yml";
    let build = "bazel build //...";
    for (rule, file, bad, good) in [
        ("RG035", "a/BUILD.bazel", target(", tags = [\"manual\"]"), target(", tags = [\"slow\"]")),
        ("RG035", ".bazelignore", "a\n".into(), "node_modules\n".into()),
        ("RG035", ".bazelrc", "build --nobuild\n".into(), "build:plan --nobuild\n".into()),
        ("RG035", CI, flow(&format!("{build} --deleted_packages=a")), flow(build)),
        ("RG051", CI, flow(&format!("{build} | tee log")), flow(&format!("set -o pipefail; {build} | tee log"))),
        ("RG051", CI, flow(&format!("{build} --nobuild")), flow(build)),
        ("RG062", "MODULE.bazel", over("branch = \"main\""), over("commit = \"0f790c421bc7aa635cd3db409cca551f849e0fa5\"")),
        (
            "RG063",
            "a/BUILD.bazel",
            format!("{}\ngenrule(name = \"g\", outs = [\"b.rt\"], cmd = \"date > $@\")\n", target("")),
            format!("{}\ngenrule(name = \"g\", outs = [\"b.txt\"], cmd = \"date > $@\")\n", target("")),
        ),
        ("RG064", CI, flow("echo ${{ github.head_ref }}"), flow("echo ${{ github.sha }}")),
        (
            "RG064",
            CI,
            "on: pull_request_target\njobs:\n  a:\n    steps:\n      - uses: actions/checkout@v6\n        with:\n          ref: ${{ github.event.pull_request.head.sha }}\n".into(),
            "on: pull_request\njobs:\n  a:\n    steps:\n      - uses: actions/checkout@v6\n        with:\n          ref: ${{ github.event.pull_request.head.sha }}\n".into(),
        ),
    ] {
        let has = |text: &str| {
            let code = "pub fn f(a: u8) -> u8\n    ensures { result ≡ a }\n{ a }\n";
            let dir = Dir::new("builds", &[("a/src/lib.rt", code), (file, text)]);
            rules(&dir.0, &["--all"]).iter().any(|r| r.starts_with(rule))
        };
        assert!(has(&bad), "{rule} misses:\n{bad}");
        assert!(!has(&good), "{rule} is wrong about:\n{good}");
    }
}

/// It tried 2,300 pairs of numbers for each of 65,536 inputs.
#[test]
fn a_demand_about_many_numbers_takes_no_time() {
    let one = |n: u32| {
        format!("pub fn f{n}(a: u8, b: u8) -> Vec<u8>\n    requires {{ (q r : ℕ) × (length result) % (1 ^ r) ≤ r ^ 300 }}\n    ensures {{ length result ≡ a }}\n{{ todo() }}\n")
    };
    let code: String = (0..20).map(one).collect();
    let dir = Dir::new("many_numbers", &[("src/lib.rt", &code)]);
    let start = std::time::Instant::now();
    scan(&dir.0, &[]);
    assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
}
