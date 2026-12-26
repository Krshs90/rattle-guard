#!/usr/bin/env python3
"""Run rattle-guard and fourteen other tools for Rattle on the same cases. report.py makes docs/comparison.md of it.

    python3 scripts/rivals/compare.py [--projects DIR] [--changes FILE [--first N]] [--base IMAGE]

Needs Docker. The other tools are other people's code, so they are built and run only in a container. While they run
it has no network, no rights and a read-only disk, and it sees nothing of yours but the cases and DIR, read-only.

DIR holds public projects, one folder each. Without it there are no times and no sample of findings to judge.
"""

import argparse
import collections
import json
import re
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(ROOT / "scripts"))
sys.dont_write_bytecode = True
from compare_versions import across_cases, first_cases  # noqa: E402

IMAGE = "rattle-rivals"
OURS = "rattle-guard"
FILL = {
    "BUILD.bazel": 'load("@rattle//bazel:rules.bzl", "rattle_library")\n\nrattle_library(name = "demo")\n',
    "src/lib.rt": "#![total]\n\npub fn same(x: u8) -> u8\n    ensures { result ≡ x }\n{ x }\n",
}
LOCK_DOWN = [
    "--rm", "-i", "--network=none", "--read-only", "--tmpfs=/tmp:exec,size=512m", "--cap-drop=ALL",
    "--security-opt=no-new-privileges", "--memory=4g", "--pids-limit=256",
]


def rival_cases() -> list[tuple[str, dict, dict, dict]]:
    text = (ROOT / "accuracy/rivals.md").read_text(encoding="utf-8")
    out = []
    for case in re.split(r"^### ", text, flags=re.M)[1:]:
        files: dict[str, dict[str, str]] = collections.defaultdict(dict)
        for kind, name, code in re.findall(r"^```(before|misleading|fixed) (\S+)\n(.*?)^```$", case, flags=re.M | re.S):
            files[kind][name] = code
        assert files["misleading"] and files["fixed"], case
        out.append((case.partition("\n")[0], files["before"], files["misleading"], files["fixed"]))
    return out


def fill(case: tuple) -> dict:
    """Give a case the files that a crate has to have, the same ones in each version."""
    name, before, misleading, fixed = case
    names = {*before, *misleading, *fixed}
    extra = {}
    if "BUILD.bazel" not in names:
        extra["BUILD.bazel"] = FILL["BUILD.bazel"]
    if not names & {"src/lib.rt", "src/main.rt"}:
        extra["src/lib.rt"] = FILL["src/lib.rt"]
    return {"name": name, "before": {**extra, **before} if before else {}, "misleading": {**extra, **misleading}, "fixed": {**extra, **fixed}}


def build(base: str | None, more: list[str]) -> None:
    """Build from what git has of rattle-guard, so no other file of yours goes along."""
    with tempfile.TemporaryDirectory() as folder:
        for name in ("Dockerfile", "inside.py"):
            Path(folder, name).write_bytes((HERE / name).read_bytes())
        ours = Path(folder, "rattle-guard")
        ours.mkdir()
        pack = subprocess.run(["git", "-C", ROOT, "archive", "HEAD", "src", "Cargo.toml", "Cargo.lock", "README.md"], check=True, capture_output=True)
        subprocess.run(["tar", "-x", "-C", ours], input=pack.stdout, check=True)
        subprocess.run(["docker", "build", "-t", IMAGE, *([f"--build-arg=BASE={base}"] if base else []), *more, folder], check=True)


def pick(given: dict, first: int | None) -> list[dict]:
    """The changes to run: without those that weaken nothing after all, and the first few of each kind."""
    out = set()
    for lock in (ROOT / "accuracy").glob("held-out*.json"):
        text = json.loads(lock.read_text(encoding="utf-8"))
        if text["sha256"] == given["sha256"]:
            out = {c["case"] for c in text.get("left_out", [])}
    seen: collections.Counter = collections.Counter()
    kept = []
    for i, case in enumerate(given["cases"]):
        if i not in out and (first is None or seen[case["kind"]] < first):
            seen[case["kind"]] += 1
            kept.append(case)
    return kept


def run_changes(cases: list[dict], mount: list[str], jobs: int, only: list[str] | None = None) -> list[dict]:
    """All changes of a crate go to one container, so that each sets it up once."""
    crates = sorted({c["crate"] for c in cases}, key=lambda name: (-sum(c["crate"] == name for c in cases), name))
    parts = [[i for i, c in enumerate(cases) if crates.index(c["crate"]) % jobs == n] for n in range(jobs)]

    def one(part: list[int]) -> list[dict]:
        given = json.dumps({"changes": [cases[i] for i in part], **({"only": only} if only else {})})
        return json.loads(subprocess.run(["docker", "run", *LOCK_DOWN, *mount, IMAGE], input=given, text=True, stdout=subprocess.PIPE, check=True).stdout)

    out: list[dict] = [{} for _ in cases]
    with ThreadPoolExecutor(jobs) as pool:
        for part, found in zip(parts, pool.map(one, parts)):
            for i, f in zip(part, found):
                out[i] = f
    return out


def score(bad: list, good: list) -> tuple[bool, bool]:
    """Caught: some rule finds more in the misleading version. New on the fix: some rule finds more in the fixed one."""
    a, b = (collections.Counter(f[0] for f in found) for found in (bad, good))
    return any(a[r] > b[r] for r in a), any(b[r] > a[r] for r in b)


def version() -> str:
    return re.search(r'^version = "(.+?)"', (ROOT / "Cargo.toml").read_text(encoding="utf-8"), flags=re.M).group(1)


def groups() -> list[tuple[str, list[dict]]]:
    return [("Our own cases", [fill(c) for c in first_cases() + across_cases()]), ("Cases from the other tools", [fill(c) for c in rival_cases()])]


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--projects", type=Path, help="a folder of public projects, one folder each")
    p.add_argument("--changes", type=Path, help="run on what changes.py made from --projects instead, and write what each tool says to --out")
    p.add_argument("--first", type=int, help="only the first N changes of each kind, in the order that they were drawn")
    p.add_argument("--again", type=Path, help="run only rattle-guard on the changes of such a file, and put what it says in place of what it said")
    p.add_argument("--jobs", type=int, default=1, help="how many containers to run the changes in")
    p.add_argument("--base", help="build on this image instead of the one in the Dockerfile")
    p.add_argument("--build-arg", action="append", default=[], help="more for docker build, such as --build-arg=--network=host")
    p.add_argument("--sample", type=int, default=50, help="how many findings of each tool to write out for you to judge")
    p.add_argument("--out", type=Path, default=ROOT / "target/rivals/changes.json", help="where --changes writes")
    args = p.parse_args()

    build(args.base, args.build_arg)
    mount = [f"--mount=type=bind,src={args.projects.resolve()},dst=/projects,readonly"] if args.projects else []
    if args.again:
        cases = json.loads(args.again.read_text(encoding="utf-8"))
        for case, found in zip(cases, run_changes([{k: v for k, v in c.items() if k != "found"} for c in cases], mount, args.jobs, [OURS])):
            case["found"][OURS] = found[OURS]
        args.again.write_text(json.dumps(cases, ensure_ascii=False, indent=1), encoding="utf-8")
        print(f"wrote {args.again}")
        return
    if args.changes:
        cases = pick(json.loads(args.changes.read_text(encoding="utf-8")), args.first)
        found = run_changes(cases, mount, args.jobs)
        args.out.parent.mkdir(parents=True, exist_ok=True)
        args.out.write_text(json.dumps([{**c, "found": f} for c, f in zip(cases, found)], ensure_ascii=False, indent=1), encoding="utf-8")
        print(f"wrote {args.out}")
        return
    given = json.dumps({"cases": [c for _, cases in groups() for c in cases], "sample": args.sample})
    done = subprocess.run(["docker", "run", *LOCK_DOWN, *mount, IMAGE], input=given, text=True, stdout=subprocess.PIPE, check=True)
    results = json.loads(done.stdout)

    keep = ROOT / "target/rivals"
    keep.mkdir(parents=True, exist_ok=True)
    (keep / "results.json").write_text(json.dumps(results, indent=1, ensure_ascii=False), encoding="utf-8")
    print(f"wrote {keep / 'results.json'}")
    if results["projects"]:
        lines = ["# Findings to judge\n", "Read each one in its project. Mark it `x` if you were glad to see it.\n"]
        for tool, work in results["projects"].items():
            if "alone" in tool:
                continue
            lines.append(f"\n## {tool} ({len(work['sample'])} of {work['total']})\n")
            lines += [f"- [ ] `{rule}` {project}/{file}:{line} {' '.join(message.split())}" for project, rule, file, line, message, _ in work["sample"]]
        (keep / "judge.md").write_text("\n".join(lines) + "\n", encoding="utf-8")
        print(f"wrote {keep / 'judge.md'}, for a person to judge")


if __name__ == "__main__":
    main()
