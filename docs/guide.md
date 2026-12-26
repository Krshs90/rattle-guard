# Guide

Everything that rattle-guard does, with the settings. [The README](../README.md) has the short version.

## Set up a project in one go

```sh
rattle-guard init --badge          # --dry-run shows what it would write
```

It reads the project and writes:

- a GitHub workflow that checks each pull request for what it adds or weakens,
- `rattle-guard.baseline` with what is there today, so that only new findings fail, and
- with `--badge`, a badge under the README's title that shows whether the last check passed.

It ends with what to read first. Run it in any folder of a repository, and it puts the workflow at the top, where GitHub looks for it.

## Commands

```sh
rattle-guard scan .                                 # find weak contracts and skipped proofs
rattle-guard scan . --diff origin/main --new-only   # only what this change adds or weakens
rattle-guard passes . --diff origin/main            # wrong answers that this change lets through
rattle-guard cheat .                                # wrong code that a contract would accept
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

### A short report

A finding that repeats across a file is shown once, with the functions that it is about. Reports end with up to three findings to read first, and why. `--all` shows each finding on its own.

Findings in tests count for nothing, so the report leaves them out and says how many there were. `--all` shows them, and `--fail-on info` still fails on them. [Tests](rules.md#tests) has the details, and [the audit](audit.md) how often a finding is right.

## See what a contract lets through

`passes` tries small inputs in each contract and shows the answers that fit. If more than one does, wrong code could pass the proof:

```text
src/lib.rt:3  larger
  - ensures { result ≡ max x y }
  + ensures { result ≤ 255 }
  larger(1, 2) had to return 2, and may now return 0, 1, 3 … 255.
```

It follows definitions in `specs/` and constants, so a change to one of those counts too, even if the contract's own file stays the same.

It evaluates contracts over whole numbers, booleans, `Option`s and lists of numbers, follows definitions with cases and ones that call themselves, and recognizes contracts that say outright what `result` equals. It says "not decided" for the rest, which is about half of those in public projects. Several right answers can be fine, so these aren't findings and don't change the score. Add `--strict` to a `--diff` to fail when a change lets in new answers.

The [contract lab](https://krshs90.github.io/rattle-guard/?tab=lab) does the same in your browser:

<img src="../assets/lab.gif" alt="The contract lab. With only a bound, most of the 256 squares light up as answers that fit. With the full contract, one square stays lit wherever the sliders go." width="820" />

## Wrong code that a contract accepts

`cheat` writes the laziest wrong function that still meets a contract. If it finds one, a proof of your code doesn't tell the two apart:

<img src="../assets/cheat.gif" alt="A contract says that a sort's result is sorted. cheat finds that returning an empty list meets it. With a full contract, it finds nothing." width="820" />

With `--prove`, AnTT proves that the wrong code meets the contract for every input, for contracts over whole numbers and booleans. It tries short answers only: a constant, a parameter, or two parameters put together. So finding nothing doesn't mean that a contract is strong. `--strict` exits with 1 if it finds any.

## Say it in plain words, and get a stronger one

`says` puts each contract in plain words and looks up every definition that it cites. `suggest` writes one that leaves a single answer:

<img src="../assets/suggest.gif" alt="says explains that a contract promises only that x is at most result, and that another says nothing when the result is false. suggest gives a full contract for each." width="820" />

A suggestion comes from the function's body if that is one plain expression, or else from what the contract already says. For the rest, give it a right answer or two:

```sh
rattle-guard suggest . --example "half(9) = 4" --example "half(20) = 10"
```

`suggest` covers functions of whole numbers and booleans, and tries each suggestion on the same inputs as `passes`. In 14 public projects it had 45, and AnTT proved that each leaves one answer for every input. One from the body says what the code does, right or wrong, so check that it's what you want. If the body gives an answer that the contract refuses, it says that instead.

## Prove it for every input

`passes` tries small inputs, so it can only show that a contract is loose. `prove` turns contracts into claims about every input and gives them to AnTT, Rattle's own proof assistant:

<img src="../assets/prove.gif" alt="Two contracts are rewritten. AnTT proves that the new contract of larger says the same as the old one. For is_small it doesn't, and is_small(1) may now return false." width="820" />

It can prove that:

- no call has two right answers, so the contract leaves no room for a wrong one,
- a contract says nothing at all, or can't be met, and
- with `--diff`, a rewritten contract says the same as the old one, or more.

It covers contracts over whole numbers and booleans, which is a small part of most projects. In 14 public ones, that was 303 contracts, and AnTT proved 281 of them exact. Each proof rests on AnTT and on how rattle-guard reads the contract, and says nothing of the function's body.

It needs the `antt` program: run `cargo build --release` in the `antt` folder of a [Rattle](https://github.com/anthropics/rattle) checkout, then pass `--antt PATH` or set `ANTT`.

## What your crates trust

Rattle won't let a proved crate depend on an unproved one. But a crate below yours can still leave a module out of its proof, state an axiom, or take foreign code at its word. `deps` finds those and shows the way there:

```text
//tls/ffi:cascabel_tls_ffi takes foreign code at its word
  RG004  tls/ffi/src/lib.rt:23
  4 crates rest on it, as in //tls/client:cascabel_tls_client → //tls:cascabel_tls → //tls/ffi:cascabel_tls_ffi
```

It also lists the modules from outside your folder, and says which of them aren't fixed to a version. Add `--outside` to look inside those too: local paths, and what Bazel has fetched. A crate that uses Rattle's own `std` rests on it and on `alloc`, and both leave a few modules unproved. With `--strict`, it fails if there is anything to trust.

## Mistakes that your build accepts

`mutate` makes one small mistake at a time, such as `<` for `<=`, and runs your own build on each. If the proofs still pass, either no contract rules that mistake out, or it makes no difference:

```sh
rattle-guard mutate . --only src/lib.rt --max 20 -- bazel build //:my_crate
```

It works in a copy next to your project and removes it at the end. This is the one command that runs your code's build, so use it only on code that you trust.

## In your editor

See what each contract lets through as you type, and findings where they are:

<img src="../assets/vscode.gif" alt="In VS Code, the line above larger says that larger(1, 2) may return 1, 2, 3 … 255. A quick fix writes the full contract, and then one answer fits each input tried." width="820" />

Point at a contract to read it in plain words. Quick fixes write a stronger contract, or correct a slip such as `Nome` for `None`. In VS Code, two commands run `prove` and `mutate` for you.

**VS Code**: install [Rattle Guard](https://marketplace.visualstudio.com/items?itemName=krshs90.rattle-guard) from the Marketplace, or run `code --install-extension krshs90.rattle-guard`. For editors built on it, such as Cursor and Windsurf, download the `.vsix` from the [latest release](https://github.com/Krshs90/rattle-guard/releases/latest), and choose **Install from VSIX** in the Extensions panel.

**Neovim, Helix, Emacs** and any other editor that speaks the Language Server Protocol: use `rattle-guard lsp`. [docs/editors.md](editors.md) has the settings to copy, and a first extension for **Zed**.

Nothing runs or changes until you pick a fix or one of those two commands.

## For coding agents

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

## GitHub Action

`rattle-guard init` writes the workflow for you. To write it by hand:

```yaml
name: Rattle contracts
on: [push, pull_request]
permissions:
  contents: read
  pull-requests: write        # only for `comment`
jobs:
  audit:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
        with:
          fetch-depth: 0
      - uses: Krshs90/rattle-guard@v0.8.3
        with:
          fail-on: "high"
          comment: "true"
```

On a pull request, it reports only what the change adds or weakens, so old problems don't bury new ones. That needs `fetch-depth: 0`. Without it, or with `changes-only: "false"`, it reports the whole project.

Findings show up on the changed lines and in the job's summary. With `comment`, the pull request also gets one comment with the wrong answers that it lets through, which each push updates. It stays quiet if there is nothing to say. A pull request from a fork gets no comment, since GitHub gives it no right to write one. For [pre-commit](https://pre-commit.com), use this repo with the hook `rattle-guard`.

## A badge with your score

[The website makes one](https://krshs90.github.io/rattle-guard/#badge) for a public repository, and gives you the text to paste. A click on the badge runs the check again in the reader's browser, so nobody has to take the score on trust.

- **Every change is checked.** `rattle-guard init --badge` sets up the check of each pull request and adds this one. It is the easiest, and starts out green, since only new findings fail.
- **One that stays up to date with your score.** Set `badge: "true"` on the Action, in a job for pushes with `contents: write`. After each push to the default branch, it saves the score as one small file on a branch of its own, `rattle-guard-badge`, and the badge reads that. It never touches your code, and a problem with the badge doesn't fail the job. The score is of the whole repository, and findings in your baseline count too.
- **Only today's score.** `rattle-guard badge .` prints it. It doesn't change when your code does.

```yaml
name: rattle-guard badge
on:
  push:
permissions:
  contents: write
jobs:
  badge:
    if: github.ref_name == github.event.repository.default_branch
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
      - uses: Krshs90/rattle-guard@v0.8.3
        with:
          badge: "true"
          min-score: "0"
          fail-on: "none"
```

The score is what rattle-guard found, and not a proof that the contracts are right.

## Written in Rattle too

The tool is Rust, so Rattle can't prove it. Its scoring rule is also written in Rattle, in [`proved/score`](../proved), with proofs that:

- a critical finding always keeps the score at 49 or below,
- more findings never raise a score, and
- the program makes no system calls, doesn't panic, and exits with the score it promises.

A test compares that code with the Rust scoring. The [Prove workflow](../.github/workflows/prove.yml) checks the proofs with Rattle, and [`proved/README.md`](../proved/README.md) says what they don't cover.

