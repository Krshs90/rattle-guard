# Rattle Ecosystem TCB Report — 2026-12-28 (v0.15.0)

> Static TCB, specification, and contract audit of **100 public community Rattle repositories** (`6,174` files, `722,314` lines, `9,580` findings) plus **8 official `anthropics/rattle` crates** (`524` files) scanned with `rattle-guard v0.15.0` (66 rules, `RG001`–`RG068`).

Explore the interactive version (with verdict filters, repo search, rule breakdown bars, and live GitHub re-audit) in the **[04 Reports tab](https://krshs90.github.io/rattle-guard/?tab=reports)**.

## Headline Metrics

| Metric | Value |
| :--- | :--- |
| Community repos audited (`attempted`) | **100** (`100`) |
| Total files scanned | **6,174** (`.rt`: 2,267, specs: 755, proofs: 1,950, Bazel: 1,202, verdict axioms: 0) |
| Total `.rt` / `.antt` lines | **722,314** |
| Total findings detected | **9,580** (Crit: 4, High: 63, Med: 4,781, Low: 4,427, Info: 305) |
| Mean / Median Trust Score, of those with a score | **95.5 / 98.0** |
| Weighted `ensures` coverage (`pub fn`) | **38.0%** (2,509 / 6,597) |
| Weighted `#[total]` coverage (`pub fn`) | **37.3%** (2,459 / 6,597) |
| Total `unsafe` / axiom occurrences | **501** / **0** |
| Contracts that let several answers through | **47** of 1,420 that `passes` can decide |
| Functions that `suggest` has a full contract for | **28** |
| Total scan time (`rattle-guard` release) | **2.60 s** (2,379.0 files/s, 278,321 lines/s) |

## Verdict & Grade Distribution

| Verdict | Repos | % of Corpus |
| :--- | :---: | :---: |
| `NO_FINDINGS` | **12** | 12.0% |
| `MINOR_FINDINGS` | **81** | 81.0% |
| `REVIEW_REQUIRED` | **5** | 5.0% |
| `UNVERIFIED_OR_COMPROMISED` | **1** | 1.0% |
| `NOT_ENOUGH_DATA` | **0** | 0.0% |
| `NOT_PARSED` | **1** | 1.0% |

| Grade | `A+` | `A` | `B` | `C` | `D` | `F` | `N/A` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| Repos | 9 | 51 | 0 | 0 | 0 | 0 | 40 |

## Findings by Rule (`RG001`–`RG068`)

| Rule | Severity | Title | Repos Triggering | % of Repos | Total Findings |
| :--- | :---: | :--- | :---: | :---: | :---: |
| **`RG001`** | `CRITICAL` | Vacuous Postcondition | 1 / 100 | 1.0% | 1 |
| **`RG002`** | `CRITICAL` | Contradictory Precondition | 1 / 100 | 1.0% | 1 |
| **`RG003`** | `CRITICAL` | Unproved Build Target | 2 / 100 | 2.0% | 5 |
| **`RG004`** | `CRITICAL` | Foreign FFI Axiom Boundary | 0 / 100 | 0.0% | 0 |
| **`RG005`** | `HIGH` | Opted-In Proof Axiom | 1 / 100 | 1.0% | 2 |
| **`RG006`** | `HIGH` | Incomplete Proof Hole | 1 / 100 | 1.0% | 2 |
| **`RG007`** | `HIGH` | Active Verdict Axioms Artifact | 0 / 100 | 0.0% | 0 |
| **`RG008`** | `MEDIUM` | Unsafe Block or Impl Surface | 16 / 100 | 16.0% | 541 |
| **`RG009`** | `MEDIUM` | Public Function Missing Contract | 77 / 100 | 77.0% | 4,398 |
| **`RG010`** | `LOW` | Public Function Missing `#[total]` | 61 / 100 | 61.0% | 4,229 |
| **`RG011`** | `MEDIUM` | Prechecked Proof Trust | 1 / 100 | 1.0% | 1 |
| **`RG012`** | `INFO` | Commented-Out Contract or Suppression | 8 / 100 | 8.0% | 25 |
| **`RG013`** | `HIGH` | Vacuous `panics_only_if` Clause | 0 / 100 | 0.0% | 0 |
| **`RG014`** | `HIGH` | Result-Disconnected Postcondition | 0 / 100 | 0.0% | 0 |
| **`RG015`** | `HIGH` | Weakened Contract in Diff | 0 / 100 | 0.0% | 0 |
| **`RG016`** | `MEDIUM` | Redundant Unsigned Type Bound | 1 / 100 | 1.0% | 1 |
| **`RG019`** | `HIGH` | Unproved Library Modules | 0 / 100 | 0.0% | 0 |
| **`RG020`** | `MEDIUM` | Trivial Spec Definition | 0 / 100 | 0.0% | 0 |
| **`RG021`** | `HIGH` | Misleading Constructor Pattern | 1 / 100 | 1.0% | 1 |
| **`RG022`** | `MEDIUM` | Rewritten Contract in Diff | 0 / 100 | 0.0% | 0 |
| **`RG023`** | `MEDIUM` | Unscanned Source | 1 / 100 | 1.0% | 1 |
| **`RG024`** | `HIGH` | Hidden or Look-alike Text | 0 / 100 | 0.0% | 0 |
| **`RG025`** | `LOW` | Unspecified Mutation | 2 / 100 | 2.0% | 3 |
| **`RG026`** | `MEDIUM` | Unlimited IO | 0 / 100 | 0.0% | 0 |
| **`RG027`** | `MEDIUM` | Equality on an Opaque Type | 0 / 100 | 0.0% | 0 |
| **`RG028`** | `MEDIUM` | Meaning Changed Beneath a Contract | 0 / 100 | 0.0% | 0 |
| **`RG029`** | `HIGH` | Audit Settings Changed | 0 / 100 | 0.0% | 0 |
| **`RG030`** | `HIGH` | Precondition on a Later Value | 0 / 100 | 0.0% | 0 |
| **`RG031`** | `LOW` | Postcondition Ignores the Input | 7 / 100 | 7.0% | 7 |
| **`RG032`** | `HIGH` | Code That Runs Out of Memory | 1 / 100 | 1.0% | 2 |
| **`RG033`** | `INFO` | Precondition on a const fn | 2 / 100 | 2.0% | 4 |
| **`RG034`** | `LOW` | Byte Count That Misses Calls | 1 / 100 | 1.0% | 3 |
| **`RG035`** | `MEDIUM` | Proofs That the Build Skips | 4 / 100 | 4.0% | 36 |
| **`RG036`** | `HIGH` | Foreign Function That Says Too Little | 0 / 100 | 0.0% | 0 |
| **`RG037`** | `MEDIUM` | Code That Isn't Checked | 0 / 100 | 0.0% | 0 |
| **`RG038`** | `HIGH` | File Not Read to Its End | 1 / 100 | 1.0% | 62 |
| **`RG039`** | `MEDIUM` | Limit That Doesn't Bind | 0 / 100 | 0.0% | 0 |
| **`RG040`** | `HIGH` | Contract No Answer Meets | 0 / 100 | 0.0% | 0 |
| **`RG041`** | `MEDIUM` | Contract Nobody Approved | 0 / 100 | 0.0% | 0 |
| **`RG042`** | `LOW` | Code Under Other Rules | 6 / 100 | 6.0% | 11 |
| **`RG043`** | `MEDIUM` | Weaker Check in CI | 0 / 100 | 0.0% | 0 |
| **`RG044`** | `LOW` | Field That Nothing Describes | 2 / 100 | 2.0% | 6 |
| **`RG045`** | `HIGH` | Compiler From Elsewhere | 59 / 100 | 59.0% | 77 |
| **`RG046`** | `MEDIUM` | Proofs From a Shared Cache | 0 / 100 | 0.0% | 0 |
| **`RG047`** | `MEDIUM` | Function May Do More | 0 / 100 | 0.0% | 0 |
| **`RG048`** | `LOW` | New Code That No Proof Covers | 0 / 100 | 0.0% | 0 |
| **`RG049`** | `LOW` | Weaker Test in Diff | 0 / 100 | 0.0% | 0 |
| **`RG050`** | `MEDIUM` | Target Hidden From the Build | 0 / 100 | 0.0% | 0 |
| **`RG051`** | `MEDIUM` | CI That Checks No Proof | 5 / 100 | 5.0% | 17 |
| **`RG052`** | `HIGH` | Foreign Contract Changed | 0 / 100 | 0.0% | 0 |
| **`RG053`** | `MEDIUM` | Can Run Out of Stack | 4 / 100 | 4.0% | 6 |
| **`RG054`** | `MEDIUM` | Known Compiler Trap | 0 / 100 | 0.0% | 0 |
| **`RG055`** | `MEDIUM` | Contract Against the Name or Comment | 1 / 100 | 1.0% | 1 |
| **`RG056`** | `HIGH` | C Declares It Another Way | 0 / 100 | 0.0% | 0 |
| **`RG057`** | `LOW` | One Answer Always Fits | 21 / 100 | 21.0% | 128 |
| **`RG058`** | `HIGH` | Type That No Value Has | 0 / 100 | 0.0% | 0 |
| **`RG059`** | `HIGH` | Code That Never Answers | 0 / 100 | 0.0% | 0 |
| **`RG060`** | `MEDIUM` | Model That Hides the Value | 1 / 100 | 1.0% | 1 |
| **`RG061`** | `MEDIUM` | Clause That Reads Otherwise | 0 / 100 | 0.0% | 0 |
| **`RG062`** | `MEDIUM` | Dependency That Can Change | 0 / 100 | 0.0% | 0 |
| **`RG063`** | `MEDIUM` | Source That the Build Writes | 1 / 100 | 1.0% | 1 |
| **`RG064`** | `HIGH` | Workflow Open to Strangers | 5 / 100 | 5.0% | 5 |
| **`RG065`** | `LOW` | Secret Compared the Quick Way | 1 / 100 | 1.0% | 2 |
| **`RG066`** | `HIGH` | Text That Steers an Agent | 0 / 100 | 0.0% | 0 |
| **`RG067`** | `HIGH` | Refused Answer That Passes Again | 0 / 100 | 0.0% | 0 |
| **`RG068`** | `HIGH` | Locked Contract Changed | 0 / 100 | 0.0% | 0 |

## Official `anthropics/rattle` Benchmark (8 Crates)

| Crate | Files | Lines | `ensures` | `#[total]` | Score | Grade | Verdict |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :--- |
| `rattle/examples/rounding` | 31 | 5,067 | 100.0% | 100.0% | **100** | `A+` | `NO_FINDINGS` |
| `rattle/examples/chunks` | 7 | 370 | 100.0% | 0.0% | **100** | `A+` | `MINOR_FINDINGS` |
| `rattle/examples/exprc` | 72 | 8,343 | 81.8% | 18.2% | **96** | `A` | `MINOR_FINDINGS` |
| `rattle/examples/zlib` | 279 | 25,605 | 96.2% | 50.0% | **60** | `D` | `REVIEW_REQUIRED` |
| `rattle/library/bump` | 15 | 1,468 | 100.0% | 100.0% | **100** | `A+` | `MINOR_FINDINGS` |
| `rattle/library/arena` | 41 | 4,767 | 0.0% | 0.0% | **95** | `N/A` | `REVIEW_REQUIRED` |
| `rattle/library/os` | 73 | 14,820 | 60.0% | 0.0% | **95** | `A` | `REVIEW_REQUIRED` |
| `rattle/library/global` | 6 | 148 | 50.0% | 100.0% | **100** | `A+` | `MINOR_FINDINGS` |

## Not read to their end, so not scored

- [`guanyangwang/rattle-kernels`](https://github.com/guanyangwang/rattle-kernels) at `2c54407`

## Highest-scoring Community Repositories (top 15)

| Repository | Commit | Files | Lines | Score | Grade |
| :--- | :---: | :---: | :---: | :---: | :---: |
| [`alexvresearch/rattle-parallel`](https://github.com/alexvresearch/rattle-parallel) | `423acc5` | 154 | 15,858 | **100** | `A` |
| [`EricFinland/rattle-llm-eval`](https://github.com/EricFinland/rattle-llm-eval) | `06b5e47` | 133 | 1,507 | **100** | `A` |
| [`ngomes82/evenstep`](https://github.com/ngomes82/evenstep) | `7bc24a8` | 43 | 13,206 | **100** | `N/A` |
| [`iluebbe/coilbig`](https://github.com/iluebbe/coilbig) | `c2ae22a` | 39 | 4,774 | **100** | `A` |
| [`iluebbe/coilson`](https://github.com/iluebbe/coilson) | `21ad707` | 36 | 5,113 | **100** | `A` |
| [`iluebbe/coilmend`](https://github.com/iluebbe/coilmend) | `359ba97` | 31 | 5,035 | **100** | `A` |
| [`iluebbe/coilregex`](https://github.com/iluebbe/coilregex) | `5699f98` | 29 | 4,911 | **100** | `A` |
| [`chigwell/rattle-json`](https://github.com/chigwell/rattle-json) | `933290d` | 26 | 1,668 | **100** | `N/A` |
| [`iluebbe/coilproto`](https://github.com/iluebbe/coilproto) | `d060e38` | 26 | 2,157 | **100** | `A` |
| [`FilippTrigub/safe-rename`](https://github.com/FilippTrigub/safe-rename) | `498ebeb` | 24 | 4,448 | **100** | `N/A` |
| [`rattle-tools/rattle-toolchain`](https://github.com/rattle-tools/rattle-toolchain) | `3959f95` | 23 | 73 | **100** | `A+` |
| [`omnet-systems/rattle-http`](https://github.com/omnet-systems/rattle-http) | `6c23467` | 22 | 7,059 | **100** | `N/A` |
| [`iluebbe/coilback`](https://github.com/iluebbe/coilback) | `2199f43` | 21 | 1,364 | **100** | `A+` |
| [`iluebbe/coilcsv`](https://github.com/iluebbe/coilcsv) | `7cdfec5` | 21 | 1,837 | **100** | `A` |
| [`iluebbe/coilroute`](https://github.com/iluebbe/coilroute) | `d724289` | 20 | 1,976 | **100** | `A` |

## Methodology & Reproduction

- **Corpus:** Deduplicated public repositories from the previous report, `freakynit/awesome-rattle` and `rattle-community/rattle-lang.org`, excluding `anthropics/*` and list/meta repos. Only repositories containing `.rt` or `.antt` files are counted.
- **Engine:** `rattle-guard v0.15.0` release binary (zero external runtime dependencies, a scan of the files; nothing is built or proved here).
- **Raw data:** Available in [`site/report-data.json`](../site/report-data.json).

```bash
rattle-guard scan /path/to/your-rattle-repo --format json
rattle-guard scan /path/to/your-rattle-repo --html report.html
```
