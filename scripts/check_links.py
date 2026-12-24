"""Fails if a GitHub repository that the site or the docs link to is gone."""

import os
import re
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
FILES = ["README.md", "CONTRIBUTING.md", "SECURITY.md", "docs/rules.md", "site/index.html", "site/app.js"]
LINK = re.compile(r'(?:github\.com/|data-repo=")([A-Za-z0-9][\w-]*/[\w.-]*\w)')
NOT_REPOS = ("marketplace/", "owner/")


def exists(repo: str) -> bool:
    # A missing repository asks for a login, which this turns into a failure.
    env = {**os.environ, "GIT_TERMINAL_PROMPT": "0", "GIT_ASKPASS": "true"}
    cmd = ["git", "-c", "credential.helper=", "ls-remote", f"https://github.com/{repo}", "HEAD"]
    return any(subprocess.run(cmd, env=env, capture_output=True, timeout=60).returncode == 0 for _ in range(2))


def main() -> int:
    text = "\n".join((ROOT / f).read_text(encoding="utf-8") for f in FILES)
    repos = sorted({r for r in LINK.findall(text) if not r.startswith(NOT_REPOS)})
    with ThreadPoolExecutor(8) as pool:
        gone = [repo for repo, ok in zip(repos, pool.map(exists, repos)) if not ok]
    for repo in gone:
        print(f"gone: https://github.com/{repo}")
    print(f"{len(repos) - len(gone)} of {len(repos)} linked repositories exist")
    return 1 if gone else 0


if __name__ == "__main__":
    sys.exit(main())
