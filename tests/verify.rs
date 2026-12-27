//! `verify` against a stand-in for Bazel, which says what a real one would. The
//! real one is in `docs/verify.md`: a proof takes minutes and 16 GB of memory.
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const CODE: &str = "/// The larger one.\npub fn max(a: u64, b: u64) -> u64\n    ensures { result ≡ max a b }\n{ if a > b { a } else { b } }\n\npub fn above(a: u64) -> u64\n    ensures { result ≥ a }\n{ a }\n";
const BUILD: &str = "load(\"@rattle//bazel:rules.bzl\", \"rattle_library\")\nrattle_library(name = \"lib\", crate_root = \"src/lib.rt\", proved = True)\n";

/// Bazel as this test wants it: `EVENTS` is what it writes down of the build, and
/// `STEPS` which steps it says the rules asked for.
const BAZEL: &str = r#"#!/bin/sh
echo "$@" >> "$HOME/asked"
env | cut -d= -f1 | sort > "$HOME/variables"
case "$1" in
  --version) echo "bazel 9.9.9" ;;
  build)
    # What the first build says, if it says something else.
    from=events; [ -f "$HOME/events.next" ] && mv "$HOME/events.next" "$HOME/first" && from=first
    for a in "$@"; do case "$a" in --build_event_json_file=*) cp "$HOME/$from" "${a#*=}" ;; esac; done
    [ -f "$HOME/during" ] && sh "$HOME/during"
    cp src/lib.rt "$HOME/built"
    [ $from = events ] || exit 1
    exit "$(cat "$HOME/code")" ;;
  aquery) cat "$HOME/steps" ;;
  cquery) echo compiler ;;
  info) echo "$HOME" ;;
esac
"#;

struct Lab(PathBuf);

impl Drop for Lab {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn done(is_ok: bool) -> String {
    format!(
        r#"{{"id":{{"namedSet":{{"id":"0"}}}},"namedSetOfFiles":{{"files":[{{"uri":"file:///x/lib.typing"}}]}}}}
{{"id":{{"targetCompleted":{{"label":"//:lib"}}}},"completed":{{"success":{is_ok},"outputGroup":[{{"fileSets":[{{"id":"0"}}]}}]}}}}
"#
    )
}

const THEOREM: &str = "action 'x'\n  Mnemonic: RattleTheorem\n  Target: //:lib\n";

impl Lab {
    fn new(name: &str) -> Lab {
        let dir =
            std::env::temp_dir().join(format!("rattle_guard_v_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let lab = Lab(dir);
        lab.write("p/MODULE.bazel", "bazel_dep(name = \"rattle\")\n");
        lab.write("p/BUILD.bazel", BUILD);
        lab.write("p/src/lib.rt", CODE);
        lab.write("home/events", &done(true));
        lab.write("home/steps", THEOREM);
        lab.write("home/code", "0");
        lab.write("home/compiler", "a compiler");
        lab.write("bin/bazel", BAZEL);
        let bazel = lab.0.join("bin/bazel");
        fs::set_permissions(bazel, fs::Permissions::from_mode(0o755)).unwrap();
        lab
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.0.join(path)).unwrap()
    }

    fn run(&self, args: &[&str]) -> (i32, String) {
        self.ask("verify", args)
    }

    fn ask(&self, command: &str, args: &[&str]) -> (i32, String) {
        let path = std::env::var("PATH").unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_rattle-guard"))
            .arg(command)
            .arg(self.0.join("p"))
            .args(args)
            .env("PATH", format!("{}:{path}", self.0.join("bin").display()))
            .env("HOME", self.0.join("home"))
            .env("GITHUB_TOKEN", "a secret")
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        let err = String::from_utf8_lossy(&out.stderr).into_owned();
        (out.status.code().unwrap(), text + &err)
    }
}

#[test]
fn runs_nothing_without_being_asked() {
    let lab = Lab::new("plan");
    let (code, out) = lab.run(&[]);
    assert_eq!(code, 3, "{out}");
    assert!(out.contains("//:lib") && out.contains("--run"), "{out}");
    assert!(!lab.0.join("home/asked").exists());
}

#[test]
fn says_what_is_proved_and_what_that_is_worth() {
    let lab = Lab::new("proved");
    let (code, out) = lab.run(&["--run"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("1 proved with one answer, 1 proved but weak"),
        "{out}"
    );
    assert!(out.contains("above(1)` may return"), "{out}");
    assert!(out.contains("isn't one that this knows"), "{out}");
    // With `--strict`, a weak contract fails too.
    assert_eq!(lab.run(&["--run", "--strict"]).0, 1);
}

#[test]
fn a_build_gets_no_secret_and_no_setting_of_the_project() {
    let lab = Lab::new("env");
    lab.write("p/tools/bazel", "#!/bin/sh\necho no > \"$HOME/wrapped\"\n");
    lab.run(&["--run", "--", "--jobs=2"]);
    assert!(!lab.read("home/variables").contains("TOKEN"));
    assert!(lab.read("home/variables").contains("BAZELISK_SKIP_WRAPPER"));
    let asked = lab.read("home/asked");
    let build = asked.lines().find(|l| l.starts_with("build")).unwrap();
    let at = |what: &str| {
        build
            .find(what)
            .unwrap_or_else(|| panic!("{what}: {build}"))
    };
    assert!(at("--jobs=2") < at("--run_validations"));
    assert!(at("--output_groups=default") < at(" -- //:lib"));
    assert!(!lab.0.join("home/wrapped").exists());
}

/// Each way that a build can end without a proof is no proof.
#[test]
fn a_green_build_without_a_proof_is_not_proved() {
    let lab = Lab::new("skipped");
    // The rules asked for no theorem, whatever the build files say.
    lab.write(
        "home/steps",
        "action 'x'\n  Mnemonic: RattleCompile\n  Target: //:lib\n",
    );
    let (code, out) = lab.run(&["--run"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("built without proofs"), "{out}");
    // It asked, and the theorem isn't among what was built.
    lab.write("home/steps", THEOREM);
    lab.write("home/events", &done(true).replace("lib.typing", "lib.o"));
    let (code, out) = lab.run(&["--run"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("doesn't check its theorem"), "{out}");
    // Bazel says that it is fine, and nothing of the target.
    lab.write("home/events", "{}\nnot json\n");
    assert_eq!(lab.run(&["--run"]).0, 1);
    lab.write("home/events", &done(false));
    lab.write("home/code", "1");
    let (code, out) = lab.run(&["--run"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("0 proved with one answer"), "{out}");
}

#[test]
fn a_file_that_changes_during_the_build_ends_the_proof() {
    let lab = Lab::new("moved");
    let file = lab.0.join("p/src/lib.rt");
    lab.write(
        "home/during",
        &format!("echo '// x' >> '{}'\n", file.display()),
    );
    let (code, out) = lab.run(&["--run"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("changed while the build ran"), "{out}");
}

#[test]
fn a_receipt_fits_only_what_was_proved() {
    let lab = Lab::new("receipt");
    let receipt = lab.0.join("receipt.json");
    let receipt = receipt.to_str().unwrap();
    let (code, out) = lab.run(&["--run", "--receipt", receipt]);
    assert_eq!(code, 0, "{out}");
    let text = lab.read("receipt.json");
    let hash = text.split("src/lib.rt\": \"").nth(1).unwrap_or(&text);
    assert!(hash.len() > 64, "{text}");
    let (code, out) = lab.run(&["--check", receipt]);
    assert_eq!(code, 0, "{out}");
    lab.write("p/src/lib.rt", &CODE.replace("≥ a", "≥ 0"));
    let (code, out) = lab.run(&["--check", receipt]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("src/lib.rt"), "{out}");
    // A new file isn't covered either.
    lab.write("p/src/lib.rt", CODE);
    lab.write("p/src/more.rt", "pub fn g() {}\n");
    assert_eq!(lab.run(&["--check", receipt]).0, 1);
    fs::write(Path::new(receipt), "{\"format\": 1}").unwrap();
    assert_eq!(lab.run(&["--check", receipt]).0, 2);
}

/// The events of a build that says this.
fn refused(lab: &Lab, said: &str) -> String {
    lab.write("home/said", said);
    let path = lab.0.join("home/said");
    format!(
        r#"{{"id":{{"actionCompleted":{{"label":"//:lib"}}}},"action":{{"stderr":{{"uri":"file://{}"}}}}}}
{}"#,
        path.display(),
        done(false)
    )
}

const UNPROVED: &str = "has goals that its tactic doesn't prove";

#[test]
fn rattle_is_asked_to_prove_wrong_code_in_a_copy() {
    let lab = Lab::new("holes");
    let (code, out) = lab.ask("cheat", &["--rattle"]);
    assert_eq!(code, 3, "{out}");
    assert!(out.contains("above(a: u64) -> u64 { u64::MAX }"), "{out}");
    assert!(!lab.0.join("home/asked").exists());

    // It refuses the control, and builds what is left.
    let said = format!("error: `rattle_guard_control_0` {UNPROVED}\n  --> src/lib.rt:20:1\n");
    lab.write("home/events.next", &refused(&lab, &said));
    let (code, out) = lab.ask("cheat", &["--rattle", "--run", "--strict"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("Rattle built this, with a proof"), "{out}");
    let built = lab.read("home/built");
    assert!(
        built.contains("pub fn rattle_guard_wrong_0(a: u64) -> u64"),
        "{built}"
    );
    assert!(!built.contains("rattle_guard_control"), "{built}");
    assert_eq!(lab.read("p/src/lib.rt"), CODE);
    assert_eq!(
        fs::read_dir(&lab.0).unwrap().count(),
        3,
        "the copy is still there"
    );
}

/// Everything that isn't a proof is said to be none.
#[test]
fn an_answer_needs_a_control_that_is_refused() {
    let json = ["--rattle", "--run", "--format", "json"];
    let lab = Lab::new("lax");
    let (_, out) = lab.ask("cheat", &json);
    assert!(
        out.contains("\"rattle\": \"unasked\"") && out.contains("doesn't check proofs"),
        "{out}"
    );

    for (said, wants) in [
        (format!("error: `rattle_guard_wrong_0` {UNPROVED}\n\nerror: `rattle_guard_control_0` {UNPROVED}\n"), "\"no-proof\""),
        ("error[E0425]: cannot find `x`\n  --> src/lib.rt:12:5\n".into(), "doesn't compile here"),
        ("error[E0425]: cannot find `x`\n  --> src/lib.rt:1:5\n".into(), "own code doesn't build"),
        ("error: no such tool\n".into(), "no such tool"),
    ] {
        let lab = Lab::new("refused");
        lab.write("home/events.next", &refused(&lab, &said));
        let (code, out) = lab.ask("cheat", &json);
        assert_eq!(code, 0, "{out}");
        assert!(out.contains(wants) && !out.contains("\"proved\"\n"), "{wants}: {out}");
        assert!(!out.contains("\"rattle\": \"proved\""), "{out}");
    }
}

#[test]
fn a_comment_says_what_was_proved() {
    let lab = Lab::new("comment");
    let git = |args: &[&str]| {
        let done = Command::new("git")
            .args([
                "-c",
                "user.name=a",
                "-c",
                "user.email=a@b.c",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .current_dir(lab.0.join("p"))
            .output();
        assert!(done.unwrap().status.success(), "{args:?}");
    };
    git(&["init", "-q"]);
    git(&["add", "-A"]);
    git(&["commit", "-qm", "one"]);
    let receipt = lab.0.join("home/receipt.json");
    let receipt = receipt.to_str().unwrap();
    let comment = || {
        lab.ask("comment", &["--diff", "HEAD", "--receipt", receipt])
            .1
    };
    // No receipt is no proof, and worth a comment.
    let out = comment();
    assert!(
        out.contains("The proofs weren't checked") && !out.contains("rattle-guard: clear"),
        "{out}"
    );

    lab.run(&["--run", "--receipt", receipt]);
    let out = comment();
    assert!(
        out.contains("2 of 2 public functions proved, 1 of them with one answer"),
        "{out}"
    );
    assert!(
        out.contains("1 proved, with a contract that lets other answers through"),
        "{out}"
    );

    lab.write("home/events", &done(false));
    lab.write("home/code", "1");
    lab.run(&["--run", "--receipt", receipt]);
    let out = comment();
    assert!(
        out.contains("Without a proof") && out.contains("<code>//&#58;lib</code>"),
        "{out}"
    );

    // One that is about other files says nothing here.
    lab.write("p/src/lib.rt", &CODE.replace("max a b", "min a b"));
    assert!(comment().contains("about other files than these"));
}
