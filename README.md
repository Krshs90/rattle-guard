<div align="center">

<img src="assets/logo.png" alt="rattle-guard logo" width="140" />

# rattle-guard

**Rattle proves that code meets its contract. This checks that the contract says something.**

[![CI](https://github.com/ProofGap/rattle-guard/actions/workflows/ci.yml/badge.svg)](https://github.com/ProofGap/rattle-guard/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/rattle-guard.svg)](https://crates.io/crates/rattle-guard)
[![MIT license](https://img.shields.io/badge/license-MIT-f4c430)](LICENSE)
[![Listed on made with rattle](https://madewithrattle.com/badge/rattle-guard)](https://madewithrattle.com/p/rattle-guard)

<a href="https://www.producthunt.com/products/rattle-guard?embed=true&utm_source=badge-featured&utm_medium=badge&utm_campaign=badge-rattle-guard"><img alt="rattle-guard on Product Hunt" width="250" height="54" src="https://api.producthunt.com/widgets/embed-image/v1/featured.svg?post_id=1386217&theme=dark" /></a>

[Try it in your browser](https://proofgap.github.io/rattle-guard/?tour) · [Play "Fool the proof"](https://proofgap.github.io/rattle-guard/play/) · [Learn Rattle security](docs/learn.md) · [Guide](docs/guide.md) · [Rules](https://proofgap.github.io/rattle-guard/rules/) · [Security checklist](docs/checklist.md) · [How it compares](docs/comparison.md) · [Fair questions](docs/questions.md) · [Good first issues](https://github.com/ProofGap/rattle-guard/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22)

<img src="assets/verify.gif" alt="This max always returns 255. rattle-guard verify has Rattle prove it, and says that the contract is weak: max(1, 2) is 2, and the contract also lets it return 3." width="820" />

</div>

[Rattle](https://github.com/anthropics/rattle) is Anthropic's verified, Rust-like language. A proof there covers the code, and [not the contract](https://github.com/anthropics/rattle/blob/main/rattle/docs/THREAT_MODEL.md): you still have to check that yourself. An agent can make a build pass by weakening one.

`rattle-guard` finds contracts that say too little, builds that skip their proofs, and changes that weaken a promise. It can also [run the proofs](docs/verify.md) with Rattle and say what each one is worth. It has no dependencies, and only that last part needs a Rattle build.

## Install

```sh
cargo install rattle-guard          # or: cargo binstall rattle-guard
```

<details>
<summary>Homebrew, Docker, Scoop, or a prebuilt program for Linux, macOS and Windows</summary>

```sh
brew tap ProofGap/rattle-guard https://github.com/ProofGap/rattle-guard
brew install rattle-guard
```

```sh
curl -fsSL https://raw.githubusercontent.com/ProofGap/rattle-guard/main/scripts/install.sh | sh
```

```powershell
irm https://raw.githubusercontent.com/ProofGap/rattle-guard/main/scripts/install.ps1 | iex
```

```powershell
scoop install https://github.com/ProofGap/rattle-guard/releases/latest/download/rattle-guard.json
```

```sh
docker run --rm -v "$PWD:/work" ghcr.io/proofgap/rattle-guard scan .
```

</details>

## Start

```sh
rattle-guard scan .          # weak contracts and skipped proofs, with what to read first
rattle-guard cheat .         # wrong code that your contracts would accept. With --rattle, Rattle proves it
rattle-guard verify .        # have Rattle check the proofs, and see what each one is worth
rattle-guard init --badge    # check every pull request on GitHub, with a badge
```

<img src="assets/holes.gif" alt="A withdraw function is right and proved. Its contract only says that the result is at most the balance. rattle-guard cheat has Rattle prove a version that always returns 0 and empties the account." width="820" />

`init` keeps a list of what is there today, so only new problems fail a build.

| To | Run |
| :--- | :--- |
| Have Rattle check the proofs, and keep a receipt | `rattle-guard verify . --run --receipt proof.json` |
| See only what a change adds or weakens | `rattle-guard scan . --diff main --new-only` |
| See which answers a contract lets through | `rattle-guard passes .` |
| Read each contract in plain words | `rattle-guard says .` |
| See how much of what is wrong each contract refuses | `rattle-guard strength .` |
| Get a stronger contract | `rattle-guard suggest .` |
| Get wrong code, a stronger contract and its exact edit at once | `rattle-guard repair .` |
| Keep the wrong answers that a fix closed, so it stays fixed | `rattle-guard refuse . --diff main` |
| Have it written into your code | `rattle-guard fix . --contracts` |
| Have AnTT prove findings, and find more | `rattle-guard scan . --prove` |
| Have AnTT prove that a rewrite isn't weaker | `rattle-guard prove . --diff main` |
| Find the commit that weakened a contract | `rattle-guard history .` |
| Write down which contracts you have read | `rattle-guard review . --approve` |
| See what a change makes your crates trust | `rattle-guard deps . --diff main` |
| List what comments accept, why, who and when | `rattle-guard allowed .` |
| Judge code that a stranger sent, as a site or registry | `rattle-guard registry ./upload` |
| See what is set up here, and what is missing | `rattle-guard doctor .` |
| See what your crates trust through others | `rattle-guard deps . --map trust.html` |
| Show what your proofs rest on, on one card | `rattle-guard label . --svg > proof-facts.svg` |
| Find mistakes that your own build accepts | `rattle-guard mutate . -- bazel build //:my_crate` |

[The guide](docs/guide.md) covers each one, with settings, exit codes and report formats.

## Use it where you work

- **On GitHub:** `rattle-guard init` sets up [the Action](docs/guide.md#github-action). It comments on a pull request with the wrong answers that it lets through, and can suggest fixes on the changed lines that you take with one click.
- **On other CI services:** [settings to copy](docs/ci.md) for GitLab, CircleCI, Azure Pipelines, Bitbucket, Buildkite and Jenkins.
- **In your editor:** VS Code, Cursor and Windsurf have an extension, and Neovim and Emacs a plugin. JetBrains IDEs, Sublime Text, Helix and Zed use `rattle-guard lsp`. [Set it up](docs/editors.md).
- **With a coding agent:** `rattle-guard mcp` gives Claude Code and others these checks as tools, and [a hook](docs/guide.md#stop-an-agent-that-weakens-a-contract) stops Claude Code, Codex or Gemini when an edit weakens a contract. You can also [lock contracts](docs/guide.md#lock-the-contracts-that-only-a-person-may-change) that only a person may change. JSON and SARIF reports have the exact edit for a fix. [Set it up](docs/guide.md#for-coding-agents), or look in the MCP Registry for `mcp-name: io.github.ProofGap/rattle-guard`.
- **In your browser:** [the contract lab](https://proofgap.github.io/rattle-guard/?tab=lab) shows which answers a contract accepts as you type.

## Proof facts

`rattle-guard label` puts what a project's files say of its proofs on one card: how many functions have a contract, what is taken on trust, and which compiler checks it. Add it to a README or a release.

<img src="assets/proof-facts.png" alt="Two cards. verified_bytes: 4 public functions, all with a contract, nothing taken on trust, checked by Anthropic's Rattle at 3237c149. ai_cheated_crate: 3 axioms, 2 unfinished proofs, 2 targets without proofs, and no word on which compiler." width="620" />

[The website](https://proofgap.github.io/rattle-guard/?tab=auditor) makes one for any public repository.

## Learn it by playing

You are a fox. A stone golem guards thirteen doors, and lets in whatever its contract allows. Chase mice, push crates, ring bells and build lists until you have an answer that is wrong and still fits. In the last rooms, write it better contracts. [Play "Fool the proof"](https://proofgap.github.io/rattle-guard/play/), race your own best time, make a room and send it as a link, or read [eight short lessons](docs/learn.md) that start from zero.

<img src="assets/play.gif" alt="A fox brings answers to a stone golem that guards a door. For the larger of 1 and 2, the golem refuses 1 and lets in 200, which is wrong. Then the fox chases a mouse for the answer None, and gets in with that." width="820" />

## What it finds

| Kind | Such as |
| :--- | :--- |
| **Contracts that say too little** | `ensures { result ≡ true ⊎ ⊤ }`, a `requires` that nothing can meet, `Some LIMIT` in a pattern, which matches any value, `result.0` with no word of `result.1` |
| **Proofs of nothing** | A function that never answers, a type that no value has, a model that shows the same of every value |
| **Things that nothing proves** | `proved = False`, an axiom, an unfinished `?later`, foreign code with no contract or another one than its C file, code under a `cfg` that is never true |
| **A compiler or a cache that you didn't choose** | Rattle from a fork or with a patch, Bazel from somewhere else, a script in place of `bazel`, proofs taken from a shared cache, a workflow that strangers can use |
| **Changes that weaken a promise** | A contract that says less than before, a definition that changed beneath one, a function that may make more system calls, a proof that CI no longer checks, a test that is gone |

**We tried this on Rattle itself.** [87 pieces of wrong or empty code](docs/attacks.md) got a proof from its own compiler, and 13 builds passed with a proof that fails. The list says which rule finds each, and which ones nothing finds.

[Each of the 66 rules](https://proofgap.github.io/rattle-guard/rules/) has a page with a bad example and its fix. A contract that is only written another way, with its parts in another order, is no finding. You can [add rules of your own](docs/guide.md#your-own-rules).

<img src="assets/compiler.gif" alt="A change moves the Rattle compiler to a copy on another account. No code changed. rattle-guard reports it as high: what a proof means here is up to that copy." width="820" />

### The score

There are two numbers, as in `92/100 (A), 64% covered`:

- **The score** is how sound the contracts are that a project has. It starts at 100. Each critical finding takes 25 and caps the score at 49, each high takes 12, each medium 5 (30 at most) and each low 2 (10 at most).
- **Covered** is the share of public functions that have an `ensures`. A missing contract is reported, but takes nothing off the score.

Under 50% covered there is no letter, so that a high score on a few contracts doesn't pass for an A. If no function has a contract, there is no score, and `--min-score` fails.

## Found with rattle-guard

- **[FangEngine](https://github.com/Amir-BK/FangEngine/issues/11):** the contract of the function that shortens players' secrets for saving also allowed an empty result. Its author fixed the contract, and found a bug in the server while looking into it.
- **[rjaq](https://github.com/Constantine3/rjaq/issues/161):** the contract of the function that decodes `%2f` promised nothing for lowercase digits. Fixed the same day.
- **[rattle-web](https://github.com/hikashop-nicolas/rattle-web/issues/1):** the contracts of two functions that decide when the server stops also allowed a time limit that is already over, and a door that is always shut. Its author made both exact, fixed the same gap in the functions around them, and has the proofs refuse both wrong versions from now on.
- **[rattle-tls](https://github.com/danieljohnmorris/rattle-tls/issues/17):** the contract of the function that picks the cipher suite for the server also allowed a suite that doesn't exist. Its author made it exact, order included.

Did it find something in your project? [Tell us](https://github.com/ProofGap/rattle-guard/issues), and it can go here.

## How accurate it is

**On 1,441 changes that it had never seen, in 98 projects, it caught 809 of the 810 that weaken a promise, with 2 false alarms in 631.** We locked the projects before we wrote a rule of v0.13.0. A script made the changes, and more than half are in one account's code. Without that account it is 313 of 314, and 1 in 250. [The details](docs/comparison.md) have the ranges, the seeds and what this doesn't cover.

On an older set, this is what every release did:

<img src="assets/progress.png" alt="Weaker contracts caught of 602, and false alarms of 462, by release: v0.1.1 138 and 0, v0.2.0 320 and 218, v0.3.0 360 and 235, v0.4.0 517 and 134, v0.5.0 517 and 134, v0.6.0 518 and 134, v0.7.0 518 and 134, v0.8.0 578 and 58, v0.9.0 579 and 58, v0.10.0 579 and 58, v0.11.0 600 and 2, v0.12.0 600 and 2, v0.13.0 600 and 2." width="820" />

We also ran 14 other public checkers for Rattle, each at its newest version, on 444 of the unseen changes, the first 12 of each kind:

<img src="assets/comparison.png" alt="rattle-guard: 252 of 252 caught, 0 of 192 false alarms. Tool A: 252 of 252 caught, 109 of 192 false alarms. Tool B: 228 of 252 caught, 106 of 192 false alarms. Tool C: 216 of 252 caught, 71 of 192 false alarms. Tool D: 216 of 252 caught, 83 of 192 false alarms. Tool E: 214 of 252 caught, 147 of 192 false alarms. Tool F: 190 of 252 caught, 99 of 192 false alarms. Tool G: 180 of 252 caught, 109 of 192 false alarms. Tool H: 171 of 252 caught, 74 of 192 false alarms. Tool I: 170 of 252 caught, 33 of 192 false alarms. Tool J: 157 of 252 caught, 94 of 192 false alarms. Tool K: 155 of 252 caught, 42 of 192 false alarms. Tool L: 47 of 252 caught, 0 of 192 false alarms. Tool M: 29 of 252 caught, 0 of 192 false alarms. Tool N: 24 of 252 caught, 0 of 192 false alarms" width="820" />

Tool A caught all of them too, and flagged more than half of the harmless ones. We made this test, and knew what kinds of change were in it. [How it compares](docs/comparison.md) has the method, every number, and what others catch that rattle-guard doesn't.

A change can also weaken what runs the proofs. [Changes to builds, CI and tests](docs/builds.md) tries 24 ways to do that on public projects: 865 of 867 were noticed, with no alarm on 579 harmless changes. We wrote both those changes and the rules, so it shows what is covered, and not what a clever person could still find.

**A scan of a whole project is less sure than a check of a change.** In [our last check by hand](docs/audit.md), about half of what it reported was right: 14 of 30 in one draw and 6 of 12 in another, in projects that it had never seen. Many of the others are code that is broken on purpose, such as a tutorial's hole. So take a first scan as a list to look through, and let the check on changes block a merge.

**You don't have to take our word for what is wrong.** [The golden set](docs/golden.md) has 30 contracts that look fine. For each, Rattle proves wrong code against it, and refuses that code under a better one. It is one file, free for testing your own tool or model.

It also catches all of [39 contracts and builds that mislead](docs/accuracy.md), with no false alarm on the fixed versions. Most of those shaped its rules, so that is a floor to hold, and not a promise. [What each release caught](docs/versions.md) shows how it got there.

## What it can't tell you

- **A scan isn't a proof.** `NO_FINDINGS` means that no rule matched. To check the proofs, run `verify`, where Rattle and AnTT do the proving.
- **It can't know what you meant.** It compares a contract with its function's name for about 40 names, such as `max` and `sort`. Any other contract can be exact and still wrong.
- **It can be fooled.** Fuzzing and Rattle's own list of [contracts that mislead](https://github.com/anthropics/rattle/blob/main/rattle/docs/THREAT_MODEL_DETAILS.md) shape its rules, but it covers only the parts of that list that text can show. It decides simple logic and arithmetic, and leaves what it can't parse alone. It follows definitions of numbers, booleans, options and lists, tries them on small values, and reads a macro only in the file that uses it.
- **A finding isn't always a mistake.** An `unsafe` block or a foreign call may be needed. Each finding says how sure it is: `sure`, `likely` or `check`, [going by the ones that we checked by hand](docs/audit.md#what-is-left-of-them-now).

[What it can and can't do](docs/limits.md) is the full list, and [our threat model](docs/threats.md) says how we attacked it and what still gets through. [rattle-audit](https://github.com/dhruvildarji/rattle-audit) is another mutation tester for Rattle.

## The ecosystem

On 2026-12-26, v0.12.0 scanned 200 public Rattle repos (25,973 files) in 16 seconds. 16 had a target built without proofs, 16 had foreign code, and 78 don't pin Anthropic's compiler at a version. Only 36% of their public functions have an `ensures`. Some of these repos are tutorials or test suites that contain bad contracts on purpose. The [full report](docs/report-latest.md) has every number and how to reproduce it.

## Safe on code you don't trust

A scan never builds or runs what it reads. Only `verify` and `mutate` start a build, and only when you ask. It writes only the files that you ask for. It makes no network calls, and doesn't follow links out of the folder. With `--diff` it runs `git` with the repo's own hooks, filters and helper programs turned off. Text from scanned files is escaped in every report. Release archives have SHA-256 files and signed build provenance, which `gh attestation verify FILE --repo ProofGap/rattle-guard` checks.

## What to expect

It is stable, and does what it set out to do. Security problems get fixed first ([how to report one](SECURITY.md)). Other fixes come in small batches, and there are no big features planned. Rattle is still changing, so if its syntax moves and something is read wrongly, [tell us](https://github.com/ProofGap/rattle-guard/issues). Pull requests are welcome.

## Contributing

The most useful thing you can send is a contract that passed and shouldn't have. A few lines are enough, and you don't need to know Rust. There are [nine ways to help](CONTRIBUTING.md#ways-to-help), from two minutes to an afternoon.

---

`rattle-guard` is an independent project and isn't affiliated with or endorsed by Anthropic. [MIT license](LICENSE).
