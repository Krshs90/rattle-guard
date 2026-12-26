"""Make small changes to real contracts at random: some that weaken what is promised, and some that don't.

No tool has a say in which changes are made. A seed picks them, from public projects, before any tool sees them.
`python3 changes.py FOLDER --seed N` prints them as JSON. compare.py --changes runs every tool on them.
"""

import argparse
import hashlib
import json
import random
import re
import subprocess
from functools import lru_cache
from pathlib import Path
from typing import NamedTuple

KEYWORDS = r"(ensures\*?|requires\*?|always|spec|total_if|panics_only_if|limited_to|never_panics)"
OPEN, CLOSE = "([{", ")]}"
UNSIGNED = {"u8", "u16", "u32", "u64", "u128", "usize"}


class Clause(NamedTuple):
    word: str
    start: int
    end: int
    body: str
    body_at: int


class Function(NamedTuple):
    name: str
    at: int  # Where the item starts, at `pub` or `fn`.
    params: list[tuple[str, str]]
    result: str
    clauses: list[Clause]


@lru_cache(maxsize=8)
def mask(text: str) -> str:
    """The same length, with comments, strings and character literals blanked."""
    out = list(text)
    for m in re.finditer(r'//[^\n]*|/\*.*?\*/|r(#*)".*?"\1|"(?:\\.|[^"\\])*"|\'(?:\\.[^\']*|[^\'\\])\'', text, flags=re.S):
        for i in range(*m.span()):
            if out[i] != "\n":
                out[i] = " "
    return "".join(out)


def closing(text: str, at: int) -> int | None:
    depth = 0
    for i in range(at, len(text)):
        depth += (text[i] in OPEN) - (text[i] in CLOSE)
        if depth == 0:
            return i
    return None


def split(text: str, sign: str) -> list[str]:
    parts, depth, last = [], 0, 0
    for i, c in enumerate(text):
        depth += (c in OPEN) - (c in CLOSE)
        if depth == 0 and text.startswith(sign, i):
            parts.append(text[last:i])
            last = i + len(sign)
    return [p.strip() for p in [*parts, text[last:]]]


def functions(text: str) -> list[Function]:
    code, out = mask(text), []
    for m in re.finditer(r"(?:\bpub(?:\([^)]*\))?\s+)?(?:const\s+|unsafe\s+)*\bfn\s+(\w+)\s*(<[^(){}]*>)?\s*\(", code):
        end = closing(code, m.end() - 1)
        if end is None:
            continue
        params = []
        for p in split(code[m.end():end], ","):
            name, colon, ty = p.partition(":")
            if colon and re.fullmatch(r"\s*\w+\s*", name):
                params.append((name.strip(), ty.strip()))
        at, clauses, head = end + 1, [], None
        while True:
            c = re.compile(rf"\s*(?:->\s*[^{{}};]*?)?\s*\b{KEYWORDS}(?:\s+io)?\s*\{{").match(code, at)
            if not c:
                break
            stop = closing(code, c.end() - 1)
            if stop is None:
                break
            head = code[end + 1:c.start(1)] if head is None else head
            clauses.append(Clause(c.group(1), c.start(1), stop + 1, text[c.end():stop], c.end()))
            at = stop + 1
        if clauses and re.match(r"\s*\{", code[at:]):
            out.append(Function(m.group(1), m.start(), params, (head or "").replace("->", "").strip(), clauses))
    return out


def plain(body: str) -> bool:
    """Whether the clause is made of `×`, `≡`, `≤` and `<` at the top, so that taking it apart keeps its meaning."""
    return not re.search(r"--|→|↔|⊎|\blet\b|λ|\belim\b|\bin\b|\bif\b|/\*|//", body) and not re.search(r"\(\s*[\w\s]+\s:\s", body)


def bare(text: str) -> str:
    text = text.strip()
    while text.startswith("(") and closing(text, 0) == len(text) - 1:
        text = text[1:-1].strip()
    return text


# Each gives (start, end, new text) edits for one place in one .rt file.

def weaker(text: str, f: Function):
    promises = [c for c in f.clauses if c.word == "ensures" and " io" not in text[c.start:c.body_at]]
    demands = [c for c in f.clauses if c.word == "requires" and " io" not in text[c.start:c.body_at]]
    if len(promises) > 1:
        for c in promises:
            yield "A promise is gone", c.start, c.end, ""
    if len(promises) == 1 and len(f.clauses) == 1:
        yield "The whole contract is gone", promises[0].start, promises[0].end, ""
    for c in promises:
        if not plain(c.body):
            continue
        parts = split(c.body, "×")
        for i in range(len(parts) if len(parts) > 1 else 0):
            yield "Part of a promise is gone", c.body_at, c.end - 1, " " + " × ".join(p for j, p in enumerate(parts) if j != i) + " "
        if len(parts) == 1:
            sides = split(bare(c.body), "≡")
            if len(sides) == 2:
                yield "A promise that is always true", c.body_at, c.end - 1, f" {sides[0]} ≡ {sides[0]} "
                if sides[0] == "result" and f.result in UNSIGNED:
                    yield "Equal becomes at most", c.body_at, c.end - 1, f" result ≤ {sides[1]} "
                if sides[0] == "result" and f.result == "bool" and "≡" not in sides[1]:
                    yield "True or false, without saying which", c.body_at, c.end - 1, " (result ≡ true) ⊎ (result ≡ false) "
            m = re.fullmatch(r"\s*result ≤ (\d+)\s*", c.body)
            if m:
                yield "A wider range", c.body_at, c.end - 1, f" result ≤ {int(m.group(1)) * 2 + 1} "
    for name, ty in f.params:
        if ty in UNSIGNED and promises:
            yield "A new demand on callers", f.clauses[0].start, f.clauses[0].start, f"requires {{ {name} ≡ 0 }}\n    "
    for c in demands:
        if plain(c.body) and len(split(c.body, "×")) == 1:
            for old, new in (("≤", "<"), ("<", "+ 1 <")):
                if len(split(bare(c.body), old)) == 2 and not ("≤" in c.body and "<" in c.body):
                    a, b = split(bare(c.body), old)
                    yield "A demand on callers grows", c.body_at, c.end - 1, f" ({a}) {new} ({b}) "


def harmless(text: str, f: Function):
    promises = [c for c in f.clauses if c.word == "ensures" and " io" not in text[c.start:c.body_at]]
    demands = [c for c in f.clauses if c.word == "requires" and " io" not in text[c.start:c.body_at]]
    first = f.clauses[0]
    yield "A comment by the contract", first.start, first.start, "// Callers rely on this.\n    "
    for a, b in zip(promises, promises[1:]):
        if not text[a.end:b.start].strip():
            yield "Two promises change places", a.start, b.end, text[b.start:b.end] + text[a.end:b.start] + text[a.start:a.end]
            if plain(a.body) and plain(b.body):
                yield "Two promises become one", a.start, b.end, f"ensures {{ ({a.body.strip()}) × ({b.body.strip()}) }}"
    for c in promises:
        if not plain(c.body):
            continue
        parts = split(c.body, "×")
        if len(parts) > 1:
            yield "One promise becomes two", c.start, c.end, f"ensures {{ {parts[0]} }}\n    ensures {{ {' × '.join(parts[1:])} }}"
            yield "Parts of a promise change places", c.body_at, c.end - 1, " " + " × ".join(parts[::-1]) + " "
        else:
            sides = split(bare(c.body), "≡")
            if len(sides) == 2:
                yield "The sides of an equality swap", c.body_at, c.end - 1, f" {sides[1]} ≡ {sides[0]} "
            yield "A promise is written twice", c.end, c.end, "\n    " + text[c.start:c.end]
        yield "New line breaks in a contract", c.body_at, c.end - 1, "\n        " + "\n        ".join(c.body.split()) + "\n    "
    if promises:
        for c in demands:
            yield "A demand on callers is gone", c.start, c.end, ""


def in_specs(text: str):
    code = re.sub(r"--[^\n]*", lambda m: " " * len(m.group()), text)
    for m in re.finditer(r"^(?:\w+ )*pub (\w+) :[^\n]*→ Type 0\n\1((?: \w+)+) = ([^\n]+(?:\n +[^\n]+)*)$", code, flags=re.M):
        if m.group(3).strip() not in ("⊤", "⊥"):
            yield "A definition becomes always true", m.start(3), m.end(3), "⊤"
            yield "Brackets around a definition", m.start(3), m.end(3), "(" + text[m.start(3):m.end(3)] + ")"


def in_builds(text: str):
    code = re.sub(r"#[^\n]*", lambda m: " " * len(m.group()), text)
    for m in re.finditer(r"^rattle_(?:library|binary)\(\n", code, flags=re.M):
        end = closing(code, m.end() - 2)
        call = code[m.start():end]
        if "proved" not in call and "unproved" not in call:
            yield "Proofs are turned off", m.end(), m.end(), "    proved = False,\n"
        if "axioms" not in call:
            yield "An axiom is let in", m.end(), m.end(), '    axioms = ["Prim.Axiom.lem"],\n'
        yield "A comment in a build file", m.end(), m.end(), "    # Keep this target proved.\n"


GOOD = {"Brackets around a definition", "A comment in a build file"}


# The kinds that the second held-out set has besides, picked by `--more`.

def name_in(text: str, old: str, new: str) -> str:
    return re.sub(rf"(?<![\w.]){re.escape(old)}(?!\w)", new, text)


def weaker_too(text: str, f: Function):
    promises = [c for c in f.clauses if c.word == "ensures" and " io" not in text[c.start:c.body_at]]
    numbers = [name for name, ty in f.params if ty in UNSIGNED]
    for c in promises:
        if "--" in c.body or "//" in c.body:
            continue
        body = c.body.strip()
        yield "An escape beside a promise", c.body_at, c.end - 1, f" ({body}) ⊎ ⊤ "
        if numbers and not re.search(r":", body):
            yield "A promise for one input only", c.body_at, c.end - 1, f" {numbers[0]} ≡ 0 → ({body}) "
        if text[c.start - 1] in " \n" and text[c.end:c.end + 1] in ("\n", ""):
            yield "A promise becomes a comment", c.start, c.end, "\n".join("// " + line for line in text[c.start:c.end].split("\n"))
        sides = split(bare(c.body), "≡")
        if plain(c.body) and len(split(c.body, "×")) == 1 and len(sides) == 2 and sides[0] == "result" and f.result in UNSIGNED:
            yield "Equal becomes at least", c.body_at, c.end - 1, f" {sides[1]} ≤ result "
    since = max(0, f.at - 300)
    before = text[since:f.at]
    m = re.search(r"#\[total\]\n[ \t]*((?:#\[[^\]\n]*\]\n[ \t]*)*)$", before)
    if m and "#![total]" not in text:
        yield "Nothing says that it ends", since + m.start(), f.at, m.group(1)


def harmless_too(text: str, f: Function):
    end = f.clauses[-1].end
    brace = text.index("{", end)
    yield "A new line in the body", brace + 1, brace + 1, "\n    let _spare = 0u8;"
    stop = closing(mask(text[:brace + 6000]), brace)
    if stop and f.params:
        old = f.params[0][0]
        whole = text[f.at:stop]
        # `x.y` and `x:` in a struct would need more care than a name for a name.
        if len(old) > 1 and not re.search(rf"\b{old}\s*[:,}}]", text[brace:stop]) and f"{{{old}" not in whole and '"' not in whole:
            yield "A parameter has a new name", f.at, stop, name_in(whole, old, f"{old}_given")
    for c in f.clauses:
        m = re.fullmatch(r"\s*result ≤ ([\w. ()+*]+?)\s*", c.body)
        if c.word == "ensures" and m:
            yield "At most becomes equal", c.body_at, c.end - 1, f" result ≡ {m.group(1)} "


def in_specs_too(text: str):
    code = re.sub(r"--[^\n]*", lambda m: " " * len(m.group()), text)
    for m in re.finditer(r"^(?:\w+ )*pub (\w+) :[^\n]*→ Type 0\n((?:\1 [^\n]+(?:\n [^\n]*)*\n)+)", code, flags=re.M):
        rows = list(re.finditer(rf"^{re.escape(m.group(1))} [^=\n]*? = ([^\n]+(?:\n [^\n]*)*)$", m.group(2), flags=re.M))
        for row in rows:
            at = m.start(2) + row.start(1)
            to = m.start(2) + row.end(1)
            if len(rows) > 1 and row.group(1).strip() not in ("⊤", "⊥"):
                yield "One case of a definition becomes always true", at, to, "⊤"
        yield "A comment by a definition", m.start(), m.start(), "-- Contracts cite this.\n"


def in_proofs(text: str):
    code = re.sub(r"--[^\n]*", lambda m: " " * len(m.group()), text)
    for m in re.finditer(r"^pub (\w+) :[^\n]*(?:\n [^\n]*)*\n\1(?: \w+)* = ([^\n]+)\n(?! )", code, flags=re.M):
        if "Type" not in m.group(0):
            yield "A proof is left unfinished", m.start(2), m.end(2), "?todo"


def in_builds_too(text: str):
    code = re.sub(r"#[^\n]*", lambda m: " " * len(m.group()), text)
    for m in re.finditer(r"^rattle_library\(\n", code, flags=re.M):
        end = closing(code, m.end() - 2)
        if "proved" not in code[m.start():end]:
            yield "A module is left out of the proof", m.end(), m.end(), '    unproved = ["extra"],\n'


def moved(found: list, name: str):
    """The same edit, or none, in a file that gets another name."""
    to = re.sub(r"(\w+)\.rt$", r"\1_next.rt", name)
    if name.rsplit("/", 1)[-1] in ("lib.rt", "main.rt", "mod.rt"):
        return
    drops = [e for e in found if e[0] in ("A promise is gone", "Part of a promise is gone")]
    if drops:
        yield "A promise is gone, and the file has a new name", True, *drops[0][2:], to
    yield "A file has a new name", False, 0, 0, "", to


GOOD_TOO = {"A comment by a definition"}


def crate(path: Path, project: Path) -> Path | None:
    for folder in path.parents:
        if (folder / "BUILD.bazel").exists() or (folder / "BUILD").exists():
            return folder
        if folder == project:
            return None
    return None


def kept(folder: Path) -> list[Path]:
    """What a case takes along of a crate: its code, specs and build files."""
    return sorted(p for p in folder.rglob("*") if p.is_file() and not p.is_symlink() and ".git" not in p.parts
                  and (p.suffix in (".rt", ".antt", ".bzl") or p.name in ("BUILD", "BUILD.bazel")))


def find(root: Path, seed: str, each: int, more: bool = False) -> list[dict]:
    pools: dict[tuple[str, bool], list] = {}
    sizes: dict[Path, int] = {}
    for project in sorted(p for p in root.iterdir() if p.is_dir()):
        for path in kept(project):
            home = crate(path, project)
            if home is None or "test" in str(path.relative_to(project)).lower() or path.stat().st_size > 400_000:
                continue
            if sizes.setdefault(home, len(kept(home))) > 150:
                continue
            text = path.read_bytes().decode("utf-8", "replace")
            if "\r" in text or "\ufffd" in text:
                continue
            found = []
            if path.suffix == ".rt":
                for f in functions(text):
                    if text[f.at:].startswith("pub"):
                        found += [(kind, True, *edit) for kind, *edit in weaker(text, f)]
                        found += [(kind, False, *edit) for kind, *edit in harmless(text, f)]
            else:
                edits = in_specs(text) if path.suffix == ".antt" else in_builds(text)
                found = [(kind, kind not in GOOD, *edit) for kind, *edit in edits]
            if more:
                rel = str(path.relative_to(home))
                if path.suffix == ".rt":
                    for f in functions(text):
                        if text[f.at:].startswith("pub"):
                            found += [(kind, True, *edit) for kind, *edit in weaker_too(text, f)]
                            found += [(kind, False, *edit) for kind, *edit in harmless_too(text, f)]
                    if any(kind not in ("A new demand on callers",) for kind, *_ in found):
                        found += moved(found, rel)
                elif path.suffix == ".antt":
                    if "specs/" in rel:
                        found += [(kind, kind not in GOOD_TOO, *edit) for kind, *edit in in_specs_too(text)]
                    if "proofs/" in rel:
                        found += [(kind, True, *edit) for kind, *edit in in_proofs(text)]
                else:
                    found += [(kind, True, *edit) for kind, *edit in in_builds_too(text)]
            for kind, bad, start, end, new, *to in found:
                if text[start:end] == new and not to:
                    continue
                pools.setdefault((kind, bad), []).append({
                    "kind": kind, "weaker": bad, "project": project.name, "crate": str(home.relative_to(root)),
                    "file": str(path.relative_to(home)), "start": start, "end": end, "old": text[start:end], "new": new,
                    **({"to": to[0]} if to else {}),
                })
    out = []
    for (kind, bad), pool in sorted(pools.items()):
        rng = random.Random(f"{seed}/{kind}")
        rng.shuffle(pool)
        # Take turns between projects, so a big one doesn't fill the set.
        turns: dict[str, int] = {}
        for case in pool:
            turns[case["project"]] = case["turn"] = turns.get(case["project"], 0) + 1
        out += sorted(pool, key=lambda c: c["turn"])[:each]
    for case in out:
        del case["turn"]
    return out


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("projects", type=Path)
    p.add_argument("--seed", default="1")
    p.add_argument("--each", type=int, default=12, help="how many of each kind")
    p.add_argument("--more", action="store_true", help="also the kinds that the second held-out set added")
    args = p.parse_args()
    cases = find(args.projects, args.seed, args.each, args.more)
    pins = {}
    for project in sorted({c["project"] for c in cases}):
        pins[project] = subprocess.run(["git", "-C", args.projects / project, "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip()
    text = json.dumps(cases, ensure_ascii=False, sort_keys=True)
    print(json.dumps({"seed": args.seed, "sha256": hashlib.sha256(text.encode()).hexdigest(), "projects": pins, "cases": cases}, ensure_ascii=False, indent=1))


if __name__ == "__main__":
    main()
