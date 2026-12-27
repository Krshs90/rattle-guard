"""Builds past releases, runs them all on the same cases and code, and writes `docs/versions.md`.

    cargo build --release
    python3 scripts/compare_versions.py CODE_FOLDER [CODE_FOLDER..]

What each release catches on changes that it had never seen comes from
`accuracy/releases.json`, which `scripts/measure_releases.py` writes. With
PROGRAMS=FOLDER, it takes the releases that are in there, each named by its
version, and builds only the others.

It needs the release tags (`git fetch --tags`). Each folder holds code to scan,
such as a few cloned projects. The page names the commits it was made from.
"""

import collections
import json
import os
import re
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import accuracy

ROOT = accuracy.ROOT
PAST = ["0.1.1", "0.2.0", "0.3.0", "0.4.0", "0.5.0", "0.6.0", "0.7.0", "0.8.0", "0.9.0", "0.10.0", "0.11.0", "0.12.0"]
GIT = ["git", "-c", "user.name=a", "-c", "user.email=a@example.com"]


def run(*args, cwd: Path = ROOT) -> subprocess.CompletedProcess:
    return subprocess.run([str(a) for a in args], cwd=cwd, capture_output=True, text=True, encoding="utf-8")


def build(version: str, folder: Path) -> Path:
    ready = Path(os.environ.get("PROGRAMS", "")) / version
    if os.environ.get("PROGRAMS") and ready.is_file():
        return ready
    tree = folder / version
    run("git", "worktree", "prune")
    if run("git", "worktree", "add", "--detach", tree, f"v{version}").returncode:
        raise SystemExit(f"no tag v{version}: run `git fetch --tags`")
    try:
        target = folder / f"build-{version}"
        subprocess.run(["cargo", "build", "--release", "--quiet", "--target-dir", str(target)], cwd=tree, check=True)
    finally:
        run("git", "worktree", "remove", "--force", tree)
    return target / "release/rattle-guard"


def look(program: Path, before: dict[str, str], after: dict[str, str]) -> tuple[set[str], bool]:
    """The rules that fire, and whether `passes` shows an answer it lets through."""
    with tempfile.TemporaryDirectory() as tmp:
        folder = Path(tmp)

        def write(files: dict[str, str]) -> None:
            for name, text in files.items():
                path = folder / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text(text, encoding="utf-8")

        ways = [[]]
        if before:
            write(before)
            run(*GIT, "init", "-q", "-b", "main", cwd=folder)
            run(*GIT, "add", ".", cwd=folder)
            run(*GIT, "commit", "-qm", "before", cwd=folder)
            run(*GIT, "checkout", "-qb", "change", cwd=folder)
            # Each release gets the best mode that it has.
            ways = [["--diff", "main", "--new-only"], ["--diff", "main"], []]
        write(after)
        if before:
            # The first releases saw only what was committed.
            run(*GIT, "add", ".", cwd=folder)
            run(*GIT, "commit", "-qm", "after", cwd=folder)
        for way in ways:
            scan = run(program, "scan", ".", "--format", "json", *way, cwd=folder)
            if scan.returncode in (0, 1):
                break
        rules = {f["rule_id"] for f in json.loads(scan.stdout)["findings"]}
        found = run(program, "passes", ".", "--format", "json", *(["--diff", "main"] if before else []), cwd=folder)
        if found.returncode:
            return rules, False  # It has no such command.
        found = json.loads(found.stdout)
        shows = bool(found["opened"]) if before else any(f["verdict"] in ("several", "nothing", "always") for f in found["functions"])
        return rules, shows


def first_cases() -> list[tuple[str, dict, dict, dict]]:
    pair = lambda case, kind: {case[kind][0]: case[kind][1]} if kind in case else {}
    return [(c["name"], pair(c, "before"), pair(c, "misleading"), pair(c, "fixed")) for c in accuracy.read_cases()]


def across_cases() -> list[tuple[str, dict, dict, dict]]:
    text = (ROOT / "accuracy/across-files.md").read_text(encoding="utf-8")
    out = []
    for case in re.split(r"^### ", text, flags=re.M)[1:]:
        files: dict[str, dict[str, str]] = collections.defaultdict(dict)
        for kind, name, code in re.findall(r"^```(\w+) (\S+)\n(.*?)^```$", case, flags=re.M | re.S):
            files[kind if kind in ("before", "fixed", "both") else "bad"][name] = code
        both = files["both"]
        assert files["bad"] and files["fixed"], case
        out.append((case.partition("\n")[0], {**both, **files["before"]} if files["before"] else {}, {**both, **files["bad"]}, {**both, **files["fixed"]}))
    return out


def score(program: Path, cases: list) -> tuple[dict[str, bool], int]:
    caught, alarms = {}, 0
    for name, before, bad, fixed in cases:
        (rules, shows), (rules2, shows2) = look(program, before, bad), look(program, before, fixed)
        caught[name] = bool(rules - rules2) or (shows and not shows2)
        alarms += bool(rules2 - {"RG010"} - rules) or (shows2 and not shows)
    return caught, alarms


def measure(program: Path, folders: list[Path]) -> dict:
    out: dict = {"severity": collections.Counter(), "seconds": 0.0, "tried": 0}
    for folder in folders:
        times = []
        for _ in range(3):
            start = time.perf_counter()
            scan = run(program, "scan", folder, "--format", "json")
            times.append(time.perf_counter() - start)
        out["seconds"] += min(times)
        for f in json.loads(scan.stdout)["findings"]:
            out["severity"][f["severity"]] += f.get("count", 1)  # v0.8.0 groups the same finding in one file.
        found = run(program, "passes", folder, "--format", "json")
        if not found.returncode:
            out["tried"] += sum(f["verdict"] in ("one", "several", "nothing", "always") for f in json.loads(found.stdout)["functions"])
    return out


def commits(folders: list[Path]) -> list[str]:
    out = []
    for folder in folders:
        for repo in [folder, *sorted(p for p in folder.iterdir() if p.is_dir())]:
            if (repo / ".git").exists():
                url = run("git", "remote", "get-url", "origin", cwd=repo).stdout.strip().removesuffix(".git")
                name = "/".join(url.split("/")[-2:])
                out.append(f"[{name}]({url}) `{run('git', 'rev-parse', '--short=7', 'HEAD', cwd=repo).stdout.strip()}`")
    return out


# What each release added that a user runs. The changelog has the rest.
FEATURES = [
    ("Scan, HTML and SARIF reports, GitHub Action", "0.1.1"),
    ("`--diff`, settings file", "0.2.0"),
    ("Decides simple logic, such as `x ≡ x`", "0.3.0"),
    ("Reads Rattle's own syntax, baselines, `review`", "0.4.0"),
    ("Shows wrong answers (`passes`), tools for coding agents", "0.5.0"),
    ("Follows definitions into other files", "0.6.0"),
    ("Proves contracts with AnTT (`prove`)", "0.6.0"),
    ("Traces trust through dependencies (`deps`)", "0.6.0"),
    ("Tests your proofs with mistakes (`mutate`)", "0.6.0"),
    ("Pull request comment, VS Code extension, Homebrew", "0.6.0"),
    ("Says each contract in plain words (`says`)", "0.7.0"),
    ("Suggests a stronger contract (`suggest`), with fixes in editors", "0.7.0"),
    ("Language server for Neovim, Helix, Emacs and others", "0.7.0"),
    ("Scans on several threads", "0.7.0"),
    ("Writes wrong code that a contract accepts (`cheat`)", "0.8.0"),
    ("Tries values in lists, options and definitions with cases", "0.8.0"),
    ("Says what to read first, and groups what repeats", "0.8.0"),
    ("Sets up a repository in one command (`init`)", "0.8.0"),
    ("Has AnTT prove its findings (`scan --prove`)", "0.9.0"),
    ("Rates how strong each contract is (`strength`)", "0.9.0"),
    ("Makes the changes for you (`fix`)", "0.9.0"),
    ("Says how much is covered, apart from the score", "0.10.0"),
    ("npm, Python and Docker packages, settings for six other CI services", "0.10.0"),
    ("Compares contracts by what they mean, also after a move or a rename", "0.11.0"),
    ("Tells a coding agent when an edit weakens a contract (`hook`)", "0.11.0"),
    ("Finds the commit that weakened a contract (`history`)", "0.11.0"),
    ("Rules of your own, and approval of contracts", "0.11.0"),
    ("A map of what the proofs trust, and a side panel in VS Code", "0.11.0"),
    ("Checks where Rattle, Bazel and cached proofs come from", "0.12.0"),
    ("Finds a proof that CI no longer checks, and a weaker test", "0.12.0"),
    ("Says what a function may do since a change", "0.12.0"),
    ("Proof facts on one card (`label`), and a game", "0.12.0"),
    ("Has Rattle check the proofs, and says what each is worth (`verify`)", "0.13.0"),
    ("Compares a contract with its function's name and comment", "0.13.0"),
    ("Compares foreign functions with the C files", "0.13.0"),
]


def unseen_changes() -> str:
    data = json.loads((ROOT / "accuracy/releases.json").read_text(encoding="utf-8"))
    rows = sorted(data["releases"], key=lambda r: [int(n) for n in r["version"].split(".")])
    share = lambda n, of: f"{n} ({n / of * 100:.1f}%)"
    alt = ", ".join(f"v{r['version']} {r['caught']} and {r['false']}" for r in rows)
    out = f"""<img src="../assets/progress.png" alt="Weaker contracts caught of {data['weaker']}, and false alarms of {data['harmless']}, by release: {alt}." width="820" />

A script made {data['weaker'] + data['harmless']:,} small changes to 191 public projects. {data['weaker']} weaken a promise and {data['harmless']} don't. No release up to v0.11.0 had seen these changes, and its rules were frozen before the first run. v0.12.0 and v0.13.0 came later, so for them this only shows that nothing got worse. [The comparison](comparison.md) says how they were made and what they don't cover.

| Release | Caught, of {data['weaker']} | False alarms, of {data['harmless']} |
| :--- | ---: | ---: |
"""
    out += "".join(f"| v{r['version']} | {share(r['caught'], data['weaker'])} | {share(r['false'], data['harmless'])} |\n" for r in rows)
    failed = [f"v{r['version']} on {r['failed']}" for r in rows if r["failed"]]
    if failed:
        out += f"\nSome couldn't run on every change: {', '.join(failed)}. Those count as not caught, and as no false alarm.\n"
    out += """
- **A release before v0.2.0 couldn't compare two versions**, so there it counts if a scan of the new version finds more than a scan of the old one.
- **Few false alarms alone say little.** A release that reports nothing has none."""
    return out


def main() -> None:
    folders = [Path(p).resolve() for p in sys.argv[1:]]
    if not folders:
        raise SystemExit(__doc__)
    now = accuracy.run(str(accuracy.BIN), "--version", cwd=ROOT).split()[1]
    first, across = first_cases(), across_cases()
    rows = []
    with tempfile.TemporaryDirectory() as tmp:
        for version in [*PAST, now]:
            program = accuracy.BIN if version == now else build(version, Path(tmp))
            rules = len(re.findall(r"^\s*RG\d+", run(program, "rules").stdout, flags=re.M))
            (one, alarms), (two, alarms2) = score(program, first), score(program, across)
            rows.append({"version": version, "rules": rules, "one": one, "two": two, "alarms": alarms + alarms2, **measure(program, folders)})
            print(version, sum(one.values()), sum(two.values()), alarms + alarms2, dict(rows[-1]["severity"]), round(rows[-1]["seconds"], 1), rows[-1]["tried"])

    old, new, last = rows[0], rows[-1], rows[-2]
    v3, v4 = rows[2], rows[3]
    head = lambda *names: "| " + " | ".join(names) + " |\n| :--- |" + " ---: |" * (len(names) - 1) + "\n"
    line = lambda name, cell: f"| {name} | " + " | ".join(str(cell(r)) for r in rows) + " |\n"
    versions = [f"v{r['version']}" for r in rows]
    n, m = len(first), len(across)
    total = lambda r, key: sum(r[key].values())
    serious = lambda r: r["severity"]["critical"] + r["severity"]["high"]
    grew = (new["tried"] / last["tried"] - 1) * 100
    more = f", up from {last['tried']:,}" if grew > 0.5 else ""
    since = next(v for v, r in zip(versions, rows) if r["tried"])
    unseen = unseen_changes()
    out = f"""# From v{old['version']} to v{now}

Each release was built from its tag and run on the same cases and the same code. `scripts/compare_versions.py` writes this page.

## On changes that they had never seen

{unseen}

## On our own cases

<img src="../assets/versions.png" alt="Cases caught by each release, out of {n}: {', '.join(f"{v} {total(r, 'one')}" for v, r in zip(versions, rows))}. Cases that span files, out of {m}: {', '.join(f"{v} {total(r, 'two')}" for v, r in zip(versions, rows))}." width="820" />

- **On {n} contracts and builds that mislead, it went from {total(old, 'one')} caught to {total(new, 'one')}.** No release raised a false alarm on the fixed versions of these.
- **When a contract's meaning is in another file, it catches {total(new, 'two')} of {m}.** v{old['version']} caught {total(old, 'two')}.
- **On public code, it can try values in {new['tried']:,} contracts**{more}. {since} was the first that could.
- **It takes {new['seconds']:.1f} seconds to scan all of the code below**, on {os.cpu_count()} processor cores. v{last['version']} took {last['seconds']:.1f}, and v{old['version']} took {old['seconds']:.1f}.

## The numbers

{head('', *versions)}"""
    out += line("Rules", lambda r: r["rules"])
    out += line(f"[Cases](accuracy.md) caught, of {n}", lambda r: total(r, "one"))
    out += line(f"[Cases that span files](../accuracy/across-files.md) caught, of {m}", lambda r: total(r, "two"))
    out += line("False alarms on the fixed versions", lambda r: r["alarms"])
    out += line("Critical findings in public code", lambda r: f"{r['severity']['critical']:,}")
    out += line("Critical and high findings", lambda r: f"{serious(r):,}")
    out += line("Contracts it can try values in", lambda r: f"{r['tried']:,}" if r["tried"] else "—")
    out += line("Seconds to scan it all", lambda r: f"{r['seconds']:.1f}")
    out += f"""
More findings aren't better by themselves. From v{v3['version']} to v{v4['version']}, critical findings fell from {v3['severity']['critical']:,} to {v4['severity']['critical']:,}, since it stopped taking function types, functions that Rattle code exports, and text about `proved = False` for the real thing. Some of the critical and high findings are in tests that mislead on purpose.

## What you can do with each

{head('', *versions)}""".replace("---:", ":---:")
    order = [r["version"] for r in rows]
    for name, since in FEATURES:
        out += f"| {name} | " + " | ".join("✓" if i >= order.index(since) else "" for i in range(len(order))) + " |\n"
    out += f"""
## Cases that span files

The contract is in one file, and what it means is in another. "✓" means that something fires on the misleading version and not on the fixed one.

{head('Case', *versions)}""".replace("---:", ":---:")
    for name, *_ in across:
        out += line(name, lambda r: "✓" if r["two"][name] else "")
    out += f"""
## How far to trust this

- **The {n} cases favor the newer releases.** Many come from Rattle's own list of contracts that mislead, which shaped the rules of v0.4.0, and v0.5.0 and v0.6.0 each added checks for the ones still missed. A full score says that those checks work, and not that nothing gets past them.
- **The {m} that span files were written for v0.6.0.** They show what following definitions adds, and not how often it is right on your code. Three of them needed definitions that it couldn't follow until v0.8.0, which was made to catch them.
- **Neither set is large, and Rattle hasn't compiled them.** [Accuracy](accuracy.md) has every case.
- `prove`, `deps`, `mutate`, `says`, `suggest` and `cheat` find or say other things, so only the table above mentions them.
- A false alarm here means any rule but `RG010`, which both versions of a case can break.
- [The comparison with other tools](comparison.md) uses changes that no release had seen, so it is the better guide to what gets caught.
- Times are the best of three runs on one machine.

## The code

{', '.join(commits(folders))}.
"""
    (ROOT / "docs/versions.md").write_text(out, encoding="utf-8")
    data = {"cases": n, "across": m, "versions": [{"version": r["version"], "caught": total(r, "one"), "across": total(r, "two")} for r in rows]}
    (ROOT / "scripts/media/versions.json").write_text(json.dumps(data) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
