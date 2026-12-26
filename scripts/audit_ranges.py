#!/usr/bin/env python3
"""Works out the ranges in docs/audit.md from its own tables of findings.

    python3 scripts/audit_ranges.py Fifth Sixth

By owner is a bootstrap: whole owners are drawn again, each with all of its findings. The seed is below.
"""

import math
import random
import re
import sys
from pathlib import Path

SEED, DRAWS = "audit-ranges-1", 20_000
PAGE = (Path(__file__).resolve().parents[1] / "docs/audit.md").read_text(encoding="utf-8")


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


def by_owner(calls: list[tuple[str, bool]]) -> tuple[float, float]:
    owners = sorted({o for o, _ in calls})
    parts = [(sum(c for o, c in calls if o == owner), sum(o == owner for o, _ in calls)) for owner in owners]
    draw, shares = random.Random(SEED), []
    for _ in range(DRAWS):
        some = [parts[draw.randrange(len(parts))] for _ in parts]
        shares.append(sum(t for t, _ in some) / sum(n for _, n in some))
    shares.sort()
    return shares[int(DRAWS * 0.025)], shares[int(DRAWS * 0.975) - 1]


def tell(name: str, rows: list[tuple[str, str, str, str]]) -> None:
    calls = [(owner.lower(), call == "True") for _, _, owner, call in rows if call != "Undecidable"]
    k, n = sum(c for _, c in calls), len(calls)
    show = lambda r: f"{r[0]:.1%} to {r[1]:.1%}"
    print(f"{name}: {k} of {n}, {k / n:.0%}, {len({o for o, _ in calls})} owners")
    print(f"  Wilson {show(wilson(k, n))}, Clopper-Pearson {show(exact(k, n))}, by owner {show(by_owner(calls))} (seed {SEED!r}, {DRAWS:,} draws)")


if __name__ == "__main__":
    for name in sys.argv[1:]:
        part = PAGE.split(f"\n## {name} audit\n", 1)[1].split("\n## ")[0]
        rows = re.findall(r"^\| *\d+ \|(?: (First|Second) \|)?(?: (Yes|No) \|)? RG\d+ \| ([\w.-]+)/[^|]*\| (True|False|Undecidable)", part, flags=re.M)
        if not rows:
            sys.exit(f"no findings in a table under '## {name} audit'")
        if name == "Seventh":
            for what, some in (("first draw", [r for r in rows if r[0] == "First"]), ("second draw", [r for r in rows if r[0] == "Second"]), ("still reported", [r for r in rows if r[1] == "Yes"])):
                tell(f"{name}, {what}", some)
            continue
        tell(name, rows)
