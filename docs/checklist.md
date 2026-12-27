# Rattle security checklist

What to look at before you rely on a Rattle proof, your own or someone else's. Each step says how to do it by hand, and what does it for you. Nothing here needs rattle-guard, and it is quicker with it.

```sh
cargo install rattle-guard
rattle-guard scan .
```

## 1. Is anything proved?

- [ ] **The build checks proofs.** Look for `proved = False`, `--unproved`, `--output_groups=code` and `--norun_validations`, in `BUILD.bazel`, `.bazelrc`, scripts and CI. ([RG003](rules.md#rg003), [RG035](rules.md#rg035), [RG051](rules.md#rg051))
- [ ] **No module is left out.** A library can list some under `unproved`. ([RG019](rules.md#rg019))
- [ ] **CI fails when a proof does.** `|| true` after a build hides it. ([RG043](rules.md#rg043))
- [ ] **You ran it.** `rattle-guard verify . --run` runs the build and looks at which proofs were checked.

## 2. By which compiler?

- [ ] **Rattle comes from Anthropic, at a commit.** A fork, a patch or a branch name in `MODULE.bazel` means that someone else can change what "proved" means. ([RG045](rules.md#rg045))
- [ ] **No proof comes from a cache that others write to.** ([RG046](rules.md#rg046))
- [ ] **There is no `tools/bazel`.** Bazelisk runs that script in place of Bazel. ([RG045](rules.md#rg045))

## 3. What is taken on trust?

- [ ] **Read each axiom.** One false axiom proves anything. ([RG005](rules.md#rg005))
- [ ] **Read each `extern` block beside the C or Rust code.** Its contracts are axioms, and Rattle can't check them. ([RG004](rules.md#rg004), [RG036](rules.md#rg036), [RG052](rules.md#rg052))
- [ ] **Read each `unsafe`.** ([RG008](rules.md#rg008))
- [ ] **No proof has a hole.** ([RG006](rules.md#rg006))

`rattle-guard label .` counts all of these on one card.

## 4. Do the contracts say enough?

- [ ] **Try a wrong answer in each one.** A sort that promises only order may return an empty list. `rattle-guard cheat .` writes such code for you. ([RG031](rules.md#rg031), [RG055](rules.md#rg055))
- [ ] **Look for a `requires` that nothing meets**, and for an `ensures` that anything does. ([RG001](rules.md#rg001), [RG002](rules.md#rg002))
- [ ] **Look for a name in a pattern.** `Some LIMIT` matches any value, and not only `LIMIT`. ([RG021](rules.md#rg021))
- [ ] **Follow each definition in `specs/`.** A contract can cite one that is always true. ([RG020](rules.md#rg020))
- [ ] **Ask what happens on an error.** A contract that says nothing of `None` or `Err` lets the function always return that.

## 5. What can the program still do?

- [ ] **It says what it may read and write.** A contract about `result` says nothing of files or the network. `specs/Allows.antt` and `always io` do. ([RG026](rules.md#rg026), [RG047](rules.md#rg047))
- [ ] **It can't be stopped by its input.** A verdict lets a program end when stack or memory runs out. ([RG053](rules.md#rg053), [RG032](rules.md#rg032))
- [ ] **It ends, and doesn't panic.** Only `#[total]` and `#[never_panics]` promise that. ([RG010](rules.md#rg010))

## 6. Will it stay that way?

- [ ] **Someone looks at each change to a contract**, a definition in `specs/` or an axiom. An agent can make a build pass by asking for less. `rattle-guard init` checks each pull request for it. ([RG015](rules.md#rg015), [RG028](rules.md#rg028))
- [ ] **Someone has approved the contracts.** `rattle-guard review . --approve` writes that down, and a scan says when one changes. ([RG041](rules.md#rg041))
- [ ] **A coding agent can't edit the checks.** `rattle-guard hook` stops Claude Code, Codex and Gemini when they try.

This follows Rattle's own [threat model](https://github.com/anthropics/rattle/blob/main/rattle/docs/THREAT_MODEL.md), which says more on each point. We aren't Anthropic, and this isn't theirs.
