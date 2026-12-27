#!/usr/bin/env python3
"""Work out the ranges by owner again, from accuracy/ranges.json and nothing else.

    python3 ranges_from_file.py ranges.json

It needs no other file of this project. `audit_ranges.py` makes the numbers, and this one was written from what the file says
about them, so that it fails if the file leaves something out.
"""

import json
import random
import sys


class Counted(random.Random):
    """Counts the 32-bit outputs that a pick takes, and keeps them."""

    def __init__(self, seed: str, version: int) -> None:
        super().__init__()
        self.seed(seed, version)
        self.outputs = []

    def getrandbits(self, bits: int) -> int:
        self.outputs.append(super().getrandbits(32))
        return self.outputs[-1] >> (32 - bits)


def try_vectors(said: dict) -> int:
    """The short runs in the file: each output, each pick, and how many outputs the picks took."""
    wrong = 0
    for vector in said["vectors"]:
        draw = Counted(vector["seed"], vector["seed_version"])
        picks = [draw.randrange(vector["n"]) for _ in vector["five_picks"]]
        used = list(draw.outputs)
        after = [draw.getrandbits(32) for _ in vector["next_two_outputs"]]
        got = {
            "bits": vector["n"].bit_length(),
            "outputs_used": len(used),
            "32_bit_outputs": used,
            "their_top_bits": [x >> (32 - vector["bits"]) for x in used],
            "five_picks": picks,
            "next_two_outputs": after,
        }
        bad = [key for key, value in got.items() if value != vector[key]]
        wrong += bool(bad)
        print(f"{'FAIL' if bad else 'ok  '} vector for {vector['n']}: {len(used)} outputs for {len(picks)} picks" + (f", and these differ: {', '.join(bad)}" if bad else ""))
        # The generator makes 624 at a time, so this goes on into the second batch.
        while len(draw.outputs) < 626:
            draw.getrandbits(32)
        same = draw.outputs[623:626] == said["outputs_624_to_626"]
        wrong += not same
        print(f"{'ok  ' if same else 'FAIL'} vector for {vector['n']}: outputs 624 to 626")
    return wrong


def main() -> int:
    with open(sys.argv[1], encoding="utf-8") as f:
        said = json.load(f)
    wrong = try_vectors(said["golden_vectors"])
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
