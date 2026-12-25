"""Checks two text rules against AnTT, Rattle's own proof assistant.

RG001 says that a postcondition always holds, and RG002 that a precondition
never does. This writes random claims about `x` and `result`, scans them, and
has AnTT try to prove each one, or its opposite. It fails if a rule fires on a
claim that AnTT can't prove, and counts the claims that AnTT proves and the
rule leaves out.

    ANTT=/path/to/antt ANTT_LIB=/path/to/rattle/antt/lib \\
        python3 scripts/check_rules_with_antt.py [how many] [seed]

`--show` lists what the rules leave out.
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
    show = "--show" in sys.argv
    args = [int(a) for a in sys.argv[1:] if a != "--show"]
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

    proved, agreed, wrong = Counter(), Counter(), []
    for i, (rule, _, c, _) in enumerate(cases):
        fires = (rule, i) in found
        if i in unproved:
            wrong += [f"{rule}: {c}"] if fires else []
            continue
        proved[rule] += 1
        agreed[rule] += fires
        if show and not fires:
            print(f"left out by {rule}: {c}")
    if wrong:
        raise SystemExit(f"seed {seed}: AnTT can't prove what these findings say:\n" + "\n".join(wrong))
    counts = ", ".join(f"{rule} found {agreed[rule]} of {proved[rule]}" for rule in sorted(proved))
    print(f"seed {seed}: AnTT proved every finding. Of the claims that it proves, {counts}")


if __name__ == "__main__":
    main()
