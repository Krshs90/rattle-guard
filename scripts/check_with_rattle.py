#!/usr/bin/env python3
"""Compares which functions rattle-guard reads with those that Rattle's compiler does.

    python3 scripts/check_with_rattle.py RATTLE LIBRARY PROJECT...

RATTLE is the compiler, and LIBRARY the folder `rattle/library` of its sources at
the same commit. It writes the MIR of each crate that the compiler accepts without
its dependencies, and lists the functions there that are in the crate's text and
that rattle-guard didn't see. It compiles nothing to run, and runs none of it.
"""

import json
import os
import re
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BELOW = {
    "core": [], "os": ["core"], "access": ["core", "os"], "heap": ["core", "os", "access"],
    "global": ["core"], "alloc": ["core", "global"],
    "std": ["core", "os", "access", "heap", "global", "alloc"],
}
SKIPPED = {".git", "target", "node_modules"}

NAMES = """
import { readFileSync } from "node:fs";
const { cleanRt, parseFns } = await import(process.argv[1]);
const out = {};
for (const [root, files] of Object.entries(JSON.parse(readFileSync(0, "utf8")))) {
  out[root] = [...new Set(files.flatMap((f) => parseFns(Array.from(cleanRt(readFileSync(f, "utf8")))).map((d) => d.name)))];
}
console.log(JSON.stringify(out));
"""


def names_in(mir: bytes) -> set[str]:
    """The paths in a MIR file, which has the length of each before it."""
    out = set()
    for m in re.finditer(rb"zzcrate::", mir):
        at = m.start()
        length = mir[at - 1]
        if length < 4 and mir[at - 2] >= 128:
            length = (mir[at - 2] & 127) | (length << 7)
        if length < 128 or mir[at - 2] >= 128:
            out.add(mir[at : at + length].decode("utf-8", "replace").split("::")[-1])
    return out


def main() -> int:
    rattle, library, *projects = sys.argv[1:]
    with tempfile.TemporaryDirectory() as temp:
        def given(names: list[str]) -> list[str]:
            return [x for n in names for x in ("--interface", f"{temp}/{n}.rti", "--codegen-interface", f"{temp}/{n}.rtc")]

        common = ["--library-crates", ",".join(BELOW)]
        for name, below in BELOW.items():
            subprocess.run(
                [rattle, "interface", "--crate-name", name, *common, *given(below), "--output", f"{temp}/{name}.rti",
                 "--codegen-output", f"{temp}/{name}.rtc", f"{library}/{name}/src/lib.rt"], check=True)

        roots = []
        for project in projects:
            for folder, inner, files in os.walk(project):
                inner[:] = [d for d in inner if d not in SKIPPED]
                if Path(folder).name == "src":
                    roots += [f"{folder}/{r}" for r in ("lib.rt", "main.rt") if r in files]

        def mir_of(job: tuple[int, str]) -> tuple[str, set[str] | None]:
            i, root = job
            out = Path(temp) / f"{i}.mir"
            try:
                done = subprocess.run(
                    [rattle, "mir", "--crate-name", "zzcrate", *common, *given(list(BELOW)), "--output", str(out), root],
                    capture_output=True, timeout=120)
            except subprocess.TimeoutExpired:
                return root, None
            found = names_in(out.read_bytes()) if done.returncode == 0 and out.exists() else None
            out.unlink(missing_ok=True)
            return root, found

        with ThreadPoolExecutor(os.cpu_count()) as pool:
            theirs = {r: n for r, n in pool.map(mir_of, enumerate(roots)) if n is not None}

    texts = {r: [str(p) for p in sorted(Path(r).parent.rglob("*.rt")) if p.is_file()] for r in theirs}
    done = subprocess.run(
        ["node", "--input-type=module", "-e", NAMES, (ROOT / "site/engine.js").as_uri()],
        input=json.dumps(texts), capture_output=True, text=True, check=True)
    ours = {r: set(n) for r, n in json.loads(done.stdout).items()}
    same, missed = 0, []
    for root, names in theirs.items():
        text = "\n".join(Path(f).read_text(encoding="utf-8", errors="replace") for f in texts[root])
        written = set(re.findall(r"\bfn\s+([A-Za-z_][A-Za-z0-9_]*)", text))
        for name in names & written:
            same += name in ours[root]
            if name not in ours[root]:
                missed.append(f"{root}: {name}")
    print(f"{len(roots)} crates, of which Rattle's compiler accepts {len(theirs)} without their dependencies.")
    print(f"Both see {same} functions there. rattle-guard doesn't see {len(missed)} that the compiler does.")
    for line in missed[:50]:
        print(f"  {line}")
    return 1 if missed else 0


if __name__ == "__main__":
    sys.exit(main())
