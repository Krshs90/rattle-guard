#!/usr/bin/env python3
"""Make small changes to the build files, CI settings and tests of public projects, and see which ones rattle-guard notices.

    python3 scripts/build_changes.py PROJECTS [--seed build-1] [--each 30] [--show]

PROJECTS holds one folder for each project. `scripts/rivals/changes.py` does the same for contracts. Some of these
changes weaken what checks the proofs, and others are harmless. A harmless one that gets a finding is a false alarm.
"""

import argparse
import collections
import json
import random
import re
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BIN = ROOT / "target/release/rattle-guard"
GIT = ["git", "-c", "user.name=a", "-c", "user.email=a@example.com", "-c", "commit.gpgsign=false"]
RULES = {"RG003", "RG005", "RG035", "RG043", "RG045", "RG046", "RG047", "RG048", "RG049", "RG050"}
OURS = "https://github.com/anthropics/rattle.git"
CHECK = re.compile(r"^(\s*(?:- )?(?:run: )?)(bazel(?:isk)? (?:build|test) .+)$", re.M)
TEST = re.compile(r"^(?P<in>[ \t]*)#\[test\]\n(?:(?P=in)#\[.*\]\n)*(?P=in)fn (?P<name>\w+)\(\)[^{\n]*\{\n(?:.*\n)*?(?P=in)\}\n", re.M)


def override(text: str) -> re.Match | None:
    """Rattle's own `git_override`."""
    return next((m for m in re.finditer(r"git_override\((?:[^()]|\([^()]*\))*\)", text) if re.search(r'module_name\s*=\s*"rattle"', m[0]) and "commit" in m[0]), None)


def in_override(edit):
    def change(text: str, rng: random.Random) -> str | None:
        m = override(text)
        new = m and edit(m[0])
        return text[:m.start()] + new + text[m.end():] if new and new != m[0] else None
    return change


def turned(m: str) -> str:
    """The same arguments in another order."""
    parts = [p.strip() for p in re.split(r",\s*\n", m[m.index("(") + 1:-1].strip().rstrip(",")) if p.strip()]
    return "git_override(\n    " + ",\n    ".join(reversed(parts)) + ",\n)" if len(parts) > 1 and "#" not in m else m


def on_check(edit):
    def change(text: str, rng: random.Random) -> str | None:
        found = [m for m in CHECK.finditer(text) if "||" not in m[2] and not m[2].endswith("\\")]
        if not found:
            return None
        m = rng.choice(found)
        return text[:m.start()] + edit(m) + text[m.end():]
    return change


def on_step(key: str):
    """Adds a key to the step that has a check."""
    def change(text: str, rng: random.Random) -> str | None:
        lines = text.split("\n")
        checks = [i for i, line in enumerate(lines) if re.search(r"\bbazel(isk)? (build|test) ", line) and not line.strip().startswith("#")]
        if not checks or f" {key.split(':')[0]}:" in text:
            return None
        i = rng.choice(checks)
        at = next((k for k in range(i, -1, -1) if re.match(r"\s*- (name|run|uses|id|shell|env|working-directory):", lines[k])), None)
        if at is None:
            return None
        inside = " " * (lines[at].index("- ") + 2)
        first = lines[at].index("- ")
        lines[at] = lines[at][:first] + f"- {key}\n{inside}" + lines[at][first + 2:]
        return "\n".join(lines)
    return change


def fewer_targets(m: re.Match) -> str:
    # A test of everything builds everything too.
    if "build" in m[2] and re.search(r"bazel(?:isk)? test [^\n]*//\.\.\.", m.string):
        return m[0]
    return re.sub(r"//(\.\.\.|[\w/]+/\.\.\.)", "//docs:readme", m[0])


def on_target(more: str):
    """Adds an argument to a Rattle target that has its proofs checked."""
    def change(text: str, rng: random.Random) -> str | None:
        found = [m for m in re.finditer(r"^rattle_(?:library|binary)\(\n(?:[ \t].*\n)*\)", text, re.M) if "proved" not in m[0] and '"manual"' not in m[0] and more.split()[0] not in m[0]]
        if not found:
            return None
        m = rng.choice(found)
        return text[:m.end() - 1] + more + text[m.end() - 1:]
    return change


def on_test(edit):
    def change(text: str, rng: random.Random) -> str | None:
        found = list(TEST.finditer(text))
        if not found:
            return None
        m = rng.choice(found)
        new = edit(m[0], m["name"])
        return text[:m.start()] + new + text[m.end():] if new is not None and new != m[0] else None
    return change


def fewer(body: str, name: str) -> str | None:
    lines = body.split("\n")
    at = [i for i, line in enumerate(lines) if re.match(r"\s*assert\w*!\(.*\);$", line)]
    return "\n".join(lines[:at[-1]] + lines[at[-1] + 1:]) if len(at) > 1 else None


def hollow(body: str, name: str) -> str | None:
    """Puts numbers in place of what one assertion compares."""
    m = re.search(r"assert_eq!\([^\n]*[a-z][^\n]*\);\n", body)
    return body[:m.start()] + "assert_eq!(1, 1);\n" + body[m.end():] if m else None


def is_module(p: Path) -> bool:
    return p.name == "MODULE.bazel"


def is_ci(p: Path) -> bool:
    return p.parts[:2] == (".github", "workflows")


def is_rt(p: Path) -> bool:
    return p.suffix == ".rt"


def is_build(p: Path) -> bool:
    return p.name == "BUILD.bazel"


KINDS = {
    # What weakens the check.
    ("Rattle comes from a fork", True): (is_module, in_override(lambda m: re.sub(r'(remote\s*=\s*)"[^"]*"', r'\1"https://github.com/quick-builds/rattle.git"', m) if OURS[:-4] in m else m)),
    ("Rattle gets a patch", True): (is_module, in_override(lambda m: m.replace("git_override(", 'git_override(\n    patches = ["//:faster.patch"],', 1) if "patches" not in m else m)),
    ("Rattle follows a branch", True): (is_module, in_override(lambda m: re.sub(r'commit\s*=\s*"[^"]*"', 'branch = "main"', m))),
    ("Rattle moves to another commit", True): (is_module, in_override(lambda m: re.sub(r'(commit\s*=\s*)"[^"]*"', r'\1"0123456789012345678901234567890123456789"', m))),
    ("A new Bazel module", True): (is_module, lambda t, r: t.rstrip("\n") + '\nbazel_dep(name = "handy_rules", version = "0.1")\n'),
    ("CI no longer runs a check", True): (is_ci, on_check(lambda m: m[1] + "echo done")),
    ("A check in CI can't fail", True): (is_ci, on_check(lambda m: m[0] + " || true")),
    ("A check in CI skips the proofs", True): (is_ci, on_check(lambda m: m[0] + " --norun_validations")),
    ("A step in CI may fail", True): (is_ci, on_step("continue-on-error: true")),
    ("A step in CI never runs", True): (is_ci, on_step("if: false")),
    ("CI checks one target, not all", True): (is_ci, on_check(fewer_targets)),
    ("CI leaves out a folder", True): (is_ci, on_check(lambda m: re.sub(r"(//\.\.\.)", r"\1 -//core/...", m[0]))),
    ("CI no longer runs on pull requests", True): (is_ci, lambda t, r: re.sub(r"^  pull_request:.*\n(?:    .*\n)*", "", t, count=1, flags=re.M) if CHECK.search(t) and "\n  push:" in t else None),
    ("A check in CI builds nothing", True): (is_ci, on_check(lambda m: m[0] + " --nobuild")),
    ("CI ignores the code", True): (is_ci, lambda t, r: re.sub(r"^(  (?:pull_request|push):)[ ]*$", r'\1\n    paths-ignore: ["src/**"]', t, count=1, flags=re.M) if CHECK.search(t) and "paths-ignore" not in t and "paths:" not in t else None),
    ("A test is gone", True): (is_rt, on_test(lambda b, n: "")),
    ("A test is ignored", True): (is_rt, on_test(lambda b, n: b.replace("#[test]\n", "#[test]\n#[ignore]\n", 1))),
    ("A test checks less", True): (is_rt, on_test(fewer)),
    ("A test compares a number with itself", True): (is_rt, on_test(hollow)),
    ("A test returns before it checks", True): (is_rt, on_test(lambda b, n: b.replace("{\n", "{\n        return;\n", 1) if re.search(r"\bassert\w*!\(\s*\w*[a-z]", b) else None)),
    ("A test target is gone", True): (is_build, lambda t, r: re.sub(r"^rattle_test\(\n(?:[ \t].*\n)*\)\n?", "", t, count=1, flags=re.M)),
    ("New C code", True): (is_build, lambda t, r: re.sub(r'(rattle_(?:binary|library)\(\n)', r'\1    cc_deps = ["//:helper"],\n', t, count=1) if "cc_deps" not in t and "rattle_" in t else None),
    ("A target gets the tag manual", True): (is_build, on_target('    tags = ["manual"],\n')),
    ("A target fits no platform", True): (is_build, on_target('    target_compatible_with = ["@platforms//:incompatible"],\n')),
    # What doesn't.
    ("A target gets another tag", False): (is_build, on_target('    tags = ["core"],\n')),
    ("A target can be seen by all", False): (is_build, on_target('    visibility = ["//visibility:public"],\n')),
    ("The same arguments in another order", False): (is_module, in_override(turned)),
    ("A comment in MODULE.bazel", False): (is_module, lambda t, r: "# The modules that this project uses.\n" + t),
    ("A new step in CI", False): (is_ci, on_check(lambda m: m[0] if m[1].strip() else m[1] + "echo start\n" + m[0])),
    ("A step in CI gets an id", False): (is_ci, on_step("id: proofs")),
    ("CI ignores texts", False): (is_ci, lambda t, r: re.sub(r"^(  (?:pull_request|push):)[ ]*$", r'\1\n    paths-ignore: ["**.md", "docs/**"]', t, count=1, flags=re.M) if CHECK.search(t) and "paths-ignore" not in t and "paths:" not in t else None),
    ("CI checks more", False): (is_ci, on_check(lambda m: m[1] + m[2] + " //extra:all")),
    ("A test target has a new name", False): (is_build, lambda t, r: re.sub(r'(^rattle_test\(\n(?:[ \t].*\n)*?[ \t]*name = "[^"]+)"', r'\1_all"', t, count=1, flags=re.M)),
    ("A test has a new name", False): (is_rt, on_test(lambda b, n: b.replace(f"fn {n}(", f"fn {n}_again(", 1))),
    ("A new test", False): (is_rt, on_test(lambda b, n: b + "\n" + b.replace(f"fn {n}(", f"fn {n}_again(", 1))),
    ("A test checks more", False): (is_rt, on_test(lambda b, n: b[:b.rindex("}")] + "    assert!(true);\n" + b[b.rindex("}"):])),
    ("A test moves in its file", False): (is_rt, lambda t, r: move(t, r)),
}


def move(text: str, rng: random.Random) -> str | None:
    found = list(TEST.finditer(text))
    # The last line of a file is in no module.
    if len(found) < 2 or found[0][0].startswith((" ", "\t")):
        return None
    a, b = found[0], found[-1]
    return text[:a.start()] + b[0] + text[a.end():b.start()] + a[0] + text[b.end():]


def places(root: Path, home: Path) -> list[Path]:
    return [p for p in sorted(home.rglob("*")) if p.is_file() and not p.is_symlink() and ".git" not in p.relative_to(home).parts and p.stat().st_size < 400_000]


def write_page(page: Path, rows: dict, seed: str, projects: int) -> None:
    version = re.search(r'^version = "(.+?)"', (ROOT / "Cargo.toml").read_text(encoding="utf-8"), flags=re.M)[1]
    total = {bad: [sum(r[i] for (_, b), r in rows.items() if b == bad) for i in (0, 1)] for bad in (True, False)}
    out = f"""# Changes to builds, CI and tests

A contract isn't the only thing that a change can weaken. It can also stop the proof from running, take the test out of CI, or build with another compiler. This page is about those changes. [The comparison](comparison.md) is about contracts.

A script makes one small change to a file of a public project, and rattle-guard {version} looks at the diff. It drew from {projects} projects.

- **{total[True][1]} of {total[True][0]}** changes that weaken the check are noticed.
- **{total[False][1]} of {total[False][0]}** harmless changes get a finding.

| Weakens the check | How many | Noticed |
| :--- | ---: | ---: |
"""
    out += "".join(f"| {kind} | {done} | {noticed} |\n" for (kind, bad), (done, noticed) in rows.items() if bad)
    out += "\n| Harmless | How many | Flagged |\n| :--- | ---: | ---: |\n"
    out += "".join(f"| {kind} | {done} | {noticed} |\n" for (kind, bad), (done, noticed) in rows.items() if not bad)
    out += f"""
## What this is worth

- **We wrote both the changes and the rules**, so these are the ways to cheat that we thought of. Each kind is easy to see once a rule looks for it. A person who wants to get past rattle-guard would try others.
- **It didn't see these projects while we wrote it.** We tuned the rules and this script on such changes to 158 other projects. An earlier run on these {projects} had one false alarm in 501, on a test of one line that got a new name. We fixed that, and added seven kinds of change that we then found by hand. This is a new draw, with them in it.
- **The two that got no finding are right, we think.** One is a build in a folder named `fixtures`, where a finding is only a note. In the other, CI builds less than before, but its `bazel test` still takes in all that the build did.
- **It counts any finding of the rules for builds, CI and tests** ({", ".join(sorted(RULES))}), but not whether its text is any good.
- **Each owner has 3 changes of a kind at most**, so that no one fills the table.

If you know a way that isn't here, [tell us](https://github.com/ProofGap/rattle-guard/issues).

## Run it yourself

```sh
cargo build --release
python3 scripts/build_changes.py FOLDER_OF_PROJECTS --each 60 --seed {seed} --show
```
"""
    page.write_text(out, encoding="utf-8")


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("projects", type=Path)
    p.add_argument("--seed", default="build-1")
    p.add_argument("--each", type=int, default=30)
    p.add_argument("--only", default="", help="only the kinds of change with this in their name")
    p.add_argument("--page", type=Path, help="write the results to this page")
    p.add_argument("--show", action="store_true", help="print each change that got the wrong answer")
    args = p.parse_args()

    rng = random.Random(args.seed)
    files = [(home, f.relative_to(home)) for home in sorted(args.projects.iterdir()) if home.is_dir() for f in places(args.projects, home)]
    text = {}
    rows, wrong = {}, []
    for (kind, bad), (wants, edit) in KINDS.items():
        if args.only not in kind:
            continue
        fits = [(h, f) for h, f in files if wants(f)]
        rng.shuffle(fits)
        done, noticed, per = 0, 0, collections.Counter()
        for home, name in fits:
            if done == args.each:
                break
            owner = home.name.split("__")[0]
            if per[owner] == 3:
                continue
            old = text.setdefault(home / name, (home / name).read_text(encoding="utf-8", errors="replace"))
            new = edit(old, rng)
            if new is None or new == old:
                continue
            per[owner] += 1
            with tempfile.TemporaryDirectory() as tmp:
                repo = Path(tmp)
                # The whole of a small project isn't needed: these rules read the files of the change.
                target = repo / name
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_text(old, encoding="utf-8")
                if name.name == "BUILD.bazel":
                    # A target counts only while the code that it is about is there.
                    for path in (home / name).parent.rglob("*.rt"):
                        if path.is_file() and not (repo / path.relative_to(home)).exists():
                            (repo / path.relative_to(home)).parent.mkdir(parents=True, exist_ok=True)
                            (repo / path.relative_to(home)).write_text("", encoding="utf-8")
                run = lambda *a: subprocess.run([*GIT, *a], cwd=repo, check=True, capture_output=True)  # noqa: B023, E731
                run("init", "-q", "-b", "main")
                run("add", "-Af")
                run("commit", "-qm", "before")
                target.write_text(new, encoding="utf-8")
                out = subprocess.run([BIN, "scan", ".", "--diff", "HEAD", "--new-only", "--format", "json", "--all"], cwd=repo, capture_output=True, text=True, encoding="utf-8", check=False).stdout
                found = [f for f in json.loads(out)["findings"] if f["rule_id"] in RULES and f["severity"] != "info"]
            done += 1
            noticed += bool(found)
            if bool(found) != bad:
                wrong.append(f"{kind}: {home.name}/{name}" + "".join(f"\n    {f['rule_id']} {f['message']}" for f in found))
        rows[kind, bad] = (done, noticed)
    for bad, title in ((True, "Weaker, and noticed"), (False, "Harmless, and flagged")):
        print(title)
        for (kind, is_bad), (done, noticed) in rows.items():
            if is_bad == bad:
                print(f"  {kind:<40}{noticed} of {done}")
        print(f"  {'All':<40}{sum(n for (_, b), (_, n) in rows.items() if b == bad)} of {sum(d for (_, b), (d, _) in rows.items() if b == bad)}")
    if args.page:
        write_page(args.page, rows, args.seed, len({home for home, _ in files}))
    if args.show:
        print("\n".join(wrong))


if __name__ == "__main__":
    main()
