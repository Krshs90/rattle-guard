"""Checks `rattle-guard passes` against AnTT, Rattle's own proof assistant.

It writes random claims about numbers and booleans, asks rattle-guard whether
each one is true, and has AnTT prove that answer. A claim that rattle-guard
leaves undecided isn't checked.

    ANTT=/path/to/antt ANTT_LIB=/path/to/rattle/antt/lib \\
        python3 scripts/check_with_antt.py [how many] [seed]
"""

import json
import os
import random
import re
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BIN = ROOT / "target/release/rattle-guard"

NUMBERS = ["+", "-", "*", "/", "%", "^"]
HEADER = """from Prim.Native.Nat use max, min, ℕ, ◌%◌, ◌*◌, ◌+◌, ◌-◌, ◌/◌, ◌<◌, ◌^◌, ◌≤◌
from native.Bool use eqb, leb, ltb
from std.Bool use cond, false, not, true, ◌&&◌, ◌||◌
from std.Logic use Empty, ◌↔◌, ◌≢◌, ◌⊎◌
from std.Path use ◌≡◌

abbrev ⊥ : Type 0
⊥ = Empty
"""


def number(r: random.Random, depth: int) -> str:
    if depth == 0 or r.random() < 0.3:
        return str(r.choice([0, 0, 1, 1, 2, 3, 4, 7]))
    pick = r.random()
    if pick < 0.7:
        op = r.choice(NUMBERS)
        return wrap(r, f"{number(r, depth - 1)} {op} {number(r, depth - 1)}", 0.4)
    if pick < 0.9:
        return f"({r.choice(['min', 'max'])} {atom(number(r, depth - 1))} {atom(number(r, depth - 1))})"
    return f"(cond {atom(boolean(r, depth - 1))} {atom(number(r, depth - 1))} {atom(number(r, depth - 1))})"


def boolean(r: random.Random, depth: int) -> str:
    if depth == 0 or r.random() < 0.3:
        return r.choice(["true", "false"])
    pick = r.random()
    if pick < 0.4:
        return wrap(r, f"{boolean(r, depth - 1)} {r.choice(['&&', '||'])} {boolean(r, depth - 1)}", 0.4)
    if pick < 0.6:
        return f"(not {atom(boolean(r, depth - 1))})"
    return f"({r.choice(['ltb', 'leb', 'eqb'])} {atom(number(r, depth - 1))} {atom(number(r, depth - 1))})"


def claim(r: random.Random, depth: int) -> str:
    if depth <= 1 or r.random() < 0.35:
        if r.random() < 0.3:
            return f"{boolean(r, 2)} {r.choice(['≡', '≢'])} {boolean(r, 2)}"
        # AnTT can't tell the type of `7 ≢ 2` alone.
        return f"0 + {number(r, 2)} {r.choice(['≡', '≢', '≤', '<', '<'])} {number(r, 2)}"
    op = r.choice(["→", "⊎", "×", "×", "⊎", "↔"])
    return wrap(r, f"{claim(r, depth - 1)} {op} {claim(r, depth - 1)}", 0.4)


def wrap(r: random.Random, text: str, chance: float) -> str:
    """Leaves most brackets out, so that the grouping is tested too."""
    return f"({text})" if r.random() < chance else text


def atom(text: str) -> str:
    return text if re.fullmatch(r"\w+|\([^()]*\)", text) else f"({text})"


def main() -> None:
    count = int(sys.argv[1]) if len(sys.argv) > 1 else 400
    seed = int(sys.argv[2]) if len(sys.argv) > 2 else random.randrange(1 << 30)
    r = random.Random(seed)
    claims = [claim(r, 3) for _ in range(count)]
    with tempfile.TemporaryDirectory() as tmp:
        folder = Path(tmp)
        source = "".join(f"pub fn f{i}() -> bool ensures {{ {c} }} {{ true }}\n" for i, c in enumerate(claims))
        (folder / "lib.rt").write_text(source, encoding="utf-8")
        ran = subprocess.run([BIN, "passes", folder / "lib.rt", "--format", "json"], capture_output=True, text=True, check=True, encoding="utf-8")
        # Both answers fit a true claim about no result, and none fits a false one.
        verdicts = [f["verdict"] for f in json.loads(ran.stdout)["functions"]]

        lib = os.environ["ANTT_LIB"]
        project = {"name": "claims", "mounts": {"std": lib, "native": f"{lib}/native"}, "native-extensions": ["nat"]}
        (folder / "antt-project.json").write_text(json.dumps(project))
        (folder / "src").mkdir()
        (folder / "src/Lib.antt").write_text("mod Claims\n")
        text, wanted = HEADER, []
        for i, (c, verdict) in enumerate(zip(claims, verdicts, strict=True)):
            if verdict not in ("several", "nothing"):
                continue
            wanted.append(i)
            says = f"({c})" if verdict == "several" else f"({c}) → ⊥"
            text += f"\nc{i} : {says}\nc{i} = grind\n"
        (folder / "src/Claims.antt").write_text(text, encoding="utf-8")
        ran = subprocess.run([os.environ["ANTT"], "check", "src/Claims.antt"], cwd=folder, capture_output=True, text=True, check=False, encoding="utf-8")
        output = ran.stdout + ran.stderr
        done = re.search(r"(\d+) declaration\(s\) admitted, (\d+) rejected", output)
        if not done or int(done[1]) != len(wanted) + 1 or done[2] != "0":
            print(output[:4000])
            for i in sorted({int(n) for n in re.findall(r"in `c(\d+)`", output)})[:10]:
                print(f"c{i}: {claims[i]}  rattle-guard: {verdicts[i]}")
            raise SystemExit(f"seed {seed}: AnTT disagrees")
    print(f"seed {seed}: AnTT proved all {len(wanted)} answers; {count - len(wanted)} left undecided")


if __name__ == "__main__":
    main()
