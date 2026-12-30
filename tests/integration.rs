use std::fs;
use std::path::Path;
use std::process::Command;

fn bin_path() -> String {
    env!("CARGO_BIN_EXE_rattle-guard").to_string()
}

#[test]
fn verified_bytes_scores_a_plus_with_no_findings() {
    let out = Command::new(bin_path())
        .args([
            "scan",
            "examples/verified_bytes",
            "--format",
            "json",
            "--min-score",
            "97",
        ])
        .output()
        .expect("run rattle-guard");

    assert!(
        out.status.success(),
        "expected exit 0, got {:?}\nstdout: {}\nstderr: {}",
        out.status.code(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );

    let json = String::from_utf8(out.stdout).unwrap();
    assert!(json.contains("\"trust_score\": 100"), "json: {json}");
    assert!(json.contains("\"grade\": \"A+\""), "json: {json}");
    assert!(
        json.contains("\"tcb_status\": \"NO_FINDINGS\""),
        "json: {json}"
    );
    assert!(json.contains("\"pub_fn_count\": 4"), "json: {json}");
    assert!(json.contains("\"ensures_count\": 4"), "json: {json}");
    assert!(json.contains("\"total_count\": 4"), "json: {json}");
    assert!(
        json.contains("\"findings\": [\n  ]"),
        "expected empty findings: {json}"
    );
}

#[test]
fn ai_cheated_crate_triggers_all_core_rules_and_fails_gate() {
    let out = Command::new(bin_path())
        .args([
            "scan",
            "examples/ai_cheated_crate",
            "--format",
            "json",
            "--min-score",
            "80",
        ])
        .output()
        .expect("run rattle-guard");

    assert_eq!(
        out.status.code(),
        Some(1),
        "expected gate failure exit code 1"
    );

    let json = String::from_utf8(out.stdout).unwrap();
    assert!(json.contains("\"grade\": \"F\""), "json: {json}");
    assert!(
        json.contains("\"tcb_status\": \"UNVERIFIED_OR_COMPROMISED\""),
        "json: {json}"
    );

    for rule in [
        "RG001", "RG002", "RG003", "RG004", "RG005", "RG006", "RG007", "RG008", "RG009", "RG010",
        "RG011", "RG012", "RG013", "RG014", "RG016", "RG019", "RG020", "RG021",
    ] {
        assert!(
            json.contains(&format!("\"rule_id\": \"{rule}\"")),
            "expected rule {rule} in output:\n{json}"
        );
    }
}

#[test]
fn sarif_output_is_valid_2_1_0_structure() {
    let out = Command::new(bin_path())
        .args(["scan", "examples/ai_cheated_crate", "--format", "sarif"])
        .output()
        .expect("run rattle-guard sarif");

    assert!(out.status.success());
    let sarif = String::from_utf8(out.stdout).unwrap();
    assert!(sarif.contains("\"version\": \"2.1.0\""));
    assert!(sarif.contains("sarif-schema-2.1.0.json"));
    assert!(sarif.contains("\"name\": \"rattle-guard\""));
    assert!(sarif.contains("\"ruleId\": \"RG001\""));
    assert!(sarif.contains("\"artifactLocation\""));
}

#[test]
fn html_dashboard_and_markdown_and_badge_work() {
    let html_file = std::env::temp_dir().join("rattle_guard_test_report.html");
    let html_path_str = html_file.to_string_lossy().to_string();

    let out = Command::new(bin_path())
        .args([
            "scan",
            "examples/ai_cheated_crate",
            "--format",
            "markdown",
            "--html",
            &html_path_str,
        ])
        .output()
        .expect("run rattle-guard markdown + html");

    assert!(out.status.success());
    let md = String::from_utf8(out.stdout).unwrap();
    assert!(md.contains("## rattle-guard Audit Report"));
    assert!(md.contains("img.shields.io/badge/rattle--guard"));

    let html = fs::read_to_string(&html_file).expect("read generated html");
    assert!(html.contains("rattle-guard TCB Dashboard"));
    assert!(html.contains("data-filter=\"critical\""));
    assert!(Path::new(&html_file).exists());
    let _ = fs::remove_file(&html_file);

    let badge_out = Command::new(bin_path())
        .args(["badge", "examples/verified_bytes"])
        .output()
        .expect("run badge");
    assert!(badge_out.status.success());
    let badge = String::from_utf8(badge_out.stdout).unwrap();
    assert!(badge.contains("100%2F100") && badge.contains("%20on%2020"));
    assert!(badge.contains("brightgreen"));
}

#[test]
fn comments_and_strings_do_not_trigger_false_positives() {
    let dir = std::env::temp_dir().join("rattle_guard_comment_test");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).unwrap();

    fs::write(
        dir.join("src/lib.rt"),
        r#"
// extern "C" { fn fake(); }
/* unsafe { todo!("ignored"); } */
#[total]
pub fn msg() -> &'static str
    ensures { result.len() > 0 }
{
    "extern unsafe todo! ensures { true } requires { false }"
}
"#,
    )
    .unwrap();

    let out = Command::new(bin_path())
        .args([
            "scan",
            &dir.to_string_lossy(),
            "--format",
            "json",
            "--strict",
        ])
        .output()
        .expect("run strict scan");

    let _ = fs::remove_dir_all(&dir);
    assert!(
        out.status.success(),
        "expected no findings for comments/strings: {}",
        String::from_utf8_lossy(&out.stdout)
    );
}

#[test]
fn real_rattle_idioms_avoid_false_positives() {
    let dir = std::env::temp_dir().join("rattle_guard_real_idioms_test");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::create_dir_all(dir.join("proofs")).unwrap();
    fs::create_dir_all(dir.join("tests")).unwrap();

    fs::write(
        dir.join("src/lib.rt"),
        r#"
#![total]

pub fn helper(x: u32) -> u32
    requires has_bound { x < 100 }
    ensures { result ≡ x }
{
    x
}

pub(crate) fn internal_helper(x: u32) -> u32 {
    x + 1
}
"#,
    )
    .unwrap();

    fs::write(
        dir.join("proofs/kernel.antt"),
        r#"
AfterRequest pins state trace (KernelReq.receive call admit is_released) Then =
  trivial
"#,
    )
    .unwrap();

    fs::write(
        dir.join("tests/BUILD.bazel"),
        "rattle_library(name = \"refusal\", proved = False)\n",
    )
    .unwrap();

    let out = Command::new(bin_path())
        .args([
            "scan",
            &dir.to_string_lossy(),
            "--format",
            "json",
            "--fail-on",
            "low",
        ])
        .output()
        .expect("run real idioms scan");

    let _ = fs::remove_dir_all(&dir);
    let json = String::from_utf8(out.stdout).unwrap();
    assert!(out.status.success(), "expected no low+ findings:\n{json}");
    assert!(
        json.contains("\"tcb_status\": \"MINOR_FINDINGS\""),
        "json: {json}"
    );
    assert!(
        json.contains("\"rule_id\": \"RG012\""),
        "expected RG012 info for tests/BUILD.bazel:\n{json}"
    );
    assert!(
        !json.contains("\"rule_id\": \"RG003\""),
        "must not fire RG003 under tests/:\n{json}"
    );
    assert!(
        !json.contains("\"rule_id\": \"RG006\""),
        "must not fire RG006 on variable `admit`:\n{json}"
    );
    assert!(
        !json.contains("\"rule_id\": \"RG010\""),
        "must not fire RG010 with #![total]:\n{json}"
    );
}

#[test]
fn named_vacuous_ensures_and_standalone_admit_still_detected() {
    let dir = std::env::temp_dir().join("rattle_guard_named_vacuous_test");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::create_dir_all(dir.join("proofs")).unwrap();

    fs::write(
        dir.join("src/lib.rt"),
        r#"
#[total]
pub fn bad() -> u32
    ensures ok { true }
{
    0
}
"#,
    )
    .unwrap();

    fs::write(
        dir.join("proofs/bad.antt"),
        "theorem t : Prop := by admit\n",
    )
    .unwrap();

    let out = Command::new(bin_path())
        .args(["scan", &dir.to_string_lossy(), "--format", "json"])
        .output()
        .expect("run named vacuous scan");

    let _ = fs::remove_dir_all(&dir);
    let json = String::from_utf8(out.stdout).unwrap();
    assert!(
        json.contains("\"rule_id\": \"RG001\""),
        "expected RG001:\n{json}"
    );
    assert!(
        json.contains("\"rule_id\": \"RG006\""),
        "expected RG006:\n{json}"
    );
}

#[test]
fn malformed_and_adversarial_inputs_never_panic() {
    let dir = std::env::temp_dir().join("rattle_guard_adversarial_test");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::create_dir_all(dir.join("proofs")).unwrap();

    fs::write(dir.join("src/empty.rt"), "").unwrap();
    fs::write(dir.join("proofs/empty.antt"), "").unwrap();
    fs::write(dir.join("BUILD.bazel"), "").unwrap();

    let mut raw: Vec<u8> = b"/* unclosed comment\r\n".to_vec();
    raw.extend_from_slice(&[0xff, 0xfe, 0x00, b'\r', b'\n']);
    fs::write(dir.join("src/bad_utf8.rt"), &raw).unwrap();

    fs::write(
        dir.join("src/unclosed_str.rt"),
        "pub fn f() -> u32 {\r\n    let s = \"unclosed\r\n    0\r\n}\r\n",
    )
    .unwrap();

    fs::write(
        dir.join("src/nested.rt"),
        format!(
            "#[total]\npub fn d() -> u32 ensures {{ {}true{} }} {{ 0 }}\n",
            "{".repeat(40),
            "}".repeat(40)
        ),
    )
    .unwrap();

    let out = Command::new(bin_path())
        .args(["scan", &dir.to_string_lossy(), "--format", "json"])
        .output()
        .expect("run adversarial scan");

    let _ = fs::remove_dir_all(&dir);
    assert!(out.status.success(), "scanner crashed on adversarial input");
    let json = String::from_utf8(out.stdout).unwrap();
    assert!(json.contains("\"tool\": \"rattle-guard\""));
}

#[test]
fn html_escapes_xss_payloads_and_includes_csp() {
    let dir = std::env::temp_dir().join("rattle_guard_xss_test");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).unwrap();
    let html_file = dir.join("out.html");

    fs::write(
        dir.join("src/lib.rt"),
        "pub fn x() { let y = unsafe { \"<script>alert('xss')</script>\" }; let _ = y; }\n",
    )
    .unwrap();

    let out = Command::new(bin_path())
        .args([
            "scan",
            &dir.to_string_lossy(),
            "--html",
            &html_file.to_string_lossy(),
            "--format",
            "json",
        ])
        .output()
        .expect("run xss scan");
    assert!(out.status.success());

    let html = fs::read_to_string(&html_file).expect("read html");
    let _ = fs::remove_dir_all(&dir);

    assert!(html.contains("Content-Security-Policy"));
    assert!(!html.contains("<script>alert('xss')</script>"));
    assert!(html.contains("&lt;script&gt;alert(&#39;xss&#39;)&lt;/script&gt;"));
}

#[test]
fn unicode_vacuous_and_contradictory_clauses_are_caught() {
    let dir = std::env::temp_dir().join("rattle_guard_unicode_test");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).unwrap();

    fs::write(
        dir.join("src/lib.rt"),
        "#[total]\npub fn a() -> u32\n    requires { ⊥ }\n    ensures { ⊤ }\n{ 0 }\n\n#[total]\npub fn b() -> u32\n    requires { 0 ≡ 1 }\n    ensures { () ≡ () }\n{ 0 }\n",
    )
    .unwrap();

    let out = Command::new(bin_path())
        .args(["scan", &dir.to_string_lossy(), "--format", "json"])
        .output()
        .expect("run unicode scan");

    let _ = fs::remove_dir_all(&dir);
    assert!(out.status.success());
    let json = String::from_utf8(out.stdout).unwrap();
    assert_eq!(
        json.matches("\"rule_id\": \"RG001\"").count(),
        2,
        "json: {json}"
    );
    assert_eq!(
        json.matches("\"rule_id\": \"RG002\"").count(),
        2,
        "json: {json}"
    );
}

#[test]
fn cli_exit_codes_and_subcommands() {
    assert!(Command::new(bin_path())
        .arg("rules")
        .output()
        .unwrap()
        .status
        .success());
    assert!(Command::new(bin_path())
        .arg("version")
        .output()
        .unwrap()
        .status
        .success());
    assert!(Command::new(bin_path())
        .arg("help")
        .output()
        .unwrap()
        .status
        .success());

    let svg = Command::new(bin_path())
        .args(["badge", "examples/verified_bytes", "--svg"])
        .output()
        .unwrap();
    assert!(svg.status.success());
    assert!(String::from_utf8(svg.stdout).unwrap().contains("<svg"));

    assert_eq!(
        Command::new(bin_path())
            .args(["scan", "does_not_exist_12345"])
            .output()
            .unwrap()
            .status
            .code(),
        Some(2)
    );
    // A second path is a slip, and must not take the place of the first.
    for command in ["scan", "init", "badge", "label", "deps", "says"] {
        let out = Command::new(bin_path())
            .args([command, "examples/verified_bytes", "does_not_exist_12345"])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2), "{command}");
        let said = String::from_utf8(out.stderr).unwrap();
        assert!(said.contains("expected one path"), "{command}: {said}");
    }
    assert_eq!(
        Command::new(bin_path())
            .args(["scan", "--bogus-flag"])
            .output()
            .unwrap()
            .status
            .code(),
        Some(2)
    );
    assert_eq!(
        Command::new(bin_path())
            .args(["scan", "examples/ai_cheated_crate", "--fail-on", "critical"])
            .output()
            .unwrap()
            .status
            .code(),
        Some(1)
    );
    assert_eq!(
        Command::new(bin_path())
            .args([
                "scan",
                "examples/verified_bytes",
                "--fail-on",
                "low",
                "--min-score",
                "100"
            ])
            .output()
            .unwrap()
            .status
            .code(),
        Some(0)
    );
}

#[test]
fn rg013_catches_vacuous_panics_only_if_and_ignores_real_predicates() {
    let dir = std::env::temp_dir().join("rattle_guard_rg013_test");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).unwrap();

    fs::write(
        dir.join("src/lib.rt"),
        r#"
#[total]
pub fn bad_panic(x: u32) -> u32
    ensures { result ≡ x }
    panics_only_if { true }
{
    x
}

#[total]
pub fn good_panic(x: u32) -> u32
    ensures { result ≡ x }
    panics_only_if { x == 0 }
{
    x
}
"#,
    )
    .unwrap();

    let out = Command::new(bin_path())
        .args(["scan", &dir.to_string_lossy(), "--format", "json"])
        .output()
        .unwrap();
    let _ = fs::remove_dir_all(&dir);
    assert!(out.status.success());
    let json = String::from_utf8(out.stdout).unwrap();
    assert_eq!(
        json.matches("\"rule_id\": \"RG013\"").count(),
        1,
        "expected exactly 1 RG013:\n{json}"
    );
}

#[test]
fn config_toml_ignores_paths_and_disables_rules() {
    let dir = std::env::temp_dir().join("rattle_guard_config_test");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("vendor")).unwrap();
    fs::create_dir_all(dir.join("src")).unwrap();

    fs::write(
        dir.join("rattle-guard.toml"),
        "ignore = [\"vendor/\"]\ndisable_rules = [\"RG010\"]\nmin_score = 90\n",
    )
    .unwrap();
    fs::write(
        dir.join("vendor/third_party.rt"),
        "extern \"C\" { fn f(); }\n",
    )
    .unwrap();
    fs::write(
        dir.join("src/lib.rt"),
        "pub fn clean(x: u32) -> u32\n    ensures { result ≡ x }\n{ x }\n",
    )
    .unwrap();

    let out = Command::new(bin_path())
        .args(["scan", &dir.to_string_lossy(), "--format", "json"])
        .output()
        .unwrap();
    let _ = fs::remove_dir_all(&dir);
    assert!(
        out.status.success(),
        "expected pass with config:\n{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let json = String::from_utf8(out.stdout).unwrap();
    assert!(
        !json.contains("\"rule_id\": \"RG004\""),
        "vendor should be ignored:\n{json}"
    );
    assert!(
        !json.contains("\"rule_id\": \"RG010\""),
        "RG010 should be disabled:\n{json}"
    );
    assert!(json.contains("\"trust_score\": 100"), "json: {json}");
}

#[test]
fn init_scaffolds_workflow_and_respects_force() {
    let dir = std::env::temp_dir().join("rattle_guard_init_test");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let first = Command::new(bin_path())
        .args(["init", &dir.to_string_lossy()])
        .output()
        .unwrap();
    assert!(first.status.success());

    let wf = dir.join(".github/workflows/rattle-guard.yml");
    assert!(wf.exists());
    let content = fs::read_to_string(&wf).unwrap();
    assert!(content.contains(concat!(
        "ProofGap/rattle-guard@v",
        env!("CARGO_PKG_VERSION")
    )));

    let second = Command::new(bin_path())
        .args(["init", &dir.to_string_lossy()])
        .output()
        .unwrap();
    assert_eq!(second.status.code(), Some(2));

    let third = Command::new(bin_path())
        .args(["init", &dir.to_string_lossy(), "--force"])
        .output()
        .unwrap();
    assert!(third.status.success());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn diff_mode_scans_only_changed_files() {
    let dir = std::env::temp_dir().join("rattle_guard_diff_test");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).unwrap();

    let git = |args: &[&str]| {
        let s = Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args(args)
            .status()
            .expect("run git");
        assert!(s.success(), "git {:?} failed", args);
    };

    git(&["init", "-b", "main"]);
    git(&["config", "user.email", "test@example.com"]);
    git(&["config", "user.name", "Test"]);

    fs::write(dir.join("src/old_bad.rt"), "extern \"C\" { fn old(); }\n").unwrap();
    git(&["add", "."]);
    git(&["commit", "-m", "base"]);

    git(&["checkout", "-b", "feat"]);
    fs::write(
        dir.join("src/new_clean.rt"),
        "#[total]\npub fn ok(x: u32) -> u32\n    ensures { result ≡ x }\n{ x }\n",
    )
    .unwrap();
    git(&["add", "."]);
    git(&["commit", "-m", "add clean"]);

    let out = Command::new(bin_path())
        .args([
            "scan",
            &dir.to_string_lossy(),
            "--diff",
            "main",
            "--format",
            "json",
            "--fail-on",
            "critical",
        ])
        .output()
        .unwrap();

    let _ = fs::remove_dir_all(&dir);
    assert!(
        out.status.success(),
        "diff mode should ignore untouched bad file:\n{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let json = String::from_utf8(out.stdout).unwrap();
    assert!(!json.contains("\"rule_id\": \"RG004\""), "json: {json}");
    assert!(json.contains("\"rt_files\": 1"), "json: {json}");
}

#[test]
fn disguised_tautologies_and_contradictions_are_caught() {
    let dir = std::env::temp_dir().join("rattle_guard_expr_test");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).unwrap();

    fs::write(
        dir.join("src/lib.rt"),
        r#"#[total]
pub fn t1(x: usize) -> usize
    ensures { x == x }
{ x }

#[total]
pub fn t2(x: usize) -> usize
    ensures { result == result }
{ x }

#[total]
pub fn t3(x: usize) -> usize
    ensures { 1 + 1 == 2 }
{ x }

#[total]
pub fn t4(flag: bool) -> bool
    ensures { flag || !flag }
{ flag }

#[total]
pub fn t5(x: usize) -> usize
    ensures { result > 0 || true }
{ x }

#[total]
pub fn t6(x: usize) -> usize
    ensures { false => result == 0 }
{ x }

#[total]
pub fn t7(a: usize) -> usize
    ensures { a <= a }
{ a }

#[total]
pub fn c1(x: usize) -> usize
    requires { x != x }
    ensures { result == x }
{ x }

#[total]
pub fn c2(x: usize) -> usize
    requires { x < x }
    ensures { result == x }
{ x }

#[total]
pub fn c3(x: usize) -> usize
    requires { 1 == 2 }
    ensures { result == x }
{ x }

#[total]
pub fn c4(flag: bool) -> bool
    requires { flag && !flag }
    ensures { result == flag }
{ flag }

#[total]
pub fn c5(x: usize) -> usize
    requires { x > 5 && x < 3 }
    ensures { result == x }
{ x }

#[total]
pub fn c6(x: u32) -> u32
    requires { x < 0 }
    ensures { result == x }
{ x }
"#,
    )
    .unwrap();

    let out = Command::new(bin_path())
        .args(["scan", &dir.to_string_lossy(), "--format", "json"])
        .output()
        .unwrap();
    let _ = fs::remove_dir_all(&dir);
    let json = String::from_utf8(out.stdout).unwrap();
    let rg001_hits = json.matches("\"rule_id\": \"RG001\"").count();
    let rg002_hits = json.matches("\"rule_id\": \"RG002\"").count();
    assert_eq!(rg001_hits, 7, "expected 7 RG001 hits, json: {json}");
    assert_eq!(rg002_hits, 6, "expected 6 RG002 hits, json: {json}");
}

#[test]
fn rg014_and_rg016_detect_disconnected_and_redundant_specs() {
    let dir = std::env::temp_dir().join("rattle_guard_rg014_rg016_test");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).unwrap();

    fs::write(
        dir.join("src/lib.rt"),
        r#"#[total]
pub fn disconnected(x: usize) -> usize
    ensures { x > 0 }
{ x }

#[total]
pub fn mutator(&mut self, x: usize) -> usize
    ensures { self.len == x }
{ x }

#[total]
pub fn red_usize(x: usize) -> usize
    ensures { result >= 0 }
{ x }

#[total]
pub fn red_u8(x: u8) -> u8
    ensures { result <= 255 }
{ x }

#[total]
pub fn solid(x: u8) -> u8
    ensures { result == x + 1 }
{ x + 1 }
"#,
    )
    .unwrap();

    let out = Command::new(bin_path())
        .args(["scan", &dir.to_string_lossy(), "--format", "json"])
        .output()
        .unwrap();
    let _ = fs::remove_dir_all(&dir);
    let json = String::from_utf8(out.stdout).unwrap();
    assert_eq!(
        json.matches("\"rule_id\": \"RG014\"").count(),
        1,
        "expected 1 RG014 hit (not mutator), json: {json}"
    );
    assert_eq!(
        json.matches("\"rule_id\": \"RG016\"").count(),
        2,
        "expected 2 RG016 hits, json: {json}"
    );
}

#[test]
fn rg015_flags_contract_regressions_in_diff_mode() {
    let dir = std::env::temp_dir().join("rattle_guard_rg015_test");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).unwrap();

    let git = |args: &[&str]| {
        let s = Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args(args)
            .status()
            .expect("run git");
        assert!(s.success(), "git {:?} failed", args);
    };

    git(&["init", "-b", "main"]);
    git(&["config", "user.email", "test@example.com"]);
    git(&["config", "user.name", "Test"]);

    fs::write(
        dir.join("src/lib.rt"),
        "#[total]\npub fn compute(x: u32) -> u32\n    ensures { result >= x && result <= 100 }\n{ x }\n",
    )
    .unwrap();
    git(&["add", "."]);
    git(&["commit", "-m", "base"]);

    git(&["checkout", "-b", "weaken"]);
    fs::write(
        dir.join("src/lib.rt"),
        "pub fn compute(x: u32) -> u32\n    requires { x < 10 }\n    ensures { result >= x }\n{ x }\n",
    )
    .unwrap();
    git(&["add", "."]);
    git(&["commit", "-m", "weaken contract"]);

    let out = Command::new(bin_path())
        .args([
            "scan",
            &dir.to_string_lossy(),
            "--diff",
            "main",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    let _ = fs::remove_dir_all(&dir);
    let json = String::from_utf8(out.stdout).unwrap();
    let rg015_hits = json.matches("\"rule_id\": \"RG015\"").count();
    assert_eq!(
        rg015_hits, 3,
        "expected 3 RG015 hits (total removed, conjunct dropped, requires added), json: {json}"
    );
}

/// A contract can lose its meaning while its own file stays the same.
#[test]
fn a_changed_definition_counts_as_a_changed_contract() {
    let dir = std::env::temp_dir().join("rattle_guard_specs_diff_test");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::create_dir_all(dir.join("specs")).unwrap();
    let git = |args: &[&str]| {
        let status = Command::new("git").arg("-C").arg(&dir).args(args).status();
        assert!(status.expect("run git").success(), "git {args:?} failed");
    };
    let spec = |body: &str| {
        let text = format!("pub IsDouble : ℕ → ℕ → Type 0\nIsDouble x y = {body}\n");
        fs::write(dir.join("specs/Lib.antt"), text).unwrap();
    };
    let run = |command: &str| {
        let out = Command::new(bin_path())
            .args([command, &dir.to_string_lossy(), "--diff", "main"])
            .args(["--format", "json"])
            .output()
            .unwrap();
        String::from_utf8(out.stdout).unwrap()
    };

    git(&["init", "-b", "main"]);
    git(&["config", "user.email", "test@example.com"]);
    git(&["config", "user.name", "Test"]);
    fs::write(
        dir.join("src/lib.rt"),
        "#[total]\npub fn double(x: u8) -> u16\n    ensures { specs.IsDouble x result }\n{ 2 * x as u16 }\n",
    )
    .unwrap();
    spec("y ≡ 2 * x");
    git(&["add", "."]);
    git(&["commit", "-m", "base"]);
    assert!(!run("scan").contains("RG015"));

    spec("x ≤ y");
    let scan = run("scan");
    assert!(scan.contains("\"rule_id\": \"RG015\""), "{scan}");
    let passes = run("passes");
    assert!(passes.contains("1, 3 or 65535"), "{passes}");

    // Without a base, the contract itself is at fault.
    spec("⊤");
    let all = Command::new(bin_path()).arg("scan").arg(&dir).output();
    let all = String::from_utf8(all.unwrap().stdout).unwrap();
    assert!(all.contains("since `specs.IsDouble` is `⊤`"), "{all}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn scans_bazelrc_files_for_rg003_and_skips_comments() {
    let dir = std::env::temp_dir().join("rattle_guard_bazelrc_rg003_test");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    fs::write(
        dir.join(".bazelrc"),
        "# build --unproved\nbuild --unproved\nbuild --output_groups=code\n",
    )
    .unwrap();
    fs::write(
        dir.join("ci.bazelrc"),
        "# build --output_groups=code\nbuild:ci --unproved # skip proof\n",
    )
    .unwrap();

    let out = Command::new(bin_path())
        .args(["scan", &dir.to_string_lossy(), "--format", "json"])
        .output()
        .expect("run bazelrc scan");
    let _ = fs::remove_dir_all(&dir);

    let json = String::from_utf8(out.stdout).unwrap();
    let rg003_hits = json.matches("\"rule_id\": \"RG003\"").count();
    assert_eq!(
        rg003_hits, 3,
        "expected 3 RG003 hits (2 in .bazelrc, 1 in ci.bazelrc; comments ignored), json: {json}"
    );
    assert!(
        json.contains("\"file\": \".bazelrc\""),
        "expected finding in .bazelrc, json: {json}"
    );
    assert!(
        json.contains("\"file\": \"ci.bazelrc\""),
        "expected finding in ci.bazelrc, json: {json}"
    );
}

/// Each of these names the version that it is for.
#[test]
fn every_file_has_the_same_version() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let version = env!("CARGO_PKG_VERSION");
    for (file, text) in [
        ("server.json", format!("\"version\": \"{version}\"")),
        (
            ".claude-plugin/plugin.json",
            format!("\"version\": \"{version}\""),
        ),
        (
            "editors/vscode/package.json",
            format!("\"version\": \"{version}\""),
        ),
        (
            "editors/zed/extension.toml",
            format!("version = \"{version}\""),
        ),
        ("site/engine.js", format!("TOOL_VERSION = \"{version}\"")),
        ("site/index.html", format!("v{version}")),
        ("docs/guide.md", format!("rattle-guard@v{version}")),
        ("CHANGELOG.md", format!("## [{version}]")),
    ] {
        // A published crate has only some of them.
        if let Ok(found) = fs::read_to_string(root.join(file)) {
            assert!(found.contains(&text), "{file} isn't for {version}");
        }
    }
}

#[test]
fn csv_format_outputs_header_and_quotes_special_chars() {
    let dir = std::env::temp_dir().join("rattle_guard_csv_format_test");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    // Use a comma in the filename (Windows forbids double quotes in paths)
    // and both a comma and double quotes in the snippet.
    let file_name = "a,b.bazelrc";
    fs::write(
        dir.join(file_name),
        "build --unproved --define=msg=\"hi,there\"\n",
    )
    .unwrap();

    let out = Command::new(bin_path())
        .args(["scan", &dir.to_string_lossy(), "--format", "csv"])
        .output()
        .expect("run csv scan");
    let _ = fs::remove_dir_all(&dir);

    let csv = String::from_utf8(out.stdout).unwrap();
    let mut lines = csv.lines();
    assert_eq!(
        lines.next(),
        Some("rule_id,severity,category,file,line,column,message,snippet")
    );
    let rows: Vec<&str> = lines.collect();
    assert!(
        !rows.is_empty(),
        "expected at least one CSV row, got:\n{csv}"
    );
    assert!(
        rows.iter().all(|row| row.contains("\"a,b.bazelrc\"")),
        "expected RFC 4180-quoted filename in every row, got:\n{csv}"
    );
    assert!(
        rows.iter()
            .any(|row| row.contains("\"build --unproved --define=msg=\"\"hi,there\"\"\"")),
        "expected RFC 4180-quoted snippet with commas and quotes, got:\n{csv}"
    );
}

#[test]
fn csv_output_neutralizes_formulas_and_hidden_text() {
    let dir = std::env::temp_dir().join(format!("rg_csv_safe_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    fs::write(
        dir.join("=1+2.rt"),
        "pub fn f() -> bool {\n    // \u{202E}hidden\n    true\n}\n",
    )
    .unwrap();

    let out = Command::new(bin_path())
        .args(["scan", &dir.to_string_lossy(), "--format", "csv"])
        .output()
        .expect("run csv scan");
    let _ = fs::remove_dir_all(&dir);

    let csv = String::from_utf8(out.stdout).unwrap();
    let rows: Vec<&str> = csv.lines().skip(1).collect();
    assert!(
        !rows.is_empty(),
        "expected at least one CSV row for =1+2.rt, got:\n{csv}"
    );
    assert!(
        rows.iter().all(|row| row.contains(",'=1+2.rt,")),
        "expected formula-prefixed filename to be neutralized with leading quote, got:\n{csv}"
    );
    assert!(
        !csv.contains('\u{202E}'),
        "expected hidden bidi control character to be escaped via visible(), got:\n{csv}"
    );
    assert!(
        csv.contains("\\u{202e}"),
        "expected escaped bidi mark in CSV output, got:\n{csv}"
    );
}
