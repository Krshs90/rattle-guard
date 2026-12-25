#!/usr/bin/env python3
import argparse
import concurrent.futures
import datetime as dt
import json
import os
import re
import shutil
import statistics
import subprocess
import tempfile
import time
import urllib.request
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SITE_JSON = ROOT / "site" / "report-data.json"
DOCS_LATEST = ROOT / "docs" / "report-latest.md"

SOURCE_URLS = [
    ("awesome", "https://raw.githubusercontent.com/freakynit/awesome-rattle/main/README.md"),
    ("ecosystem", "https://raw.githubusercontent.com/rattle-community/rattle-lang.org/main/src/data/ecosystem.json"),
]

VERDICTS = (
    "NO_FINDINGS", "MINOR_FINDINGS", "REVIEW_REQUIRED", "UNVERIFIED_OR_COMPROMISED", "NOT_ENOUGH_DATA", "NOT_PARSED",
)
GRADES = ("A+", "A", "B", "C", "D", "F", "N/A")

UPSTREAM_CRATES = (
    "rattle/examples/rounding", "rattle/examples/chunks", "rattle/examples/exprc", "rattle/examples/zlib",
    "rattle/library/bump", "rattle/library/arena", "rattle/library/os", "rattle/library/global",
)


def load_rules(binary: Path) -> list[tuple[str, str, str]]:
    """The rules that this binary has, as (id, severity, title)."""
    out = subprocess.run([str(binary), "rules"], capture_output=True, text=True, encoding="utf-8", check=True).stdout
    return [
        (m[1], m[2].lower(), m[3].strip())
        for m in re.finditer(r"^(RG\d+)  \[(\w+)\s*\].{20}(.*)$", out, re.M)
    ]


EXCLUDED_OWNERS = {
    "anthropics", "features", "topics", "settings", "explore", "marketplace",
    "sponsors", "orgs", "users", "site", "about", "security", "pricing", "enterprise",
}
EXCLUDED_REPOS_SUBSTR = ("awesome-rattle", "rattle-index", "rattle-guard", ".github")

def fetch_text(url: str) -> str:
    req = urllib.request.Request(url, headers={"User-Agent": "rattle-guard-weekly-report"})
    with urllib.request.urlopen(req, timeout=20) as resp:
        return resp.read().decode("utf-8", errors="ignore")

def collect_candidates(max_candidates: int, known: list[str]) -> list[str]:
    ordered: list[str] = []
    seen: set[str] = set()

    def add_slug(slug: str) -> None:
        slug = slug.strip().rstrip(".,);:]'\"")
        if slug.endswith(".git"):
            slug = slug[:-4]
        parts = slug.split("/")
        if len(parts) != 2:
            return
        owner, _repo = parts
        low = slug.lower()
        if owner.lower() in EXCLUDED_OWNERS:
            return
        if any(sub in low for sub in EXCLUDED_REPOS_SUBSTR):
            return
        if not re.match(r"^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$", slug):
            return
        if low not in seen:
            seen.add(low)
            ordered.append(slug)

    # Lists move and vanish, so start from the repos of the last report.
    for slug in known:
        add_slug(slug)

    for kind, url in SOURCE_URLS:
        try:
            text = fetch_text(url)
        except Exception as exc:
            print(f"WARN: failed to fetch {url}: {exc}")
            continue
        if kind == "awesome":
            for m in re.finditer(r"https://github\.com/([A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+)", text):
                add_slug(m.group(1))
        else:
            try:
                entries = json.loads(text)
                for item in entries:
                    if item.get("category") == "tools":
                        u = item.get("url", "")
                        m = re.match(r"https://github\.com/([A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+)", u)
                        if m:
                            add_slug(m.group(1))
            except Exception as exc:
                print(f"WARN: failed to parse {url}: {exc}")

    return ordered[:max_candidates]

def clone_repo(args: tuple[str, Path]) -> tuple[str, Path | None, str | None]:
    slug, clone_root = args
    dest = clone_root / slug.replace("/", "__")
    env = os.environ.copy()
    env["GIT_TERMINAL_PROMPT"] = "0"
    try:
        r = subprocess.run(
            ["git", "clone", "--depth", "1", "--quiet", f"https://github.com/{slug}.git", str(dest)],
            capture_output=True,
            text=True,
            timeout=15,
            env=env,
        )
        if r.returncode != 0:
            return slug, None, "clone_failed"
        return slug, dest, None
    except subprocess.TimeoutExpired:
        shutil.rmtree(dest, ignore_errors=True)
        return slug, None, "clone_timeout"
    except Exception as exc:
        shutil.rmtree(dest, ignore_errors=True)
        return slug, None, f"clone_err:{type(exc).__name__}"

def get_sha(dest: Path) -> str:
    try:
        out = subprocess.run(
            ["git", "-C", str(dest), "rev-parse", "--short", "HEAD"],
            capture_output=True,
            text=True,
            timeout=5,
        ).stdout.strip()
        return out or "unknown"
    except Exception:
        return "unknown"

def scan_repo(binary: Path, dest: Path) -> tuple[dict | None, float, str | None]:
    t0 = time.perf_counter()
    try:
        p = subprocess.run(
            [str(binary), "scan", str(dest), "--format", "json", "--all"],
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            timeout=25,
        )
    except subprocess.TimeoutExpired:
        return None, 0.0, "scan_timeout"
    dt_ms = (time.perf_counter() - t0) * 1000.0
    if p.returncode not in (0, 1):
        return None, dt_ms, f"rc_{p.returncode}"
    try:
        return json.loads(p.stdout), dt_ms, None
    except Exception as exc:
        return None, dt_ms, f"bad_json:{exc}"

def read_answers(binary: Path, dest: Path) -> dict:
    """How many contracts this could try, and how many of those leave several answers."""
    def ask(command: str) -> dict:
        p = subprocess.run(
            [str(binary), command, str(dest), "--format", "json"],
            capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=60,
        )
        return json.loads(p.stdout)

    try:
        verdicts = Counter(f["verdict"] for f in ask("passes")["functions"])
        suggested = sum(1 for s in ask("suggest")["suggestions"] if s["clauses"])
    except (subprocess.TimeoutExpired, ValueError, KeyError):
        return {"tried": 0, "loose": 0, "suggested": 0}
    loose = verdicts["several"] + verdicts["always"]
    return {"tried": loose + verdicts["one"] + verdicts["pinned"] + verdicts["nothing"], "loose": loose, "suggested": suggested}


def extract_record(name: str, sha: str, data: dict, dt_ms: float) -> dict:
    m = data["metrics"]
    n_files = (
        m["rt_files"]
        + m["antt_spec_files"]
        + m["antt_proof_files"]
        + m["bazel_files"]
        + m["verdict_axiom_files"]
    )
    n_lines = m["rt_lines"] + m["antt_spec_lines"] + m["antt_proof_lines"]
    rule_counts = dict(Counter(f["rule_id"] for f in data["findings"]))
    return {
        "repo": name,
        "sha": sha,
        "files": n_files,
        "rt_files": m["rt_files"],
        "spec_files": m["antt_spec_files"],
        "proof_files": m["antt_proof_files"],
        "bazel_files": m["bazel_files"],
        "verdict_files": m["verdict_axiom_files"],
        "lines": n_lines,
        "pub_fn": m["pub_fn_count"],
        "ensures": m["ensures_count"],
        "total_fn": m["total_count"],
        "contract_coverage_pct": round(float(m["contract_coverage_pct"]), 1),
        "total_coverage_pct": round(float(m["total_coverage_pct"]), 1),
        "unsafe_count": m["unsafe_count"],
        "axiom_count": m["axiom_count"],
        "trust_score": data["trust_score"],
        "grade": data["grade"],
        "tcb_status": data["tcb_status"],
        "summary": data["summary"],
        "rule_counts": rule_counts,
        "scan_ms": round(dt_ms, 1),
    }

def score(r: dict) -> str:
    return "–" if r["trust_score"] is None else str(r["trust_score"])


def render_markdown(payload: dict) -> str:
    agg = payload["aggregate"]
    upstream = payload["upstream"]
    results = payload["repos"]
    verdicts = agg["verdicts"]
    grades = agg["grades"]
    sev = agg["severity_totals"]
    n = agg["repos_audited"] or 1
    up_files = sum(u["files"] for u in upstream)
    rules = agg["rules"]
    rule_range = f"`{rules[0]['id']}`–`{rules[-1]['id']}`"

    lines = [
        f"# Rattle Ecosystem TCB Report — {payload['generated_at']} (v{payload['tool_version']})",
        "",
        f"> Static TCB, specification, and contract audit of **{agg['repos_audited']} public community Rattle repositories** "
        f"(`{agg['total_files']:,}` files, `{agg['total_lines']:,}` lines, `{agg['total_findings']:,}` findings) "
        f"plus **{len(upstream)} official `anthropics/rattle` crates** (`{up_files:,}` files) scanned with `rattle-guard v{payload['tool_version']}` ({len(rules)} rules, {rule_range}).",
        "",
        "Explore the interactive version (with verdict filters, repo search, rule breakdown bars, and live GitHub re-audit) in the **[04 Reports tab](https://krshs90.github.io/rattle-guard/?tab=reports)**.",
        "",
        "## Headline Metrics",
        "",
        "| Metric | Value |",
        "| :--- | :--- |",
        f"| Community repos audited (`attempted`) | **{agg['repos_audited']}** (`{agg['repos_attempted']}`) |",
        f"| Total files scanned | **{agg['total_files']:,}** (`.rt`: {agg['rt_files']:,}, specs: {agg['spec_files']:,}, proofs: {agg['proof_files']:,}, Bazel: {agg['bazel_files']:,}, verdict axioms: {agg['verdict_files']:,}) |",
        f"| Total `.rt` / `.antt` lines | **{agg['total_lines']:,}** |",
        f"| Total findings detected | **{agg['total_findings']:,}** (Crit: {sev['critical']:,}, High: {sev['high']:,}, Med: {sev['medium']:,}, Low: {sev['low']:,}, Info: {sev['info']:,}) |",
        f"| Mean / Median Trust Score, of those with a score | **{agg['mean_score']:.1f} / {agg['median_score']:.1f}** |",
        f"| Weighted `ensures` coverage (`pub fn`) | **{agg['avg_contract_coverage_pct']:.1f}%** ({agg['total_ensures']:,} / {agg['total_pub_fn']:,}) |",
        f"| Weighted `#[total]` coverage (`pub fn`) | **{agg['avg_total_coverage_pct']:.1f}%** ({agg['total_total_fn']:,} / {agg['total_pub_fn']:,}) |",
        f"| Total `unsafe` / axiom occurrences | **{agg['total_unsafe']:,}** / **{agg['total_axioms']:,}** |",
        f"| Contracts that let several answers through | **{agg['answers']['loose']:,}** of {agg['answers']['tried']:,} that `passes` can decide |",
        f"| Functions that `suggest` has a full contract for | **{agg['answers']['suggested']:,}** |",
        f"| Total scan time (`rattle-guard` release) | **{agg['total_scan_ms']/1000:.2f} s** ({agg['files_per_sec']:,.1f} files/s, {agg['lines_per_sec']:,} lines/s) |",
        "",
        "## Verdict & Grade Distribution",
        "",
        "| Verdict | Repos | % of Corpus |",
        "| :--- | :---: | :---: |",
        *[f"| `{v}` | **{verdicts.get(v, 0)}** | {verdicts.get(v, 0)*100/n:.1f}% |" for v in VERDICTS],
        "",
        "| Grade | " + " | ".join(f"`{g}`" for g in GRADES) + " |",
        "| :--- |" + " :---: |" * len(GRADES),
        "| Repos | " + " | ".join(str(grades.get(g, 0)) for g in GRADES) + " |",
        "",
        f"## Findings by Rule ({rule_range})",
        "",
        "| Rule | Severity | Title | Repos Triggering | % of Repos | Total Findings |",
        "| :--- | :---: | :--- | :---: | :---: | :---: |",
    ]
    for r in agg["rules"]:
        lines.append(
            f"| **`{r['id']}`** | `{r['severity'].upper()}` | {r['title']} | {r['repos_triggered']} / {agg['repos_audited']} | {r['pct_repos']:.1f}% | {r['total_findings']:,} |"
        )

    lines.extend([
        "",
        "## Official `anthropics/rattle` Benchmark (8 Crates)",
        "",
        "| Crate | Files | Lines | `ensures` | `#[total]` | Score | Grade | Verdict |",
        "| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :--- |",
    ])
    for u in upstream:
        lines.append(
            f"| `{u['repo']}` | {u['files']} | {u['lines']:,} | {u['contract_coverage_pct']:.1f}% | {u['total_coverage_pct']:.1f}% | **{score(u)}** | `{u['grade']}` | `{u['tcb_status']}` |"
        )

    unread = [x for x in results if x["tcb_status"] == "NOT_PARSED"]
    if unread:
        lines.extend(["", "## Not read to their end, so not scored", ""])
        lines.extend(f"- [`{r['repo']}`](https://github.com/{r['repo']}) at `{r['sha']}`" for r in unread)

    lines.extend([
        "",
        "## Highest-scoring Community Repositories (top 15)",
        "",
        "| Repository | Commit | Files | Lines | Score | Grade |",
        "| :--- | :---: | :---: | :---: | :---: | :---: |",
    ])
    for r in [x for x in results if x["trust_score"] is not None][:15]:
        lines.append(
            f"| [`{r['repo']}`](https://github.com/{r['repo']}) | `{r['sha']}` | {r['files']} | {r['lines']:,} | **{score(r)}** | `{r['grade']}` |"
        )

    lines.extend([
        "",
        "## Methodology & Reproduction",
        "",
        "- **Corpus:** Deduplicated public repositories from the previous report, `freakynit/awesome-rattle` and `rattle-community/rattle-lang.org`, excluding `anthropics/*` and list/meta repos. Only repositories containing `.rt` or `.antt` files are counted.",
        f"- **Engine:** `rattle-guard v{payload['tool_version']}` release binary (zero external runtime dependencies, static analysis only — does not execute AnTT or compile Rattle code).",
        "- **Raw data:** Available in [`site/report-data.json`](../site/report-data.json).",
        "",
        "```bash",
        "rattle-guard scan /path/to/your-rattle-repo --format json",
        "rattle-guard scan /path/to/your-rattle-repo --html report.html",
        "```",
        "",
    ])
    return "\n".join(lines)

def main() -> int:
    parser = argparse.ArgumentParser(description="Refresh Rattle ecosystem TCB report.")
    parser.add_argument("--binary", default=str(ROOT / "target" / "release" / "rattle-guard"), help="Path to rattle-guard binary")
    parser.add_argument("--target-repos", type=int, default=100, help="Target number of audited repos")
    parser.add_argument("--max-candidates", type=int, default=140, help="Maximum candidate slugs to attempt")
    parser.add_argument("--workers", type=int, default=6, help="Parallel clone workers")
    parser.add_argument("--upstream", type=Path, help="A checkout of anthropics/rattle, to rescan its crates too")
    parser.add_argument("--dry-run", action="store_true", help="Do not write output files")
    args = parser.parse_args()

    binary = Path(args.binary)
    if not binary.exists():
        raise FileNotFoundError(f"rattle-guard binary not found: {binary}")

    existing_upstream = []
    known: list[str] = []
    tool_version = "0.2.0"
    if SITE_JSON.exists():
        prev = json.loads(SITE_JSON.read_text(encoding="utf-8"))
        existing_upstream = prev.get("upstream", [])
        known = [r["repo"] for r in prev.get("repos", [])]
        tool_version = prev.get("tool_version", tool_version)

    if args.upstream:
        sha = get_sha(args.upstream)
        existing_upstream = []
        for crate in UPSTREAM_CRATES:
            data, dt_ms, err = scan_repo(binary, args.upstream / crate)
            if err or not data:
                raise RuntimeError(f"couldn't scan {crate}: {err}")
            existing_upstream.append(extract_record(crate, sha, data, dt_ms))

    candidates = collect_candidates(args.max_candidates, known)
    print(f"Collected {len(candidates)} candidate repos (target: {args.target_repos}).")
    if not candidates:
        print("ERROR: no candidate repositories found.")
        return 1

    results: list[dict] = []
    skipped = 0
    attempted = 0
    total_scan_ms = 0.0

    with tempfile.TemporaryDirectory(prefix="rattle-weekly-") as tmp:
        clone_root = Path(tmp)
        batch_size = 12
        for i in range(0, len(candidates), batch_size):
            if len(results) >= args.target_repos:
                break
            batch = [(slug, clone_root) for slug in candidates[i : i + batch_size]]
            with concurrent.futures.ThreadPoolExecutor(max_workers=args.workers) as ex:
                outcomes = list(ex.map(clone_repo, batch))

            for slug, dest, err in outcomes:
                if len(results) >= args.target_repos:
                    if dest:
                        shutil.rmtree(dest, ignore_errors=True)
                    continue
                attempted += 1
                if err or not dest:
                    skipped += 1
                    continue
                try:
                    data, dt_ms, scan_err = scan_repo(binary, dest)
                    if scan_err or not data:
                        skipped += 1
                        continue
                    m = data["metrics"]
                    if (m["rt_files"] + m["antt_spec_files"] + m["antt_proof_files"]) == 0:
                        skipped += 1
                        continue
                    total_scan_ms += dt_ms
                    sha = get_sha(dest)
                    results.append({**extract_record(slug, sha, data, dt_ms), "answers": read_answers(binary, dest)})
                    tool_version = data.get("version", tool_version)
                finally:
                    shutil.rmtree(dest, ignore_errors=True)

    if len(results) < 20:
        print(f"ERROR: only {len(results)} valid repos scanned; aborting update to preserve previous report.")
        return 1

    # A project that wasn't read to its end comes first, and one with nothing to
    # score comes last. Neither is a 0.
    results.sort(key=lambda r: (r["tcb_status"] != "NOT_PARSED", r["trust_score"] is None, -(r["trust_score"] or 0), -r["files"], r["repo"].lower()))

    total_files = sum(r["files"] for r in results)
    total_lines = sum(r["lines"] for r in results)
    total_findings = sum(r["summary"]["total"] for r in results)
    total_pub_fn = sum(r["pub_fn"] for r in results)
    total_ensures = sum(r["ensures"] for r in results)
    total_total_fn = sum(r["total_fn"] for r in results)
    scores = [r["trust_score"] for r in results if r["trust_score"] is not None]
    if not scores:
        print("ERROR: no repository got a score; aborting update to preserve previous report.")
        return 1
    scan_sec = max(total_scan_ms / 1000.0, 0.001)

    verdicts_c = Counter(r["tcb_status"] for r in results)
    grades_c = Counter(r["grade"] for r in results)
    rule_repos = Counter()
    rule_findings = Counter()
    for r in results:
        for rid, cnt in r["rule_counts"].items():
            rule_repos[rid] += 1
            rule_findings[rid] += cnt

    n = len(results)
    payload = {
        "generated_at": dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%d"),
        "tool_version": tool_version,
        "aggregate": {
            "repos_attempted": attempted,
            "repos_audited": n,
            "repos_skipped": skipped,
            "total_files": total_files,
            "rt_files": sum(r["rt_files"] for r in results),
            "spec_files": sum(r["spec_files"] for r in results),
            "proof_files": sum(r["proof_files"] for r in results),
            "bazel_files": sum(r["bazel_files"] for r in results),
            "verdict_files": sum(r["verdict_files"] for r in results),
            "total_lines": total_lines,
            "total_findings": total_findings,
            "total_pub_fn": total_pub_fn,
            "total_ensures": total_ensures,
            "total_total_fn": total_total_fn,
            "total_scan_ms": round(total_scan_ms, 1),
            "files_per_sec": round(total_files / scan_sec, 1),
            "lines_per_sec": int(round(total_lines / scan_sec)),
            "mean_score": round(statistics.mean(scores), 1),
            "median_score": round(statistics.median(scores), 1),
            "avg_contract_coverage_pct": round(total_ensures / total_pub_fn * 100.0, 1) if total_pub_fn else 0.0,
            "avg_total_coverage_pct": round(total_total_fn / total_pub_fn * 100.0, 1) if total_pub_fn else 0.0,
            "total_unsafe": sum(r["unsafe_count"] for r in results),
            "total_axioms": sum(r["axiom_count"] for r in results),
            "answers": {
                key: sum(r["answers"][key] for r in results) for key in ("tried", "loose", "suggested")
            },
            "verdicts": {v: verdicts_c.get(v, 0) for v in VERDICTS},
            "grades": {g: grades_c.get(g, 0) for g in GRADES},
            "severity_totals": {
                sev: sum(r["summary"][sev] for r in results)
                for sev in ("critical", "high", "medium", "low", "info")
            },
            "rules": [
                {
                    "id": rid,
                    "severity": sev,
                    "title": title,
                    "repos_triggered": rule_repos.get(rid, 0),
                    "pct_repos": round(rule_repos.get(rid, 0) * 100.0 / n, 1),
                    "total_findings": rule_findings.get(rid, 0),
                }
                for rid, sev, title in load_rules(binary)
            ],
        },
        "upstream": existing_upstream,
        "repos": results,
    }

    print(f"Audited {n} repos ({total_files:,} files, {total_lines:,} lines, mean={payload['aggregate']['mean_score']}).")
    if args.dry_run:
        print("Dry run — no files written.")
        return 0

    SITE_JSON.write_text(json.dumps(payload, separators=(",", ":")), encoding="utf-8")
    DOCS_LATEST.write_text(render_markdown(payload), encoding="utf-8")
    print(f"Updated {SITE_JSON} and {DOCS_LATEST}.")
    return 0

if __name__ == "__main__":
    raise SystemExit(main())
