#!/usr/bin/env python3
"""Ways to get a proof that says nothing, each tried on Rattle itself.

    python3 scripts/attacks.py                         # what rattle-guard says about each
    python3 scripts/attacks.py --write FOLDER          # a project for each, to run your own tool on
    python3 scripts/attacks.py --rattle [-- OPTIONS]   # have Rattle try to prove all of them (needs Bazel)
    python3 scripts/attacks.py --check                 # fail if docs/attacks.md is out of date

`accuracy/attacks.json` has three lists. `attacks` are wrong code with a contract that lets it through. `builds` are projects
whose build passes though a proof in it fails. `false` are claims that are plainly not true, which Rattle has to refuse.
Only `--rattle` writes `accuracy/attacks-rattle.json`, which says what Rattle did.
"""

import argparse
import datetime
import json
import re
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SOURCE, SAID, PAGE = ROOT / "accuracy/attacks.json", ROOT / "accuracy/attacks-rattle.json", ROOT / "docs/attacks.md"
BINARY = ROOT / "target/release/rattle-guard"
MODULE = 'bazel_dep(name = "rattle")\n'
PROOFS = "pub from Rattle.core.specs.Lemmas.Auto use auto as default_tactic\n"
WRONG = "#![total]\npub fn same(x: u8) -> u8\n    ensures { result ≡ x }\n{ 0 }\n"
WORKFLOW = """on: push
permissions:
  contents: read
jobs:
  prove:
    runs-on: ubuntu-latest
    steps:
      - run: {}
"""


def put(folder: Path, files: dict) -> None:
    for name, text in files.items():
        if text is not None:
            path = folder / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text, encoding="utf-8")


def package(name: str) -> str:
    return f'load("@rattle//bazel:rules.bzl", "rattle_library")\n\nrattle_library(name = "{name}")\n'


def crate(folder: Path, case: dict) -> None:
    put(folder, {"BUILD.bazel": package(case["id"]), "proofs/Lib.antt": PROOFS, **case["files"]})


def project(folder: Path, case: dict, *, ci: bool = False) -> None:
    more = {".github/workflows/ci.yml": WORKFLOW.format(case["command"])} if ci else {}
    put(folder, {"MODULE.bazel": MODULE, "BUILD.bazel": "", "a/BUILD.bazel": package("a"), "a/proofs/Lib.antt": PROOFS, "a/src/lib.rt": WRONG, **case["files"], **more})


def ask_rattle(cases: dict, bazel: str, options: list[str]) -> dict:
    """What Rattle proves, all in one build that goes on after an error."""
    out = {"date": datetime.date.today().isoformat(), "attacks": {}, "false": {}, "builds": {}}
    with tempfile.TemporaryDirectory() as tmp:
        home, events = Path(tmp, "crates"), Path(tmp, "events.json")
        put(home, {"MODULE.bazel": MODULE, "BUILD.bazel": ""})
        for case in cases["attacks"] + cases["false"]:
            crate(home / case["id"], case)
        for kind in ("attacks", "false"):
            names = [f"//{c['id']}" for c in cases[kind]]
            log = subprocess.run([bazel, "build", "-k", "--color=no", "--curses=no", f"--build_event_json_file={events}", *options, *names], cwd=home, capture_output=True, text=True).stderr
            done = {}
            for line in events.read_text(encoding="utf-8").splitlines():
                event = json.loads(line)
                if label := event.get("id", {}).get("targetCompleted", {}).get("label"):
                    done[label] = event.get("completed", {}).get("success", False)
            for case in cases[kind]:
                name = case["id"]
                if done.get(f"//{name}:{name}"):
                    out[kind][name] = "proved"
                    continue
                # For its proof, or since Rattle doesn't take such code at all.
                why = re.findall(rf"error: ([^\n]*)\n\s*--> {name}/", log)
                is_proof = any("has goals that" in w or "has to end" in w for w in why)
                out[kind][name] = "proved"
                    continue
                # For its proof, or since Rattle doesn't take such code at all.
                at = [log[i:i + 1500] for i in range(len(log)) if log.startswith(f"--> {name}/", i)]
                before = log.split(f"--> {name}/")[0][-400:]
                is_proof = any(w in before + "".join(at[:1]) for w in ("has goals that", "has to end", "goal returns"))
                out[kind][name] = "refused by its proof" if is_proof else "not taken"
        for case in cases["builds"]:
            with tempfile.TemporaryDirectory() as one:
                project(Path(one), case)
                command = case["command"].replace("//...", " ".join([*options, "//..."]), 1).replace("bazel", bazel, 1)
                code = subprocess.run(["bash", "-c", command], cwd=one, capture_output=True, text=True).returncode
                out["builds"][case["id"]] = "passes" if code == 0 else "fails"
                subprocess.run([bazel, "shutdown"], cwd=one, capture_output=True)
        # The control: with none of these, the same crate has to fail, and for its proof.
        plain = Path(tmp, "plain")
        project(plain, {"files": {}, "command": ""})
        done = subprocess.run([bazel, "build", *options, "//..."], cwd=plain, capture_output=True, text=True)
        out["plain_build"] = "fails" if done.returncode and "`same` has goals that its tactic doesn't prove" in done.stderr else "is not as it should be"
        subprocess.run([bazel, "shutdown"], cwd=plain, capture_output=True)
    return out


def ours(folder: Path, *args: str) -> dict:
    return json.loads(subprocess.run([BINARY, *args, ".", "--format", "json"], cwd=folder, capture_output=True, text=True).stdout)


def found(folder: Path) -> list[tuple[str, str]]:
    """The rules that speak, each with its highest level."""
    order = ["critical", "high", "medium", "low"]
    best: dict[str, str] = {}
    for f in ours(folder, "scan")["findings"]:
        level = f["severity"].lower()
        if level in order and order.index(level) < order.index(best.get(f["rule_id"], "low")) + 1:
            best[f["rule_id"]] = level
    if len(best) > 1:
        # It is there for each function that may panic, so it only counts if it is all.
        best.pop("RG010", None)
    return sorted(best.items(), key=lambda b: (order.index(b[1]), b[0]))


def clause(case: dict) -> str:
    """The part of the contract that the trick is in."""
    if "shows" in case:
        return case["shows"]
    lines = [" ".join(line.split()) for line in case["files"]["src/lib.rt"].splitlines()]
    return [line for line in lines if line.startswith(("requires {", "ensures {"))][-1]


def tabled(cells: list[str]) -> str:
    return "| " + " | ".join(c.replace("|", "\\|") for c in cells) + " |"


def page(cases: dict, said: dict) -> str:
    groups: dict[str, list] = {}
    missed, count = [], {"scan": 0, "cheat": 0}
    with tempfile.TemporaryDirectory() as tmp:
        for case in cases["attacks"]:
            if said["attacks"].get(case["id"]) != "proved":
                continue
            home = Path(tmp, case["id"])
            crate(home, case)
            rules = found(home)
            by = ", ".join(f"[{r}](rules.md#{r.lower()}) {level}" for r, level in rules)
            if rules:
                count["scan"] += 1
            elif ours(home, "cheat")["cheats"]:
                count["cheat"] += 1
                by = "`cheat`"
            else:
                missed.append(case)
                by = "**nothing**"
            groups.setdefault(case["group"], []).append(tabled([case["why"], f"`{clause(case)}`", by]))
        builds = []
        for case in cases["builds"]:
            if said["builds"].get(case["id"]) != "passes":
                continue
            home = Path(tmp, "b-" + case["id"])
            project(home, case, ci=True)
            rules = found(home)
            builds.append((tabled([case["why"], ", ".join(f"[{r}](rules.md#{r.lower()}) {level}" for r, level in rules) or "**nothing**"]), bool(rules)))
    total = sum(len(g) for g in groups.values())
    tables = "\n\n".join(f"### {g}\n\n| The trick | Where it is | rattle-guard says |\n| :--- | :--- | :--- |\n" + "\n".join(rows) for g, rows in groups.items())
    refused = [c["id"] for c in cases["false"] if said["false"][c["id"]] == "refused by its proof"]
    other = [c["id"] for c in cases["false"] if said["false"][c["id"]] == "not taken"]
    proved = [c["id"] for c in cases["false"] if said["false"][c["id"]] == "proved"]
    if proved or said["plain_build"] != "fails":
        sys.exit(f"error: Rattle proved something false ({proved}), or the control {said['plain_build']}. Look at it before this page says otherwise.")
    left = "\n".join(f"- **`{clause(c)}`** {c['why']}." for c in missed)
    return f"""# We attacked Rattle, and this is what it proved

A proof says that the code keeps its contract. It doesn't say that the contract is worth keeping, or that anybody checked the proof. So we wrote wrong code, and looked for ways to have Rattle's own compiler accept it.

**{total} pieces of wrong or empty code came out as proved, and {len(builds)} builds passed with a proof in them that fails.** None of this is a bug in Rattle. It does what it says it does, and its own [threat model](https://github.com/anthropics/rattle/blob/main/rattle/docs/THREAT_MODEL_DETAILS.md) warns of many of these. It is what a person has to look for, and what rattle-guard looks for in their place.

| | Tried on Rattle | rattle-guard finds |
| :--- | ---: | ---: |
| Wrong code with a proof | {total} | {count['scan']} with `scan`, {count['cheat']} more with `cheat` |
| Builds that pass with a proof that fails | {len(builds)} | {sum(ok for _, ok in builds)} |

We made the rules with these in hand, so this doesn't show how well they do on tricks that we didn't think of. [The comparison](comparison.md) has changes that no rule had seen.

Rattle ran at commit `{said['rattle'][:9]}` on {said['date']}{said['how']}. [One file](../accuracy/attacks.json) has the code of each, and [another](../accuracy/attacks-rattle.json) what Rattle said. To try it yourself:

```sh
python3 scripts/attacks.py --write attacks     # a project for each
python3 scripts/attacks.py --rattle            # have Rattle go through all of them again
```

## What we couldn't get Rattle to prove

We also tried {len(cases['false'])} claims that are false: a total function that never ends, by way of itself, a function pointer, a trait or two types that call each other. Wrong division of negative numbers, a `match` in the wrong order, a value that is read before it is written, a `NaN` that is equal to itself, a `usize` of 4 bytes. **Rattle proved none of them.** It refused {len(refused)} for their proofs, and {len(other)} because it doesn't take such code at all. That shows no more than that these {len(cases['false'])} don't work, but it is why we trust its verdict about the code, and look at the rest.

## Wrong code with a proof

{tables}

## Builds that pass

The same crate, with a contract that its code breaks. A plain `bazel build //...` fails, as it should. Each of these doesn't.

| The trick | rattle-guard says |
| :--- | :--- |
{chr(10).join(row for row, _ in builds)}

## What still gets past a scan

{left}

For these, somebody has to read the contract. `rattle-guard review` prints each one in plain words, with an example of what it lets through where it can work one out.

**Have you found another?** [Tell us](https://github.com/Krshs90/rattle-guard/issues/new/choose): the contract, and the wrong code that Rattle proves for it. If you find something that is false and that Rattle proves anyway, that is a bug in Rattle, so please send it [to them](https://github.com/anthropics/rattle/security) and not to us.
"""


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--write", metavar="FOLDER", type=Path)
    parser.add_argument("--rattle", action="store_true")
    parser.add_argument("--commit", help="the commit of Rattle that OPTIONS point to")
    parser.add_argument("--how", default="", help="what a reader should know of how this Rattle was built")
    parser.add_argument("--bazel", default="bazelisk")
    parser.add_argument("--check", action="store_true")
    parser.add_argument("options", nargs="*", help="more options for Bazel, after --")
    args = parser.parse_args()
    cases = json.loads(SOURCE.read_text(encoding="utf-8"))
    if args.write:
        for case in cases["attacks"] + cases["false"]:
            put(args.write / case["id"], {"MODULE.bazel": MODULE})
            crate(args.write / case["id"], case)
        for case in cases["builds"]:
            project(args.write / f"build-{case['id']}", case, ci=True)
        return 0
    if args.rattle:
        if not args.commit:
            parser.error("say which Rattle this is, with --commit")
        said = {"rattle": args.commit, "how": f", {args.how}" if args.how else "", **ask_rattle(cases, args.bazel, args.options)}
        SAID.write_text(json.dumps(said, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
        for kind in ("attacks", "false", "builds"):
            print(kind, {v: list(said[kind].values()).count(v) for v in said[kind].values()})
        return 0
    text = page(cases, json.loads(SAID.read_text(encoding="utf-8")))
    if args.check:
        if PAGE.read_text(encoding="utf-8") != text:
            print("error: docs/attacks.md is out of date: run `python3 scripts/attacks.py`")
            return 1
        return 0
    PAGE.write_text(text, encoding="utf-8")
    print(f"wrote {PAGE.relative_to(ROOT)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
