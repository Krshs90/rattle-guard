"""Checks `rattle-guard passes` against AnTT, Rattle's own proof assistant.

It writes random claims about numbers, booleans, options and short lists, asks rattle-guard whether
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
HEADER = """from Prim.Native.Nat use max, min, suc, zero, ℕ, ◌%◌, ◌*◌, ◌+◌, ◌-◌, ◌/◌, ◌<◌, ◌^◌, ◌≤◌
from native.Bool use eqb, leb, ltb
from std.Bool use Bool, cond, false, not, true, ◌&&◌, ◌||◌
from native.List use drop, length, take
from std.List use List, [], map, ◌++◌, ◌∷◌
from std.Logic use Empty, ◌↔◌, ◌≢◌, ◌⊎◌
from std.Option use Option, none as None, some as Some
from std.Path use ◌≡◌
"""
BOTTOM = """
abbrev ⊥ : Type 0
⊥ = Empty

abbrev All : (ℕ → Type 0) → List ℕ → Type 0
All P [] = 0 ≤ 0
All P (x ∷ xs) = P x × All P xs
"""


# What a random part may use besides numbers: `(name, kind, how many arguments)`.
FUNCTIONS: list[tuple[str, str, int]] = []
NAMES: list[str] = []
# Whether claims may bind names. Definitions here don't.
ALSO_BINDS: list[bool] = []


def own(r: random.Random, depth: int, kind: str) -> str | None:
    """A call of one of the definitions, where there is one of this kind."""
    fitting = [(name, count) for name, k, count in FUNCTIONS if k == kind]
    if not fitting or r.random() < 0.7:
        return None
    name, count = r.choice(fitting)
    return f"({name} {' '.join(given(r, max(depth - 1, 0), name, i) for i in range(count))})"


def given(r: random.Random, depth: int, name: str, i: int) -> str:
    """What a call gives for an argument. The names of some say that it's a list."""
    if i == 0 and name.split(".")[-1].startswith("list_"):
        return numbers(r, min(depth, 1))
    # Definitions that call themselves go on for as long as this is large.
    if name.split(".")[-1].startswith("rec_"):
        return str(r.randrange(6))
    return atom(number(r, depth))


def numbers(r: random.Random, depth: int) -> str:
    """A list. Most stay short enough for rattle-guard to follow."""
    if depth == 0 or r.random() < 0.3:
        return r.choice(["(drop 9 ((0 + 1) ∷ []))", "((0 + 1) ∷ [])", "((0 + 2) ∷ 0 ∷ [])", "((0 + 0) ∷ 3 ∷ [])"])
    if call := own(r, depth, "List ℕ"):
        return call
    pick = r.random()
    if pick < 0.35:
        return f"({numbers(r, depth - 1)} ++ {numbers(r, depth - 1)})"
    if pick < 0.7:
        return f"({atom(number(r, depth - 1))} ∷ {numbers(r, depth - 1)})"
    return f"({r.choice(['take', 'drop'])} {atom(number(r, depth - 1))} {numbers(r, depth - 1)})"


def option(r: random.Random, depth: int) -> str:
    if r.random() < 0.3:
        return "None"
    if call := own(r, depth, "Option ℕ"):
        return call
    return f"(Some (0 + {atom(number(r, depth - 1))}))"


def number(r: random.Random, depth: int) -> str:
    if NAMES and r.random() < 0.3:
        return r.choice(NAMES)
    if depth == 0 or r.random() < 0.3:
        return str(r.choice([0, 0, 1, 1, 2, 3, 4, 7]))
    if call := own(r, depth, "ℕ"):
        return call
    pick = r.random()
    if pick < 0.12:
        return f"(length {numbers(r, depth - 1)})"
    if pick < 0.24:
        return f"(elim {option(r, depth)} [ Some v ↦ v + {atom(number(r, depth - 1))} | None ↦ {number(r, depth - 1)} ])"
    if pick < 0.7:
        op = r.choice(NUMBERS)
        return wrap(r, f"{number(r, depth - 1)} {op} {number(r, depth - 1)}", 0.4)
    if pick < 0.9:
        return f"({r.choice(['min', 'max'])} {atom(number(r, depth - 1))} {atom(number(r, depth - 1))})"
    return f"(cond {atom(boolean(r, depth - 1))} {atom(number(r, depth - 1))} {atom(number(r, depth - 1))})"


def boolean(r: random.Random, depth: int) -> str:
    if depth == 0 or r.random() < 0.3:
        return r.choice(["true", "false"])
    if call := own(r, depth, "Bool"):
        return call
    pick = r.random()
    if pick < 0.4:
        return wrap(r, f"{boolean(r, depth - 1)} {r.choice(['&&', '||'])} {boolean(r, depth - 1)}", 0.4)
    if pick < 0.6:
        return f"(not {atom(boolean(r, depth - 1))})"
    return f"({r.choice(['ltb', 'leb', 'eqb'])} {atom(number(r, depth - 1))} {atom(number(r, depth - 1))})"


def binding(r: random.Random) -> str:
    """A claim with a name of its own: `let`, `λ`, or for all or some numbers below a limit."""
    before = list(NAMES)
    name = r.choice(["q", "k"])
    NAMES[:] = [*before, name, name]
    body = f"0 + {number(r, 1)} {r.choice(['≡', '≢', '≤', '<'])} {number(r, 1)}"
    NAMES[:] = before
    few, pick = r.randrange(4), r.random()
    if pick < 0.25:
        return f"(let {name} = 0 + {atom(number(r, 1))} in {body})"
    if pick < 0.45:
        return f"(({name} : ℕ) → {name} < {few} → {body})"
    if pick < 0.65:
        return f"(({name} : ℕ) × ({name} < {few}) × ({body}))"
    if pick < 0.85:
        return f"(All (λ {name}. {body}) {numbers(r, 1)})"
    return f"((0 + 0) ∷ map (λ {name}. {name} + {atom(number(r, 0))}) {numbers(r, 1)} {r.choice(['≡', '≢'])} {numbers(r, 1)})"


def claim(r: random.Random, depth: int) -> str:
    if ALSO_BINDS and r.random() < 0.2:
        return binding(r)
    if call := own(r, depth, "Type 0"):
        return call
    if depth <= 1 or r.random() < 0.35:
        if r.random() < 0.3:
            return f"{boolean(r, 2)} {r.choice(['≡', '≢'])} {boolean(r, 2)}"
        if r.random() < 0.25:
            return f"{option(r, 2)} {r.choice(['≡', '≢'])} (Some (0 + {atom(number(r, 1))}))"
        if r.random() < 0.3:
            return f"(0 + 0) ∷ {numbers(r, 2)} {r.choice(['≡', '≢'])} {numbers(r, 2)}"
        # AnTT can't tell the type of `7 ≢ 2` alone.
        return f"0 + {number(r, 2)} {r.choice(['≡', '≢', '≤', '<', '<'])} {number(r, 2)}"
    op = r.choice(["→", "⊎", "×", "×", "⊎", "↔"])
    return wrap(r, f"{claim(r, depth - 1)} {op} {claim(r, depth - 1)}", 0.4)


def wrap(r: random.Random, text: str, chance: float) -> str:
    """Leaves most brackets out, so that the grouping is tested too."""
    return f"({text})" if r.random() < chance else text


def atom(text: str) -> str:
    return text if re.fullmatch(r"\w+|\([^()]*\)", text) else f"({text})"


def spec_files(r: random.Random) -> dict[str, str]:
    """Random definitions in two files. Later ones use earlier ones."""
    files, texts = {}, {"More": HEADER, "Lib": HEADER + "pub mod More\n"}
    exported = []
    for module in ("More", "Lib"):
        if module == "Lib":
            taken = [f for f in exported if r.random() < 0.5]
            if taken:
                texts["Lib"] += f"pub from {r.choice(['More', 'Rattle.claims.specs.More'])} use {', '.join(name for name, _, _ in taken)}\n"
            FUNCTIONS[:] = taken
        # Definitions with cases that call themselves.
        base = module.lower()
        for i in range(2):
            kind = r.choice(["ℕ", "Bool", "Type 0"])
            name, step = f"rec_{base}{i}", {"ℕ": "{} + {}", "Bool": "not ({}) || {}", "Type 0": "({}) ⊎ {}"}[kind]
            parts = {"ℕ": number, "Bool": boolean, "Type 0": claim}[kind]
            NAMES[:] = ["y"]
            first = parts(r, 1)
            NAMES[:] = ["n", "y"]
            more = parts(r, 1)
            texts[module] += f"\npub {name} : ℕ → ℕ → {kind}\n{name} zero y = {first}\n{name} (suc n) y = {step.format(f'{name} n y', f'({more})')}\n"
            FUNCTIONS.append((name, kind, 2))
            name = f"list_{base}{i}"
            NAMES[:] = ["x", "y"]
            more = parts(r, 1)
            NAMES[:] = []
            texts[module] += f"\npub {name} : List ℕ → {kind}\n{name} [] = {parts(r, 0)}\n{name} (x ∷ []) = {parts(r, 1)}\n{name} (x ∷ y ∷ rest) = {step.format(f'{name} (y ∷ rest)', f'({more})')}\n"
            FUNCTIONS.append((name, kind, 1))
        for i in range(6):
            kind, count = r.choice(["ℕ", "Bool", "Type 0"]), r.choice([1, 1, 2])
            NAMES[:] = ["x", "y"][:count]
            body = {"ℕ": number, "Bool": boolean, "Type 0": claim}[kind](r, 2)
            name = f"{module.lower()}{i}"
            arrows = f"({' '.join(NAMES)} : ℕ) → {kind}" if r.random() < 0.5 else " → ".join(["ℕ"] * count + [kind])
            texts[module] += f"\npub {name} : {arrows}\n{name} {' '.join(NAMES)} =\n    {body}\n"
            FUNCTIONS.append((name, kind, count))
        if module == "More":
            exported = list(FUNCTIONS)
            FUNCTIONS.clear()
    NAMES.clear()
    FUNCTIONS[:] = [(f"specs.{name}", kind, count) for name, kind, count in FUNCTIONS] + [(f"specs.More.{name}", kind, count) for name, kind, count in exported]
    files["specs/More.antt"], files["specs/Lib.antt"] = texts["More"], texts["Lib"]
    return files


def main() -> None:
    count = int(sys.argv[1]) if len(sys.argv) > 1 else 400
    seed = int(sys.argv[2]) if len(sys.argv) > 2 else random.randrange(1 << 30)
    r = random.Random(seed)
    specs = spec_files(r)
    ALSO_BINDS.append(True)
    claims = [claim(r, 3) for _ in range(count)]
    with tempfile.TemporaryDirectory() as tmp:
        folder = Path(tmp)
        source = "".join(f"pub fn f{i}() -> bool ensures {{ {c} }} {{ true }}\n" for i, c in enumerate(claims))
        (folder / "crate/src").mkdir(parents=True)
        (folder / "crate/src/lib.rt").write_text(source, encoding="utf-8")
        for name, text in specs.items():
            for home in ("crate", "claims"):
                path = folder / home / (name if home == "crate" else name.replace("specs/", "src/"))
                path.parent.mkdir(parents=True, exist_ok=True)
                # AnTT's copy is a library of its own, so its name there differs,
                # and `abbrev` lets `grind` see through its definitions.
                if home == "claims":
                    text = re.sub(r"^pub (?=\w+ :)", "abbrev pub ", text.replace("Rattle.claims.specs", "claimspecs"), flags=re.M)
                path.write_text(text, encoding="utf-8")
        ran = subprocess.run([BIN, "passes", folder / "crate", "--format", "json"], capture_output=True, text=True, check=True, encoding="utf-8")
        # Both answers fit a true claim about no result, and none fits a false one.
        verdicts = [f["verdict"] for f in json.loads(ran.stdout)["functions"]]

        lib = os.environ["ANTT_LIB"]
        project = {"name": "claimspecs", "mounts": {"Rattle.claims.specs": ".", "std": lib, "native": f"{lib}/native"}, "native-extensions": ["nat"]}
        (folder / "claims/antt-project.json").write_text(json.dumps(project | {"mounts": {k: v for k, v in project["mounts"].items() if v != "."}}))
        (folder / "antt-project.json").write_text(json.dumps(project | {"name": "claims", "mounts": project["mounts"] | {"Rattle.claims.specs": "claims"}}))
        (folder / "src").mkdir()
        (folder / "src/Lib.antt").write_text("mod Claims\n")
        text, wanted = HEADER + "use Rattle.claims.specs as specs\n" + BOTTOM, []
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
        if not done or int(done[1]) != len(wanted) + 2 or done[2] != "0":
            print("\n".join(l for l in output.splitlines() if "DependsOn" not in l)[:5000])
            for i in sorted({int(n) for n in re.findall(r"in `c(\d+)`", output)})[:10]:
                print(f"c{i}: {claims[i]}  rattle-guard: {verdicts[i]}")
            raise SystemExit(f"seed {seed}: AnTT disagrees")
    print(f"seed {seed}: AnTT proved all {len(wanted)} answers; {count - len(wanted)} left undecided")


if __name__ == "__main__":
    main()
