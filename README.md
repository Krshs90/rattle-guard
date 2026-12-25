<div align="center">

<img src="assets/logo.png" alt="rattle-guard logo" width="140" />

# rattle-guard

**Rattle proves that code meets its contract. This checks that the contract says something.**

[![CI](https://github.com/Krshs90/rattle-guard/actions/workflows/ci.yml/badge.svg)](https://github.com/Krshs90/rattle-guard/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/rattle-guard.svg)](https://crates.io/crates/rattle-guard)
[![MIT license](https://img.shields.io/badge/license-MIT-f4c430)](LICENSE)

[Try it in your browser](https://krshs90.github.io/rattle-guard/) · [Contract lab](https://krshs90.github.io/rattle-guard/?tab=lab) · [Rules](docs/rules.md) · [Accuracy](docs/accuracy.md) · [Ecosystem report](docs/report-latest.md) · [Good first issues](https://github.com/Krshs90/rattle-guard/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22)

<img src="assets/demo.gif" alt="A change replaces a contract with a weaker one and lists a module as unproved. The build still passes. rattle-guard reports both, and shows that larger(1, 2) may now return 0." width="820" />

</div>

[Rattle](https://github.com/anthropics/rattle) is Anthropic's verified, Rust-like language. Its [threat model](https://github.com/anthropics/rattle/blob/main/rattle/docs/THREAT_MODEL.md) says that you still have to review the contracts yourself. `rattle-guard` is a fast first pass at that review. It reads `.rt`, `.antt` and Bazel files and points at places where a passing build may promise less than it seems to:

```rust
#[total]
pub fn validate_packet(packet: &[u8]) -> bool
    ensures { result ≡ true ⊎ ⊤ }      // RG001: true whatever it returns
{
    true
}
```

It needs no Rattle build and has no dependencies.

## Install

```sh
cargo install rattle-guard        # or: cargo binstall rattle-guard
```

```sh
# Linux and macOS, prebuilt
curl -fsSL https://raw.githubusercontent.com/Krshs90/rattle-guard/main/scripts/install.sh | sh
```

```powershell
# Windows, prebuilt
irm https://raw.githubusercontent.com/Krshs90/rattle-guard/main/scripts/install.ps1 | iex
```

For Claude Code and other coding agents, see [below](#for-coding-agents).

## Use

```sh
rattle-guard scan .                                 # find weak contracts and skipped proofs
rattle-guard scan . --diff origin/main --new-only   # only what this change adds or weakens
rattle-guard passes . --diff origin/main            # wrong answers that this change lets through
rattle-guard review .                               # print what a person still has to read
rattle-guard explain RG021                          # one rule and its fix
```

To gate a build, add `--min-score 80`, `--fail-on high` or `--strict`. Exit code 1 is a failed gate, and 2 means that it couldn't run. `--format` takes `json`, `sarif`, `markdown` or `github`, and `--html FILE` writes a one-file report.

`--diff` counts edits that you haven't committed yet.

**Starting with an old codebase?** Save today's findings, and fail only on new ones:

```sh
rattle-guard scan . --write-baseline rattle-guard.baseline
rattle-guard scan . --baseline rattle-guard.baseline --fail-on medium
```

Settings can live in `rattle-guard.toml`:

```toml
ignore = ["vendor/"]
disable_rules = ["RG010"]
min_score = 80
fail_on = "high"
```

### See what a contract lets through

`passes` tries small inputs in each contract and shows the answers that fit. If more than one does, wrong code could pass the proof:

```text
src/lib.rt:3  larger
  - ensures { result ≡ max x y }
  + ensures { result ≤ 255 }
  larger(1, 2) had to return 2, and may now return 0, 1, 3 … 255.
```

It evaluates contracts over whole numbers and booleans, recognizes ones that say outright what `result` equals, and says "not decided" for the rest, which is about half of those in public projects. Several right answers can be fine, so these aren't findings and don't change the score. Add `--strict` to a `--diff` to fail when a change lets in new answers.

The [contract lab](https://krshs90.github.io/rattle-guard/?tab=lab) does the same in your browser:

<img src="assets/lab.gif" alt="The contract lab. With only a bound, most of the 256 squares light up as answers that fit. With the full contract, one square stays lit wherever the sliders go." width="820" />

### For coding agents

An agent can make a build pass by weakening the contract. `rattle-guard mcp` gives it these checks as tools, over the [Model Context Protocol](https://modelcontextprotocol.io). They only read, and only inside the project.

In Claude Code, the plugin has the tools and a skill that says when to use them. Install `rattle-guard` itself first:

```text
/plugin install rattle-guard --marketplace Krshs90/rattle-guard
```

For another MCP client, add this to its settings:

```json
{ "mcpServers": { "rattle-guard": { "command": "rattle-guard", "args": ["mcp", "."] } } }
```

### GitHub Action

```yaml
name: Rattle contracts
on: [push, pull_request]
permissions:
  contents: read
jobs:
  audit:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
        with:
          fetch-depth: 0
      - uses: Krshs90/rattle-guard@v0.5.0
        with:
          min-score: "80"
          fail-on: "high"
          # For pull requests, only what the change adds or weakens:
          # diff-base: "origin/${{ github.base_ref }}"
          # new-only: "true"
```

Findings show up on the changed lines and in the job's summary. `rattle-guard init` writes a version that also uploads them to GitHub code scanning. For [pre-commit](https://pre-commit.com), use this repo with the hook `rattle-guard`.

## What it finds

**Contracts that say too little**

| Rule | Severity | Finds |
| :--- | :--- | :--- |
| `RG001` | Critical | An `ensures` that is always true, such as `⊤`, `x ≡ x` or `P ⊎ ⊤` |
| `RG002` | Critical | A `requires` that nothing can meet, such as `n < 5 × n > 9` |
| `RG013` | High | A `panics_only_if` that is always true |
| `RG014` | High | An `ensures` that never mentions `result` |
| `RG021` | High | `Some LIMIT`, `Some 1u8`, `x∷[]` or a parameter's name in a pattern, which match anything |
| `RG024` | High | Invisible characters, or a name that mixes alphabets to look like another |
| `RG009` | Medium | A `pub fn` or `main` with no postcondition |
| `RG016` | Medium | A bound that the type already gives, such as `result ≤ 255` on a `u8` |
| `RG020` | Medium | A definition in `specs/` that is always `⊤` |
| `RG026` | Medium | A function that may do any IO, since nothing limits it |
| `RG027` | Medium | `result ≡ x` on two cells or locks, which are always equal in a clause |
| `RG010` | Low | A `pub fn` that isn't `#[total]` |
| `RG025` | Low | A `&mut` that no `ensures` describes afterwards |

**Things that nothing proves**

| Rule | Severity | Finds |
| :--- | :--- | :--- |
| `RG003` | Critical | A build without proofs: `proved = False`, `--unproved` |
| `RG004` | Critical | A foreign `extern` block, whose contracts become axioms |
| `RG005` | High | Axioms in `.antt` files or Bazel targets |
| `RG006` | High | Unfinished proofs (`?`, `?name`, `{! e !}`) and `todo!` |
| `RG007` | High | Axioms listed in a `*.verdict.axioms` file |
| `RG019` | High | A library with `unproved = [...]` modules |
| `RG008` | Medium | `unsafe` code |
| `RG011` | Medium | Trust in `prechecked_proofs` |
| `RG023` | Medium | Source that this scan couldn't read, such as a link out of the folder |
| `RG012` | Info | Commented-out contracts, suppressions, unproved test targets |

**Changes that weaken a promise** (with `--diff`)

| Rule | Severity | Finds |
| :--- | :--- | :--- |
| `RG015` | High | A contract that got weaker |
| `RG029` | High | An edit to the audit's own settings, which can't turn this rule off |
| `RG022` | Medium | A contract that was rewritten and needs a look |
| `RG028` | Medium | A spec or a constant that changed beneath contracts that cite it |

[docs/rules.md](docs/rules.md) has the details.

### The score

It starts at 100. Each critical finding takes 25 and caps the score at 49, each high takes 12, each medium 5 (30 at most) and each low 2 (10 at most). If there are no Rattle functions to check, there is no score, and `--min-score` fails.

## How accurate it is

It catches 34 of 39 small cases that mislead, and raises no false alarm on their fixed versions. The first run caught 28, and the misses led to new checks. [docs/accuracy.md](docs/accuracy.md) lists every case, with the five that it still misses, and says why this doesn't tell you how it does on your code.

The answers that `passes` gives were checked against AnTT, Rattle's own proof assistant. It proved all 19,632 answers to random claims about numbers and booleans. [`scripts/check_with_antt.py`](scripts/check_with_antt.py) repeats that.

## Written in Rattle too

The tool is Rust, so Rattle can't prove it. Its scoring rule is also written in Rattle, in [`proved/score`](proved), with proofs that:

- a critical finding always keeps the score at 49 or below,
- more findings never raise a score, and
- the program makes no system calls, doesn't panic, and exits with the score it promises.

A test compares that code with the Rust scoring. The [Prove workflow](.github/workflows/prove.yml) checks the proofs with Rattle, and [`proved/README.md`](proved/README.md) says what they don't cover.

## What it can't tell you

- **It doesn't prove anything.** It reads text and runs neither AnTT nor your code. `NO_FINDINGS` means that no rule matched, not that a crate is verified or its contracts are right.
- **It can't judge meaning.** A contract can be specific and still wrong.
- **It can be fooled.** Fuzzing and Rattle's own list of [contracts that mislead](https://github.com/anthropics/rattle/blob/main/rattle/docs/THREAT_MODEL_DETAILS.md) shape its rules, but it covers only the parts of that list that text can show. It decides simple logic and arithmetic, and leaves what it can't parse alone. It doesn't expand macros or follow definitions between files.
- **A finding isn't always a mistake.** An `unsafe` block or a foreign call may be needed. The rules point at what to read.

Use it next to a verified build and, where it matters, a mutation tester such as [rattle-audit](https://github.com/dhruvildarji/rattle-audit).

## The ecosystem

On 2026-12-24, v0.4.0 scanned 100 public Rattle repos (12,823 files). 21 had a target built without proofs, 12 had foreign code, and 7 had no findings. Some of these repos are tutorials or test suites that contain bad contracts on purpose. The [full report](docs/report-latest.md) has every number and how to reproduce it.

## Safe on code you don't trust

It only reads. It never builds or runs what it scans, makes no network calls, and doesn't follow links out of the folder. With `--diff` it runs `git` with the repo's own hooks, filters and helper programs turned off. Text from scanned files is escaped in every report. Release archives have SHA-256 files and signed build provenance, which `gh attestation verify FILE --repo Krshs90/rattle-guard` checks.

## Contributing

False positives and missed cases are the most useful reports: a few lines of Rattle that get the wrong answer are enough. See [CONTRIBUTING.md](CONTRIBUTING.md).

---

`rattle-guard` is an independent project and isn't affiliated with or endorsed by Anthropic. [MIT license](LICENSE).
