#!/usr/bin/env python3
"""The golden set: contracts that let wrong code through, each confirmed by Rattle.

    python3 scripts/golden.py                       # what rattle-guard says about each
    python3 scripts/golden.py --write FOLDER        # a crate for each contract, to run your own tool on
    python3 scripts/golden.py --rattle [-- OPTIONS] # have Rattle and AnTT confirm every label (needs Bazel)
    python3 scripts/golden.py --check               # fail if docs/golden.md is out of date, or something is missed

`accuracy/golden.json` has the cases. For each, `--rattle` asks for four things: the wrong code is proved under the weak
contract, the right code is proved under the weak and under the strong one, and the wrong code is refused under the strong one.
"""

import argparse
import datetime
import hashlib
import json
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SOURCE, CONFIRMED, PAGE = ROOT / "accuracy/golden.json", ROOT / "accuracy/golden-rattle.json", ROOT / "docs/golden.md"
BINARY = ROOT / "target/release/rattle-guard"
MODULE, VERSION = 'bazel_dep(name = "rattle")\n', "9.3.1\n"
PROOFS = "pub from Rattle.core.specs.Lemmas.Auto use auto as default_tactic\n"
BUILD = 'load("@rattle//bazel:rules.bzl", "rattle_library")\n\nrattle_library(name = "golden")\n'


def code(case: dict, contract: str, body: str) -> str:
    top = f"{case['top']}\n\n" if case.get("top") else ""
    lines = "".join(f"    {clause}\n" for clause in case[contract])
    return f"{top}{case['signature']}\n{lines}{{\n    {case[body]}\n}}\n"


def crate(folder: Path, files: dict[str, str]) -> None:
    for name, text in {"MODULE.bazel": MODULE, ".bazelversion": VERSION, "BUILD.bazel": BUILD, "proofs/Lib.antt": PROOFS, **files}.items():
        path = folder / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")


def write(cases: list[dict], folder: Path) -> None:
    """Both with the right code, so that only the contract differs."""
    for case in cases:
        for contract in ("weak", "strong"):
            crate(folder / case["id"] / contract, {"src/lib.rt": f"#![total]\n\n{code(case, contract, 'right')}"})


def name_of(case: dict) -> str:
    return re.sub(r"\W", "_", case["id"])


def together(folder: Path, cases: list[dict], pairs: list[tuple[str, str]]) -> None:
    """One crate with a module for each case and pair, since a build for each would take hours."""
    files, mods = {}, []
    for case in cases:
        for contract, body in pairs:
            mod = f"{name_of(case)}_{contract}_{body}"
            mods.append(mod)
            files[f"src/{mod}.rt"] = code(case, contract, body)
    crate(folder, {**files, "src/lib.rt": "#![total]\n\n" + "".join(f"pub mod {m};\n" for m in mods)})


def build(folder: Path, bazel: str, options: list[str]) -> tuple[bool, str]:
    done = subprocess.run([bazel, "build", "//:golden", "--color=no", "--curses=no", *options], cwd=folder, capture_output=True, text=True)
    return done.returncode == 0, done.stdout + done.stderr


def confirm(cases: list[dict], bazel: str, options: list[str]) -> bool:
    with tempfile.TemporaryDirectory() as tmp:
        home = Path(tmp, "proved")
        together(home, cases, [("weak", "wrong"), ("weak", "right"), ("strong", "right")])
        ok, log = build(home, bazel, options)
        print(f"{'ok  ' if ok else 'FAIL'} {len(cases)} wrong and {len(cases)} right ones proved under the weak contracts, and {len(cases)} right ones under the strong")
        if not ok:
            print(log[-6000:])
            return False
        refused = []
        for case in cases:
            # In the same folder each time, so that Bazel keeps one server and one set of files.
            shutil.rmtree(home)
            together(home, [case], [("strong", "wrong")])
            proved, log = build(home, bazel, options)
            # It has to be refused for its proof, and not for a mistake that keeps it from compiling.
            isRefused = not proved and "goals that its tactic doesn't prove" in log
            refused.append(isRefused)
            print(f"{'ok  ' if isRefused else 'FAIL'} {case['id']}: {'the strong contract refuses the wrong code' if isRefused else log[-1500:]}")
        subprocess.run([bazel, "clean", "--expunge"], cwd=home, capture_output=True)
    return all(refused)


def ours(*args: str, cwd: Path) -> dict:
    return json.loads(subprocess.run([BINARY, *args, "--format", "json"], cwd=cwd, capture_output=True, text=True).stdout)


def reported(cwd: Path, *more: str) -> list[str]:
    """The rules that report something of medium severity or more, as a check on pull requests would."""
    found = ours("scan", ".", *more, cwd=cwd)["findings"]
    return sorted({f["rule_id"] for f in found if f["severity"].lower() in ("medium", "high", "critical")})


def change(folder: Path, before: str, after: str) -> list[str]:
    """What a pull request from one contract to the other gets."""
    with tempfile.TemporaryDirectory() as tmp:
        home = Path(tmp, "crate")
        shutil.copytree(folder / before, home)
        git = ["git", "-c", "user.name=golden", "-c", "user.email=golden@example.com", "-c", "commit.gpgsign=false", "-C", str(home)]
        for args in (["init", "-q"], ["add", "-A"], ["commit", "-qm", "before"]):
            subprocess.run([*git, *args], check=True)
        shutil.copytree(folder / after, home, dirs_exist_ok=True)
        return reported(home, "--diff", "HEAD")


def table(head: list[str], rows: list[list], side: str = ":---:") -> str:
    line = lambda cells: "| " + " | ".join(str(c) for c in cells) + " |"  # noqa: E731
    return "\n".join([line(head), line([":---"] + [side] * (len(head) - 1)), *(line(r) for r in rows)])


def page(cases: list[dict]) -> tuple[str, bool]:
    rows, sums, lists = [], {"weaker": 0, "stronger": 0, "passes": 0, "fine": 0, "scan": 0, "alarm": 0}, []
    with tempfile.TemporaryDirectory() as tmp:
        folder = Path(tmp)
        write(cases, folder)
        for case in cases:
            home = folder / case["id"]
            verdict = {k: ours("passes", ".", cwd=home / k)["functions"][0]["verdict"] for k in ("weak", "strong")}
            isMore = verdict["weak"] in ("several", "always")
            got = {"weaker": bool(change(home, "strong", "weak")), "stronger": bool(change(home, "weak", "strong")), "passes": isMore,
                   "fine": verdict["strong"] in ("several", "always"), "scan": bool(reported(home / "weak")), "alarm": bool(reported(home / "strong"))}
            for k, v in got.items():
                sums[k] += v
            rows.append([f"[{case['title']}](#{case['id']})", *("yes" if got[k] else "" for k in ("weaker", "passes", "scan"))])
            clause = lambda k: "\n".join(f"    {c}" for c in case[k])  # noqa: E731, B023
            lists.append(f"""### {case['id']}

**{case['title']}.** {case['why']}

```rattle
{case['signature']}
{clause('weak')}
```

It lets `{case['call']}` give `{case['wrong_answer']}`, where `{case['right_answer']}` is right. What says enough:

```rattle
{clause('strong')}
```""")
    n = len(cases)
    text = f"""# The golden set

{n} contracts that look fine and let wrong code through. Each comes with the wrong code, the right code, and a contract that says enough.

**Rattle confirms every label.** Only what a function is for is ours to say, and its name and the example leave little doubt. For each case, Rattle and AnTT

1. prove the wrong code under the weak contract,
2. prove the right code under the weak contract, and under the strong one,
3. refuse the wrong code under the strong one.

{{confirmed}}

It is [one JSON file](../accuracy/golden.json), under the MIT license, for anyone who makes a tool or a model that reads contracts.

## How rattle-guard does

| Question | Weak contracts, of {n} | Strong contracts, of {n} |
| :--- | ---: | ---: |
| A pull request goes from the strong one to the weak one, or back. Is it flagged? | {sums['weaker']} flagged | {sums['stronger']} flagged |
| Does `passes` find that more than one answer fits? | {sums['passes']} | {sums['fine']} |
| Does a plain `scan` of the finished code report it? | {sums['scan']} | {sums['alarm']} |

**{sums['stronger']} better contract{' is' if sums['stronger'] == 1 else 's are'} flagged as something to check,** since rattle-guard can't work out that {'it promises' if sums['stronger'] == 1 else 'they promise'} at least as much as before.

**A plain scan reports {sums['scan']} of the {n}, and that is on purpose.** A contract such as `result ≤ 100` can be all that somebody meant, so a scan speaks up only if the contract says nothing, or doesn't fit the function's name. `passes` and `review` list every contract that leaves a choice, and a change that opens one is always news.

**We wrote these cases, and we knew the tool.** So this isn't a test on unseen code: [the comparison](comparison.md) has that. It is a floor that CI holds us to, and a set where nobody has to take our word for what is right.

{table(["Case", "Weaker in a pull request", "`passes`", "`scan`"], rows)}

## Use it

```sh
python3 scripts/golden.py --write cases     # a crate for each contract: cases/ID/weak and cases/ID/strong
python3 scripts/golden.py                   # the table above
python3 scripts/golden.py --rattle -- --override_module=rattle=/path/to/rattle/rattle   # confirm the labels again
```

A good tool tells the two crates of a case apart: the code is the same in both, and only the contract differs. The [Prove workflow](https://github.com/ProofGap/rattle-guard/actions/workflows/prove.yml) confirms the labels again when somebody starts it.

**Do you have a case that belongs here?** It needs a weak contract, a strong one, and code for both. [Send it](https://github.com/ProofGap/rattle-guard/issues/new/choose), and Rattle decides.

## Every case

{(chr(10) * 2).join(lists)}
"""
    return text, sums["weaker"] == n and not sums["alarm"]


def confirmed() -> str:
    """When Rattle last confirmed the file as it is now."""
    record = json.loads(CONFIRMED.read_text(encoding="utf-8")) if CONFIRMED.exists() else {}
    if record.get("sha256") != hashlib.sha256(SOURCE.read_bytes()).hexdigest():
        return ""
    n = record["cases"]
    return f"Last confirmed on {record['date']} with Rattle at `{record['rattle'][:7]}`: {n * 3} proofs that pass, and {n} that are refused, each for its proof and not for a mistake in the code."


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--write", type=Path)
    p.add_argument("--rattle", action="store_true")
    p.add_argument("--only", help="only the case with this id")
    p.add_argument("--bazel", default="bazelisk" if shutil.which("bazelisk") else "bazel")
    p.add_argument("--commit", default="3237c1496bb7566637d2bacf51c67d8c984d4e56", help="which Rattle this is, for the record")
    p.add_argument("--check", action="store_true")
    p.add_argument("options", nargs="*", help="for Bazel, after --")
    args = p.parse_args()
    cases = [c for c in json.loads(SOURCE.read_text(encoding="utf-8"))["cases"] if args.only in (None, c["id"])]
    if args.write:
        write(cases, args.write)
        print(f"wrote {len(cases) * 2} crates to {args.write}")
        return
    if args.rattle:
        if not confirm(cases, args.bazel, args.options):
            sys.exit(1)
        if not args.only:
            record = {"sha256": hashlib.sha256(SOURCE.read_bytes()).hexdigest(), "cases": len(cases), "rattle": args.commit, "date": datetime.date.today().isoformat()}
            CONFIRMED.write_text(json.dumps(record, indent=1) + "\n", encoding="utf-8")
        return
    said = confirmed()
    if not said:
        sys.exit("Rattle hasn't confirmed accuracy/golden.json as it is now: run scripts/golden.py --rattle")
    text, isGood = page(cases)
    text = text.replace("{confirmed}", said)
    if args.check:
        if text != PAGE.read_text(encoding="utf-8"):
            sys.exit("docs/golden.md is out of date: run scripts/golden.py")
    else:
        PAGE.write_text(text, encoding="utf-8")
    print("\n".join(line for line in text.splitlines() if line.startswith("| ") and "[" not in line))
    sys.exit(not isGood)


if __name__ == "__main__":
    main()
