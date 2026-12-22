<p align="center">
  <img src="assets/banner.svg" alt="rattle-guard banner" width="100%" />
</p>

<p align="center">
  <a href="https://github.com/Krshs90/rattle-guard/actions/workflows/ci.yml"><img src="https://github.com/Krshs90/rattle-guard/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <img src="https://img.shields.io/badge/Rust-2021%20Edition-dea584?logo=rust&logoColor=white" alt="Rust" />
  <img src="https://img.shields.io/badge/dependencies-0%20(pure%20std)-brightgreen" alt="Zero Dependencies" />
  <img src="https://img.shields.io/badge/SARIF-2.1.0-7c3aed" alt="SARIF 2.1.0" />
  <img src="https://img.shields.io/badge/GitHub%20Action-Ready-2088FF?logo=github-actions&logoColor=white" alt="GitHub Action" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue" alt="MIT License" /></a>
</p>

<p align="center">
  <strong>Anthropic's Rattle proves code matches its contract. <code>rattle-guard</code> catches the ways AI agents and build scripts cheat the contract.</strong>
</p>

---

## Why `rattle-guard` Exists

On December 17, 2026, Anthropic released **[Rattle](https://github.com/anthropics/rattle)** — a Rust-like, dependently-typed systems language verified down to x86-64 machine code via **AnTT**.

The #1 caveat in Rattle's own [`THREAT_MODEL.md`](https://github.com/anthropics/rattle/blob/main/rattle/docs/THREAT_MODEL.md) is simple:

> *"Given a correct trusted base, Rattle is designed so that you can trust a program without reading its proofs... **You still need to review the contracts and specifications.**"*

A Rattle build can be mathematically "verified" while still being completely unsafe if an AI agent or rushed commit sneaks in:
- Vacuous postconditions (`ensures { true }`, `ensures { ⊤ }`)
- Contradictory preconditions (`requires { false }`, `requires { ⊥ }`)
- Disabled proof checking (`proved = False`, `--unproved`, `--output_groups=code`)
- Foreign FFI `extern` boundaries (every C contract becomes an **unverified axiom** and drops verification from x86-64 bytes back to MIR)
- Opted-in proof axioms (`axioms = ["excluded_middle"]`, `axiom`/`postulate` in `.antt`)
- Active entries left inside `*.verdict.axioms`
- Incomplete proof holes (`sorry`, `admit`, `todo!()`, `unimplemented!()`)

**`rattle-guard`** audits any Rattle crate in **milliseconds**, with **zero runtime dependencies**, and outputs a deterministic **Trust Score (0–100)**, **CLI report**, **SARIF 2.1.0**, **GitHub Job Summary Markdown**, **shields.io badge**, and a **self-contained dark-mode HTML TCB Dashboard**.

---

## Architecture

```mermaid
flowchart LR
    A["Rattle Crate<br/>(.rt, .antt, BUILD.bazel, *.verdict.axioms)"] --> B["Comment-Aware Scanner<br/>(line-preserving strip)"]
    B --> C["12-Rule TCB Engine<br/>(RG001 – RG012)"]
    C --> D["Trust Score & Verdict<br/>(0–100, Grade A+..F)"]
    D --> E["Pretty Terminal Report"]
    D --> F["SARIF 2.1.0 (GitHub Security)"]
    D --> G["Markdown Summary & SVG Badge"]
    D --> H["Interactive HTML Dashboard"]
```

---

## Side-by-Side Example: Clean Crate vs. AI-Cheated Crate

This repo ships with two realistic crates in [`examples/`](examples/):

| Crate | Trust Score | Grade | TCB Verdict | Findings |
| :--- | :---: | :---: | :--- | :--- |
| [`examples/verified_vec`](examples/verified_vec) | **100 / 100** | **`A+`** | `VERIFIED_CLEAN` | 0 findings — 100% `ensures` & `#[total]` coverage, 0 axioms |
| [`examples/ai_cheated_crate`](examples/ai_cheated_crate) | **0 / 100** | **`F`** | `UNVERIFIED_OR_COMPROMISED` | Triggers all 12 rules (`RG001`–`RG012`) |

### Terminal Output Preview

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
  Contract coverage : 100.0% (4/4 pub fn with `ensures`)
  #[total] coverage : 100.0% (4/4 pub fn annotated `#[total]`)
  Risk surface      : unsafe=0, extern=0, axioms=0, holes=0, unproved=0

  Findings (0 total):  CRIT: 0  HIGH: 0  MED: 0  LOW: 0  INFO: 0
  ──────────────────────────────────────────────────────────────

  ✓ No TCB gaps, vacuous specs, axioms, or unproved targets found.
```

---

## Quick Start

### Install / Build from Source

Because `rattle-guard` has **zero external dependencies**, compiling the optimized release binary takes just seconds:

```bash
git clone https://github.com/Krshs90/rattle-guard.git
cd rattle-guard
cargo build --release
```

### Run Your First Audit

```bash
# Scan a crate with pretty ANSI output
./target/release/rattle-guard scan examples/verified_vec

# Gate CI with minimum Trust Score and severity threshold
./target/release/rattle-guard scan examples/ai_cheated_crate --min-score 80 --fail-on high

# Generate a self-contained interactive HTML TCB Dashboard
./target/release/rattle-guard scan examples/ai_cheated_crate --html report.html

# Export SARIF 2.1.0 for GitHub Code Scanning
./target/release/rattle-guard scan . --format sarif > rattle-guard.sarif

# Export JSON or Markdown
./target/release/rattle-guard scan . --format json
./target/release/rattle-guard scan . --format markdown

# Generate a shields.io Markdown badge or raw inline SVG badge
./target/release/rattle-guard badge examples/verified_vec
./target/release/rattle-guard badge examples/verified_vec --svg > badge.svg

# List all 12 rules mapped to THREAT_MODEL.md
./target/release/rattle-guard rules
```

---

## GitHub Action Integration

Drop this into `.github/workflows/rattle-guard.yml` to block PRs with vacuous specs, hidden axioms, or unproved targets and post a full Markdown report in the GitHub Job Summary:

```yaml
name: Rattle TCB Audit

on: [push, pull_request]

jobs:
  audit:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: Krshs90/rattle-guard@main
        with:
          path: "."
          min-score: "80"
          fail-on: "high"
          sarif-file: "rattle-guard.sarif"
          html-report: "rattle-guard-report.html"
```

---

## Rule Matrix (`RG001`–`RG012`)

Every rule maps directly to a documented risk in `anthropics/rattle`'s [`THREAT_MODEL.md`](https://github.com/anthropics/rattle/blob/main/rattle/docs/THREAT_MODEL.md):

| Rule | Severity | Category | What It Detects |
| :--- | :---: | :--- | :--- |
| **`RG001`** | **CRITICAL** | Spec Soundness | Vacuous postcondition (`ensures { true }`, `⊤`, `() ≡ ()`) |
| **`RG002`** | **CRITICAL** | Spec Soundness | Contradictory precondition (`requires { false }`, `⊥`) |
| **`RG003`** | **CRITICAL** | Build Verification | Unproved build target (`proved = False`, `--unproved`, `--output_groups=code`) |
| **`RG004`** | **CRITICAL** | Axiom Boundary | Foreign FFI `extern` boundary (drops verification from x86-64 to MIR) |
| **`RG005`** | **HIGH** | Axiom Boundary | Non-empty `axioms = [...]` in Bazel or `axiom`/`postulate` in `.antt` |
| **`RG006`** | **HIGH** | Proof Hygiene | Proof hole or stub (`sorry`, `admit`, `todo!`, `unimplemented!`) |
| **`RG007`** | **HIGH** | Axiom Boundary | Active axiom entries in `*.verdict.axioms` |
| **`RG008`** | **MEDIUM** | Unsafe Surface | Raw `unsafe` block or `unsafe impl` in `.rt` files |
| **`RG009`** | **MEDIUM** | Spec Soundness | Public function (`pub fn`) missing an `ensures { ... }` contract |
| **`RG010`** | **LOW** | Termination | Public function missing `#[total]` termination attribute |
| **`RG011`** | **MEDIUM** | Build Verification | External `prechecked_proofs` trust in Bazel rules |
| **`RG012`** | **INFO** | Proof Hygiene | Commented-out `requires`/`ensures` contract or suppression directive |

---

## Trust Score Methodology

`rattle-guard` computes a deterministic score from `0` to `100`:

| Severity | Penalty | Notes |
| :--- | :---: | :--- |
| `CRITICAL` | `-25` | **Hard cap at `49/100` (`F`)** whenever any Critical finding exists |
| `HIGH` | `-12` | Sets TCB verdict to `REVIEW_REQUIRED` |
| `MEDIUM` | `-5` | Sets TCB verdict to `REVIEW_REQUIRED` |
| `LOW` | `-2` | Informational hygiene gap |
| `INFO` | `0` | Logged for reviewer visibility |

Grades: **`A+`** (97–100) • **`A`** (90–96) • **`B`** (80–89) • **`C`** (70–79) • **`D`** (60–69) • **`F`** (<60)

---

## Contributing & License

Contributions are welcome! See [CONTRIBUTING.md](CONTRIBUTING.md) and [SECURITY.md](SECURITY.md).  
Licensed under the [MIT License](LICENSE).

> **Note:** `rattle-guard` is an independent community project and is not affiliated with or endorsed by Anthropic.
