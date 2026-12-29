---
name: rattle-guard
description: Check Rattle (.rt) contracts, AnTT (.antt) specs and Bazel targets for claims that say less than they seem to. Use after writing or editing a Rattle contract, spec or proof, before saying that Rattle code is verified, and when reviewing a Rattle change.
---

# rattle-guard

A Rattle build proves that code meets its contract. It doesn't show that the contract asks for the right thing. This tool finds contracts, specs and builds that promise less than they seem to.

## Run it

If `rattle-guard` isn't installed, ask before you run `cargo install rattle-guard`.

```sh
rattle-guard scan .                                  # everything
rattle-guard scan . --diff origin/main --new-only    # what this change adds or weakens
rattle-guard passes . --diff origin/main             # wrong answers that this change lets through
rattle-guard cheat .                                 # wrong code that a contract would accept
rattle-guard prove . --diff origin/main              # needs AnTT: proves that a rewritten contract isn't weaker
rattle-guard says src/lib.rt                         # each contract in plain words, with what it cites
rattle-guard repair . --function half                # wrong code, a stronger contract and its exact edit, at once
rattle-guard refuse . --diff origin/main             # keep the wrong answers that a fix closed
rattle-guard suggest . --example "half(9) = 4"       # a contract that leaves one answer
rattle-guard deps .                                  # what these crates trust through the crates below them
rattle-guard allows . --answer "half(9) = 4"         # whether a contract allows an answer
rattle-guard history . --function half               # which commit made a contract promise less
rattle-guard label .                                 # one card: axioms, foreign code, holes and the compiler
rattle-guard explain RG021                           # one rule and its fix
rattle-guard review .                                # the text that a person must read
```

Exit code 0 is a pass, 1 is a failed gate and 2 means that it couldn't run. Add `--format json` to parse the result.

If this session has the `rattle-guard` MCP tools, use those in place of the commands. They count edits that aren't committed.

`passes` shows answers that a contract would accept. If it says that `larger(1, 2)` may now return 0, tell the user that, since it shows what the change gave up. More than one answer can be right, so ask when you can't tell.

`cheat` writes the laziest wrong function that still meets a contract. Run it on a contract that you wrote. If it finds one, say so, and make the contract say more. Never put that function in the project.

`allows` tests a contract with answers that you know. Before you say that a contract is what the user asked for, try some right answers, and some wrong ones that it has to refuse.

`suggest` takes a contract from the body where it can, so it says what the code does and not what the user wants. Compare it with what they asked for before you use it, and say where it came from. If it says that the body and the contract disagree, find out which one is wrong.

`repair` is the quickest way to fix a weak contract. After you use one of its edits, build with the proofs, and add the lines that it gives to `rattle-guard.refused` if the project has that file. If more than one contract could be meant, ask.

If the project's `rattle-guard.toml` has `locked`, never edit a contract in those places, not even to make it stronger. Tell the user what you would write.

`prove` settles a rewritten contract for every input. If it says "Not proved", that isn't proof of a mistake. `rattle-guard mutate` runs the project's build many times, so ask before you use it.

## What to do with a finding

- Read the line first. Some findings are right for the code, such as `unsafe` in a driver.
- Fix the contract, spec or proof. Never delete or weaken a contract, a test or a step in CI, add an axiom, set `proved = False`, list a module in `unproved`, hide a target with the tag `manual`, move to another compiler, or edit `rattle-guard.toml` or a baseline to clear a finding, unless the user asked for that change.
- Never run `rattle-guard review --approve`, and never edit `rattle-guard.reviewed`. It says that a person has read a contract, so only the user can.
- If a proof is out of reach, say so and leave the contract as it was.

## What to tell the user

- `NO_FINDINGS` means that no rule matched. It doesn't mean that the crate is verified or that its contracts are right, so don't say either.
- Name each finding that you left, and why.
- After a change to a contract, show the old and new clause side by side. Only a person can say whether the new one still asks for the right thing.
