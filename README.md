<div align="center">

<img src="assets/logo.png" alt="rattle-guard logo" width="140" />

# rattle-guard

**Rattle proves that code meets its contract. This checks that the contract says something.**

[![CI](https://github.com/Krshs90/rattle-guard/actions/workflows/ci.yml/badge.svg)](https://github.com/Krshs90/rattle-guard/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/rattle-guard.svg)](https://crates.io/crates/rattle-guard)
[![MIT license](https://img.shields.io/badge/license-MIT-f4c430)](LICENSE)
[![Listed on made with rattle](https://madewithrattle.com/badge/rattle-guard)](https://madewithrattle.com/p/rattle-guard)

[Try it in your browser](https://krshs90.github.io/rattle-guard/?tour) · [Play "Fool the proof"](https://krshs90.github.io/rattle-guard/play/) · [Guide](docs/guide.md) · [Rules](https://krshs90.github.io/rattle-guard/rules/) · [How it compares](docs/comparison.md) · [Good first issues](https://github.com/Krshs90/rattle-guard/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22)

<img src="assets/cheat.gif" alt="A contract says that a sort's result is sorted. rattle-guard cheat shows that a function that returns an empty list meets it. With a full contract, it finds nothing." width="820" />

</div>

[Rattle](https://github.com/anthropics/rattle) is Anthropic's verified, Rust-like language. A proof there covers the code, and [not the contract](https://github.com/anthropics/rattle/blob/main/rattle/docs/THREAT_MODEL.md): you still have to check that yourself. An agent can make a build pass by weakening one.

`rattle-guard` finds contracts that say too little, builds that skip their proofs, and changes that weaken a promise. It needs no Rattle build and has no dependencies.

## Install

```sh
cargo install rattle-guard          # or: cargo binstall rattle-guard
```

<details>
<summary>Homebrew, Docker, Scoop, or a prebuilt program for Linux, macOS and Windows</summary>

```sh
brew tap Krshs90/rattle-guard https://github.com/Krshs90/rattle-guard
brew install rattle-guard
```

```sh
curl -fsSL https://raw.githubusercontent.com/Krshs90/rattle-guard/main/scripts/install.sh | sh
```

```powershell
irm https://raw.githubusercontent.com/Krshs90/rattle-guard/main/scripts/install.ps1 | iex
```

```powershell
scoop install https://github.com/Krshs90/rattle-guard/releases/latest/download/rattle-guard.json
```

```sh
docker run --rm -v "$PWD:/work" ghcr.io/krshs90/rattle-guard scan .
```

</details>

## Start

```sh
rattle-guard scan .          # weak contracts and skipped proofs, with what to read first
rattle-guard cheat .         # wrong code that your contracts would accept
rattle-guard init --badge    # check every pull request on GitHub, with a badge
```

`init` keeps a list of what is there today, so only new problems fail a build.

| To | Run |
| :--- | :--- |
| See only what a change adds or weakens | `rattle-guard scan . --diff main --new-only` |
| See which answers a contract lets through | `rattle-guard passes .` |
| Read each contract in plain words | `rattle-guard says .` |
| See how much of what is wrong each contract refuses | `rattle-guard strength .` |
| Get a stronger contract | `rattle-guard suggest .` |
| Have it written into your code | `rattle-guard fix . --contracts` |
| Have AnTT prove findings, and find more | `rattle-guard scan . --prove` |
| Have AnTT prove that a rewrite isn't weaker | `rattle-guard prove . --diff main` |
| Find the commit that weakened a contract | `rattle-guard history .` |
| Write down which contracts you have read | `rattle-guard review . --approve` |
| See what your crates trust through others | `rattle-guard deps . --map trust.html` |
| Show what your proofs rest on, on one card | `rattle-guard label . --svg > proof-facts.svg` |
| Find mistakes that your own build accepts | `rattle-guard mutate . -- bazel build //:my_crate` |

[The guide](docs/guide.md) covers each one, with settings, exit codes and report formats.

## Use it where you work

- **On GitHub:** `rattle-guard init` sets up [the Action](docs/guide.md#github-action). It comments on a pull request with the wrong answers that it lets through.
- **On other CI services:** [settings to copy](docs/ci.md) for GitLab, CircleCI, Azure Pipelines, Bitbucket, Buildkite and Jenkins.
- **In your editor:** VS Code, Cursor and Windsurf have an extension, and Neovim and Emacs a plugin. JetBrains IDEs, Sublime Text, Helix and Zed use `rattle-guard lsp`. [Set it up](docs/editors.md).
- **With a coding agent:** `rattle-guard mcp` gives Claude Code and others these checks as tools, and [a hook](docs/guide.md#stop-an-agent-that-weakens-a-contract) stops Claude Code when an edit weakens a contract. [Set it up](docs/guide.md#for-coding-agents), or look in the MCP Registry for `mcp-name: io.github.Krshs90/rattle-guard`.
- **In your browser:** [the contract lab](https://krshs90.github.io/rattle-guard/?tab=lab) shows which answers a contract accepts as you type.

## Proof facts

`rattle-guard label` puts what a project's files say of its proofs on one card: how many functions have a contract, what is taken on trust, and which compiler checks it. Add it to a README or a release.

<img src="assets/proof-facts.png" alt="Two cards. verified_bytes: 4 public functions, all with a contract, nothing taken on trust, checked by Anthropic's Rattle at 3237c149. ai_cheated_crate: 3 axioms, 2 unfinished proofs, 2 targets without proofs, and no word on which compiler." width="620" />

[The website](https://krshs90.github.io/rattle-guard/?tab=auditor) makes one for any public repository.

## What it finds

| Kind | Such as |
| :--- | :--- |
| **Contracts that say too little** | `ensures { result ≡ true ⊎ ⊤ }`, a `requires` that nothing can meet, `Some LIMIT` in a pattern, which matches any value |
| **Things that nothing proves** | `proved = False`, an axiom, an unfinished `?later`, foreign code with no contract, code under a `cfg` that is never true |
| **A compiler or a cache that you didn't choose** | Rattle from a fork or with a patch, Bazel from somewhere else, a script in place of `bazel`, proofs taken from a shared cache |
| **Changes that weaken a promise** | A contract that says less than before, a definition that changed beneath one, a function that may make more system calls, a proof that CI no longer checks, a test that is gone |

[Each of the 47 rules](https://krshs90.github.io/rattle-guard/rules/) has a page with a bad example and its fix. A contract that is only written another way, with its parts in another order, is no finding. You can [add rules of your own](docs/guide.md#your-own-rules).

<img src="assets/compiler.gif" alt="A change moves the Rattle compiler to a copy on another account. No code changed. rattle-guard reports it as high: what a proof means here is up to that copy." width="820" />

### The score

There are two numbers, as in `92/100 (A), 64% covered`:

- **The score** is how sound the contracts are that a project has. It starts at 100. Each critical finding takes 25 and caps the score at 49, each high takes 12, each medium 5 (30 at most) and each low 2 (10 at most).
- **Covered** is the share of public functions that have an `ensures`. A missing contract is reported, but takes nothing off the score.

Under 50% covered there is no letter, so that a high score on a few contracts doesn't pass for an A. If no function has a contract, there is no score, and `--min-score` fails.

## Found with rattle-guard

- **[FangEngine](https://github.com/Amir-BK/FangEngine/issues/11):** the contract of the function that shortens players' secrets for saving also allowed an empty result. Its author fixed the contract, and found a bug in the server while looking into it.
- **[rjaq](https://github.com/Constantine3/rjaq/issues/161):** the contract of the function that decodes `%2f` promised nothing for lowercase digits. Fixed the same day.

Did it find something in your project? [Tell us](https://github.com/Krshs90/rattle-guard/issues), and it can go here.

## How accurate it is

**On 1,064 changes that it had never seen, in 191 projects, v0.11.0 caught 600 of the 602 that weaken a promise, with 2 false alarms in 462.** v0.10.0 caught 579, with 58 false alarms. On 85 edits that people really made, it missed none of the 18 that promise less. [The details](docs/comparison.md) say what is behind these numbers, and what they don't cover.

For v0.8.0 we also ran six other public checkers.

A script made 452 small changes to contracts and builds in 51 public projects that no test had used. 232 weaken a promise and 220 are harmless. We locked them before we started on that version.

<img src="assets/comparison.png" alt="rattle-guard 0.11.0: 225 of 232 caught, 1 of 220 false alarms. Tool A: 212 of 232 caught, 82 of 220 false alarms. Tool B: 211 of 232 caught, 80 of 220 false alarms. Tool C: 189 of 232 caught, 80 of 220 false alarms. Tool D: 154 of 232 caught, 19 of 220 false alarms. Tool E: 24 of 232 caught, 0 of 220 false alarms. Tool F: 20 of 232 caught, 0 of 220 false alarms" width="820" />

We made the test, and knew what kinds of change were in it. v0.7.0, which came before we did, caught 83% with 22% false alarms. [How it compares](docs/comparison.md) has the method, every number, and what others catch that rattle-guard doesn't.

**A scan of a whole project is less sure than a check of a change.** In [our last check by hand](docs/audit.md), 10 of 11 findings were right, in 47 projects that it had never seen. That is few, and in the check before, only 14 of 38 were. So take a first scan as a list to look through, and let the check on changes block a merge.

It also catches all of [39 contracts and builds that mislead](docs/accuracy.md), with no false alarm on the fixed versions. Most of those shaped its rules, so that is a floor to hold, and not a promise. [What each release caught](docs/versions.md) shows how it got there.

## What it can't tell you

- **It doesn't prove your code.** It reads text, and only `prove` runs AnTT, on contracts alone. `NO_FINDINGS` means that no rule matched, not that a crate is verified or its contracts are right.
- **It can't judge meaning.** A contract can be specific and still wrong.
- **It can be fooled.** Fuzzing and Rattle's own list of [contracts that mislead](https://github.com/anthropics/rattle/blob/main/rattle/docs/THREAT_MODEL_DETAILS.md) shape its rules, but it covers only the parts of that list that text can show. It decides simple logic and arithmetic, and leaves what it can't parse alone. It follows definitions of numbers, booleans, options and lists, tries them on small values, and doesn't expand macros.
- **A finding isn't always a mistake.** An `unsafe` block or a foreign call may be needed. The rules point at what to read.

Use it next to a verified build. [rattle-audit](https://github.com/dhruvildarji/rattle-audit) is another mutation tester for Rattle.

## The ecosystem

On 2026-12-25, v0.7.0 scanned 100 public Rattle repos (13,360 files) in 2.8 seconds. 21 had a target built without proofs, 12 had foreign code, and 7 had no findings. Only 26% of their public functions have an `ensures`. Some of these repos are tutorials or test suites that contain bad contracts on purpose. The [full report](docs/report-latest.md) has every number and how to reproduce it.

## Safe on code you don't trust

It never builds or runs what it scans, apart from `mutate`, which runs the build that you give it. It writes only the files that you ask for. It makes no network calls, and doesn't follow links out of the folder. With `--diff` it runs `git` with the repo's own hooks, filters and helper programs turned off. Text from scanned files is escaped in every report. Release archives have SHA-256 files and signed build provenance, which `gh attestation verify FILE --repo Krshs90/rattle-guard` checks.

## Contributing

False positives and missed cases are the most useful reports: a few lines of Rattle that get the wrong answer are enough. See [CONTRIBUTING.md](CONTRIBUTING.md).

---

`rattle-guard` is an independent project and isn't affiliated with or endorsed by Anthropic. [MIT license](LICENSE).
