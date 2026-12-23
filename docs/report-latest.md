# Rattle Ecosystem TCB Report — 2026-12-23 (v0.2.0)

> Static TCB, specification, and contract audit of **100 public community Rattle repositories** (`12,066` files, `2,366,680` lines, `48,253` findings) plus **8 official `anthropics/rattle` crates** (`532` files) scanned with `rattle-guard v0.2.0` (all 13 rules `RG001`–`RG013`).

Explore the interactive version (with verdict filters, repo search, rule breakdown bars, and live GitHub re-audit) in the **[04 Reports tab](https://krshs90.github.io/rattle-guard/?tab=reports)**.

## Headline Metrics

| Metric | Value |
| :--- | :--- |
| Community repos audited (`attempted`) | **100** (`130`) |
| Total files scanned | **12,066** (`.rt`: 6,203, specs: 1,401, proofs: 3,223, Bazel: 1,235, verdict axioms: 4) |
| Total `.rt` / `.antt` lines | **2,366,680** |
| Total findings detected | **48,253** (Crit: 746, High: 225, Med: 23,660, Low: 23,591, Info: 31) |
| Mean / Median Trust Score | **61.4 / 60.0** |
| Weighted `ensures` coverage (`pub fn`) | **24.1%** (6,933 / 28,795) |
| Weighted `#[total]` coverage (`pub fn`) | **18.1%** (5,204 / 28,795) |
| Total `unsafe` / axiom occurrences | **1,798** / **198** |
| Total scan time (`rattle-guard` release) | **69.46 s** (173.7 files/s, 34,071 lines/s) |

## Verdict & Grade Distribution

| Verdict | Repos | % of Corpus |
| :--- | :---: | :---: |
| `VERIFIED_CLEAN` | **33** | 33.0% |
| `REVIEW_REQUIRED` | **40** | 40.0% |
| `UNVERIFIED_OR_COMPROMISED` | **27** | 27.0% |

| Grade | `A+` | `A` | `B` | `C` | `D` | `F` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| Repos | 20 | 18 | 3 | 2 | 26 | 31 |

## All 13 Rules Breakdown (`RG001`–`RG013`)

| Rule | Severity | Title | Repos Triggering | % of Repos | Total Findings |
| :--- | :---: | :--- | :---: | :---: | :---: |
| **`RG001`** | `CRITICAL` | Vacuous Postcondition | 0 / 100 | 0.0% | 0 |
| **`RG002`** | `CRITICAL` | Contradictory Precondition | 1 / 100 | 1.0% | 1 |
| **`RG003`** | `CRITICAL` | Unproved Build Target | 20 / 100 | 20.0% | 558 |
| **`RG004`** | `CRITICAL` | Foreign FFI Axiom Boundary | 13 / 100 | 13.0% | 187 |
| **`RG005`** | `HIGH` | Opted-In Proof Axiom | 8 / 100 | 8.0% | 31 |
| **`RG006`** | `HIGH` | Incomplete Proof Hole | 0 / 100 | 0.0% | 0 |
| **`RG007`** | `HIGH` | Active Verdict Axioms Artifact | 2 / 100 | 2.0% | 167 |
| **`RG008`** | `MEDIUM` | Unsafe Block or Impl Surface | 21 / 100 | 21.0% | 1,798 |
| **`RG009`** | `MEDIUM` | Public Function Missing Contract | 59 / 100 | 59.0% | 21,862 |
| **`RG010`** | `LOW` | Public Function Missing #[total] | 74 / 100 | 74.0% | 23,591 |
| **`RG011`** | `MEDIUM` | Prechecked Proof Trust | 0 / 100 | 0.0% | 0 |
| **`RG012`** | `INFO` | Commented-Out Contract or Suppression | 8 / 100 | 8.0% | 31 |
| **`RG013`** | `HIGH` | Vacuous panics_only_if Clause | 3 / 100 | 3.0% | 27 |

## Official `anthropics/rattle` Benchmark (8 Crates)

| Crate | Files | Lines | `ensures` | `#[total]` | Score | Grade | Verdict |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :--- |
| `rattle/examples/rounding` | 31 | 5,067 | 100.0% | 100.0% | **100** | `A+` | `VERIFIED_CLEAN` |
| `rattle/examples/chunks` | 7 | 370 | 100.0% | 0.0% | **96** | `A` | `VERIFIED_CLEAN` |
| `rattle/examples/exprc` | 71 | 8,343 | 81.8% | 18.2% | **80** | `B` | `REVIEW_REQUIRED` |
| `rattle/examples/zlib` | 286 | 25,613 | 93.8% | 50.0% | **65** | `D` | `REVIEW_REQUIRED` |
| `rattle/library/bump` | 15 | 1,468 | 100.0% | 100.0% | **70** | `C` | `REVIEW_REQUIRED` |
| `rattle/library/arena` | 42 | 4,768 | 0.0% | 0.0% | **64** | `D` | `REVIEW_REQUIRED` |
| `rattle/library/os` | 74 | 14,821 | 2.5% | 0.0% | **60** | `D` | `REVIEW_REQUIRED` |
| `rattle/library/global` | 6 | 148 | 0.0% | 100.0% | **45** | `F` | `UNVERIFIED_OR_COMPROMISED` |

## Cleanest Community Repositories (`VERIFIED_CLEAN`, top 15)

| Repository | Commit | Files | Lines | Score | Grade |
| :--- | :---: | :---: | :---: | :---: | :---: |
| [`guanyangwang/rattle-kernels`](https://github.com/guanyangwang/rattle-kernels) | `2c54407` | 329 | 29,320 | **100** | `A+` |
| [`aeyakovenko/percolator-antt`](https://github.com/aeyakovenko/percolator-antt) | `1c1f941` | 165 | 45,964 | **100** | `A+` |
| [`EricFinland/rattle-llm-eval`](https://github.com/EricFinland/rattle-llm-eval) | `06b5e47` | 133 | 1,507 | **100** | `A+` |
| [`pete-builds/rattle-workshop`](https://github.com/pete-builds/rattle-workshop) | `7fe0833` | 20 | 1,082 | **100** | `A+` |
| [`rattle-tools/rattle-toolchain`](https://github.com/rattle-tools/rattle-toolchain) | `3959f95` | 17 | 73 | **100** | `A+` |
| [`Amir-BK/FangEngine`](https://github.com/Amir-BK/FangEngine) | `7bd48d0` | 16 | 459 | **100** | `A+` |
| [`martinshane/rattle-sha256`](https://github.com/martinshane/rattle-sha256) | `bd319e6` | 15 | 1,799 | **100** | `A+` |
| [`Zdgsd/rattle-pm`](https://github.com/Zdgsd/rattle-pm) | `2fd80f4` | 12 | 116 | **100** | `A+` |
| [`mikamika06/lanternwold`](https://github.com/mikamika06/lanternwold) | `981613d` | 9 | 20 | **100** | `A+` |
| [`oryxonchain/rattleR`](https://github.com/oryxonchain/rattleR) | `19aa4e5` | 9 | 70 | **100** | `A+` |
| [`mikamika06/rattle-playground`](https://github.com/mikamika06/rattle-playground) | `5b60e41` | 7 | 84 | **100** | `A+` |
| [`Abreto/rattle-prebuilt`](https://github.com/Abreto/rattle-prebuilt) | `b48ea5e` | 6 | 34 | **100** | `A+` |
| [`ChinmayBhattt/rattle-guide`](https://github.com/ChinmayBhattt/rattle-guide) | `6e4ed3c` | 6 | 61 | **100** | `A+` |
| [`rattle-tools/setup-rattle`](https://github.com/rattle-tools/setup-rattle) | `d5a0343` | 5 | 27 | **100** | `A+` |
| [`mikamika06/rattleup`](https://github.com/mikamika06/rattleup) | `d0ebb92` | 3 | 75 | **100** | `A+` |

## Methodology & Reproduction

- **Corpus:** Deduplicated public repositories from `mikamika06/awesome-rattle` and `rattle-community/rattle-lang.org`, excluding `anthropics/*` and list/meta repos. Only repositories containing `.rt` or `.antt` files are counted.
- **Engine:** `rattle-guard v0.2.0` release binary (zero external runtime dependencies, static analysis only — does not execute AnTT or compile Rattle code).
- **Raw data:** Available in [`site/report-data.json`](../site/report-data.json).

```bash
rattle-guard scan /path/to/your-rattle-repo --format json
rattle-guard scan /path/to/your-rattle-repo --html report.html
```
