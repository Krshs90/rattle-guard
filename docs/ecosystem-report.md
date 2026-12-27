# State of the Rattle Ecosystem — Day 5

> **An older version made this report, and its scores are too kind.** It misread some of Rattle's syntax and gave top marks to repositories with nothing to check. The [latest report](report-latest.md) replaces it.

> Static TCB & contract audit of **37 public community Rattle repositories** (`3,614` files, `865,567` lines of code) scanned in **24.3 seconds** with `rattle-guard v0.1.0`.  
> **Date:** December 22, 2026 (5 days after `anthropics/rattle` launched).

<p align="center">
  <img src="../assets/ecosystem-report.png" alt="State of the Rattle Ecosystem — Day 5 infographic" width="100%" />
</p>

## Headline Numbers

We pulled the top **42 public community repositories** listed in [`mikamika06/awesome-rattle`](https://github.com/mikamika06/awesome-rattle). **37** contained `.rt` or `.antt` source files and were audited (5 were skipped because they had no `.rt`/`.antt` files or failed to clone).

| Metric | Value |
| :--- | :--- |
| Public community repos audited | **37** (`42` attempted) |
| Total files scanned (`.rt`, `.antt`, Bazel, `*.verdict.axioms`) | **3,614** |
| Total lines of `.rt` / `.antt` code | **865,567** |
| Total scan time (`rattle-guard` release binary) | **24.3 s** |
| Mean / Median Trust Score | **52.0 / 60.0** |
| `VERIFIED_CLEAN` (0 Critical, 0 High, 0 Medium) | **6 / 37 (16.2%)** |
| `REVIEW_REQUIRED` (High or Medium findings, 0 Critical) | **20 / 37 (54.1%)** |
| `UNVERIFIED_OR_COMPROMISED` (≥1 Critical finding) | **11 / 37 (29.7%)** |

## Aggregate Rule Breakdown

Percentage of the 37 audited repositories triggering each `rattle-guard` rule (spot-checked for zero false positives on Critical findings):

| Rule | Severity | Repos Triggering | % of Repos | Meaning |
| :--- | :---: | :---: | :---: | :--- |
| **`RG010`** | LOW | 29 / 37 | **78.4%** | Public `fn` missing `#[total]` (or module `#![total]`) |
| **`RG009`** | MEDIUM | 27 / 37 | **73.0%** | Public `fn` missing an `ensures { ... }` contract |
| **`RG008`** | MEDIUM | 10 / 37 | **27.0%** | Uses `unsafe` block, `unsafe fn`, or `unsafe impl` |
| **`RG003`** | CRITICAL | 8 / 37 | **21.6%** | Production Bazel target with `proved = False` / `--unproved` |
| **`RG004`** | CRITICAL | 5 / 37 | **13.5%** | Foreign `extern` FFI boundary (downgrades to MIR) |
| **`RG005`** | HIGH | 3 / 37 | **8.1%** | Opted-in proof axioms (`axioms = [...]` / `axiom` / `postulate`) |
| **`RG007`** | HIGH | 2 / 37 | **5.4%** | Active axiom entries in `*.verdict.axioms` |
| **`RG002`** | CRITICAL | 1 / 37 | **2.7%** | Contradictory precondition (`requires { false }`) |
| **`RG012`** | INFO | 2 / 37 | **5.4%** | Commented-out contract, suppression, or test-only `proved = False` |

*(Rules `RG001`, `RG006`, and `RG011` triggered in `0/37` repos in this snapshot.)*

## Cleanest Community Repos Spotlight

Instead of shaming early prototypes (Rattle is only 5 days old!), here are the highest-scoring repositories we audited that keep their TCB remarkably clean:

| Repository | Commit | Score | Grade | Files |
| :--- | :---: | :---: | :---: | :---: |
| [`aeyakovenko/percolator-antt`](https://github.com/aeyakovenko/percolator-antt) | `1c1f941` | **100 / 100** | `A+` | 165 |
| [`Amir-BK/FangEngine`](https://github.com/Amir-BK/FangEngine) | `411de67` | **100 / 100** | `A+` | 16 |
| [`mikamika06/lanternwold`](https://github.com/mikamika06/lanternwold) | `a75fd42` | **100 / 100** | `A+` | 9 |
| [`ShuaixinHuang/sculta-rattle`](https://github.com/ShuaixinHuang/sculta-rattle) | `0c45b8b` | **100 / 100** | `A+` | 1 |
| [`innovisora-ai/rattle-alu`](https://github.com/innovisora-ai/rattle-alu) | `3c35f5d` | **95 / 100** | `A` | 1 |
| [`martinshane/rattle-web`](https://github.com/martinshane/rattle-web) | `43223d2` | **91 / 100** | `A` | 25 |
| [`iluebbe/coilbig`](https://github.com/iluebbe/coilbig) | `c2ae22a` | **90 / 100** | `A` | 36 |
| [`iluebbe/coilback`](https://github.com/iluebbe/coilback) | `2199f43` | **90 / 100** | `A` | 18 |

## Methodology & Caveats

- **A scan of the files:** for this report, `rattle-guard` reads `.rt`, `.antt`, `BUILD.bazel`/`*.bzl`, and `*.verdict.axioms` files directly and does **not** run AnTT or compile Rattle code.
- **Early ecosystem context:** Rattle launched on December 17, 2026 as an unmaintained research preview. Many community repos are active experiments, emulators, OS kernels, or FFI wrappers where `unsafe` or `proved = False` is temporarily expected during prototyping.
- **Reproduce on your own repo:**
  ```bash
  rattle-guard scan /path/to/your-rattle-repo --html report.html
  ```
