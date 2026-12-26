"""Runs in the container that compare.py starts. Reads the cases from stdin and writes every tool's findings to stdout.

Each finding is [rule, file, line, message, level], where the level is the tool's own word for how bad it is. Nothing here decides who is right: compare.py scores what this prints.
"""

import collections
import json
import os
import random
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

TOOLS = Path("/tools")
WORK = Path("/tmp/work")
GIT = ["git", "-c", "user.name=x", "-c", "user.email=x@x", "-c", "commit.gpgsign=false", "-c", "init.defaultBranch=main"]


class Failed(Exception):
    pass


def run(*args, ok=(0, 1), cwd=None) -> str:
    try:
        done = subprocess.run([str(a) for a in args], capture_output=True, text=True, timeout=600, cwd=cwd)
    except subprocess.TimeoutExpired as e:
        raise Failed("took over 10 minutes") from e
    if done.returncode not in ok:
        raise Failed(f"exit {done.returncode}: {(done.stderr or done.stdout).strip()[-300:]}")
    return done.stdout


def rattle_guard(path, base):
    program = TOOLS / "rattle-guard/target/release/rattle-guard"
    out = json.loads(run(program, "scan", path, "--format", "json", *(["--diff", base, "--new-only"] if base else [])))
    return [[f["rule_id"], f["file"], f["line"], f["message"], f["severity"]] for f in out["findings"]]


def rattle_guard_passes(path, base):
    program = TOOLS / "rattle-guard/target/release/rattle-guard"
    out = json.loads(run(program, "passes", path, "--format", "json", *(["--diff", base] if base else [])))
    if base:
        return [["passes", f["file"], f["line"], f"`{f['name']}` can newly return {f['new_answers']}", "high"] for f in out["opened"]]
    return [["passes", f["file"], f["line"], f"`{f['name']}`: {f['verdict']}, {f.get('answers', '')}", "medium"]
            for f in out["functions"] if f["verdict"] in ("several", "nothing", "always")]


def rattle_lens(path, base):
    program = TOOLS / "rattle-lens/bin/rattle-lens.mjs"
    if base:
        out = json.loads(run("node", program, ".", "--diff", base, "--format", "json", cwd=path))
        return [[i["kind"], i["file"], i["line"], i["message"], i["severity"]]
                for f in out["files"] for i in f["items"] if i["severity"] != "info"]  # Info: it got stronger.
    out = json.loads(run("node", program, path, "--format", "json"))
    return [[i["ruleId"], f["file"]["filename"], i["line"], i["title"], i["severity"]] for f in out["files"] for i in f["findings"]]


def rattle_assure(path, base):
    out = json.loads(run("python3", "-m", "rattle_assure", path, "-f", "json", *(["--base", base] if base else [])))
    return [[f["rule"], f["path"], f["line"], f["message"], f["severity"]] for f in out["findings"]]


def rattle_audit(path, base):
    text = run(TOOLS / "rattle-audit/rattle-audit", path, "--json", *(["--against", base] if base else []))
    found = []
    for crate in json.loads(text):
        if base:
            # It says itself that these two need no look.
            found += [[f"contract {c['verdict']}", c["file"], c["line"], c["name"], "warning"]
                      for c in crate["contracts"] if c["verdict"] not in ("stronger", "reworded")]
            found += [["meaning changed", m.get("file", ""), m.get("line", 0), m.get("name", ""), "warning"] for m in crate["meanings"]]
            found += [["more trust", t["where"], 0, t["detail"], "warning"] for t in crate["trust"]]
        else:
            # Its list of what is trusted without proof, by the kind that it names.
            found += [["trusted: " + re.sub(r"rule `[^`]*`: ", "", t["detail"]), *place(t["where"]), t["what"], "warning"] for t in crate["trusted"]]
        found += [[f["check"], f["file"], f["line"], f"{f['name']} {f['detail']}", f["severity"]] for f in crate["warnings" if base else "findings"]]
    return found


def place(where):
    name, _, line = where.rpartition(":")
    return (name, int(line)) if line.isdigit() else (where, 0)


def rattle_specguard(path, base):
    program = TOOLS / "rattle-specguard/target/release/rattle-specguard"
    way = ["diff", "--base", base] if base else ["scan", "."]
    out = json.loads(run(program, *way, "--format", "json", cwd=path))
    return [[f["rule_id"], f["file"], f["line"], f["message"], f["severity"]] for f in (out["findings"] if isinstance(out, dict) else out)]


def sarif(file):
    found = []
    run_ = json.loads(Path(file).read_text(encoding="utf-8"))["runs"][0]
    levels = {r["id"]: r.get("defaultConfiguration", {}).get("level", "warning") for r in run_["tool"]["driver"].get("rules", [])}
    for result in run_["results"]:
        at = result["locations"][0]["physicalLocation"]
        found.append([result["ruleId"], at["artifactLocation"]["uri"], at.get("region", {}).get("startLine", 0),
                      result["message"]["text"], result.get("level", levels.get(result["ruleId"], "warning"))])
    return found


def rattlekit(path, base):
    run(TOOLS / "rattlekit/target/release/rattle-lint", "--format", "sarif", "-o", "/tmp/out.sarif", path)
    return sarif("/tmp/out.sarif")


def codeql_rattle(path, base):
    run("python3", TOOLS / "codeql-rattle/rattle_analyze.py", "--root", path, "--output", "/tmp/out.sarif")
    return sarif("/tmp/out.sarif")


def charmer(path, base):
    if not base:
        return []  # Its scan takes one file at a time and lists the answers that are left. Its diff is made for this.
    out = json.loads(run("node", TOOLS / "charmer/bin/charmer.js", "diff", "--base", base, "--json", cwd=path))
    # Those that it exits with 1 for itself.
    return [[f["status"], d["file"], f["line"] or 0, f["name"], "warning"] for d in out for f in d["functions"]
            if f["status"] in ("weaker", "reshaped", "unknown") or (f["status"] == "gone" and f["had"])]


def rattle_warden(path, base):
    if not base:
        return []
    out = json.loads(run("python3", "-m", "warden", "diff", "--git", path, base, "HEAD", "--json", ok=(0, 1, 2), cwd=TOOLS / "rattle-warden"))
    return [[f["code"], f["path"], f.get("line") or 0, f["message"], f["level"]] for f in out["findings"] if f["level"] != "skip"]


def rattle_diff(path, base):
    if not base:
        return []
    out = json.loads(run("python3", "-m", "rattle_diff", "--git", base, "HEAD", "--repo", path, "--json", "-", cwd=TOOLS / "rattle-diff"))
    return [[f["kind"], f.get("path", ""), 0, f["title"], f["severity"]] for f in out["findings"]]


def proofread(path, base):
    if not base:
        return []
    out = json.loads(run("node", TOOLS / "proofread/bin/proofread.mjs", "diff", "--git", base, ".", "--json", cwd=path))
    # What it calls new, or stronger or reworded, needs no look.
    return [["removed" if c["kind"] == "removed" else "weaker", d["file"], 0, c["name"], "warning"]
            for d in out for c in d["changes"] if c["kind"] == "removed" or c.get("weakens")]


def rattlegate(path, base):
    program = TOOLS / "rattlegate/rattlegate"
    if not base:
        out = json.loads(run(program, "scan", path, "--format", "json"))
        return [[f["rule_id"], os.path.relpath(f["path"], path), f["line"], f["message"], f["severity"]] for f in out]
    found = []
    # It compares two files, so it gets each pair that git says is one.
    fields = iter(run(*GIT, "-C", path, "diff", "--name-status", "-z", "-M", base, "HEAD", "--", "*.rt", ok=(0,)).split("\0"))
    for status in fields:
        if not status:
            break
        old = next(fields)
        new = next(fields) if status[0] in "RC" else old
        if status[0] in "AD":
            continue
        Path("/tmp/old.rt").write_text(run(*GIT, "-C", path, "show", f"{base}:{old}", ok=(0,)), encoding="utf-8")
        out = json.loads(run(program, "diff", "/tmp/old.rt", Path(path) / new, "--format", "json"))
        found += [[f["rule_id"], new, f["line"], f["message"], f["severity"]] for f in out]
    return found


def contract_diff(path, base):
    if not base:
        return []
    program = ["python3", "-B", "-E", "-S", "-X", "utf8", TOOLS / "contract-diff/contracts/pull_request.py", base, "HEAD", "--repo", path]
    text = run(*program)
    # It says only that something changed. With this, it exits with 1 if so.
    changed = subprocess.run([str(a) for a in [*program, "--fail-on-change"]], capture_output=True, timeout=600).returncode == 1
    return [["contract changed", "", 0, text, "warning"]] if changed else []


def rattle_cover(path, base):
    if not base:
        return []
    out = json.loads(run(TOOLS / "rattle-cover/target/release/rattle-cover", "diff", "--git", base, "HEAD", "--specs", "--json", cwd=path))
    return [[f["level"], f["path"], f["new_line"] or 0, f"{f['function']} {f['field'] or ''}: {f['reason']}", f["level"]] for f in out["findings"] if f["level"] in ("regression", "review")]


def specguard(path, base):
    out = json.loads(run("python3", "-m", "rattle_contract_linter", "--format", "json", path, cwd=TOOLS / "SpecGuard/src"))
    return [[f["rule_id"], f["path"], f["line"], f["message"], f["severity"]] for f in out]


# A tool with no way to compare with an older version gets its scan in each case.
RUNS = {
    "rattle-guard": ([rattle_guard, rattle_guard_passes], True),
    "rattle-lens": ([rattle_lens], True),
    "rattle-assure": ([rattle_assure], True),
    "rattle-audit": ([rattle_audit], True),
    "rattle-specguard": ([rattle_specguard], True),
    "rattlekit": ([rattlekit], False),
    "codeql-rattle": ([codeql_rattle], False),
    "charmer": ([charmer], True),
    "rattle-warden": ([rattle_warden], True),
    "rattle-diff": ([rattle_diff], True),
    "proofread": ([proofread], True),
    "rattlegate": ([rattlegate], True),
    "contract-diff": ([contract_diff], True),
    "rattle-cover": ([rattle_cover], True),
    "SpecGuard": ([specguard], False),
}


def lay_out(files: dict[str, str]) -> None:
    for old in WORK.iterdir():
        if old.name != ".git":
            shutil.rmtree(old) if old.is_dir() else old.unlink()
    for name, text in files.items():
        assert not Path(name).is_absolute() and ".." not in Path(name).parts, name
        path = WORK / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")


def git(*args) -> None:
    run(*GIT, "-C", WORK, *args, ok=(0,))


def look(before: dict, after: dict) -> dict[str, list | str]:
    shutil.rmtree(WORK, ignore_errors=True)
    WORK.mkdir()
    if before:
        lay_out(before)
        git("init", "-q")
        git("add", "-A")
        git("commit", "-qm", "before")
        git("checkout", "-qb", "change")
        lay_out(after)
        git("add", "-A")
        git("commit", "-qm", "after", "--allow-empty")
    else:
        lay_out(after)
    out = {}
    for tool, (ways, compares) in RUNS.items():
        try:
            found = [f for way in ways for f in way(WORK, None)]
            if before and compares:
                found += [[f"diff {f[0]}", *f[1:]] for way in ways for f in way(WORK, "main")]
            out[tool] = found
        except (Failed, ValueError, KeyError, OSError) as e:
            out[tool] = f"{type(e).__name__}: {e}"
    return out


# Only findings that the tool itself puts above low, info or note, which a reader can leave for later.
def projects(folder: Path, sample: int) -> dict:
    out = {}
    names = sorted(p for p in folder.iterdir() if p.is_dir())
    for tool, (ways, _) in RUNS.items():
        found, seconds, failed = [], 0.0, []
        for path in names:
            times = []
            try:
                for _ in range(3):
                    start = time.perf_counter()
                    here = [f for way in ways for f in way(path, None)]
                    times.append(time.perf_counter() - start)
            except (Failed, ValueError, KeyError, OSError) as e:
                failed.append([path.name, f"{type(e).__name__}: {e}"])
                continue
            seconds += min(times)
            found += [[path.name, *f] for f in here if f[4] not in ("low", "info", "note")]
        found.sort(key=str)
        random.Random(1).shuffle(found)
        out[tool] = {"seconds": seconds, "failed": failed, "total": len(found),
                     "rules": collections.Counter(f[1] for f in found), "sample": found[:sample]}
    return out


def change(root: Path, cases: list[dict]) -> list[dict]:
    """What each tool newly says about each change, as if it were a pull request."""
    out: list[dict] = [{} for _ in cases]
    by_crate = collections.defaultdict(list)
    for i, case in enumerate(cases):
        by_crate[case["crate"]].append((i, case))
    for home, group in sorted(by_crate.items()):
        lay_out_crate(root / home)
        before = {tool: counted(ways, None) for tool, (ways, _) in RUNS.items()}
        for i, case in group:
            path = WORK / case["file"]
            old = path.read_bytes().decode("utf-8")
            assert old[case["start"]:case["end"]] == case["old"], case
            path.write_bytes((old[:case["start"]] + case["new"] + old[case["end"]:]).encode("utf-8"))
            if "to" in case:
                path.rename(WORK / case["to"])
            git("add", "-A")
            git("commit", "-qm", "after", "--allow-empty")
            for tool, (ways, compares) in RUNS.items():
                after, diff = counted(ways, None), counted(ways, "main") if compares else {}
                bad = next((x for x in (before[tool], after, diff) if isinstance(x, str)), None)
                if bad:
                    out[i][tool] = bad
                    continue
                new = {rule: say for rule, (n, say) in after.items() if n > before[tool].get(rule, (0, ""))[0]}
                out[i][tool] = {**new, **{f"diff {rule}": say for rule, (n, say) in diff.items()}}
            git("reset", "-q", "--hard", "main")
    return out


def counted(ways, base) -> dict | str:
    """How often each rule fires, and one thing that it said. What a tool calls info or a note doesn't count."""
    try:
        found = [f for way in ways for f in way(WORK, base) if f[4] not in ("info", "note")]
    except (Failed, ValueError, KeyError, OSError) as e:
        return f"{type(e).__name__}: {e}"
    count = collections.Counter(f[0] for f in found)
    return {f[0]: (count[f[0]], f"{f[1]}:{f[2]} {f[3]}"[:300]) for f in found}


def lay_out_crate(home: Path) -> None:
    shutil.rmtree(WORK, ignore_errors=True)
    WORK.mkdir()
    for p in home.rglob("*"):
        if p.is_file() and not p.is_symlink() and ".git" not in p.parts and (
                p.suffix in (".rt", ".antt", ".bzl") or p.name in ("BUILD", "BUILD.bazel")):
            to = WORK / p.relative_to(home)
            to.parent.mkdir(parents=True, exist_ok=True)
            to.write_bytes(p.read_bytes())
    git("init", "-q")
    git("add", "-Af")
    git("commit", "-qm", "before")
    git("checkout", "-qb", "change")


def main() -> None:
    os.environ.update(HOME="/tmp", PYTHONPATH=str(TOOLS / "rattle-assure"), PYTHONDONTWRITEBYTECODE="1")
    given = json.load(sys.stdin)
    for tool in [t for t in RUNS if t not in given.get("only", RUNS)]:
        del RUNS[tool]
    if "changes" in given:
        json.dump(change(Path("/projects"), given["changes"]), sys.stdout)
        return
    cases = [{"misleading": look(c["before"], c["misleading"]), "fixed": look(c["before"], c["fixed"])} for c in given["cases"]]
    where = Path("/projects")
    json.dump({"cases": cases, "projects": projects(where, given["sample"]) if where.is_dir() else None}, sys.stdout)


main()
