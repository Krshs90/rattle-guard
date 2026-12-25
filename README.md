<div align="center">

<img src="assets/logo.png" alt="rattle-guard logo" width="140" />

# rattle-guard

**Rattle proves that code meets its contract. This checks that the contract says something.**

[![CI](https://github.com/Krshs90/rattle-guard/actions/workflows/ci.yml/badge.svg)](https://github.com/Krshs90/rattle-guard/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/rattle-guard.svg)](https://crates.io/crates/rattle-guard)
[![MIT license](https://img.shields.io/badge/license-MIT-f4c430)](LICENSE)

[Try it in your browser](https://krshs90.github.io/rattle-guard/) · [Contract lab](https://krshs90.github.io/rattle-guard/?tab=lab) · [Rules](https://krshs90.github.io/rattle-guard/rules/) · [Accuracy](docs/accuracy.md) · [v0.1 to v0.7](docs/versions.md) · [Ecosystem report](docs/report-latest.md) · [Good first issues](https://github.com/Krshs90/rattle-guard/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22)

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
# Homebrew
brew tap Krshs90/rattle-guard https://github.com/Krshs90/rattle-guard
brew install rattle-guard
```

```sh
# Linux and macOS, prebuilt
curl -fsSL https://raw.githubusercontent.com/Krshs90/rattle-guard/main/scripts/install.sh | sh
```

```powershell
# Windows, prebuilt
irm https://raw.githubusercontent.com/Krshs90/rattle-guard/main/scripts/install.ps1 | iex
```

There is also [support for your editor](#in-your-editor), a [GitHub Action](#github-action), and [tools for Claude Code and other coding agents](#for-coding-agents).

## Use

```sh
rattle-guard scan .                                 # find weak contracts and skipped proofs
rattle-guard scan . --diff origin/main --new-only   # only what this change adds or weakens
rattle-guard passes . --diff origin/main            # wrong answers that this change lets through
rattle-guard says .                                 # each contract in plain words
rattle-guard suggest .                              # contracts that leave one answer
rattle-guard prove . --diff origin/main             # have AnTT prove that a rewrite isn't weaker
rattle-guard deps .                                 # what your crates trust through other crates
rattle-guard mutate . -- bazel build //:my_crate    # mistakes that your build would accept
rattle-guard review .                               # print what a person still has to read
rattle-guard explain RG021                          # one rule and its fix
```

`prove` needs AnTT and `mutate` needs your build. The rest need nothing.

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

It follows definitions in `specs/` and constants, so a change to one of those counts too, even if the contract's own file stays the same.

It evaluates contracts over whole numbers and booleans, recognizes ones that say outright what `result` equals, and says "not decided" for the rest, which is about half of those in public projects. Several right answers can be fine, so these aren't findings and don't change the score. Add `--strict` to a `--diff` to fail when a change lets in new answers.

The [contract lab](https://krshs90.github.io/rattle-guard/?tab=lab) does the same in your browser:

<img src="assets/lab.gif" alt="The contract lab. With only a bound, most of the 256 squares light up as answers that fit. With the full contract, one square stays lit wherever the sliders go." width="820" />

### Say it in plain words, and get a stronger one

`says` puts each contract in plain words and looks up every definition that it cites. `suggest` writes one that leaves a single answer:

<img src="assets/suggest.gif" alt="says explains that a contract promises only that x is at most result, and that another says nothing when the result is false. suggest gives a full contract for each." width="820" />

A suggestion comes from the function's body if that is one plain expression, or else from what the contract already says. For the rest, give it a right answer or two:

```sh
rattle-guard suggest . --example "half(9) = 4" --example "half(20) = 10"
```

It covers functions of whole numbers and booleans, and tries each suggestion on the same inputs as `passes`. In 14 public projects it had 45, and AnTT proved that each leaves one answer for every input. One from the body says what the code does, right or wrong, so check that it's what you want. If the body gives an answer that the contract refuses, it says that instead.

### Prove it for every input

`passes` tries small inputs, so it can only show that a contract is loose. `prove` turns contracts into claims about every input and gives them to AnTT, Rattle's own proof assistant:

<img src="assets/prove.gif" alt="Two contracts are rewritten. AnTT proves that the new contract of larger says the same as the old one. For is_small it doesn't, and is_small(1) may now return false." width="820" />

It can prove that:

- no call has two right answers, so the contract leaves no room for a wrong one,
- a contract says nothing at all, or can't be met, and
- with `--diff`, a rewritten contract says the same as the old one, or more.

It covers contracts over whole numbers and booleans, which is a small part of most projects. In 14 public ones, that was 303 contracts, and AnTT proved 281 of them exact. Each proof rests on AnTT and on how rattle-guard reads the contract, and says nothing of the function's body.

It needs the `antt` program: run `cargo build --release` in the `antt` folder of a [Rattle](https://github.com/anthropics/rattle) checkout, then pass `--antt PATH` or set `ANTT`.

### What your crates trust

Rattle won't let a proved crate depend on an unproved one. But a crate below yours can still leave a module out of its proof, state an axiom, or take foreign code at its word. `deps` finds those and shows the way there:

```text
//tls/ffi:cascabel_tls_ffi takes foreign code at its word
  RG004  tls/ffi/src/lib.rt:23
  4 crates rest on it, as in //tls/client:cascabel_tls_client → //tls:cascabel_tls → //tls/ffi:cascabel_tls_ffi
```

It also lists the modules from outside your folder, and says which of them aren't fixed to a version. Add `--outside` to look inside those too: local paths, and what Bazel has fetched. A crate that uses Rattle's own `std` rests on it and on `alloc`, and both leave a few modules unproved. With `--strict`, it fails if there is anything to trust.

### Mistakes that your build accepts

`mutate` makes one small mistake at a time, such as `<` for `<=`, and runs your own build on each. If the proofs still pass, either no contract rules that mistake out, or it makes no difference:

```sh
rattle-guard mutate . --only src/lib.rt --max 20 -- bazel build //:my_crate
```

It works in a copy next to your project and removes it at the end. This is the one command that runs your code's build, so use it only on code that you trust.

### In your editor

See what each contract lets through as you type, and findings where they are:

<img src="assets/vscode.gif" alt="In VS Code, the line above larger says that larger(1, 2) may return 1, 2, 3 … 255. A quick fix writes the full contract, and then one answer fits each input tried." width="820" />

Point at a contract to read it in plain words. Quick fixes write a stronger contract, or correct a slip such as `Nome` for `None`. In VS Code, two commands run `prove` and `mutate` for you.

**VS Code**, and editors built on it such as Cursor and Windsurf: download the `.vsix` from the [latest release](https://github.com/Krshs90/rattle-guard/releases/latest), and choose **Install from VSIX** in the Extensions panel.

**Neovim, Helix, Emacs** and any other editor that speaks the Language Server Protocol: use `rattle-guard lsp`. [docs/editors.md](docs/editors.md) has the settings to copy, and a first extension for **Zed**.

Nothing runs or changes until you pick a fix or one of those two commands.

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

Its name in the MCP Registry is `mcp-name: io.github.Krshs90/rattle-guard`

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
      - uses: Krshs90/rattle-guard@v0.7.0
        with:
          min-score: "80"
          fail-on: "high"
          # For pull requests, only what the change adds or weakens:
          # diff-base: "origin/${{ github.base_ref }}"
          # new-only: "true"
          # And one comment that says what it does (needs pull-requests: write):
          # comment: "true"
```

Findings show up on the changed lines and in the job's summary. With `comment`, the pull request also gets one comment with the wrong answers that it lets through, which each push updates. It stays quiet if there is nothing to say. A pull request from a fork gets no comment, since GitHub gives it no right to write one. `rattle-guard init` writes a version that also uploads them to GitHub code scanning. For [pre-commit](https://pre-commit.com), use this repo with the hook `rattle-guard`.

## What it finds

**Contracts that say too little**

| Rule | Severity | Finds |
| :--- | :--- | :--- |
| `RG001` | Critical | An `ensures` that is always true, such as `⊤`, `x ≡ x` or `P ⊎ ⊤` |
| `RG002` | Critical | A `requires` that nothing can meet, such as `n < 5 × n > 9` |
| `RG013` | High | A `panics_only_if` that is always true |
| `RG014` | High | An `ensures` that never mentions `result` |
| `RG021` | High | `Some LIMIT`, `Some 1u8`, `x∷[]` a misspelled `None` or a parameter's name in a pattern, which match anything |
| `RG030` | High | A `requires` about `x.new`, the value after the call, which can make a contract empty |
| `RG024` | High | Invisible characters, or a name that mixes alphabets to look like another |
| `RG009` | Medium | A `pub fn` or `main` with no postcondition |
| `RG016` | Medium | A bound that the type already gives, such as `result ≤ 255` on a `u8` |
| `RG020` | Medium | A definition in `specs/` that is always `⊤` |
| `RG026` | Medium | A function that may do any IO, since nothing limits it |
| `RG027` | Medium | `result ≡ x` on two cells or locks, which are always equal in a clause, or two `MaybeUninit`s |
| `RG010` | Low | A `pub fn` that isn't `#[total]` |
| `RG031` | Low | A result that is described without a word about the input, as a sort that promises only sorted |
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

It catches all 39 of our small cases that mislead, and raises no false alarm on their fixed versions. The first run caught 28, and each miss led to a new check, so that is what it was built to do and not proof that nothing gets past it. [docs/accuracy.md](docs/accuracy.md) lists every case, and says why this doesn't tell you how it does on your code.

<img src="assets/versions.png" alt="Of 39 cases, the releases from v0.1.1 to v0.7.0 catch 3, 3, 7, 22, 34, 39 and 39. Of 8 cases whose meaning is in another file, they catch 0, 0, 0, 1, 1, 5 and 5." width="820" />

[From v0.1.1 to v0.7.0](docs/versions.md) runs every release on the same cases and the same public code.

[Seven tools on the same cases](docs/rivals.md) runs six other checkers for Rattle too, with cases taken from what they look for. It shows where they do better.

The answers that `passes` gives were checked against AnTT, Rattle's own proof assistant. It proved all 19,632 answers to random claims about numbers and booleans, and 10,661 more about claims that cite definitions in other files. [`scripts/check_with_antt.py`](scripts/check_with_antt.py) repeats that.

## Written in Rattle too

The tool is Rust, so Rattle can't prove it. Its scoring rule is also written in Rattle, in [`proved/score`](proved), with proofs that:

- a critical finding always keeps the score at 49 or below,
- more findings never raise a score, and
- the program makes no system calls, doesn't panic, and exits with the score it promises.

A test compares that code with the Rust scoring. The [Prove workflow](.github/workflows/prove.yml) checks the proofs with Rattle, and [`proved/README.md`](proved/README.md) says what they don't cover.

## What it can't tell you

- **It doesn't prove your code.** It reads text, and only `prove` runs AnTT, on contracts alone. `NO_FINDINGS` means that no rule matched, not that a crate is verified or its contracts are right.
- **It can't judge meaning.** A contract can be specific and still wrong.
- **It can be fooled.** Fuzzing and Rattle's own list of [contracts that mislead](https://github.com/anthropics/rattle/blob/main/rattle/docs/THREAT_MODEL_DETAILS.md) shape its rules, but it covers only the parts of that list that text can show. It decides simple logic and arithmetic, and leaves what it can't parse alone. It follows only simple definitions, of numbers, booleans and claims about them, and doesn't expand macros.
- **A finding isn't always a mistake.** An `unsafe` block or a foreign call may be needed. The rules point at what to read.

Use it next to a verified build. [rattle-audit](https://github.com/dhruvildarji/rattle-audit) is another mutation tester for Rattle.

## The ecosystem

On 2026-12-25, v0.7.0 scanned 100 public Rattle repos (13,360 files) in 2.8 seconds. 21 had a target built without proofs, 12 had foreign code, and 7 had no findings. Only 26% of their public functions have an `ensures`. Some of these repos are tutorials or test suites that contain bad contracts on purpose. The [full report](docs/report-latest.md) has every number and how to reproduce it.

## Safe on code you don't trust

It only reads. Apart from `mutate`, which runs the build that you give it, it never builds or runs what it scans. It makes no network calls, and doesn't follow links out of the folder. With `--diff` it runs `git` with the repo's own hooks, filters and helper programs turned off. Text from scanned files is escaped in every report. Release archives have SHA-256 files and signed build provenance, which `gh attestation verify FILE --repo Krshs90/rattle-guard` checks.

## Contributing

False positives and missed cases are the most useful reports: a few lines of Rattle that get the wrong answer are enough. See [CONTRIBUTING.md](CONTRIBUTING.md).

---

`rattle-guard` is an independent project and isn't affiliated with or endorsed by Anthropic. [MIT license](LICENSE).
