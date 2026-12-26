"""Checks two text rules against AnTT, Rattle's own proof assistant.

RG001 says that a postcondition always holds, and RG002 that a precondition
never does. This writes random claims about `x` and `result`, scans them, and
has AnTT try to prove what the rule would say of each. It fails if a rule fires
on a claim that AnTT can't prove, and counts the claims that AnTT proves and the
rule leaves out.

The claims are built from a grammar, so AnTT can read and type every one, and
this fails if it can't. They look nothing like the contracts that people write.

    ANTT=/path/to/antt ANTT_LIB=/path/to/rattle/antt/lib \\
        python3 scripts/check_rules_with_antt.py [how many] [seed]

`--table FILE` writes each claim where AnTT and the rule disagree, and why the
rule stays silent.
"""

import hashlib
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


# Claims that this script made once, that a rule missed then, and that it may
# never miss again. There is one or more for each fix.
FIXED = [
    ("RG002", "0 + ((1 % 3) % (1 * 0)) ≢ 1", "divides by zero"),
    ("RG001", "0 + 2 ≤ (max 2 (1 + 0))", "`max` of two numbers"),
    ("RG002", "0 + 2 ≤ (min 3 (x - x))", "`min` of something unknown"),
    ("RG001", "0 + ((x % x) + (min 1 result)) ≤ 2", "`min` of something unknown"),
    ("RG001", "0 + 0 ≡ ((0 + 0) % (3 * result))", "`0 % x`"),
    ("RG002", "0 + ((x + 3) ^ 1) ≡ ((x + 0) ^ 1)", "`x + 3` against `x`"),
]

# Why a rule stays silent, whether it was meant to see this, and what to do.
WHY = {
    "zero": ("Divides by zero", "Yes", "Fix the rule"),
    "numbers": ("`min` or `max` of two numbers", "Yes", "Fix the rule"),
    "min": ("Has a `min` or `max` of something unknown", "In part", "Look at each. Most need the next row too"),
    "algebra": ("Needs algebra with `x` or `result`, such as `x * 2 - x ≡ x`", "No", "Known limitation. This needs a prover, and AnTT is one"),
}
WORK_OUT = {
    "+": lambda a, b: a + b, "-": lambda a, b: max(a - b, 0), "*": lambda a, b: a * b,
    "/": lambda a, b: a // b if b else 0, "%": lambda a, b: a % b if b else a,
    "^": lambda a, b: a**b, "min": min, "max": max,
}


def worked_out(claim: str, *, min_max: bool) -> str:
    """The same claim, with divisions by zero gone, and every sum of numbers done.
    With `min_max`, a `min` or `max` of two numbers is done too."""
    parts: list[str] = []

    def one(m: re.Match) -> str:
        inside = m[1].strip()
        words = inside.split()
        if len(words) == 1:
            return inside
        if len(words) == 3:
            name, a, b = words if words[0] in ("min", "max") else (words[1], words[0], words[2])
            if name in WORK_OUT and (min_max or name not in ("min", "max")):
                if a.isdigit() and b.isdigit():
                    return str(WORK_OUT[name](int(a), int(b)))
                if b == "0" and name in "/%":
                    return "0" if name == "/" else a
        parts.append(f"({inside})")
        return f"§{len(parts) - 1}"

    while "(" in claim:
        claim = re.sub(r"\(([^()]*)\)", one, claim)
    while "§" in claim:
        claim = re.sub(r"§(\d+)", lambda m: parts[int(m[1])], claim)
    return claim


def fired(cases: list[tuple[str, str]]) -> set[tuple[str, int]]:
    """Which rule fires on which claim, each given with the rule that it is for."""
    with tempfile.TemporaryDirectory() as tmp:
        word = {"RG001": "ensures", "RG002": "requires"}
        code = "".join(f"pub fn f{i}(x: u64) -> u64 {word[rule]} {{ {c} }} {{ x }}\n" for i, (rule, c) in enumerate(cases))
        (Path(tmp) / "lib.rt").write_text(code, encoding="utf-8")
        ran = subprocess.run([BIN, "scan", tmp, "--all", "--format", "json"], capture_output=True, text=True, check=True, encoding="utf-8")
        return {(f["rule_id"], f["line"] - 1) for f in json.loads(ran.stdout)["findings"]}


def reasons(silent: list[tuple[str, str]]) -> list[str]:
    """Why each claim gets no finding, by making it simpler until it does."""
    no_zero = fired([(rule, worked_out(c, min_max=False)) for rule, c in silent])
    no_numbers = fired([(rule, worked_out(c, min_max=True)) for rule, c in silent])
    return [
        "zero" if (rule, i) in no_zero
        else "numbers" if (rule, i) in no_numbers
        else "min" if re.search(r"\bmin |\bmax ", worked_out(c, min_max=True))
        else "algebra"
        for i, (rule, c) in enumerate(silent)
    ]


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
    # The rule, the claim, and what AnTT has to prove if the rule fires.
    cases = []
    for i in range(count):
        if i % 2 == 0:
            c = claim(r, ["x", "result"], 2)
            cases.append(("RG001", c, f"(x result : ℕ) → ({c})"))
        else:
            c = claim(r, ["x"], 2)
            cases.append(("RG002", c, f"(x : ℕ) → ({c}) → ⊥"))
    for rule, c, _ in FIXED:
        cases.append((rule, c, f"(x result : ℕ) → ({c})" if rule == "RG001" else f"(x : ℕ) → ({c}) → ⊥"))
    found = fired([(rule, c) for rule, c, _ in cases])

    with tempfile.TemporaryDirectory() as tmp:
        folder = Path(tmp)
        lib = os.environ["ANTT_LIB"]
        project = {"name": "claims", "mounts": {"std": lib, "native": f"{lib}/native"}, "native-extensions": ["nat"]}
        (folder / "antt-project.json").write_text(json.dumps(project))
        (folder / "src").mkdir()
        (folder / "src/Lib.antt").write_text("mod Claims\n")
        text = HEADER + BOTTOM + "".join(f"\nc{i} : {says}\nc{i} = grind\n" for i, (_, _, says) in enumerate(cases))
        (folder / "src/Claims.antt").write_text(text, encoding="utf-8")
        ran = subprocess.run([os.environ["ANTT"], "check", "src/Claims.antt"], cwd=folder, capture_output=True, text=True, check=False, encoding="utf-8")
        output = ran.stdout + ran.stderr
    done = re.search(r"(\d+) declaration\(s\) admitted, (\d+) rejected", output)
    # The only thing that may go wrong is that there is no proof. A claim that
    # AnTT can't read or type would say nothing about the rule.
    unproved = {int(n) for n in re.findall(r"NoProofFound: .*?\bin `c(\d+)`", output)}
    refuted = {int(n) for n in re.findall(r"NoProofFound: in `c(\d+)`.*the goal does not follow", output)}
    if not done or int(done[2]) != len(unproved) or int(done[1]) + int(done[2]) != len(cases) + 1:
        raise SystemExit(f"seed {seed}: couldn't read what AnTT says:\n{output[-2000:]}")

    again = [c for i, (_, c, _) in enumerate(FIXED, count) if i in unproved or (FIXED[i - count][0], i) not in found]
    if again:
        raise SystemExit("a rule misses what it was fixed to find:\n" + "\n".join(again))
    cases = cases[:count]
    unproved = {i for i in unproved if i < count}
    refuted &= unproved
    fires = [(rule, i) in found for i, (rule, _, _) in enumerate(cases)]
    wrong = [i for i in range(count) if fires[i] and i in unproved]
    silent = [i for i in range(count) if not fires[i] and i not in unproved]
    if table:
        version = subprocess.run([os.environ["ANTT"], "--version"], capture_output=True, text=True, check=True).stdout.strip()
        why = reasons([cases[i][:2] for i in silent])
        table.write_text(page(count, seed, version, cases, sum(fires), wrong, refuted, unproved, silent, why), encoding="utf-8")
        table.with_name(LISTED).write_bytes(contracts(cases))
    if wrong:
        raise SystemExit(f"seed {seed}: AnTT can't prove what these findings say:\n" + "\n".join(f"{cases[i][0]}: {cases[i][1]}" for i in wrong))
    proved = Counter(rule for i, (rule, _, _) in enumerate(cases) if i not in unproved)
    left = Counter(cases[i][0] for i in silent)
    counts = ", ".join(f"{rule} found {proved[rule] - left[rule]} of {proved[rule]}" for rule in sorted(proved))
    print(f"seed {seed}: AnTT proved all {sum(fires)} findings. Of the claims that it proves, {counts}")


# What earlier releases had with `400 1`: the release, the rule, how often it
# fired, how often of those without a proof, and how often AnTT has a proof. The
# contracts were the same.
EARLIER = [
    ("v0.8.2", "RG001", 42, 0, 56), ("v0.8.2", "RG002", 24, 0, 47),
    ("v0.8.3", "RG001", 51, 0, 56), ("v0.8.3", "RG002", 38, 0, 47),
]


EXPECTED = {
    ("v0.8.3", "RG001"): "1 of 56, for `min` and `max` of plain numbers",
    ("v0.8.3", "RG002"): "3 of 47, for `min` and `max` of plain numbers",
}


# Goes up with any change to what a seed makes, or to its order.
GENERATOR = 1

# All contracts of the page, beside it.
LISTED = "antt-contracts.txt"


def contracts(cases) -> bytes:
    """What the page's SHA-256 is of. The page says how this is written."""
    return "\n".join(f"{rule} {text}" for rule, text, *_ in cases).encode()


def page(count, seed, version, cases, fires, wrong, refuted, unproved, silent, why) -> str:
    clause = lambda i: f"`{'ensures' if cases[i][0] == 'RG001' else 'requires'} {{ {cases[i][1]} }}`"
    says = {"RG001": "always holds", "RG002": "never holds"}
    kinds = [k for k in WHY if k in why]
    per = Counter((k, cases[i][0]) for i, k in zip(silent, why))
    rules = sorted({cases[i][0] for i in silent})
    proved = Counter(rule for i, (rule, _, _) in enumerate(cases) if i not in unproved)
    silent_in, wrong_in = (Counter(cases[i][0] for i in which) for which in (silent, wrong))
    release = "v" + re.search(r'^version = "(.+)"', (Path(__file__).resolve().parents[1] / "Cargo.toml").read_text(encoding="utf-8"), re.M)[1]
    history = [e for e in EARLIER if (count, seed) == (400, 1) and e[0] != release]
    history += [(release, rule, p - silent_in[rule] + wrong_in[rule], wrong_in[rule], p) for rule, p in sorted(proved.items())]
    history.sort(key=lambda e: e[1])
    rows = [f"| {release} | {seed} | {cases[i][0]} | {clause(i)} | {'false' if i in refuted else 'not decided'} | {says[cases[i][0]]} | wrong, or not known |" for i in wrong]
    rows += [f"| {release} | {seed} | {cases[i][0]} | {clause(i)} | {says[cases[i][0]]} | no finding | {WHY[k][0]} |" for i, k in sorted(zip(silent, why), key=lambda t: (kinds.index(t[1]), t[0]))]
    out = [
        "# Where a rule and AnTT disagree", "",
        f"RG001 says that a postcondition always holds, and RG002 that a precondition never does. This is how often that is right on {count} random contracts, going by AnTT, Rattle's own proof assistant.", "",
        "| | Contracts |", "| :--- | ---: |",
        f"| **The rule fires, and AnTT has no proof** | **{len(wrong)} of {fires}** |",
        f"| The rule is silent, and AnTT has a proof | {len(silent)} of {count - len(unproved)} |", "",
        f"The first row is the one that must stay at zero, and the script fails if it doesn't. The second is what the rules miss. It is out of the {count - len(unproved)} contracts that say nothing, going by AnTT. The other {len(unproved)} aren't for these rules to find, so {len(silent)} of {count} is no error rate.", "",
        "For each rule, to compare between releases:", "",
        "| Rule | Release | Seed | Fires | Fires with no proof | AnTT has a proof | Found | Expected from the size of one fix, not measured |", "| :--- | :--- | ---: | ---: | ---: | ---: | ---: | :--- |",
        *(f"| {rule} | {of} | {seed} | {fired} | {bad} | {p} | {round(100 * (fired - bad) / p)}% | {EXPECTED.get((of, rule), "–")} |" for of, rule, fired, bad, p in history), "",
        "Read each rule on its own. The last column has how many contracts one fix had to find. The fixes in v0.8.3 went out together, so what each did alone was never measured.", "",
        "Why the rules miss the rest:", "",
        f"| Why the rule is silent | {' | '.join(rules)} | Meant to see it? | What to do |",
        f"| :--- |{' ---: |' * len(rules)} :--- | :--- |",
        *(f"| {WHY[k][0]} | {' | '.join(str(per[k, rule]) for rule in rules)} | {WHY[k][1]} | {WHY[k][2]} |" for k in kinds), "",
        "The script finds the reason by making the contract simpler until the rule fires. Whether the rule was meant to see it is our own call.", "",
        "## What was fixed", "",
        "The script made each of these once, and a rule missed it. Now it fails if that happens again.", "",
        "| Rule | Contract | What the rule didn't know |", "| :--- | :--- | :--- |",
        *(f"| {rule} | `{'ensures' if rule == 'RG001' else 'requires'} {{ {c} }}` | {what[0].upper() + what[1:]} |" for rule, c, what in FIXED), "",
        "## Run it again", "", "```sh", f"python3 scripts/check_rules_with_antt.py {count} {seed} --table FILE", "```", "",
        f"- **Seed:** {seed}. The same seed gives the same contracts.",
        f"- **Contracts:** `sha256:{hashlib.sha256(contracts(cases)).hexdigest()}`, {count} contracts on {count} lines, seed {seed}, generator v{GENERATOR}. Another seed or generator changes the digest and this line with it.",
        f"- **What is hashed:** the bytes of [`{LISTED}`]({LISTED}), so `sha256sum accuracy/{LISTED}` gives the same. It is UTF-8 text with one contract on each line, as `RULE CONTRACT` with one space between. The lines are in the order that the seed makes them, with LF between two lines and nothing after the last, so `wc -l` says {count - 1}. There are no keys to sort. To see if only the order changed, compare the digests of both files after `LC_ALL=C sort`.",
        f"- **AnTT:** `{version}`", "",
        "## What the contracts are", "",
        "- **None is malformed.** A grammar builds them, AnTT reads and types every one, and the script fails if it can't.",
        f"- **{round(100 * (count - len(unproved)) / count)}% are well-formed and say nothing**, going by AnTT. That is far more than in code that people write.",
        "- **None is realistic.** Each compares sums of `x`, `result` and the numbers 0 to 3, with `+ - * / % ^ min max`, up to two deep. Half join two or more of those with `×`, `⊎`, `→` or `↔`. People don't write contracts like that, so these shares say nothing about real projects. [The audit](../docs/audit.md) does.",
        f"- **AnTT gives up on some.** It shows that {len(refuted)} of the {len(unproved)} without a proof don't follow, and leaves {len(unproved - refuted)} undecided.",
        "- **Not covered:** definitions, lists, options, `elim`, quantifiers, and signs that the rules also read and AnTT may not, such as `==` and `&&`.", "",
        "## Every disagreement", "",
        "| Release | Seed | Rule | Contract | AnTT says | The rule says | Why |", "| :--- | ---: | :--- | :--- | :--- | :--- | :--- |", *rows, "",
    ]
    return "\n".join(out)


if __name__ == "__main__":
    main()
