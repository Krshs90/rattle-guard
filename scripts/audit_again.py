#!/usr/bin/env python3
"""Which findings of the hand checks this version still reports.

Fetches each project of docs/audit.md at the commit that was read, scans it, and
writes accuracy/audit-again.json. `scripts/sureness.py` counts from there.

    cargo build --release && python3 scripts/audit_again.py
"""
import collections
import json
import re
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BINARY = ROOT / "target/release/rattle-guard"
LINK = re.compile(r"https://github\.com/([^/]+/[^/]+)/blob/([0-9a-f]{40})/([^)#]+)#L(\d+)")


def rows() -> list[dict]:
    """Every call that we made, from the tables of the audits."""
    out, head, audit = [], [], ""
    for line in (ROOT / "docs/audit.md").read_text(encoding="utf-8").splitlines():
        if line.startswith("## "):
            audit = line[3:].split()[0].lower()
        if line.startswith("| #"):
            head = [c.strip() for c in line.strip("|").split("|")]
        link = LINK.search(line)
        if line.startswith("|") and link and re.search(r"\| RG\d{3} \|", line):
            cells = dict(zip(head, (c.strip() for c in line.strip("|").split("|"))))
            repo, commit, path, at = link.groups()
            out.append({"audit": audit, "number": int(cells["#"]), "rule": cells["Rule"], "repo": repo, "commit": commit, "path": path, "line": int(at), "call": cells["Call"].strip("*").split()[0].rstrip(".,")})
    return out


def fetch(repo: str, commit: str, folder: str) -> bool:
    git = ["git", "-C", folder]
    for args in (["init", "-q"], ["fetch", "-q", "--depth", "1", f"https://github.com/{repo}", commit], ["checkout", "-q", "FETCH_HEAD"]):
        if subprocess.run([*git, *args], capture_output=True, timeout=300).returncode:
            return False
    return True


def main() -> None:
    projects = collections.defaultdict(list)
    for row in rows():
        projects[row["repo"], row["commit"]].append(row)
    out = []
    for (repo, commit), found in sorted(projects.items()):
        with tempfile.TemporaryDirectory() as tmp:
            # A project can be gone by now.
            now = None
            if fetch(repo, commit, tmp):
                report = json.loads(subprocess.run([BINARY, "scan", tmp, "--format", "json"], capture_output=True, text=True).stdout)
                now = {(f["rule_id"], f["file"], f["line"]) for f in report["findings"] if f["severity"].lower() not in ("low", "info")}
        for row in found:
            still = None if now is None else (row["rule"], row["path"], row["line"]) in now
            out.append({k: row[k] for k in ("audit", "number", "rule", "call")} | {"still": still})
        print(repo, [o["still"] for o in out[-len(found):]], flush=True)
    order = {name: i for i, name in enumerate(("first", "second", "third", "fourth", "fifth", "sixth", "seventh"))}
    out.sort(key=lambda o: (order[o["audit"]], o["number"]))
    version = subprocess.run([BINARY, "--version"], capture_output=True, text=True).stdout.split()[-1]
    text = json.dumps({"version": version, "findings": out})
    (ROOT / "accuracy/audit-again.json").write_text(text.replace("}, {", "},\n{") + "\n", encoding="utf-8")


main()
