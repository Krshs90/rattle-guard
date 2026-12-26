#!/usr/bin/env python3
"""Write docs/comparison.md from what compare.py found. The page names no other tool: this prints which is which.

    python3 scripts/rivals/report.py CHANGES.json

CHANGES.json is what `compare.py --changes` wrote. The other cases and the times come from target/rivals/results.json,
which `compare.py` writes when it runs without `--changes`.
"""

import argparse
import collections
import datetime
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(Path(__file__).resolve().parent))
sys.dont_write_bytecode = True
from compare import OURS, groups, score, version  # noqa: E402

ALONE = f"{OURS}, scan alone"


def spread(hits: int, of: int) -> str:
    """The 95% range of a share, by Wilson's method."""
    z, p = 1.96, hits / of
    middle, half = p + z * z / (2 * of), z * ((p * (1 - p) + z * z / (4 * of)) / of) ** 0.5
    low, high = ((middle + sign * half) / (1 + z * z / of) for sign in (-1, 1))
    return f"{low * 100:.0f}–{high * 100:.0f}%"


class Changes:
    def __init__(self, path: Path) -> None:
        self.cases = json.loads(path.read_text(encoding="utf-8"))
        self.size = {bad: sum(c["weaker"] == bad for c in self.cases) for bad in (True, False)}

    def hits(self, tool: str, bad: bool, kind: str | None = None) -> int:
        return sum(bool(c["found"][tool]) and not isinstance(c["found"][tool], str)
                   for c in self.cases if c["weaker"] == bad and kind in (None, c["kind"]))

    def without(self, owner: str) -> "Changes":
        some = Changes.__new__(Changes)
        some.cases = [c for c in self.cases if c["project"].split("__")[0] != owner]
        some.size = {bad: sum(c["weaker"] == bad for c in some.cases) for bad in (True, False)}
        return some

    def failed(self, tool: str) -> int:
        return sum(isinstance(c["found"][tool], str) for c in self.cases)

    def kinds(self, bad: bool) -> dict[str, int]:
        return collections.Counter(c["kind"] for c in self.cases if c["weaker"] == bad)


def table(head: list[str], rows: list[list], side: str = "---:") -> str:
    line = lambda cells: "| " + " | ".join(str(c) for c in cells) + " |"  # noqa: E731
    return "\n".join([line(head), line([":---"] + [side] * (len(head) - 1)), *(line(r) for r in rows)])


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("changes", type=Path)
    p.add_argument("--results", type=Path, default=ROOT / "target/rivals/results.json")
    p.add_argument("--builds", type=Path, default=ROOT / "target/rivals/builds.json")
    args = p.parse_args()

    run = Changes(args.changes)
    lock = json.loads((ROOT / "accuracy/held-out-3.json").read_text(encoding="utf-8"))
    others = [t for t in run.cases[0]["found"] if t not in (OURS, ALONE)]
    # The letters go by the result, so they say nothing about the order in the Dockerfile.
    others.sort(key=lambda t: (-run.hits(t, True), run.hits(t, False), t))
    letter = {t: f"Tool {chr(65 + i)}" for i, t in enumerate(others)}
    names = {OURS: f"**{OURS}**", **letter}
    print("\n".join(f"{b} is {a}" for a, b in letter.items()))
    tools = [OURS, *others]
    weaker, harmless = run.size[True], run.size[False]
    share = lambda n, of: f"{n} ({n / of * 100:.{int(0 < n / of < .01 or .99 < n / of < 1)}f}%)"  # noqa: E731

    main_rows = [[names[t], share(run.hits(t, True), weaker), spread(run.hits(t, True), weaker),
                  share(run.hits(t, False), harmless), spread(run.hits(t, False), harmless)] for t in tools]
    head = ["Tool", f"Caught, of {weaker} that weaken", "95% range", f"False alarms, of {harmless} harmless", "95% range"]
    text = {"score": table(head, main_rows)}
    for bad, key in ((True, "weaker"), (False, "harmless")):
        text[key] = table([("Change" if bad else "Harmless change"), "How many", OURS, *(letter[t] for t in others)],
                          [[k, n, *(run.hits(t, bad, k) for t in tools)] for k, n in sorted(run.kinds(bad).items())])
    # The same without the owner that has the most of the code, since one author's contracts are alike.
    most, text["most"] = collections.Counter(c["project"].split("__")[0] for c in run.cases).most_common(1)[0]
    rest = run.without(most)
    text["without"] = table(["Tool", f"Caught, of {rest.size[True]} that weaken", f"False alarms, of {rest.size[False]} harmless"],
                            [[names[t], share(rest.hits(t, True), rest.size[True]), share(rest.hits(t, False), rest.size[False])] for t in tools])
    text["failed"] = "\n".join(
        f"- {names[t]} couldn't run on {run.failed(t)} of the {len(run.cases)} changes. Those count as not caught, and as no false alarm."
        for t in tools if run.failed(t)) or "Every tool ran on every change."

    # What another tool got right and ours didn't, and the kinds where the most did.
    lead = []
    for bad in (True, False):
        for kind, n in sorted(run.kinds(bad).items()):
            right = lambda t: run.hits(t, bad, kind) if bad else n - run.hits(t, bad, kind)  # noqa: E731, B023
            better = [letter[t] for t in others if right(t) > right(OURS)]
            if better:
                lead.append(f"- **{kind}:** {', '.join(better)} did better than rattle-guard, which got {right(OURS)} of {n}.")
    text["well"] = (Path(__file__).with_name("others.md").read_text(encoding="utf-8").strip() + "\n\n" + "\n".join(lead)).strip()
    text["alt"] = ". ".join(f"{t if t == OURS else letter[t]}: {run.hits(t, True)} of {weaker} caught, {run.hits(t, False)} of {harmless} false alarms" for t in tools)

    results = json.loads(args.results.read_text(encoding="utf-8"))
    found, sums, lost, lists = iter(results["cases"]), [], [], []
    for title, cases in groups():
        caught, new, rows = collections.Counter(), collections.Counter(), []
        for case in cases:
            result, marks = next(found), {}
            for t in tools:
                bad, good = result["misleading"][t], result["fixed"][t]
                marks[t] = (False, False) if isinstance(bad, str) or isinstance(good, str) else score(bad, good)
                caught[t] += marks[t][0]
                new[t] += marks[t][1]
            rows.append([case["name"], *("yes" if marks[t][0] else "" for t in tools)])
            if not marks[OURS][0] and any(m[0] for m in marks.values()):
                lost.append(case["name"])
        sums.append((title, len(cases), caught, new))
        lists.append(f"### {title}\n\n" + table(["Case", OURS, *(letter[t] for t in others)], rows, ":---:"))
    work = results["projects"]
    text["cases"] = table(
        ["Tool", *(f"{title}, of {n}" for title, n, *_ in sums), "New on the fixed versions", "Findings above low", "Seconds"],
        [[names[t], *(c[t] for _, _, c, _ in sums), sum(n[t] for *_, n in sums), f"{work[t]['total']:,}", f"{work[t]['seconds']:.1f}"] for t in tools])
    text["lists"] = "\n\n".join(lists)
    text["lost"] = "\n".join(f"- {name}" for name in lost) or "None."

    builds = json.loads(args.builds.read_text(encoding="utf-8"))
    order = sorted(tools, key=lambda t: (-builds["tools"][t]["caught"], builds["tools"][t]["false"], names[t]))
    text["builds"] = table(
        ["Tool", f"Noticed, of {builds['weaker']} that weaken the check", f"False alarms, of {builds['harmless']} harmless"],
        [[names[t], share(builds["tools"][t]["caught"], builds["weaker"]), share(builds["tools"][t]["false"], builds["harmless"])] for t in order])
    text["builds_failed"] = "; ".join(f"{letter[t]} on {builds['tools'][t]['failed']}" for t in others if builds["tools"][t]["failed"])
    text["build_each"] = builds["each"]

    page = (Path(__file__).with_name("report.md")).read_text(encoding="utf-8").format(
        **text, date=datetime.date.today().isoformat(), version=version(), count=len(run.cases), projects=len({c["project"] for c in run.cases}),
        owners=len({c["project"].split("__")[0] for c in run.cases}), sha=lock["sha256"], weaker_count=weaker, harmless_count=harmless)
    (ROOT / "docs/comparison.md").write_text(page, encoding="utf-8")
    chart = {"weaker": weaker, "harmless": harmless, "tools": [
        {"name": t if t == OURS else letter[t], "caught": run.hits(t, True), "false": run.hits(t, False)} for t in tools]}
    (ROOT / "scripts/media/comparison.json").write_text(json.dumps(chart, indent=1) + "\n", encoding="utf-8")
    print("wrote docs/comparison.md and scripts/media/comparison.json")


if __name__ == "__main__":
    main()
