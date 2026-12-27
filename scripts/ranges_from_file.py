#!/usr/bin/env python3
"""Work out the ranges by owner again, from accuracy/ranges.json and nothing else.

    python3 ranges_from_file.py ranges.json

It needs no other file of this project. `audit_ranges.py` makes the numbers, and this one was written from what the file says
about them, so that it fails if the file leaves something out.
"""

import json
import random
import sys


def main() -> int:
    with open(sys.argv[1], encoding="utf-8") as f:
        said = json.load(f)
    wrong = 0
    for name, audit in said["audits"].items():
        owners = audit["owners_in_order"]
        draw = random.Random(said["seed"])
        shares = []
        for _ in range(said["draws"]):
            picked = [owners[draw.randrange(len(owners))] for _ in owners]
            shares.append(sum(right for _, right, _ in picked) / sum(decided for _, _, decided in picked))
        shares.sort()
        # Number 501 and number 19,500 of 20,000, counted from 1.
        cut = said["draws"] // 40
        got = [round(100 * shares[cut], 1), round(100 * shares[-cut - 1], 1)]
        same = got == audit["by_owner"]
        wrong += not same
        print(f"{'ok  ' if same else 'FAIL'} {name}: {got[0]} to {got[1]}, and the file says {audit['by_owner'][0]} to {audit['by_owner'][1]}")
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main())
