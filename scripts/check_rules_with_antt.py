"""Checks two text rules against AnTT, Rattle's own proof assistant.

RG001 says that a postcondition always holds, and RG002 that a precondition
never does. This writes random claims about `x` and `result`, scans them, and
has AnTT try to prove each one, or its opposite. It fails if a rule fires on a
claim that AnTT can't prove, and counts the claims that AnTT proves and the
rule leaves out.

    ANTT=/path/to/antt ANTT_LIB=/path/to/rattle/antt/lib \\
        python3 scripts/check_rules_with_antt.py [how many] [seed]

`--table FILE` writes each claim where AnTT and the rule disagree, with what each
says. It doesn't say who is right: a rule can be too weak, and AnTT can know more
than the rule was ever meant to.
"""

import json
import os
import random
import re
import subprocess
import sys
import tempfile
from collections import Counter
from pathlib import Path

from check_with_antt import BIN, BOTTOM, HEADER, atom


def number(r: random.Random, names: list[str], depth: int) -> str:
    if depth == 0 or r.random() < 0.35:
        return r.choice([*names, *names, "0", "1", "2", "3"])
    left, right = number(r, names, depth - 1), number(r, names, depth - 1)
    pick = r.random()
    if pick < 0.75:
        return f"({left} {r.choice('+-*/%')} {right})"
    if pick < 0.9:
        return f"({left} ^ {r.choice([0, 1, 2])})"
    return f"({r.choice(['min', 'max'])} {atom(left)} {atom(right)})"


def claim(r: random.Random, names: list[str], depth: int) -> str:
    if depth == 0 or r.random() < 0.5:
        left = number(r, names, 2)
        right = left if r.random() < 0.15 else number(r, names, 2)
        # AnTT can't tell the type of `7 ≢ 2` alone.
        return f"0 + {left} {r.choice(['≡', '≢', '≤', '≤', '<'])} {right}"
    parts = [claim(r, names, depth - 1) for _ in range(2)]
    return f" {r.choice(['→', '⊎', '⊎', '×', '×', '↔'])} ".join(f"({p})" for p in parts)


def main() -> None:
    args = sys.argv[1:]
    table = None
    if "--table" in args:
        at = args.index("--table")
        table = Path(args[at + 1])
        del args[at : at + 2]
    args = [int(a) for a in args]
    count = args[0] if args else 300
    seed = args[1] if len(args) > 1 else random.randrange(1 << 30)
    r = random.Random(seed)
    # The clause, the claim in it, and what AnTT has to prove if the rule fires.
    cases = []
    for i in range(count):
        if i % 2 == 0:
            c = claim(r, ["x", "result"], 2)
            cases.append(("RG001", f"ensures {{ {c} }}", c, f"(x result : ℕ) → ({c})"))
        else:
            c = claim(r, ["x"], 2)
            cases.append(("RG002", f"requires {{ {c} }}", c, f"(x : ℕ) → ({c}) → ⊥"))
    with tempfile.TemporaryDirectory() as tmp:
        folder = Path(tmp)
        (folder / "crate/src").mkdir(parents=True)
        code = "".join(f"pub fn f{i}(x: u64) -> u64 {clause} {{ x }}\n" for i, (_, clause, _, _) in enumerate(cases))
        (folder / "crate/src/lib.rt").write_text(code, encoding="utf-8")
        ran = subprocess.run([BIN, "scan", folder / "crate", "--all", "--format", "json"], capture_output=True, text=True, check=True, encoding="utf-8")
        found = {(f["rule_id"], f["line"] - 1) for f in json.loads(ran.stdout)["findings"]}

        lib = os.environ["ANTT_LIB"]
        project = {"name": "claims", "mounts": {"std": lib, "native": f"{lib}/native"}, "native-extensions": ["nat"]}
        (folder / "antt-project.json").write_text(json.dumps(project))
        (folder / "src").mkdir()
        (folder / "src/Lib.antt").write_text("mod Claims\n")
        text = HEADER + BOTTOM + "".join(f"\nc{i} : {says}\nc{i} = grind\n" for i, (_, _, _, says) in enumerate(cases))
        (folder / "src/Claims.antt").write_text(text, encoding="utf-8")
        ran = subprocess.run([os.environ["ANTT"], "check", "src/Claims.antt"], cwd=folder, capture_output=True, text=True, check=False, encoding="utf-8")
        output = ran.stdout + ran.stderr
        done = re.search(r"(\d+) declaration\(s\) admitted, (\d+) rejected", output)
        unproved = {int(n) for n in re.findall(r"in `c(\d+)`", output)}
        if not done or int(done[2]) != len(unproved) or int(done[1]) + int(done[2]) != count + 1:
            raise SystemExit(f"seed {seed}: couldn't read what AnTT says:\n{output[-2000:]}")

    proved, agreed, wrong, rows = Counter(), Counter(), [], []
    for i, (rule, clause, c, _) in enumerate(cases):
        fires = (rule, i) in found
        if fires == (i in unproved):
            holds = "always holds" if rule == "RG001" else "never holds"
            rows.append(f"| {rule} | `{clause}` | {'not proved' if i in unproved else holds} | {holds if fires else 'no finding'} |")
        if i in unproved:
            wrong += [f"{rule}: {c}"] if fires else []
            continue
        proved[rule] += 1
        agreed[rule] += fires
    if table:
        table.write_text(
            "# Where a rule and AnTT disagree\n\n"
            f"`python3 scripts/check_rules_with_antt.py {count} {seed} --table FILE` wrote this. Of {count} random contracts, "
            f"AnTT and the rule disagree on these {len(rows)}.\n\n"
            "This table doesn't say who is right. A rule can be too weak, and AnTT can know more than the rule was ever meant to. "
            "\"Not proved\" means that AnTT's `grind` found no proof, and not that the claim is false.\n\n"
            "| Rule | Contract | AnTT says | The rule says |\n| :--- | :--- | :--- | :--- |\n" + "\n".join(rows) + "\n",
            encoding="utf-8",
        )
    if wrong:
        raise SystemExit(f"seed {seed}: AnTT can't prove what these findings say:\n" + "\n".join(wrong))
    counts = ", ".join(f"{rule} found {agreed[rule]} of {proved[rule]}" for rule in sorted(proved))
    print(f"seed {seed}: AnTT proved every finding. Of the claims that it proves, {counts}")


if __name__ == "__main__":
    main()
