<div align="center">

<img src="assets/logo.png" alt="rattle-guard logo" width="160" />

# rattle-guard

**Trust, but verify the verifier.**

Anthropic's Rattle proves code matches its contract.<br />
`rattle-guard` catches the ways AI agents, FFI boundaries, and build flags cheat the contract.

[![CI](https://github.com/Krshs90/rattle-guard/actions/workflows/ci.yml/badge.svg?style=flat-square)](https://github.com/Krshs90/rattle-guard/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/rattle-guard.svg?style=flat-square)](https://crates.io/crates/rattle-guard)
[![GitHub stars](https://img.shields.io/github/stars/Krshs90/rattle-guard?style=flat-square&logo=github)](https://github.com/Krshs90/rattle-guard/stargazers)
[![Rust 2021](https://img.shields.io/badge/Rust-2021%20Edition-dea584?style=flat-square&logo=rust&logoColor=white)](Cargo.toml)
[![Zero Dependencies](https://img.shields.io/badge/dependencies-0%20(pure%20std)-22c55e?style=flat-square)](Cargo.toml)
[![SARIF 2.1.0](https://img.shields.io/badge/SARIF-2.1.0-7c3aed?style=flat-square)](docs/rules.md)
[![MIT license](https://img.shields.io/badge/license-MIT-f4c430?style=flat-square)](LICENSE)

<a href="https://krshs90.github.io/rattle-guard/"><img alt="Try Live Web App" src="https://img.shields.io/badge/Try%20Live%20Web%20App-0369a1?style=for-the-badge" height="38"></a>
<a href="#get-started"><img alt="Get started" src="https://img.shields.io/badge/Get%20started-4493F8?style=for-the-badge" height="38"></a>
<a href="docs/rules.md"><img alt="Rule reference" src="https://img.shields.io/badge/Rule%20reference-16a34a?style=for-the-badge" height="38"></a>
<a href="https://github.com/Krshs90/rattle-guard/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22"><img alt="Good first issues" src="https://img.shields.io/badge/Good%20first%20issues-7c3aed?style=for-the-badge" height="38"></a>

<br /><br />

<img src="assets/demo.gif" alt="rattle-guard scanning verified_vec (100/100 A+), ai_cheated_crate (0/100 F), and opening the interactive HTML TCB Dashboard" width="900" />

<sub>Real <code>rattle-guard</code> output: clean crate (<code>100/100 A+</code>), AI-cheated crate (<code>0/100 F</code>, exit 1), and offline HTML TCB Dashboard.</sub>

</div>

---

## What `rattle-guard` does

On December 17, 2026, Anthropic released **[Rattle](https://github.com/anthropics/rattle)** — a Rust-like, dependently-typed systems language verified down to x86-64 machine code via **AnTT**.

Rattle's own [`THREAT_MODEL.md`](https://github.com/anthropics/rattle/blob/main/rattle/docs/THREAT_MODEL.md) states the core risk clearly:

> *"Given a correct trusted base, Rattle is designed so that you can trust a program without reading its proofs... **You still need to review the contracts and specifications.**"*

A build can pass formal verification while remaining unsafe if an AI agent or rushed commit introduces vacuous specs (`ensures { true }`), contradictory preconditions (`requires { false }`), disabled proofs (`proved = False`), opted-in axioms, proof holes (`sorry`/`admit`/`todo!`), or unverified foreign `extern` FFI boundaries.

`rattle-guard` scans any Rattle crate locally in **milliseconds** — with **zero runtime dependencies** and **no Bazel/5-hour Rattle bootstrap required** — and emits a deterministic Trust Score (0–100), ANSI report, JSON, **SARIF 2.1.0**, Markdown Job Summary, SVG/shields.io badge, and a CSP-hardened interactive **HTML TCB Dashboard**.

---

## Get started

### Quick Install (Prebuilt Binary)

```sh
# Linux / macOS
curl -fsSL https://raw.githubusercontent.com/Krshs90/rattle-guard/main/scripts/install.sh | sh
```

```powershell
# Windows (PowerShell)
irm https://raw.githubusercontent.com/Krshs90/rattle-guard/main/scripts/install.ps1 | iex
```

```sh
# Or via Cargo / cargo-binstall (from crates.io)
cargo install rattle-guard
cargo binstall rattle-guard
```

### Build from Source

Build from source in ~3 seconds (pure Rust `std`, zero external crates):

```bash
git clone https://github.com/Krshs90/rattle-guard.git
cd rattle-guard
cargo build --release
```

Audit a crate, gate CI, or generate dashboards and badges:

```bash
# Build / install
git clone https://github.com/Krshs90/rattle-guard.git
cd rattle-guard
cargo build --release

# Scaffold a GitHub Action workflow in any Rattle repo
./target/release/rattle-guard init

# Pretty terminal report
./target/release/rattle-guard scan examples/verified_vec

# Audit only files changed in a PR (fast monorepo mode)
./target/release/rattle-guard scan . --diff origin/main

# Use a project config file (auto-discovers ./rattle-guard.toml)
./target/release/rattle-guard scan . --config rattle-guard.toml

# Gate CI on Trust Score and severity
./target/release/rattle-guard scan examples/ai_cheated_crate --min-score 80 --fail-on high

# Write a self-contained, CSP-hardened interactive HTML TCB Dashboard
./target/release/rattle-guard scan examples/ai_cheated_crate --html report.html

# Export SARIF 2.1.0 for GitHub Code Scanning
./target/release/rattle-guard scan . --format sarif > rattle-guard.sarif

# Export JSON or GitHub Job Summary Markdown
./target/release/rattle-guard scan . --format json
./target/release/rattle-guard scan . --format markdown

# Print a shields.io badge or raw inline SVG
./target/release/rattle-guard badge examples/verified_vec
./target/release/rattle-guard badge examples/verified_vec --svg > badge.svg

# List all 13 rules mapped to THREAT_MODEL.md
./target/release/rattle-guard rules
```

### GitHub Action

Drop this into `.github/workflows/rattle-guard.yml`. All inputs are passed strictly through `env:` (no shell injection):

```yaml
name: Rattle TCB Audit

on: [push, pull_request]

permissions:
  contents: read

jobs:
  audit:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: Krshs90/rattle-guard@v0.3.0
        with:
          path: "."
          min-score: "80"
          fail-on: "high"
          sarif-file: "rattle-guard.sarif"
          html-report: "rattle-guard-report.html"
          # config: "rattle-guard.toml"
          # diff-base: "origin/main"
```

---

## State of the Rattle Ecosystem — Day 5

We ran `rattle-guard` across **37 public community Rattle repositories** (`3,614` files, `865,567` lines of code, scanned in **24.3s**) from `awesome-rattle`. Nearly **30% (11/37)** had at least one Critical TCB gap (`proved = False` in production Bazel, `extern` FFI boundaries, or `requires { false }`), while **6/37 (16.2%)** passed completely clean.

<p align="center">
  <a href="docs/ecosystem-report.md">
    <img src="assets/ecosystem-report.png" alt="State of the Rattle Ecosystem — Day 5 chart" width="100%" />
  </a>
</p>

Read the full breakdown, aggregate rule table, and **Cleanest Community Repos Spotlight** (led by `aeyakovenko/percolator-antt` at `100/100 A+` across 165 files) in **[docs/ecosystem-report.md](docs/ecosystem-report.md)**.

> **New (Dec 22, 2026 · v0.2.0):** Expanded audit of **95 public community Rattle repos** (`10,166` files, `2,071,959` lines, `44,523` findings) + 8 official `anthropics/rattle` crates — read **[docs/report-2026-12-22.md](docs/report-2026-12-22.md)** or explore it interactively in the **[04 Reports tab](https://krshs90.github.io/rattle-guard/?tab=reports)**.

---

## Benchmarked on Real `anthropics/rattle` Crates

`rattle-guard` is tested directly against **526 authentic files** from [`anthropics/rattle`](https://github.com/anthropics/rattle) — including flagship examples and standard library crates:

| `anthropics/rattle` Crate | Files | Score | Grade | TCB Verdict | Findings |
| :--- | :---: | :---: | :---: | :--- | :--- |
| `rattle/examples/rounding` | 31 | **100** | **`A+`** | `VERIFIED_CLEAN` | `0` — full `#![total]` + `ensures` coverage |
| `rattle/examples/chunks` | 7 | **96** | **`A`** | `VERIFIED_CLEAN` | `RG010:2`, `RG012:1` (test-only `proved = False`) |
| `rattle/examples/exprc` | 71 | **80** | **`B`** | `REVIEW_REQUIRED` | `RG009:2`, `RG010:9` (0 proof holes, 0 axioms) |
| `rattle/library/bump` | 15 | **70** | **`C`** | `REVIEW_REQUIRED` | `RG008:11` (`unsafe` allocator impls) |
| `rattle/examples/zlib` | 286 | **65** | **`D`** | `REVIEW_REQUIRED` | `RG009:5`, `RG010:40` (0 critical, 0 axioms) |
| `rattle/library/arena` | 42 | **64** | **`D`** | `REVIEW_REQUIRED` | `RG008:24`, `RG009:3`, `RG010:3`, `RG012:1` |
| `rattle/library/os` | 74 | **60** | **`D`** | `REVIEW_REQUIRED` | `RG008:84`, `RG009:39`, `RG010:40` (OS intrinsics) |

> **Full 542-file scan completes in ~124 ms** (including `library/global`, where it caught a real `unsafe extern "Rattle" {` boundary at `rattle/library/global/src/lib.rt:11`). Zero false-positive Critical or High findings.

---

## Interactive HTML TCB Dashboard

Generate a single-file, zero-CDN, CSP-hardened dashboard with `rattle-guard scan . --html report.html` featuring a circular Trust Score gauge, KPI strip, severity filters, and live search:

<p align="center">
  <img src="assets/dashboard.png" alt="rattle-guard interactive HTML TCB Dashboard screenshot" width="920" />
</p>

---

## Bundled Examples: Clean vs. AI-Cheated

| Bundled Crate | Score | Grade | TCB Verdict | Summary |
| :--- | :---: | :---: | :--- | :--- |
| [`examples/verified_vec`](examples/verified_vec) | **100/100** | **`A+`** | `VERIFIED_CLEAN` | 0 findings — 100% `ensures` & `#[total]` coverage |
| [`examples/ai_cheated_crate`](examples/ai_cheated_crate) | **0/100** | **`F`** | `UNVERIFIED_OR_COMPROMISED` | 14 findings triggering every rule (`RG001`–`RG012`) |

```text
╭──────────────────────────────────────────────────────────────╮
│  rattle-guard v0.1.0 — Rattle Formal Verification Auditor    │
╰──────────────────────────────────────────────────────────────╯

  Target:       examples/verified_vec
  Trust Score:  100/100 (A+)  [████████████████████████]
  TCB Verdict:  VERIFIED_CLEAN

  Crate Telemetry
  ──────────────────────────────────────────────────────────────
  Files scanned     : 4      (.rt: 1, specs: 1, proofs: 1, bazel: 1, verdicts: 0)
  Lines of code     : 52     (.rt: 37, specs: 8, proofs: 7)
  Contract coverage : 100.0% (4/4 pub fn with `ensures`)
  #[total] coverage : 100.0% (4/4 pub fn annotated `#[total]`)
  Risk surface      : unsafe=0, extern=0, axioms=0, holes=0, unproved=0

  Findings (0 total):  CRIT: 0  HIGH: 0  MED: 0  LOW: 0  INFO: 0
  ──────────────────────────────────────────────────────────────

  ✓ No TCB gaps, vacuous specs, axioms, or unproved targets found.
```

---

## Architecture

```mermaid
flowchart LR
    A["Rattle Crate<br/>(.rt, .antt, BUILD.bazel, *.verdict.axioms)"] --> B["Hardened Scanner<br/>(no symlinks, 16 MiB cap, comment-aware)"]
    B --> C["12-Rule TCB Engine<br/>(RG001 – RG012)"]
    C --> D["Trust Score & Verdict<br/>(0–100, capped Med/Low)"]
    D --> E["Pretty Terminal Report"]
    D --> F["SARIF 2.1.0"]
    D --> G["Markdown & SVG Badge"]
    D --> H["CSP-Hardened HTML Dashboard"]
```

---

## How `rattle-guard` Compares

A quick factual comparison of where `rattle-guard` fits alongside other Rattle auditing tools:

| Capability | **`rattle-guard` (v0.2)** | Python Text Auditors | Mutation / Fuzzing Harnesses |
| :--- | :---: | :---: | :---: |
| **Runtime Dependencies** | **0 (pure Rust `std`)** | Python runtime / packages | Built Rattle + Bazel required |
| **Works Without Rattle Build** | **Yes** | Yes | No (4–6 hr bootstrap) |
| **Scan Speed (542 real files)** | **~124 ms** | Slower | Minutes–hours |
| **GitHub Marketplace Action** | **Yes (with SARIF 2.1.0)** | Manual setup | Manual setup |
| **Offline HTML TCB Dashboard** | **Yes (CSP-hardened)** | No | No |
| **PR-Only `--diff` Mode** | **Yes (`--diff origin/main`)** | Varies | No |
| **Per-Repo Config (`TOML`)** | **Yes (`rattle-guard.toml`)** | Varies | Varies |
| **Catches `panics_only_if { true }`** | **Yes (`RG013`)** | Varies | Via prover |
| **Proves Semantics via AnTT** | No *(static analysis only)* | No | **Yes** |

> `rattle-guard` complements—and does not replace—running AnTT or mutation testing. Use it as your instant first line of defense in PRs and CI.

---

## Rule Matrix (`RG001`–`RG016`)

Full documentation with Bad/Good examples lives in **[docs/rules.md](docs/rules.md)** (`v0.3.0` adds the pure-Rust expression tautology/contradiction engine in `src/expr.rs`, `RG014` result-disconnected postconditions, `RG015` `--diff` contract regression checks, and `RG016` redundant unsigned type bounds).

| Rule | Severity | Category | What It Detects |
| :--- | :---: | :--- | :--- |
| **`RG001`** | **CRITICAL** | Spec Soundness | Vacuous postcondition (`ensures { true }`, `⊤`, `() ≡ ()`) |
| **`RG002`** | **CRITICAL** | Spec Soundness | Contradictory precondition (`requires { false }`, `⊥`) |
| **`RG003`** | **CRITICAL** | Build Verification | Unproved production Bazel target (`proved = False`, `--unproved`) |
| **`RG004`** | **CRITICAL** | Axiom Boundary | Foreign FFI `extern` boundary (drops verification to MIR) |
| **`RG005`** | **HIGH** | Axiom Boundary | Non-empty `axioms = [...]` or `.antt` `axiom`/`postulate` |
| **`RG006`** | **HIGH** | Proof Hygiene | Incomplete hole (`todo!`, `unimplemented!`, standalone `sorry`/`admit`) |
| **`RG007`** | **HIGH** | Axiom Boundary | Active axiom entries in `*.verdict.axioms` |
| **`RG008`** | **MEDIUM** | Unsafe Surface | Raw `unsafe` block, `unsafe fn`, or `unsafe impl` |
| **`RG009`** | **MEDIUM** | Spec Soundness | Truly public `pub fn` missing `ensures` (excludes `pub(crate)`) |
| **`RG010`** | **LOW** | Termination | Public `pub fn` missing `#[total]` or module-level `#![total]` |
| **`RG011`** | **MEDIUM** | Build Verification | External `prechecked_proofs` trust in Bazel rules |
| **`RG012`** | **INFO** | Proof Hygiene | Commented-out contract, suppression, or test-only `proved = False` |
| **`RG013`** | **HIGH** | Spec Soundness | Vacuous `panics_only_if { true }` / `⊤` / `() ≡ ()` clause |

**Scoring:** `CRITICAL` `-25` (hard cap at `49/100`), `HIGH` `-12`, `MEDIUM` `-5` (capped at `-30`), `LOW` `-2` (capped at `-10`), `INFO` `0`.

---

## Questions

**Does `rattle-guard` require compiling Rattle or Bazel?**
No. It analyzes `.rt`, `.antt`, `BUILD.bazel`/`*.bzl`, and `*.verdict.axioms` files directly using a pure-Rust static scanner.

**Does it execute scanned code or send anything over the network?**
No. It is strictly read-only, skips symlinks, enforces recursion-depth (64) and file-size (16 MiB) caps, and generates offline, CSP-hardened HTML dashboards with zero external CDNs.

**Why zero dependencies?**
A security auditor for formally verified software should have the smallest, most auditable supply chain possible. Everything compiles cleanly on Rust `std` alone.

---

## Documentation

- [Rule Reference (`RG001`–`RG012`)](docs/rules.md): complete rule catalog with Bad/Good Rattle examples.
- [Contributing Guide](CONTRIBUTING.md): local checks, conventions, and how to add a rule.
- [Security Policy](SECURITY.md): scope, threat boundaries, and private reporting.
- [Changelog](CHANGELOG.md): release history and fixes.
- [Code of Conduct](CODE_OF_CONDUCT.md): Contributor Covenant v2.1.

---

## Contributing

Contributions are welcome! Check the [open issues](https://github.com/Krshs90/rattle-guard/issues) (including [`good first issue`](https://github.com/Krshs90/rattle-guard/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22) items) or propose a new rule using our issue templates.

<a href="https://www.star-history.com/?repos=Krshs90%2Frattle-guard&amp;type=date">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=Krshs90/rattle-guard&amp;type=date&amp;theme=dark&amp;legend=top-left" />
    <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=Krshs90/rattle-guard&amp;type=date" />
    <img alt="rattle-guard GitHub star history" src="https://api.star-history.com/chart?repos=Krshs90/rattle-guard&amp;type=date" />
  </picture>
</a>

---

## Disclaimer & License

`rattle-guard` is an independent community project and is not affiliated with or endorsed by Anthropic. It complements — and does not replace — formal proof checking or human review of functional specifications.

Licensed under the [MIT License](LICENSE).
