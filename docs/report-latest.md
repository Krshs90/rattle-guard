# Rattle Ecosystem TCB Report — 2026-12-24 (v0.4.0)

> Static TCB, specification, and contract audit of **100 public community Rattle repositories** (`12,823` files, `2,538,532` lines, `50,458` findings) plus **8 official `anthropics/rattle` crates** (`523` files) scanned with `rattle-guard v0.4.0` (27 rules, `RG001`–`RG029`).

Explore the interactive version (with verdict filters, repo search, rule breakdown bars, and live GitHub re-audit) in the **[04 Reports tab](https://krshs90.github.io/rattle-guard/?tab=reports)**.

## Headline Metrics

| Metric | Value |
| :--- | :--- |
| Community repos audited (`attempted`) | **100** (`100`) |
| Total files scanned | **12,823** (`.rt`: 6,441, specs: 1,547, proofs: 3,471, Bazel: 1,360, verdict axioms: 4) |
| Total `.rt` / `.antt` lines | **2,538,532** |
| Total findings detected | **50,458** (Crit: 682, High: 277, Med: 24,831, Low: 24,637, Info: 31) |
| Mean / Median Trust Score | **56.3 / 60.0** |
| Weighted `ensures` coverage (`pub fn`) | **24.6%** (7,352 / 29,924) |
| Weighted `#[total]` coverage (`pub fn`) | **17.9%** (5,346 / 29,924) |
| Total `unsafe` / axiom occurrences | **1,820** / **213** |
| Total scan time (`rattle-guard` release) | **4.16 s** (3,084.3 files/s, 610,582 lines/s) |

## Verdict & Grade Distribution

| Verdict | Repos | % of Corpus |
| :--- | :---: | :---: |
| `NO_FINDINGS` | **7** | 7.0% |
| `MINOR_FINDINGS` | **13** | 13.0% |
| `REVIEW_REQUIRED` | **49** | 49.0% |
| `UNVERIFIED_OR_COMPROMISED` | **29** | 29.0% |
| `NOT_ENOUGH_DATA` | **2** | 2.0% |

| Grade | `A+` | `A` | `B` | `C` | `D` | `F` | `N/A` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| Repos | 9 | 19 | 4 | 3 | 30 | 33 | 2 |

## Findings by Rule (`RG001`–`RG029`)

| Rule | Severity | Title | Repos Triggering | % of Repos | Total Findings |
| :--- | :---: | :--- | :---: | :---: | :---: |
| **`RG001`** | `CRITICAL` | Vacuous Postcondition | 1 / 100 | 1.0% | 1 |
| **`RG002`** | `CRITICAL` | Contradictory Precondition | 3 / 100 | 3.0% | 3 |
| **`RG003`** | `CRITICAL` | Unproved Build Target | 21 / 100 | 21.0% | 570 |
| **`RG004`** | `CRITICAL` | Foreign FFI Axiom Boundary | 12 / 100 | 12.0% | 108 |
| **`RG005`** | `HIGH` | Opted-In Proof Axiom | 8 / 100 | 8.0% | 46 |
| **`RG006`** | `HIGH` | Incomplete Proof Hole | 3 / 100 | 3.0% | 13 |
| **`RG007`** | `HIGH` | Active Verdict Axioms Artifact | 2 / 100 | 2.0% | 167 |
| **`RG008`** | `MEDIUM` | Unsafe Block or Impl Surface | 21 / 100 | 21.0% | 1,820 |
| **`RG009`** | `MEDIUM` | Public Function Missing Contract | 75 / 100 | 75.0% | 22,986 |
| **`RG010`** | `LOW` | Public Function Missing `#[total]` | 77 / 100 | 77.0% | 24,578 |
| **`RG011`** | `MEDIUM` | Prechecked Proof Trust | 0 / 100 | 0.0% | 0 |
| **`RG012`** | `INFO` | Commented-Out Contract or Suppression | 8 / 100 | 8.0% | 31 |
| **`RG013`** | `HIGH` | Vacuous `panics_only_if` Clause | 4 / 100 | 4.0% | 33 |
| **`RG014`** | `HIGH` | Result-Disconnected Postcondition | 0 / 100 | 0.0% | 0 |
| **`RG015`** | `HIGH` | Weakened Contract in Diff | 0 / 100 | 0.0% | 0 |
| **`RG016`** | `MEDIUM` | Redundant Unsigned Type Bound | 2 / 100 | 2.0% | 3 |
| **`RG019`** | `HIGH` | Unproved Library Modules | 1 / 100 | 1.0% | 2 |
| **`RG020`** | `MEDIUM` | Trivial Spec Definition | 5 / 100 | 5.0% | 14 |
| **`RG021`** | `HIGH` | Misleading Constructor Pattern | 5 / 100 | 5.0% | 9 |
| **`RG022`** | `MEDIUM` | Rewritten Contract in Diff | 0 / 100 | 0.0% | 0 |
| **`RG023`** | `MEDIUM` | Unscanned Source | 0 / 100 | 0.0% | 0 |
| **`RG024`** | `HIGH` | Hidden or Look-alike Text | 3 / 100 | 3.0% | 7 |
| **`RG025`** | `LOW` | Unspecified Mutation | 10 / 100 | 10.0% | 59 |
| **`RG026`** | `MEDIUM` | Unlimited IO | 4 / 100 | 4.0% | 7 |
| **`RG027`** | `MEDIUM` | Equality on an Opaque Type | 1 / 100 | 1.0% | 1 |
| **`RG028`** | `MEDIUM` | Meaning Changed Beneath a Contract | 0 / 100 | 0.0% | 0 |
| **`RG029`** | `HIGH` | Audit Settings Changed | 0 / 100 | 0.0% | 0 |

## Official `anthropics/rattle` Benchmark (8 Crates)

| Crate | Files | Lines | `ensures` | `#[total]` | Score | Grade | Verdict |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :--- |
| `rattle/examples/rounding` | 31 | 5,067 | 100.0% | 100.0% | **100** | `A+` | `NO_FINDINGS` |
| `rattle/examples/chunks` | 7 | 370 | 100.0% | 0.0% | **96** | `A` | `MINOR_FINDINGS` |
| `rattle/examples/exprc` | 71 | 8,343 | 81.8% | 18.2% | **75** | `C` | `REVIEW_REQUIRED` |
| `rattle/examples/zlib` | 279 | 25,605 | 96.2% | 50.0% | **60** | `D` | `REVIEW_REQUIRED` |
| `rattle/library/bump` | 15 | 1,468 | 100.0% | 100.0% | **70** | `C` | `REVIEW_REQUIRED` |
| `rattle/library/arena` | 41 | 4,767 | 0.0% | 0.0% | **64** | `D` | `REVIEW_REQUIRED` |
| `rattle/library/os` | 73 | 14,820 | 60.0% | 0.0% | **60** | `D` | `REVIEW_REQUIRED` |
| `rattle/library/global` | 6 | 148 | 50.0% | 100.0% | **70** | `C` | `REVIEW_REQUIRED` |

## Highest-scoring Community Repositories (top 15)

| Repository | Commit | Files | Lines | Score | Grade |
| :--- | :---: | :---: | :---: | :---: | :---: |
| [`EricFinland/rattle-llm-eval`](https://github.com/EricFinland/rattle-llm-eval) | `06b5e47` | 133 | 1,507 | **100** | `A+` |
| [`pete-builds/rattle-workshop`](https://github.com/pete-builds/rattle-workshop) | `7fe0833` | 20 | 1,082 | **100** | `A+` |
| [`martinshane/rattle-sha256`](https://github.com/martinshane/rattle-sha256) | `bd319e6` | 16 | 1,799 | **100** | `A+` |
| [`oryxonchain/rattleR`](https://github.com/oryxonchain/rattleR) | `19aa4e5` | 10 | 70 | **100** | `A+` |
| [`rattle-tools/setup-rattle`](https://github.com/rattle-tools/setup-rattle) | `d5a0343` | 6 | 27 | **100** | `A+` |
| [`apenugon/maraca`](https://github.com/apenugon/maraca) | `86a2380` | 3 | 40 | **100** | `A+` |
| [`aahmed-se/sublime-rattle`](https://github.com/aahmed-se/sublime-rattle) | `c566087` | 1 | 56 | **100** | `A+` |
| [`iluebbe/coildiff`](https://github.com/iluebbe/coildiff) | `1a052f1` | 16 | 1,573 | **98** | `A+` |
| [`valorisa/Rattle-Two-Languages`](https://github.com/valorisa/Rattle-Two-Languages) | `78d2941` | 2 | 10 | **98** | `A+` |
| [`guanyangwang/rattle-kernels`](https://github.com/guanyangwang/rattle-kernels) | `2c54407` | 328 | 29,318 | **96** | `A` |
| [`iluebbe/coilroute`](https://github.com/iluebbe/coilroute) | `d724289` | 18 | 1,976 | **96** | `A` |
| [`rattle-tools/rattle-toolchain`](https://github.com/rattle-tools/rattle-toolchain) | `3959f95` | 19 | 73 | **95** | `A` |
| [`ChinmayBhattt/rattle-guide`](https://github.com/ChinmayBhattt/rattle-guide) | `6e4ed3c` | 6 | 61 | **95** | `A` |
| [`CS21B043/setup-rattle`](https://github.com/CS21B043/setup-rattle) | `0069ff7` | 2 | 9 | **95** | `A` |
| [`saadfikri/rattle-mac`](https://github.com/saadfikri/rattle-mac) | `bc463b4` | 2 | 49 | **95** | `A` |

## Methodology & Reproduction

- **Corpus:** Deduplicated public repositories from the previous report, `mikamika06/awesome-rattle` and `rattle-community/rattle-lang.org`, excluding `anthropics/*` and list/meta repos. Only repositories containing `.rt` or `.antt` files are counted.
- **Engine:** `rattle-guard v0.4.0` release binary (zero external runtime dependencies, static analysis only — does not execute AnTT or compile Rattle code).
- **Raw data:** Available in [`site/report-data.json`](../site/report-data.json).

```bash
rattle-guard scan /path/to/your-rattle-repo --format json
rattle-guard scan /path/to/your-rattle-repo --html report.html
```
