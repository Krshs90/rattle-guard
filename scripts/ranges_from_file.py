#!/usr/bin/env python3
"""Work out the ranges by owner again, from accuracy/ranges.json and nothing else.

    python3 ranges_from_file.py ranges.json                  # work them out and compare
    python3 ranges_from_file.py ranges.json --try-mistakes   # see that a mistake in the file or the generator is noticed

It needs no other file of this project. `audit_ranges.py` makes the numbers, and this one was written from what the file says
about them, so that it fails if the file leaves something out.
"""

import copy
import json
import random
import sys


class Counted(random.Random):
    """Counts the 32-bit outputs that a pick takes, and keeps them."""

    def __init__(self, seed: str, version: int) -> None:
        super().__init__()
        self.seed(seed, version)
        self.outputs = []

    def output(self) -> int:
        return super().getrandbits(32)

    def getrandbits(self, bits: int) -> int:
        self.outputs.append(self.output())
        return self.outputs[-1] >> (32 - bits)


class NoSecondBatch(Counted):
    """Wrong on purpose: gives the first 624 outputs again and again."""

    def output(self) -> int:
        at = len(self.outputs)
        return super().output() if at < 624 else self.outputs[at - 624]


class EarlySecondBatch(Counted):
    """Wrong on purpose: leaves out the last output of the first batch."""

    def output(self) -> int:
        if len(self.outputs) == 623:
            super().output()
        return super().output()


class ShortMask(Counted):
    """Wrong on purpose: takes the bits that n - 1 needs, and not those of n."""

    def randrange(self, n: int) -> int:
        while (pick := self.getrandbits((n - 1).bit_length())) >= n:
            pass
        return pick


class HighLimit(Counted):
    """Wrong on purpose: draws again only above n, so that it can pick n itself."""

    def randrange(self, n: int) -> int:
        while (pick := self.getrandbits(n.bit_length())) > n:
            pass
        return pick


def wrong_vectors(said: dict, make=Counted) -> list[str]:
    """What differs in the short runs of the file: each output, each pick, and how many outputs the picks took."""
    wrong = []
    for vector in said["vectors"]:
        draw = make(vector["seed"], vector["seed_version"])
        picks = [draw.randrange(vector["n"]) for _ in vector["picks"]]
        used = list(draw.outputs)
        after = [draw.getrandbits(32) for _ in vector["next_two_outputs"]]
        # On into the second batch of 624.
        while len(draw.outputs) < 626:
            draw.getrandbits(32)
        got = {
            "bits": vector["n"].bit_length(),
            "outputs_used": len(used),
            "32_bit_outputs": used,
            "their_top_bits": [x >> (32 - vector["bits"]) for x in used],
            "picks": picks,
            "next_two_outputs": after,
        }
        wrong += [f"{key} for {vector['n']}" for key, value in got.items() if value != vector[key]]
        wrong += [f"output {at} for {vector['n']}" for at, value in zip((624, 625, 626), said["outputs_624_to_626"], strict=True) if draw.outputs[at - 1] != value]
    return wrong


def range_of(owners: list, draws: int, draw: random.Random) -> list[float]:
    shares = []
    for _ in range(draws):
        picked = [owners[draw.randrange(len(owners))] for _ in owners]
        shares.append(sum(right for _, right, _ in picked) / sum(decided for _, _, decided in picked))
    shares.sort()
    # Number 501 and number 19,500 of 20,000, counted from 1.
    cut = draws // 40
    return [round(100 * shares[cut], 1), round(100 * shares[-cut - 1], 1)]


def compare(said: dict) -> int:
    wrong = wrong_vectors(said["golden_vectors"])
    print(f"FAIL the vectors differ in: {', '.join(wrong)}" if wrong else "ok   the vectors")
    failed = bool(wrong)
    for name, audit in said["audits"].items():
        got = range_of(audit["owners_in_order"], said["draws"], random.Random(said["seed"]))
        same = got == audit["by_owner"]
        failed |= not same
        print(f"{'ok  ' if same else 'FAIL'} {name}: {got[0]} to {got[1]}, and the file says {audit['by_owner'][0]} to {audit['by_owner'][1]}")
    # The range that a known mistake gives. It looks right, so it's here to be told apart.
    mistake = said["golden_vectors"]["wrong_on_purpose"]
    audit = said["audits"][mistake["audit"]]
    owners = audit["owners_in_order"]
    got = range_of(owners, said["draws"], ShortMask(said["seed"], 2))
    same = got == mistake["by_owner"] != audit["by_owner"] and (len(owners) - 1).bit_length() == mistake["bits"]
    failed |= not same
    print(f"{'ok  ' if same else 'FAIL'} with a mask of {mistake['bits']} bits, {mistake['audit']} is {got[0]} to {got[1]}, and the file says {mistake['by_owner'][0]} to {mistake['by_owner'][1]}")
    return failed


def changed(value):
    """The same value with one thing in it wrong."""
    if isinstance(value, list):
        return [*value[:-1], changed(value[-1])]
    return value + 1 if isinstance(value, int) else value + "x"


def try_mistakes(said: dict) -> int:
    """Change one field at a time, and use generators that are wrong. Each has to be noticed, or a check here has become weaker."""
    right = said["golden_vectors"]
    if wrong_vectors(right):
        print("FAIL the vectors are wrong before any mistake")
        return 1
    tries = []
    for i, vector in enumerate(right["vectors"]):
        for key in vector:
            bad = copy.deepcopy(right)
            # There is no version 3, and version 1 is the other one that Python has.
            bad["vectors"][i][key] = 1 if key == "seed_version" else changed(vector[key])
            tries.append((f"{key} for {vector['n']}", bad, Counted))
        bad = copy.deepcopy(right)
        bad["vectors"][i]["n"] -= 1
        tries.append((f"n for {vector['n']}, one lower", bad, Counted))
    for i in range(3):
        bad = copy.deepcopy(right)
        bad["outputs_624_to_626"][i] += 1
        tries.append((f"output {624 + i}", bad, Counted))
    tries += [(make.__doc__.split(": ")[1].rstrip("."), right, make) for make in (NoSecondBatch, EarlySecondBatch, ShortMask, HighLimit)]
    missed = 0
    for name, file, make in tries:
        found = wrong_vectors(file, make)
        missed += not found
        print(f"{'ok  ' if found else 'FAIL'} {name}: {', '.join(found[:4]) or 'nobody noticed'}")
    print(f"{len(tries) - missed} of {len(tries)} mistakes noticed")
    return missed > 0


def main() -> int:
    with open(sys.argv[1], encoding="utf-8") as f:
        said = json.load(f)
    return int(try_mistakes(said) if "--try-mistakes" in sys.argv[2:] else compare(said))


if __name__ == "__main__":
    sys.exit(main())
