#!/usr/bin/env python3
"""Run releases of rattle-guard on the same small changes to public projects, and write accuracy/releases.json.

    python3 scripts/rivals/changes.py PROJECTS --seed held-out-2 --each 30 --more > changes.json
    python3 scripts/measure_releases.py PROJECTS changes.json VERSION=PROGRAM [VERSION=PROGRAM ..]

PROGRAM is what `cargo build --release` made from the release's tag. A change counts as noticed if any rule reports more
than before, or if a check of the change alone reports anything. What a release calls info doesn't count.
"""

import collections
import json
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
GIT = ["git", "-c", "user.name=a", "-c", "user.email=a@example.com", "-c", "commit.gpgsign=false"]
# Each release gets the best way to check a change that it has. The first had none.
WAYS = [["--diff", "main", "--new-only"], ["--diff", "main"], None]


def scan(program: str, folder: Path, *more: str) -> collections.Counter | None:
    done = subprocess.run([program, "scan", ".", "--format", "json", *more], cwd=folder, capture_output=True, text=True, encoding="utf-8", check=False)
    if done.returncode not in (0, 1) or not done.stdout.lstrip().startswith("{"):
        return None
    return collections.Counter(f["rule_id"] for f in json.loads(done.stdout)["findings"] if f["severity"].lower() != "info")


def git(folder: Path, *args: str) -> None:
    subprocess.run([*GIT, *args], cwd=folder, check=True, capture_output=True)


def measure(program: str, root: Path, crates: dict[str, list[tuple[int, dict]]]) -> tuple[dict[int, bool], int]:
    noticed, failed = {}, 0
    with tempfile.TemporaryDirectory(dir="/dev/shm" if Path("/dev/shm").is_dir() else None) as tmp:
        for crate, cases in sorted(crates.items()):
            folder = Path(tmp) / "crate"
            shutil.rmtree(folder, ignore_errors=True)
            folder.mkdir()
            for p in (root / crate).rglob("*"):
                if p.is_file() and not p.is_symlink() and ".git" not in p.parts and (p.suffix in (".rt", ".antt", ".bzl") or p.name in ("BUILD", "BUILD.bazel")):
                    to = folder / p.relative_to(root / crate)
                    to.parent.mkdir(parents=True, exist_ok=True)
                    to.write_bytes(p.read_bytes())
            git(folder, "init", "-q", "-b", "main")
            git(folder, "add", "-Af")
            git(folder, "commit", "-qm", "before")
            git(folder, "checkout", "-qb", "change")
            before = scan(program, folder)
            way = next(w for w in WAYS if w is None or scan(program, folder, *w) is not None)
            for i, case in cases:
                path = folder / case["file"]
                old = path.read_bytes().decode()
                assert old[case["start"]:case["end"]] == case["old"], case
                path.write_bytes((old[:case["start"]] + case["new"] + old[case["end"]:]).encode())
                if "to" in case:
                    path.rename(folder / case["to"])
                git(folder, "add", "-A")
                git(folder, "commit", "-qm", "after")  # The first releases saw only what was committed.
                after = scan(program, folder)
                diff = scan(program, folder, *way) if way else collections.Counter()
                if before is None or after is None or diff is None:
                    failed += 1
                    noticed[i] = False
                else:
                    noticed[i] = bool(diff) or any(after[r] > before[r] for r in after)
                git(folder, "reset", "-q", "--hard", "main")
    return noticed, failed


def main() -> None:
    root, given = Path(sys.argv[1]).resolve(), json.loads(Path(sys.argv[2]).read_text(encoding="utf-8"))
    lock = json.loads((ROOT / f"accuracy/{given['seed']}.json").read_text(encoding="utf-8"))
    assert given["sha256"] == lock["sha256"], "these aren't the held-out changes"
    left_out = {c["case"] for c in lock["left_out"]}
    crates = collections.defaultdict(list)
    for i, case in enumerate(given["cases"]):
        if i not in left_out:
            crates[case["crate"]].append((i, case))
    kept = {i: c for cases in crates.values() for i, c in cases}
    total = {bad: sum(c["weaker"] == bad for c in kept.values()) for bad in (True, False)}

    def one(pair: str) -> dict:
        version, _, program = pair.partition("=")
        noticed, failed = measure(str(Path(program).resolve()), root, crates)
        kinds = collections.Counter(kept[i]["kind"] for i, hit in noticed.items() if hit != kept[i]["weaker"])
        row = {"version": version, "caught": sum(noticed[i] for i, c in kept.items() if c["weaker"]),
               "false": sum(noticed[i] for i, c in kept.items() if not c["weaker"]), "failed": failed, "wrong": dict(sorted(kinds.items())),
               "wrong_cases": sorted(i for i, hit in noticed.items() if hit != kept[i]["weaker"])}
        print(row["version"], row["caught"], row["false"], failed, flush=True)
        return row

    with ThreadPoolExecutor(2) as pool:
        rows = list(pool.map(one, sys.argv[3:]))
    # The releases that this run leaves out keep what an earlier one found.
    path = ROOT / ("accuracy/releases.json" if given["seed"] == "held-out-2" else f"accuracy/releases-{given['seed']}.json")
    known = json.loads(path.read_text(encoding="utf-8"))["releases"] if path.exists() else []
    rows += [r for r in known if r["version"] not in {row["version"] for row in rows}]
    rows.sort(key=lambda r: [int(n) for n in r["version"].split(".")], reverse=True)
    out = {"weaker": total[True], "harmless": total[False], "releases": rows}
    path.write_text(json.dumps(out, indent=1) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
