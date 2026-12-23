# Rattle Ecosystem TCB Report — December 22, 2026 (v0.2.0)

> Expanded static TCB, specification, and contract audit of **95 public community Rattle repositories** (`10,166` files, `2,071,959` lines, `44,523` findings) plus **8 official `anthropics/rattle` crates** (`532` files) scanned with `rattle-guard v0.2.0` (all 13 rules `RG001`–`RG013`).

Explore the interactive version (with verdict filters, repo search, rule breakdown bars, and live GitHub re-audit) in the **[04 Reports tab](https://krshs90.github.io/rattle-guard/?tab=reports)**.

## Headline Metrics

| Metric | Value |
| :--- | :--- |
| Community repos audited (`attempted`) | **95** (`122`) |
| Total files scanned | **10,166** (`.rt`: 5,483, specs: 976, proofs: 2,577, Bazel: 1,126, verdict axioms: 4) |
| Total `.rt` / `.antt` lines | **2,071,959** |
| Total findings detected | **44,523** (Crit: 744, High: 211, Med: 22,547, Low: 20,993, Info: 28) |
| Mean / Median Trust Score | **61.5 / 60.0** |
| Weighted `ensures` coverage (`pub fn`) | **19.3%** (4,947 / 25,698) |
| Weighted `#[total]` coverage (`pub fn`) | **18.3%** (4,705 / 25,698) |
| Total `unsafe` / axiom occurrences | **1,796** / **189** |
| Total scan time (`rattle-guard` release) | **53.73 s** (189.2 files/s, 38,566 lines/s) |

## Verdict & Grade Distribution

| Verdict | Repos | % of Corpus |
| :--- | :---: | :---: |
| `VERIFIED_CLEAN` | **31** | 32.6% |
| `REVIEW_REQUIRED` | **37** | 38.9% |
| `UNVERIFIED_OR_COMPROMISED` | **27** | 28.4% |

| Grade | `A+` | `A` | `B` | `C` | `D` | `F` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| Repos | 20 | 16 | 4 | 2 | 23 | 30 |

## All 13 Rules Breakdown (`RG001`–`RG013`)

| Rule | Severity | Title | Repos Triggering | % of Repos | Total Findings |
| :--- | :---: | :--- | :---: | :---: | :---: |
| **`RG001`** | `CRITICAL` | Vacuous Postcondition | 0 / 95 | 0.0% | 0 |
| **`RG002`** | `CRITICAL` | Contradictory Precondition | 1 / 95 | 1.1% | 1 |
| **`RG003`** | `CRITICAL` | Unproved Build Target | 19 / 95 | 20.0% | 555 |
| **`RG004`** | `CRITICAL` | Foreign FFI Axiom Boundary | 13 / 95 | 13.7% | 188 |
| **`RG005`** | `HIGH` | Opted-In Proof Axiom | 7 / 95 | 7.4% | 22 |
| **`RG006`** | `HIGH` | Incomplete Proof Hole | 0 / 95 | 0.0% | 0 |
| **`RG007`** | `HIGH` | Active Verdict Axioms Artifact | 2 / 95 | 2.1% | 167 |
| **`RG008`** | `MEDIUM` | Unsafe Block or Impl Surface | 20 / 95 | 21.1% | 1,796 |
| **`RG009`** | `MEDIUM` | Public Function Missing Contract | 57 / 95 | 60.0% | 20,751 |
| **`RG010`** | `LOW` | Public Function Missing #[total] | 68 / 95 | 71.6% | 20,993 |
| **`RG011`** | `MEDIUM` | Prechecked Proof Trust | 0 / 95 | 0.0% | 0 |
| **`RG012`** | `INFO` | Commented-Out Contract or Suppression | 8 / 95 | 8.4% | 28 |
| **`RG013`** | `HIGH` | Vacuous panics_only_if Clause | 2 / 95 | 2.1% | 22 |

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
| [`pete-builds/rattle-workshop`](https://github.com/pete-builds/rattle-workshop) | `7fe0833` | 20 | 1,082 | **100** | `A+` |
| [`rattle-tools/rattle-toolchain`](https://github.com/rattle-tools/rattle-toolchain) | `3959f95` | 17 | 73 | **100** | `A+` |
| [`Amir-BK/FangEngine`](https://github.com/Amir-BK/FangEngine) | `411de67` | 16 | 459 | **100** | `A+` |
| [`martinshane/rattle-sha256`](https://github.com/martinshane/rattle-sha256) | `bd319e6` | 15 | 1,799 | **100** | `A+` |
| [`Zdgsd/rattle-pm`](https://github.com/Zdgsd/rattle-pm) | `2fd80f4` | 12 | 116 | **100** | `A+` |
| [`mikamika06/lanternwold`](https://github.com/mikamika06/lanternwold) | `a75fd42` | 9 | 20 | **100** | `A+` |
| [`oryxonchain/rattleR`](https://github.com/oryxonchain/rattleR) | `19aa4e5` | 9 | 70 | **100** | `A+` |
| [`mikamika06/rattle-playground`](https://github.com/mikamika06/rattle-playground) | `5b60e41` | 7 | 84 | **100** | `A+` |
| [`Abreto/rattle-prebuilt`](https://github.com/Abreto/rattle-prebuilt) | `b48ea5e` | 6 | 34 | **100** | `A+` |
| [`ChinmayBhattt/rattle-guide`](https://github.com/ChinmayBhattt/rattle-guide) | `6e4ed3c` | 6 | 61 | **100** | `A+` |
| [`rattle-tools/setup-rattle`](https://github.com/rattle-tools/setup-rattle) | `d5a0343` | 5 | 27 | **100** | `A+` |
| [`mikamika06/rattleup`](https://github.com/mikamika06/rattleup) | `42b966a` | 3 | 75 | **100** | `A+` |
| [`CS21B043/setup-rattle`](https://github.com/CS21B043/setup-rattle) | `243b801` | 2 | 9 | **100** | `A+` |

## Methodology & Reproduction

- **Corpus:** Deduplicated public repositories sourced from community Rattle directories (`mikamika06/awesome-rattle`, `rattle-index`, and sibling awesome-rattle lists), excluding `anthropics/*` and list/meta repos. Only repositories containing `.rt` or `.antt` files are counted.
- **Engine:** `rattle-guard v0.2.0` release binary (zero external runtime dependencies, static analysis only — does not execute AnTT or compile Rattle code).
- **Raw data:** Available in [`site/report-data.json`](../site/report-data.json).
- **Compare with earlier Day-5 snapshot:** [`docs/ecosystem-report.md`](ecosystem-report.md) (37 repos, `v0.1.0`).

```bash
rattle-guard scan /path/to/your-rattle-repo --format json
rattle-guard scan /path/to/your-rattle-repo --html report.html
```
