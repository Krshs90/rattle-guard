"""Runs rattle-guard on `accuracy/cases.md` and writes `docs/accuracy.md`.

    cargo build --release
    python3 scripts/accuracy.py [--check]

`--check` writes nothing, and fails if the page is out of date.
"""

import json
import re
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BIN = ROOT / "target/release/rattle-guard"
FILES = {"rt": "src/lib.rt", "antt": "specs/Lib.antt", "bazel": "BUILD.bazel"}


def read_cases() -> list[dict]:
    text = (ROOT / "accuracy/cases.md").read_text(encoding="utf-8")
    cases = []
    for part in re.split(r"^## Part: ", text.split("\n## Not shown here")[0], flags=re.M)[1:]:
        group, _, body = part.partition("\n")
        for case in re.split(r"^### ", body, flags=re.M)[1:]:
            item = re.search(r"^Item: (\d+)$", case, flags=re.M)
            blocks = {kind: (FILES[lang], code) for lang, kind, code in re.findall(r"^```(\w+) (\w+)\n(.*?)^```$", case, flags=re.M | re.S)}
            assert {"misleading", "fixed"} <= blocks.keys(), case
            cases.append({"group": group, "name": case.partition("\n")[0], "item": item and int(item[1]), **blocks})
    return cases


def run(*args: str, cwd: Path) -> str:
    return subprocess.run(args, cwd=cwd, check=True, capture_output=True, text=True, encoding="utf-8").stdout


def look(case: dict, kind: str) -> tuple[set[str], bool]:
    """The rules that fire, and whether `passes` shows an answer it lets through."""
    with tempfile.TemporaryDirectory() as tmp:
        folder = Path(tmp)

        def write(which: str) -> None:
            path = folder / case[which][0]
            path.parent.mkdir(exist_ok=True)
            path.write_text(case[which][1], encoding="utf-8")

        diff = []
        if "before" in case:
            write("before")
            git = ["git", "-c", "user.name=a", "-c", "user.email=a@example.com"]
            run(*git, "init", "-q", "-b", "main", cwd=folder)
            run(*git, "add", ".", cwd=folder)
            run(*git, "commit", "-qm", "before", cwd=folder)
            diff = ["--diff", "main"]
        write(kind)
        scan = json.loads(run(str(BIN), "scan", ".", "--format", "json", *diff, *(["--new-only"] if diff else []), cwd=folder))
        found = json.loads(run(str(BIN), "passes", ".", "--format", "json", *diff, cwd=folder))
        shows = bool(found["opened"]) if diff else any(f["verdict"] in ("several", "nothing", "always") for f in found["functions"])
        return {f["rule_id"] for f in scan["findings"]}, shows


def main() -> None:
    cases = read_cases()
    rows: dict[str, list[tuple[dict, list[str], bool]]] = {}
    for case in cases:
        bad, bad_shows = look(case, "misleading")
        good, good_shows = look(case, "fixed")
        # Only what sets the two apart counts, and not a rule that both break.
        caught = sorted(bad - good) + (["`passes`"] if bad_shows and not good_shows else [])
        alarm = bool(good - {"RG010"} - bad) or (good_shows and not bad_shows)
        rows.setdefault(case["group"], []).append((case, caught, alarm))

    everything = [row for group in rows.values() for row in group]
    caught = sum(bool(c) for _, c, _ in everything)
    alarms = [case["name"] for case, _, alarm in everything if alarm]
    version = run(str(BIN), "--version", cwd=ROOT).split()[1]
    out = f"""# Accuracy

What `rattle-guard` {version} catches, and what it misses. `scripts/accuracy.py` writes this page from [these cases](../accuracy/cases.md), and CI fails if it is out of date.

**It caught {caught} of {len(everything)} cases, and raised {len(alarms) or "no"} false alarm{"" if len(alarms) == 1 else "s"} on the {len(everything)} fixed versions.**

| Cases | Caught | Missed |
| :--- | ---: | ---: |
"""
    for group, items in rows.items():
        hit = sum(bool(c) for _, c, _ in items)
        out += f"| {group} | {hit} | {len(items) - hit} |\n"
    out += """
The first run, in December 2026, caught 28 of these 39. Each miss led to a new check, so a full score here says that the checks do what they were written for. **It isn't a score out of 100 for your code, and doesn't mean that nothing gets past it.** To keep them honest, each check was also tried on about 50,000 files of public Rattle code, and `tests/regressions.rs` has ways of writing the same mistakes that these cases don't use.

A case counts as caught if something fires on the misleading version and not on the fixed one. `passes` means that `rattle-guard passes` shows a wrong answer that the contract allows.

## How far to trust this

- **These cases don't measure how often it is right on your code.** Many of its rules were written from the same list that the first part follows, so expect it to do worse on ways to mislead that nobody has listed.
- **The examples are small and ours.** Rattle hasn't compiled them.
- **Rattle's list has 78 items, and this covers its first two groups, which have 36.** The [cases](../accuracy/cases.md#not-shown-here) name the ones without an example. rattle-guard misses nearly all of those, since they turn on names, traits or proofs that it doesn't follow.

If it gets something wrong, [open an issue](https://github.com/ProofGap/rattle-guard/issues) with the contract. It can become a case here.
"""
    for group, items in rows.items():
        out += f"\n## {group}\n\n| Case | Caught by |\n| :--- | :--- |\n"
        for case, found, alarm in items:
            name = case["name"] + (f" (item {case['item']})" if case["item"] else "")
            out += f"| {name} | {', '.join(found) or '**Missed**'}{' and a false alarm' if alarm else ''} |\n"

    page = ROOT / "docs/accuracy.md"
    if "--check" in sys.argv:
        if page.read_text(encoding="utf-8") != out:
            raise SystemExit("docs/accuracy.md is out of date: run scripts/accuracy.py")
    else:
        page.write_text(out, encoding="utf-8")
    print(f"caught {caught} of {len(everything)}; false alarms: {', '.join(alarms) or 'none'}")


if __name__ == "__main__":
    main()
