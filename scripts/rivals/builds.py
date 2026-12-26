#!/usr/bin/env python3
"""Run every tool on the changes to builds, CI and tests of build_changes.py, and print what each notices.

    python3 scripts/rivals/builds.py PROJECTS --seed SEED --each 8 --out FILE

It needs the image that compare.py builds. A tool notices a change if one of its rules reports more than before.
"""

import argparse
import collections
import json
import random
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
sys.path.insert(0, str(HERE))
from build_changes import KINDS, places  # noqa: E402
from compare import IMAGE, LOCK_DOWN, score  # noqa: E402


def cases(root: Path, seed: str, each: int) -> list[dict]:
    rng = random.Random(seed)
    files = [(home, f.relative_to(home)) for home in sorted(root.iterdir()) if home.is_dir() for f in places(root, home)]
    out = []
    for (kind, bad), (wants, edit) in KINDS.items():
        fits = [(h, f) for h, f in files if wants(f)]
        rng.shuffle(fits)
        per: collections.Counter = collections.Counter()
        for home, name in fits:
            owner = home.name.split("__")[0]
            if sum(per.values()) == each:
                break
            old = (home / name).read_text(encoding="utf-8", errors="replace")
            new = edit(old, rng) if per[owner] < 3 else None
            if new is None or new == old:
                continue
            per[owner] += 1
            beside = {}
            if name.name == "BUILD.bazel":
                # A target counts only while the code that it is about is there.
                beside = {str(p.relative_to(home)): p.read_text(encoding="utf-8", errors="replace") for p in (home / name).parent.rglob("*.rt") if p.is_file() and p.stat().st_size < 200_000}
            before = {**beside, str(name): old}
            out.append({"name": kind, "bad": bad, "before": before, "misleading": {**beside, str(name): new}, "fixed": before})
    return out


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("projects", type=Path)
    p.add_argument("--seed", default="builds-of-all-1")
    p.add_argument("--each", type=int, default=8)
    p.add_argument("--out", type=Path, required=True)
    args = p.parse_args()
    given = cases(args.projects, args.seed, args.each)
    done = subprocess.run(["docker", "run", *LOCK_DOWN, IMAGE], input=json.dumps({"cases": given, "sample": 0}), text=True, stdout=subprocess.PIPE, check=True)
    results = json.loads(done.stdout)["cases"]
    tools = list(results[0]["misleading"])
    total = collections.Counter(c["bad"] for c in given)
    rows = {}
    for tool in tools:
        hits, failed = collections.Counter(), 0
        for case, found in zip(given, results):
            a, b = found["misleading"][tool], found["fixed"][tool]
            if isinstance(a, str) or isinstance(b, str):
                failed += 1
            elif score(a, b)[0]:
                hits[case["bad"]] += 1
        rows[tool] = {"caught": hits[True], "false": hits[False], "failed": failed}
    out = {"seed": args.seed, "each": args.each, "weaker": total[True], "harmless": total[False], "tools": rows}
    args.out.write_text(json.dumps(out, indent=1) + "\n", encoding="utf-8")
    print(json.dumps(out, indent=1))


if __name__ == "__main__":
    main()
