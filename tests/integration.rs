use std::fs;
use std::path::Path;
use std::process::Command;

fn bin_path() -> String {
    env!("CARGO_BIN_EXE_rattle-guard").to_string()
}

#[test]
fn verified_vec_scores_a_plus_with_no_findings() {
    let out = Command::new(bin_path())
        .args([
            "scan",
            "examples/verified_vec",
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
        json.contains("\"tcb_status\": \"VERIFIED_CLEAN\""),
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
        "RG011", "RG012",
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
        .args(["badge", "examples/verified_vec"])
        .output()
        .expect("run badge");
    assert!(badge_out.status.success());
    let badge = String::from_utf8(badge_out.stdout).unwrap();
    assert!(badge.contains("100/100"));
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

    // File-level #![total], pub(crate) fn, and named `requires` clause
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

    // `admit` used as an identifier (must NOT fire RG006)
    fs::write(
        dir.join("proofs/kernel.antt"),
        r#"
AfterRequest pins state trace (KernelReq.receive call admit is_released) Then =
  trivial
"#,
    )
    .unwrap();

    // Test target with proved = False (downgraded to RG012 Info, NOT RG003 Critical)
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
        json.contains("\"tcb_status\": \"VERIFIED_CLEAN\""),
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
