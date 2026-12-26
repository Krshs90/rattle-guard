#!/usr/bin/env python3
"""Works out the ranges of the newest set of changes in docs/comparison.md, from the two files in accuracy/.

    python3 scripts/change_ranges.py

A change of one owner's code is much like the next, so the range by owner draws whole owners again.
"""

import json
import random
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
from audit_ranges import DRAWS, exact, wilson  # noqa: E402

SEED = "change-ranges-1"
# The owner of the code behind each change that got the wrong answer. The changes themselves aren't in this repository.
WRONG = {147: "papaonlegs", 418: "jiayaoqijia", 436: "vnishchay"}


def main() -> None:
    owners = json.loads((ROOT / "accuracy/held-out-3.json").read_text(encoding="utf-8"))["owners"]
    row = next(r for r in json.loads((ROOT / "accuracy/releases-held-out-3.json").read_text(encoding="utf-8"))["releases"] if r["version"] == "0.13.0")
    assert sorted(WRONG) == row["wrong_cases"], "WRONG is for other cases"
    show = lambda r: f"{r[0]:.2%} to {r[1]:.2%}"  # noqa: E731
    for key, right_is_hit in (("weaker", True), ("harmless", False)):
        parts = {}
        for owner, n in owners.items():
            bad = sum(o == owner and (c == 147) == right_is_hit for c, o in WRONG.items())
            if n[key]:
                parts[owner] = (n[key] - bad if right_is_hit else bad, n[key])
        k, n = (sum(p[i] for p in parts.values()) for i in (0, 1))
        rng, shares, all_ = random.Random(SEED), [], sorted(parts)
        for _ in range(DRAWS):
            some = [parts[all_[rng.randrange(len(all_))]] for _ in all_]
            shares.append(sum(a for a, _ in some) / sum(b for _, b in some))
        shares.sort()
        most = max(parts, key=lambda o: parts[o][1])
        rest = [p for o, p in parts.items() if o != most]
        clean = sum(a == (b if right_is_hit else 0) for a, b in parts.values())
        print(f"{'Caught' if right_is_hit else 'False alarms'}: {k} of {n}, from {len(parts)} owners")
        print(f"  Clopper-Pearson {show(exact(k, n))}, Wilson {show(wilson(k, n))}")
        print(f"  by owner {show((shares[int(DRAWS * .025)], shares[int(DRAWS * .975) - 1]))} (bootstrap, seed {SEED!r}, {DRAWS:,} draws)")
        print(f"  no mistake at all for {clean} of {len(parts)} owners: {show(exact(clean, len(parts)))} of owners")
        print(f"  {most} has {parts[most][1]} of them. Without: {sum(a for a, _ in rest)} of {sum(b for _, b in rest)}")


if __name__ == "__main__":
    main()
