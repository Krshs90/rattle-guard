#!/usr/bin/env python3
"""Works out the ranges in docs/audit.md from its own tables of findings.

    python3 scripts/audit_ranges.py            # print them all
    python3 scripts/audit_ranges.py --check    # fail if a table, a seed or a range isn't what was recorded
    python3 scripts/audit_ranges.py --record   # write accuracy/ranges.json, and try 100 other seeds (a few minutes)

By owner is a bootstrap: whole owners are drawn again, each with all of its findings. The numbers are drawn by `random.Random`
of Python's standard library, which is the Mersenne Twister, with a text as its seed. Nothing else is needed.
accuracy/ranges.json has the seed, the Python that it ran on, and the SHA-256 of the rows of each table.
"""

import hashlib
import json
import math
import platform
import random
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SEED, DRAWS, OTHERS = "audit-ranges-1", 20_000, 100
INTERVAL = "95%, from the 2.5th to the 97.5th percentile of the draws (a percentile interval, not BCa), each a resample of whole owners"
QUANTILES = f"no interpolation: of the {DRAWS:,} sorted shares, number {int(DRAWS * 0.025) + 1:,} and number {int(DRAWS * 0.975):,}, counted from 1"
DRAW = "the generator starts from the seed again for each audit. For each resample, n times randrange(n), over the n owners in the order of owners_in_order. Its share is the sum of right over the sum of decided"
# So that another language can give the same draws. This is what CPython does, and we checked it with a Mersenne Twister written from scratch.
SAMPLING = "randrange(n) takes the top b bits of the generator's next 32-bit output, where b is n.bit_length(), and takes the next output instead while the number is n or more"
SEEDING = "the UTF-8 bytes of the text, followed by their SHA-512, are read as one big-endian number. Its 32-bit words, lowest first, are the array that seeds the Mersenne Twister (init_by_array)"
# To compare another generator with before it runs all of it. `ranges_from_file.py` reads these from the file and tries them.
# The generator makes 624 outputs at a time, so number 625 is the first one that needs its state brought up to date.
VECTOR_NOTE = "the generator starts from the seed again for each n. Outputs are counted from 1"
VECTOR_WHY = "13 needs 4 bits. 16 is a power of two and needs 5 bits, though its largest pick has 4. A mask made for 15 draws nothing again there and gives picks that look fine. Eight picks, since the first five never draw n itself, and a limit that is one too high would pass. One of our audits has 16 owners, and with that mistake its range is 24.1 to 70.0 in place of 23.5 to 70.4"

VECTOR_BATCH = "625 is the first output of the second batch. A generator that never makes a second batch has the first output again there, and one that starts it an output early is wrong at 624"
# What that mistake gives for the audit with 16 owners, so that a test can tell the two apart.
MISTAKE = {"audit": "Seventh, first draw", "bits": 4, "by_owner": [24.1, 70.0]}


def vectors() -> dict:
    out = []
    for n in (13, 16):
        picks, outputs, raw, bits = random.Random(SEED), random.Random(SEED), [], n.bit_length()
        first = [picks.randrange(n) for _ in range(8)]
        while sum(x >> (32 - bits) < n for x in raw) < 8:
            raw.append(outputs.getrandbits(32))
        out.append({"seed": SEED, "seed_version": 2, "n": n, "bits": bits, "outputs_used": len(raw), "32_bit_outputs": raw, "their_top_bits": [x >> (32 - bits) for x in raw], "picks": first, "next_two_outputs": [picks.getrandbits(32) for _ in range(2)]})
    long = random.Random(SEED)
    return {"note": VECTOR_NOTE, "why_13_and_16": VECTOR_WHY, "vectors": out, "outputs_624_to_626": [long.getrandbits(32) for _ in range(626)][623:], "about_625": VECTOR_BATCH, "wrong_on_purpose": MISTAKE}


RECORD = ROOT / "accuracy/ranges.json"
ROW = r"^\| *\d+ \|(?: (First|Second) \|)?(?: (Yes|No) \|)? RG\d+ \| ([\w.-]+)/[^|]*\| (True|False|Undecidable)"


def exact(k: int, n: int) -> tuple[float, float]:
    """Clopper and Pearson's interval, 95%."""
    def tail(p: float, ks: range) -> float:
        return sum(math.comb(n, i) * p**i * (1 - p) ** (n - i) for i in ks)

    def solve(rises: bool, ks: range) -> float:
        low, high = 0.0, 1.0
        for _ in range(60):
            mid = (low + high) / 2
            low, high = (mid, high) if (tail(mid, ks) < 0.025) == rises else (low, mid)
        return low

    return (solve(True, range(k, n + 1)) if k else 0.0, solve(False, range(k + 1)) if k < n else 1.0)


def wilson(k: int, n: int) -> tuple[float, float]:
    z, p = 1.959964, k / n
    mid, half = p + z * z / (2 * n), z * math.sqrt(p * (1 - p) / n + z * z / (4 * n * n))
    return (mid - half) / (1 + z * z / n), (mid + half) / (1 + z * z / n)


def bootstrap(parts: list[tuple[int, int]], seed: str) -> tuple[float, float]:
    """`parts` has the hits and the size of each owner, in the order of their names."""
    draw, shares = random.Random(seed), []
    for _ in range(DRAWS):
        some = [parts[draw.randrange(len(parts))] for _ in parts]
        shares.append(sum(t for t, _ in some) / sum(n for _, n in some))
    shares.sort()
    return shares[int(DRAWS * 0.025)], shares[int(DRAWS * 0.975) - 1]


def tables() -> dict[str, tuple[str, list[tuple[str, bool]]]]:
    """The rows of each audit as they stand on the page, and the owner and the call of each decided finding."""
    page, out = (ROOT / "docs/audit.md").read_text(encoding="utf-8"), {}
    for name in ("Fifth", "Sixth", "Seventh"):
        part = page.split(f"\n## {name} audit\n", 1)[1].split("\n## ")[0]
        rows = [(line, m) for line in part.split("\n") if (m := re.match(ROW, line))]
        kinds = {name: lambda m: True}
        if name == "Seventh":
            kinds = {f"{name}, first draw": lambda m: m[1] == "First", f"{name}, second draw": lambda m: m[1] == "Second", f"{name}, still reported": lambda m: m[2] == "Yes"}
        for what, fits in kinds.items():
            some = [(line, m) for line, m in rows if fits(m)]
            out[what] = ("\n".join(line for line, _ in some), [(m[3].lower(), m[4] == "True") for _, m in some if m[4] != "Undecidable"])
    return out


def work_out(rows: str, calls: list[tuple[str, bool]]) -> tuple[dict, list[tuple[int, int]]]:
    k, n = sum(c for _, c in calls), len(calls)
    names = sorted({o for o, _ in calls})
    parts = [(sum(c for o, c in calls if o == owner), sum(o == owner for o, _ in calls)) for owner in names]
    in_percent = lambda r: [round(x * 100, 1) for x in r]  # noqa: E731
    return {"right": k, "decided_findings": n, "owners": len(parts), "rows_sha256": hashlib.sha256(rows.encode()).hexdigest(),
            "by_finding_wilson": in_percent(wilson(k, n)), "by_finding_exact": in_percent(exact(k, n)), "by_owner": in_percent(bootstrap(parts, SEED)),
            # Another order gives other draws.
            "owners_in_order": [[owner, *part] for owner, part in zip(names, parts)]}, parts


def main() -> None:
    found = {name: work_out(*table) for name, table in tables().items()}
    known = json.loads(RECORD.read_text(encoding="utf-8")) if RECORD.exists() else {}
    if "--record" in sys.argv:
        for row, parts in found.values():
            ends = [bootstrap(parts, f"other-{i}") for i in range(OTHERS)]
            row["by_owner_with_100_other_seeds"] = {what: [round(min(e[i] for e in ends) * 100, 1), round(max(e[i] for e in ends) * 100, 1)] for i, what in enumerate(("low_end", "high_end"))}
        known = {"seed": SEED, "draws": DRAWS, "interval": INTERVAL, "quantiles": QUANTILES, "draw": DRAW, "sampling": SAMPLING, "seeding": SEEDING, "seed_version": "2, the default of random.Random(text)", "golden_vectors": vectors(), "owners_in_order": "lower case, by Unicode code point: [owner, right, decided]", "rounding": "percent, to one decimal place. --check compares that and not the floats", "generator": "random.Random (Mersenne Twister) of the standard library, seeded with a text", "python": f"{platform.python_implementation()} {platform.python_version()}",
                 "hashed": "the rows of the table in docs/audit.md, joined by line feeds, in UTF-8", "audits": {name: row for name, (row, _) in found.items()}}
        text = re.sub(r'\[\s+("[^"]*"),\s+(\d+),\s+(\d+)\s+\]', r"[\1, \2, \3]", json.dumps(known, indent=1, ensure_ascii=False))
        RECORD.write_text(text + "\n", encoding="utf-8")
    bad = [name for name, (row, _) in found.items() if any(known.get("audits", {}).get(name, {}).get(key) != value for key, value in row.items())] or [known.get(key) for key in ("seed", "draws", "interval", "quantiles", "draw", "sampling", "seeding", "golden_vectors")] != [SEED, DRAWS, INTERVAL, QUANTILES, DRAW, SAMPLING, SEEDING, vectors()]
    if "--check" in sys.argv and bad:
        sys.exit(f"these aren't as recorded in accuracy/ranges.json, on {platform.python_implementation()} {platform.python_version()}: {bad}")
    print(f"seed {SEED!r}, {DRAWS:,} draws, {platform.python_implementation()} {platform.python_version()}")
    show = lambda r: f"{r[0]}–{r[1]}%"  # noqa: E731
    for name, (row, _) in found.items():
        print(f"{name}: {row['right']} of {row['decided_findings']} findings right, by {row['owners']} owners (table {row['rows_sha256'][:12]})")
        print(f"  by finding: Wilson {show(row['by_finding_wilson'])}, exact {show(row['by_finding_exact'])}. By owner: {show(row['by_owner'])}")
        if other := row.get("by_owner_with_100_other_seeds"):
            print(f"  that repeats: with 100 other seeds, the low end is {show(other['low_end'])} and the high end {show(other['high_end'])}")


if __name__ == "__main__":
    main()
