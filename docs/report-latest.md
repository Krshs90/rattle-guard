# Rattle Ecosystem TCB Report — 2026-12-26 (v0.12.0)

> Static TCB, specification, and contract audit of **200 public community Rattle repositories** (`25,973` files, `5,995,954` lines, `75,359` findings) plus **8 official `anthropics/rattle` crates** (`524` files) scanned with `rattle-guard v0.12.0` (48 rules, `RG001`–`RG050`).

Explore the interactive version (with verdict filters, repo search, rule breakdown bars, and live GitHub re-audit) in the **[04 Reports tab](https://proofgap.github.io/rattle-guard/?tab=reports)**.

## Headline Metrics

| Metric | Value |
| :--- | :--- |
| Community repos audited (`attempted`) | **200** (`202`) |
| Total files scanned | **25,973** (`.rt`: 10,357, specs: 3,903, proofs: 8,783, Bazel: 2,926, verdict axioms: 4) |
| Total `.rt` / `.antt` lines | **5,995,954** |
| Total findings detected | **75,359** (Crit: 335, High: 218, Med: 34,302, Low: 39,061, Info: 1,443) |
| Mean / Median Trust Score, of those with a score | **81.1 / 98.0** |
| Weighted `ensures` coverage (`pub fn`) | **36.2%** (17,769 / 49,018) |
| Weighted `#[total]` coverage (`pub fn`) | **23.1%** (11,307 / 49,018) |
| Total `unsafe` / axiom occurrences | **2,338** / **112** |
| Contracts that let several answers through | **183** of 9,587 that `passes` can decide |
| Functions that `suggest` has a full contract for | **91** |
| Total scan time (`rattle-guard` release) | **16.18 s** (1,605.3 files/s, 370,597 lines/s) |

## Verdict & Grade Distribution

| Verdict | Repos | % of Corpus |
| :--- | :---: | :---: |
| `NO_FINDINGS` | **3** | 1.5% |
| `MINOR_FINDINGS` | **111** | 55.5% |
| `REVIEW_REQUIRED` | **22** | 11.0% |
| `UNVERIFIED_OR_COMPROMISED` | **24** | 12.0% |
| `NOT_ENOUGH_DATA` | **39** | 19.5% |
| `NOT_PARSED` | **1** | 0.5% |

| Grade | `A+` | `A` | `B` | `C` | `D` | `F` | `N/A` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| Repos | 54 | 20 | 1 | 0 | 2 | 20 | 103 |

## Findings by Rule (`RG001`–`RG050`)

| Rule | Severity | Title | Repos Triggering | % of Repos | Total Findings |
| :--- | :---: | :--- | :---: | :---: | :---: |
| **`RG001`** | `CRITICAL` | Vacuous Postcondition | 3 / 200 | 1.5% | 7 |
| **`RG002`** | `CRITICAL` | Contradictory Precondition | 3 / 200 | 1.5% | 3 |
| **`RG003`** | `CRITICAL` | Unproved Build Target | 16 / 200 | 8.0% | 232 |
| **`RG004`** | `CRITICAL` | Foreign FFI Axiom Boundary | 16 / 200 | 8.0% | 116 |
| **`RG005`** | `HIGH` | Opted-In Proof Axiom | 13 / 200 | 6.5% | 77 |
| **`RG006`** | `HIGH` | Incomplete Proof Hole | 4 / 200 | 2.0% | 38 |
| **`RG007`** | `HIGH` | Active Verdict Axioms Artifact | 2 / 200 | 1.0% | 37 |
| **`RG008`** | `MEDIUM` | Unsafe Block or Impl Surface | 49 / 200 | 24.5% | 2,505 |
| **`RG009`** | `MEDIUM` | Public Function Missing Contract | 161 / 200 | 80.5% | 32,251 |
| **`RG010`** | `LOW` | Public Function Missing `#[total]` | 155 / 200 | 77.5% | 38,064 |
| **`RG011`** | `MEDIUM` | Prechecked Proof Trust | 0 / 200 | 0.0% | 0 |
| **`RG012`** | `INFO` | Commented-Out Contract or Suppression | 27 / 200 | 13.5% | 460 |
| **`RG013`** | `HIGH` | Vacuous `panics_only_if` Clause | 6 / 200 | 3.0% | 30 |
| **`RG014`** | `HIGH` | Result-Disconnected Postcondition | 1 / 200 | 0.5% | 3 |
| **`RG015`** | `HIGH` | Weakened Contract in Diff | 0 / 200 | 0.0% | 0 |
| **`RG016`** | `MEDIUM` | Redundant Unsigned Type Bound | 3 / 200 | 1.5% | 16 |
| **`RG019`** | `HIGH` | Unproved Library Modules | 1 / 200 | 0.5% | 2 |
| **`RG020`** | `MEDIUM` | Trivial Spec Definition | 7 / 200 | 3.5% | 17 |
| **`RG021`** | `HIGH` | Misleading Constructor Pattern | 8 / 200 | 4.0% | 13 |
| **`RG022`** | `MEDIUM` | Rewritten Contract in Diff | 0 / 200 | 0.0% | 0 |
| **`RG023`** | `MEDIUM` | Unscanned Source | 1 / 200 | 0.5% | 1 |
| **`RG024`** | `HIGH` | Hidden or Look-alike Text | 2 / 200 | 1.0% | 3 |
| **`RG025`** | `LOW` | Unspecified Mutation | 24 / 200 | 12.0% | 295 |
| **`RG026`** | `MEDIUM` | Unlimited IO | 7 / 200 | 3.5% | 42 |
| **`RG027`** | `MEDIUM` | Equality on an Opaque Type | 1 / 200 | 0.5% | 1 |
| **`RG028`** | `MEDIUM` | Meaning Changed Beneath a Contract | 0 / 200 | 0.0% | 0 |
| **`RG029`** | `HIGH` | Audit Settings Changed | 0 / 200 | 0.0% | 0 |
| **`RG030`** | `HIGH` | Precondition on a Later Value | 2 / 200 | 1.0% | 2 |
| **`RG031`** | `LOW` | Postcondition Ignores the Input | 27 / 200 | 13.5% | 105 |
| **`RG032`** | `HIGH` | Code That Runs Out of Memory | 1 / 200 | 0.5% | 2 |
| **`RG033`** | `INFO` | Precondition on a const fn | 2 / 200 | 1.0% | 4 |
| **`RG034`** | `LOW` | Byte Count That Misses Calls | 3 / 200 | 1.5% | 36 |
| **`RG035`** | `MEDIUM` | Proofs That the Build Skips | 7 / 200 | 3.5% | 10 |
| **`RG036`** | `HIGH` | Foreign Function That Says Too Little | 9 / 200 | 4.5% | 211 |
| **`RG037`** | `MEDIUM` | Code That Isn't Checked | 1 / 200 | 0.5% | 1 |
| **`RG038`** | `HIGH` | File Not Read to Its End | 5 / 200 | 2.5% | 66 |
| **`RG039`** | `MEDIUM` | Limit That Doesn't Bind | 1 / 200 | 0.5% | 3 |
| **`RG040`** | `HIGH` | Contract No Answer Meets | 0 / 200 | 0.0% | 0 |
| **`RG041`** | `MEDIUM` | Contract Nobody Approved | 0 / 200 | 0.0% | 0 |
| **`RG042`** | `LOW` | Code Under Other Rules | 27 / 200 | 13.5% | 374 |
| **`RG043`** | `MEDIUM` | Weaker Check in CI | 0 / 200 | 0.0% | 0 |
| **`RG044`** | `LOW` | Field That Nothing Describes | 19 / 200 | 9.5% | 250 |
| **`RG045`** | `HIGH` | Compiler From Elsewhere | 78 / 200 | 39.0% | 82 |
| **`RG046`** | `MEDIUM` | Proofs From a Shared Cache | 0 / 200 | 0.0% | 0 |
| **`RG047`** | `MEDIUM` | Function May Do More | 0 / 200 | 0.0% | 0 |
| **`RG048`** | `LOW` | New Code That No Proof Covers | 0 / 200 | 0.0% | 0 |
| **`RG049`** | `LOW` | Weaker Test in Diff | 0 / 200 | 0.0% | 0 |
| **`RG050`** | `MEDIUM` | Target Hidden From the Build | 0 / 200 | 0.0% | 0 |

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
| [`vicgalle/rattle-ode`](https://github.com/vicgalle/rattle-ode) | `a45b66f` | 186 | 19,539 | **100** | `A+` |
| [`mysticriverx/maracas`](https://github.com/mysticriverx/maracas) | `f3cf6f1` | 144 | 4,211 | **100** | `A+` |
| [`EricFinland/rattle-llm-eval`](https://github.com/EricFinland/rattle-llm-eval) | `06b5e47` | 133 | 1,507 | **100** | `A+` |
| [`alexvresearch/rattle-parallel`](https://github.com/alexvresearch/rattle-parallel) | `ac45f03` | 104 | 11,120 | **100** | `A+` |
| [`danieljohnmorris/rattle-tls`](https://github.com/danieljohnmorris/rattle-tls) | `8472825` | 96 | 13,749 | **100** | `N/A` |
| [`sadovsky/rattletoads`](https://github.com/sadovsky/rattletoads) | `d588cb2` | 95 | 15,076 | **100** | `A+` |
| [`Constantine3/rjaq`](https://github.com/Constantine3/rjaq) | `a2b1753` | 81 | 27,759 | **100** | `N/A` |
| [`KiwiPopLLC/rokio`](https://github.com/KiwiPopLLC/rokio) | `6eac8a3` | 79 | 10,011 | **100** | `N/A` |
| [`iluebbe/coiltile`](https://github.com/iluebbe/coiltile) | `ef6040b` | 62 | 9,334 | **100** | `A+` |
| [`ngomes82/evenstep`](https://github.com/ngomes82/evenstep) | `7bc24a8` | 43 | 13,206 | **100** | `N/A` |
| [`iluebbe/coilbig`](https://github.com/iluebbe/coilbig) | `c2ae22a` | 39 | 4,774 | **100** | `A+` |
| [`iluebbe/coilson`](https://github.com/iluebbe/coilson) | `21ad707` | 36 | 5,113 | **100** | `A+` |
| [`iluebbe/coilmend`](https://github.com/iluebbe/coilmend) | `359ba97` | 31 | 5,035 | **100** | `A+` |
| [`iluebbe/coilregex`](https://github.com/iluebbe/coilregex) | `5699f98` | 29 | 4,911 | **100** | `A+` |
| [`chigwell/rattle-json`](https://github.com/chigwell/rattle-json) | `933290d` | 26 | 1,668 | **100** | `N/A` |

## Methodology & Reproduction

- **Corpus:** Deduplicated public repositories from the previous report, `freakynit/awesome-rattle` and `rattle-community/rattle-lang.org`, excluding `anthropics/*` and list/meta repos. Only repositories containing `.rt` or `.antt` files are counted.
- **Engine:** `rattle-guard v0.12.0` release binary (zero external runtime dependencies, static analysis only — does not execute AnTT or compile Rattle code).
- **Raw data:** Available in [`site/report-data.json`](../site/report-data.json).

```bash
rattle-guard scan /path/to/your-rattle-repo --format json
rattle-guard scan /path/to/your-rattle-repo --html report.html
```
