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
rattle-guard verify . --run                          # have Rattle check the proofs, and say what they are worth
rattle-guard deps .                                 # what your crates trust through other crates
rattle-guard mutate . -- bazel build //:my_crate    # mistakes that your build would accept
rattle-guard repair .                               # wrong code, a stronger contract and its edit, at once
rattle-guard refuse . --diff main                   # keep the wrong answers that a fix closed
rattle-guard review .                               # print what a person still has to read
rattle-guard review . --approve                     # write down that you have, and hear when one changes
rattle-guard history .                              # which commit made a contract promise less
rattle-guard allows . --answer "larger(1, 2) = 2"   # whether a contract allows an answer
rattle-guard deps . --map trust.html                # a picture of what the proofs rest on
rattle-guard scan . --watch                         # scan again whenever you save
rattle-guard label . --svg > proof-facts.svg        # what the proofs rest on, as one card
rattle-guard explain RG021                          # one rule and its fix
rattle-guard allowed .                              # what comments accept, why, who and when
rattle-guard doctor .                               # what is set up here, and what is missing
rattle-guard registry .                             # one verdict on code that a stranger sent
```

`prove` needs AnTT, and `verify`, `mutate` and `cheat --rattle` need your build. The rest need nothing.

To gate a build, add `--min-score 80`, `--min-covered 50`, `--fail-on high` or `--strict`. Exit code 1 is a failed gate, and 2 means that it couldn't run. `--html FILE` writes a one-file report, and `--format` takes:

### How sure a finding is

Each finding has a word beside it. It says how far to trust it, and not how bad it is:

- **sure:** the text decides it, or AnTT proved it. Whether it matters is for you to judge.
- **likely:** it goes by what a contract means, which a scan can read wrong.
- **check:** it depends on something that a scan can't read, or most of those that we checked by hand were false.

Within a severity, the surest come first. `explain RG006` says how many of a rule's findings were right [when we checked by hand](audit.md#what-is-left-of-them-now). The JSON has it as `confidence`, and code scanning on GitHub as `precision`.

| Format | For |
| :--- | :--- |
| `json` | Scripts |
| `sarif` | GitHub code scanning, and other tools that read SARIF |
| `github` | Notes on the lines of a pull request |
| `gitlab` | GitLab's code quality report |
| `markdown` | A comment or a job summary |
| `short` | Editors: one line for each finding, as `file:line:column: severity: rule: text` |
| `csv` | Spreadsheets, BI tools, and CI scripts |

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
min_covered = 50
fail_on = "high"
```

### Allow a finding, with a reason

Some findings are right, and still fine where they are. Say so above the function or on the line:

```rattle
// rattle-guard: allow RG057 -- it may refuse too much, and the caller then asks again
#[total]
pub fn is_free(slot: usize) -> bool
    ensures { result ≡ true → specs.Free slot }
```

It can name several rules, and end on a day: `allow RG008, RG026 until 2027-03-01 -- why`. In a build file it starts with `#`, and in AnTT with `--`.

- **Nothing is hidden.** The finding stays in every report, with your reason beside it. It no longer fails a build, and it counts in the score as before, since a comment makes no contract stronger.
- **It covers one place:** the function, target or line that follows. There is none for a whole file.
- **It needs a reason** of two words or more. One without a reason, past its day, or with nothing left to allow does nothing, and the report says so.
- **A change that adds one is told of it** (RG029, Medium), and an agent has to ask you first if it runs with [the guard](#stop-an-agent-that-weakens-a-contract).
- **See them all:** `rattle-guard allowed .` lists each one with its reason, who committed it and when. With `--strict` it fails if one has nothing left to allow.
- **Your editor writes it for you:** pick "Allow RG057 here, and write why" on a finding.
- **Some can't be allowed:** a Critical finding, hidden text, a file that wasn't read to its end, a weaker contract in a change, and whatever is about the audit itself.

### Two numbers

`Score: 92/100 (A), 64% covered` says how sound the contracts are, and what share of the public functions have an `ensures`. [The README](../README.md#the-score) says how the score is counted.

Dropping a bad contract raises the first number and lowers the second, so gate on both. Before v0.10.0, missing contracts lowered the score, so an old `--min-score` may now pass where it failed. Add `--min-covered` to keep that part.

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

The [contract lab](https://proofgap.github.io/rattle-guard/?tab=lab) does the same in your browser:

<img src="../assets/lab.gif" alt="The contract lab. With only a bound, most of the 256 squares light up as answers that fit. With the full contract, one square stays lit wherever the sliders go." width="820" />

To ask about one answer, use `allows`. It says what the contract allows, and not what the code does, so it's a quick way to test a contract with answers that you know:

```text
$ rattle-guard allows . --answer "larger(1, 2) = 2" --answer "larger(1, 2) = 1"
larger(1, 2) = 2: allowed  (src/lib.rt:3)
larger(1, 2) = 1: refused  (src/lib.rt:3)
```

It takes numbers, `true`, `false`, `None`, `Some 1` and short lists such as `[1, 2]`. `--answer -` reads one a line from stdin, and it exits with 1 if the contract refuses one.

**Want to get a feel for it?** [Fool the proof](https://proofgap.github.io/rattle-guard/play/) is a pixel art game. You are a fox, and a stone golem named Verbatim guards thirteen doors. It lets in whatever its contract allows, so bring it a wrong answer that fits: catch the mouse that carries it, push a crate to reach it, or build it from numbers. In the last rooms, you write it better contracts. There is a speedrun with a ghost of your best time, and you can make a room of your own and send it to a friend as a link. [Eight short lessons](learn.md) cover the same ground in words.

<img src="../assets/play.gif" alt="The game. A fox brings answers to a stone golem that guards a door. For the larger of 1 and 2, the golem refuses 1 and lets in 200, which is wrong." width="720" />

## How strong each contract is

`strength` puts a number on that. 70% means that of 100 wrong answers tried, the contract refuses 70:

```text
    0%  up_to_32  src/island.rt:424
        up_to_32([2, 1]) may return [], [0], [1] … [2, 1, 0], of the answers tried
   64%  clamp_u32  src/fixed.rt:50
        clamp_u32(1, 2, 3) may return 2 or 3, of the answers tried
```

100% means one answer for each call. A dash means that the contract accepts `None` or an `Err` for any input, which can be fine, so it has no number.

It tries the same small inputs as `passes`, and the answers near what the contract names. So the number depends on those: use it to compare a contract with an older version of itself, and not with another function's. A promise that only starts at large inputs may show 0%. What it can't work out is counted and not rated, and that is often more than half.

`--min-strength 50` fails if a contract that it could rate refuses less than that. With `--diff main`, it only looks at files that changed.

## Wrong code that a contract accepts

`cheat` writes the laziest wrong function that still meets a contract. If it finds one, a proof of your code doesn't tell the two apart:

<img src="../assets/cheat.gif" alt="A contract says that a sort's result is sorted. cheat finds that returning an empty list meets it. With a full contract, it finds nothing." width="820" />

With `--prove`, AnTT proves that the wrong code meets the contract for every input, for contracts over whole numbers and booleans. It tries short answers only: a constant, a parameter, or two parameters put together. So finding nothing doesn't mean that a contract is strong. `--strict` exits with 1 if it finds any.

**Don't take our word for it.** With `--rattle`, Rattle itself builds the wrong code, with its proofs:

```sh
rattle-guard cheat . --rattle          # what it would build
rattle-guard cheat . --rattle --run    # build it, in a copy of the project
```

<img src="../assets/holes.gif" alt="A withdraw function is right and proved. Its contract only says that the result is at most the balance. rattle-guard cheat has Rattle prove a version that always returns 0 and empties the account." width="820" />

[This example](https://github.com/ProofGap/rattle-guard/tree/main/examples/empties_the_account) is in the repository, with what it printed.

Each wrong function goes right beside yours, so that it sees the same imports and definitions. Next to it goes a second one that breaks its contract. If Rattle doesn't refuse that one, nothing there is checked, and the answer doesn't count. On [the golden set](golden.md), it wrote wrong code for 26 of the 30 weak contracts, and Rattle proved all 26. "No proof" means that Rattle's own tactics didn't find one, so a longer proof by hand could still exist. It needs [what `verify` needs](verify.md#what-it-needs), and options for Bazel go after `--`. A copy builds everything again unless you share a cache, as in `-- --disk_cache=$HOME/.cache/bazel-disk`.

## Say it in plain words, and get a stronger one

`says` puts each contract in plain words and looks up every definition that it cites. `suggest` writes one that leaves a single answer:

<img src="../assets/suggest.gif" alt="says explains that a contract promises only that x is at most result, and that another says nothing when the result is false. suggest gives a full contract for each." width="820" />

A suggestion comes from the function's body if that is one plain expression, or else from what the contract already says. For the rest, give it a right answer or two:

```sh
rattle-guard suggest . --example "half(9) = 4" --example "half(20) = 10"
```

`suggest` covers functions of whole numbers and booleans, and tries each suggestion on the same inputs as `passes`. In 14 public projects it had 45, and AnTT proved that each leaves one answer for every input. One from the body says what the code does, right or wrong, so check that it's what you want. If the body gives an answer that the contract refuses, it says that instead.

## Have it write the change

`fix` shows a patch and changes nothing:

<img src="../assets/fix.gif" alt="strength gives a contract 15%, since it only bounds the answer. fix --contracts shows a patch that adds what the code returns and keeps the old clause. After fix --write, strength says that every contract leaves one answer." width="820" />

On its own, it only makes changes that need no judgement: a slip in a constructor's name, such as `Nome` for `None`, and characters that nobody can see. With `--contracts`, it also writes a full contract wherever the code is one plain expression of numbers and booleans.

- **It never weakens a contract.** A clause that says something stays, and the new one goes beside it, as `ensures exact { .. }`. Only a clause that says nothing is replaced.
- **It says what the code does, right or wrong.** So read each new contract. If the code has a mistake, the contract has it too.
- **Build after it.** A contract that says more can need more of a proof, and rattle-guard doesn't run that.
- **You can undo it.** `--write` refuses to touch a file with changes that git doesn't have yet, unless you add `--allow-dirty`. It leaves out tests, and never follows a link.

`rattle-guard fix . --contracts > contracts.patch` saves the patch for `git apply`. Where a file has hidden characters, the patch shows them as `\u{..}` and git can't apply that part; `--exact` keeps them as they are, so don't print that one to a terminal or a log. `--strict` exits with 1 if there is anything to fix.

Of 243 public projects, it had something to write in 37, and 163 changes in all. Where there was a contract before, AnTT proved for 100 of 101 that the new contract says all that the old one did. It found no proof for the last, where the old clause is still there.

## Repair weak contracts in one go

```sh
rattle-guard repair . --function larger
```

For each weak contract that it can work out, this shows wrong code that passes, a stronger `ensures` with the exact place to put it, what was checked of that, and lines for [the list of answers to refuse](#keep-a-fix-fixed). It writes nothing. `--format json` has the same for programs, and `--strict` exits 1 if there is any. Coding agents get it as the tool `repair`.

Each contract that it offers was tried first: one answer fits every input tried, and it lets nothing through that the old one refused. One that comes from the code says what the code does, right or wrong. So read it, and then have Rattle prove it.

`scan --format json` and `--format sarif` also have the exact edit for each finding that has one: the first and last line and column, counted in characters from 1, and the text to put there.

## Prove it for every input

`passes` tries small inputs, so it can only show that a contract is loose. `prove` turns contracts into claims about every input and gives them to AnTT, Rattle's own proof assistant:

<img src="../assets/prove.gif" alt="Two contracts are rewritten. AnTT proves that the new contract of larger says the same as the old one. For is_small it doesn't, and is_small(1) may now return false." width="820" />

It can prove that:

- no call has two right answers, so the contract leaves no room for a wrong one,
- a contract says nothing at all, or can't be met, and
- with `--diff`, a rewritten contract says the same as the old one, or more.

It covers contracts over whole numbers and booleans, which is a small part of most projects. In 14 public ones, that was 303 contracts, and AnTT proved 281 of them exact. Each proof rests on AnTT and on how rattle-guard reads the contract, and says nothing of the function's body.

`scan --prove` does the same for findings. AnTT proves what a finding says of a contract, and the report marks it, so that nobody has to take that on trust. It also finds what no rule sees, such as `ensures { (result ≡ true) ⊎ (result ≡ false) }`, and contracts that no answer meets, which is [RG040](rules.md#rg040). JSON has `"proved": true` for these, and `false` where AnTT found no proof or the contract can't be stated for it. In 924 public projects it proved 59 findings. It added 11 that no rule had, and 10 of those are in tests and examples that are wrong on purpose. The score counts what it adds, so compare scores only with or only without it.

It needs the `antt` program: run `cargo build --release` in the `antt` folder of a [Rattle](https://github.com/anthropics/rattle) checkout, then pass `--antt PATH` or set `ANTT`.

## Run the proofs

```sh
rattle-guard verify .                               # what it would run
rattle-guard verify . --run                         # run it
```

Rattle and AnTT check the project's proofs with Bazel. `verify` makes sure that the build skipped none, and says of each function whether it is proved and whether its contract leaves one answer. `--receipt FILE` writes down what was proved, by which compiler and for which files. [Its own page](verify.md) has an example, what it checks, and when it is safe to run.

## Which commit weakened a contract

`history` goes through the commits, compares each contract with the version before it, and lists the commits that made one promise less or turned off a proof:

```text
9f1c2ab034  2026-12-20  Sam
  make it build
    RG015  src/lib.rt
      Public function `larger` dropped `ensures` conjunct(s): `result ≡ max x y`. It is still so today.
```

It says if the promise is back today. `--function larger` asks about one function, `--since v1.0` starts after a tag, and `--strict` exits with 1 if a promise is still gone. Rewrites that it can't judge are left out, unless you add `--all`. It needs the whole history, so clone without `--depth`.

Weaker can be right, as when a promise was wrong. This says where to look.

## Keep a fix fixed

You made a contract stronger. A month later somebody loosens it, and every proof is still green. This keeps the wrong answers that it refuses today:

```sh
rattle-guard refuse . --diff main                              # what the change you just made closed
rattle-guard refuse . --function larger                        # a few for one function
rattle-guard refuse . --answer "larger(1, 2) = 1"              # one of your own
```

They go into `rattle-guard.refused`, one on a line, and you can write more by hand:

```text
src/lib.rt: larger(1, 2) = 1
```

Commit it. From then on each scan asks the contracts again, and [`RG067`](rules.md#rg067) reports one that lets an answer through. A pull request that takes lines off the list is told of it ([`RG029`](rules.md#rg029)). `--dry-run` only shows them.

An answer that passes today can't go on the list, since it would start out red. It works for the contracts that `passes` can work out: whole numbers, booleans, options and lists of numbers.

## What your crates trust

Rattle won't let a proved crate depend on an unproved one. But a crate below yours can still leave a module out of its proof, state an axiom, or take foreign code at its word. `deps` finds those and shows the way there:

```text
//tls/ffi:cascabel_tls_ffi takes foreign code at its word
  RG004  tls/ffi/src/lib.rt:23
  4 crates rest on it, as in //tls/client:cascabel_tls_client → //tls:cascabel_tls → //tls/ffi:cascabel_tls_ffi
```

It also lists the modules from outside your folder, and says which of them aren't fixed to a version. Add `--outside` to look inside those too: local paths, and what Bazel has fetched. A crate that uses Rattle's own `std` rests on it and on `alloc`, and both leave a few modules unproved. With `--strict`, it fails if there is anything to trust.

`--map trust.html` draws it all as one page, with each crate above the ones that it uses. Pick a crate to see what it rests on, and what rests on it:

<img src="../assets/map.png" alt="A map of 15 crates in rows, with the program server picked. Orange dashed lines lead from it to disk and tls, which have a red frame since they take something on trust." width="820" />

### What a change adds

```sh
rattle-guard deps . --diff origin/main             # --strict exits 1 if a crate trusts something new
```

It shows only what your crates trust now and didn't before: an axiom, a skipped proof, foreign code, or a module from outside with another source. For each one it names the crates that rest on it, so a small change in one crate shows what it reaches. What only moved is no news.

### As a bill of materials

```sh
rattle-guard deps . --format cyclonedx > proofs.cdx.json
```

This is a [CycloneDX](https://cyclonedx.org) 1.6 file, which tools that collect dependencies can read. Each crate has what it trusts without proof, with the place in the code: skipped proofs, axioms and foreign functions. Each module from outside says whether its content is fixed. It has no date and no random number, so the same code gives the same file. It goes by the text of the files, and doesn't say that anything is proved.

### Who checks the proofs

A verdict is worth as much as the compiler that gave it. So a scan also reads `MODULE.bazel`, `.bazelrc`, `.bazelversion`, `.bazeliskrc`, `.gitmodules` and `tools/bazel`, and says when Rattle or Bazel comes from a fork, has a patch or has no fixed version ([`RG045`](rules.md#rg045)), and when proofs come from a shared cache ([`RG046`](rules.md#rg046)). With `--diff`, it names each Bazel module and each C or Rust library that a change adds ([`RG048`](rules.md#rg048)), and each function that `specs/Allows.antt` lets do more ([`RG047`](rules.md#rg047)).

<img src="../assets/compiler.gif" alt="A change moves the Rattle compiler to a copy on another account, and a scan of the change reports it as high." width="820" />

## Proof facts on one card

```sh
rattle-guard label .                              # as text
rattle-guard label . --svg > proof-facts.svg      # as a picture for a README or a release
rattle-guard label . --svg --name "My library"    # with a name of your own
rattle-guard label . --receipt proof.json         # with what `verify` proved
```

It counts public functions, contracts, axioms, foreign functions, `unsafe` blocks, unfinished proofs and targets without proofs, and says which Rattle the project asks for. What a reader has to take on trust is in red. It is a count of what the files say, on the day that you make it. With `--receipt FILE` it also shows what [`verify`](verify.md) proved. Otherwise it proves nothing, and says so on the card.

<img src="../assets/proof-facts.png" alt="The cards of two example crates, one with nothing taken on trust and one with axioms, unfinished proofs and targets without proofs." width="620" />

[The website](https://proofgap.github.io/rattle-guard/?tab=auditor) makes one too: check a repository, then press **Proof Facts**.

## Mistakes that your build accepts

`mutate` makes one small mistake at a time, such as `<` for `<=`, and runs your own build on each. If the proofs still pass, either no contract rules that mistake out, or it makes no difference:

```sh
rattle-guard mutate . --only src/lib.rt --max 20 -- bazel build //:my_crate
```

It works in a copy next to your project and removes it at the end. This is the one command that runs your code's build, so use it only on code that you trust.

## Your own rules

Write what your team agreed on into `rattle-guard.toml`:

```toml
[[rule]]
id = "TEAM-1"
message = "Use the checked reader here."
severity = "high"
files = ["crates/crypto/"]
forbid = [".unwrap()", "get_unchecked*("]

[[rule]]
id = "TEAM-2"
message = "Money needs a full contract."
files = ["crates/billing/"]
require = ["ensures", "total", "result"]
min_strength = 90
```

| Key | What it does |
| :--- | :--- |
| `id` | Capitals, digits and `-`. It can't start with `RG` |
| `forbid` | Text that mustn't be there. A word has to match as a whole, and `*` is any text on the line. Comments and strings don't count |
| `in` | Where to look for it: `code` (the default), `contracts`, `proofs` or `builds` |
| `require` | What each public function must have: `ensures`, `requires`, `always`, `total`, `never_panics`, or `result` for a clause about its result. `safety` wants a `SAFETY:` comment at each `unsafe` |
| `functions` | Only functions of these names, where `*` is any text, as in `verify_*`. It is for `require` and `min_strength` |
| `except` | Files and folders in `files` to leave out |
| `min_strength` | The least that a contract must refuse, as [`strength`](#how-strong-each-contract-is) counts it |
| `files` | Only these files and folders. All, if you leave it out |
| `severity` | `medium`, if you leave it out |

They work with `--fail-on`, `--strict`, baselines, `--diff` and every report. They never change the score, which has to mean the same for every project, and the website doesn't check them.

## Approve the contracts that you have read

A proof covers the code, and someone still has to read the contracts. This writes down that you have:

```sh
rattle-guard review .                              # what to read
rattle-guard review . --approve                    # all of it is fine
rattle-guard review . --approve --function larger  # only this one
```

It saves a SHA-256 of each contract in `rattle-guard.reviewed`, with its types and every definition and constant that it cites, however deep. Commit that file. From then on, [`RG041`](rules.md#rg041) reports a contract that is new, or that says something else than when you read it.

**Keep the approvals for people.** An agent that can edit the file could approve its own work. On GitHub, put `rattle-guard.reviewed @your-name` in `CODEOWNERS` and require a review from code owners. [The hook](#stop-an-agent-that-weakens-a-contract) also makes Claude Code ask you first.

## Lock the contracts that only a person may change

An agent may write the code and the proofs. What they have to prove is for a person to decide. In `rattle-guard.toml`:

```toml
locked = ["crates/crypto/", "crates/billing/specs/", "BUILD.bazel"]
```

- **While an agent works,** [the hook](#stop-an-agent-that-weakens-a-contract) stops an edit to a contract in these places, also one that makes it stronger. It is told to put it back and to tell you what it would write.
- **On a pull request,** `scan --diff` reports the change as [`RG068`](rules.md#rg068), so that a person looks.

An entry can be a pattern: `*` is anything in one name, and `**` is any folders. `rattle-guard doctor` says if one fits no file. In a `.rt` file this holds the contract, the types and `#[total]`, with the constants and types of that file that its contracts use. What they use from another file isn't held, unless you lock that too. The body, comments and new functions stay free. In `specs/` it holds the definitions, and proofs elsewhere stay free. A build file is held as a whole. To change a locked contract, a person makes the change and merges it.

The list as it was before the change counts too, so no change can unlock a file for itself. An agent can still write to files through a shell, where the hook sees it only at the end. On GitHub, [`CODEOWNERS`](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/about-code-owners) with required reviews is what really holds. `rattle-guard doctor` says if it leaves out your settings or your workflows.

## In your editor

See what each contract lets through as you type, and findings where they are:

<img src="../assets/vscode.gif" alt="In VS Code, the line above larger says that larger(1, 2) may return 1, 2, 3 … 255. A quick fix writes the full contract, and then one answer fits each input tried." width="820" />

In VS Code, the side panel sums up the whole folder: its score, its findings, and each contract by how much it refuses, weakest first.

<img src="../assets/panel.png" alt="The Rattle Guard panel in VS Code. Findings are grouped by how serious they are. Contracts are listed with what they refuse, such as larger, refuses 30%." width="820" />

Point at a contract to read it in plain words. Quick fixes write a stronger contract, or correct a slip such as `Nome` for `None`. In VS Code, two commands run `prove` and `mutate` for you.

**VS Code**: install [Rattle Guard](https://marketplace.visualstudio.com/items?itemName=krshs90.rattle-guard) from the Marketplace, or run `code --install-extension krshs90.rattle-guard`. For editors built on it, such as Cursor and Windsurf, download the `.vsix` from the [latest release](https://github.com/ProofGap/rattle-guard/releases/latest), and choose **Install from VSIX** in the Extensions panel.

**Neovim** and **Emacs** have a plugin, which also lists the findings of a whole project. **JetBrains IDEs, Sublime Text, Helix, Zed** and any other editor that speaks the Language Server Protocol use `rattle-guard lsp`. [docs/editors.md](editors.md) has the plugins and the settings to copy.

Nothing runs or changes until you pick a fix or one of those two commands.

## For coding agents

An agent can make a build pass by weakening the contract. `rattle-guard mcp` gives it these checks as tools, over the [Model Context Protocol](https://modelcontextprotocol.io). They only read, and only inside the project.

In Claude Code, the plugin has the tools and a skill that says when to use them. Install `rattle-guard` itself first:

```text
/plugin install rattle-guard --marketplace ProofGap/rattle-guard
```

For another MCP client, add this to its settings:

```json
{ "mcpServers": { "rattle-guard": { "command": "rattle-guard", "args": ["mcp", "."] } } }
```

### Stop an agent that weakens a contract

The plugin for Claude Code also has hooks (for others, see [Codex and Gemini](#codex-and-gemini)), which run `rattle-guard hook`:

- **After each edit,** also one by a command such as `sed -i`, it compares the file with the commit that the session began at. If a contract promises less, a proof was turned off or an axiom came in, the agent hears which one, and is told to put it back or to tell you.
- **With [`locked`](#lock-the-contracts-that-only-a-person-may-change)** in your settings, it stops any edit to those contracts, better or worse.
- **Before it says that it's done,** it looks at all that changed since the session began, committed or not. The agent is stopped once for this, and not again and again.
- **Before it edits** `rattle-guard.toml`, a baseline or the list of approved contracts, runs `review --approve`, or writes a comment that [allows a finding](#allow-a-finding-with-a-reason), you are asked.

<img src="../assets/guard.gif" alt="An agent changes the contract of larger, and hears that it no longer says what result equals, and to put it back. Later, rattle-guard history finds the commit." width="820" />

It only speaks up about what is surely weaker. It changes none of your files, and keeps one of its own in `.git` with the commit that each session began at. An agent can still leave the change and tell you why, since a promise can be wrong, and one that sets out to can get around a hook. So keep the check on your pull requests too.

Without the plugin, copy the `hooks` part of [`hooks/hooks.json`](../hooks/hooks.json) into `.claude/settings.json`.

How often do agents do this? [The benchmark](../bench) is ready to find out, and needs someone with an account to run it.

Its name in the MCP Registry is `mcp-name: io.github.ProofGap/rattle-guard`

### Codex and Gemini

They run the same hook. For Codex, put this into `.codex/hooks.json`, and look at it once with `/hooks`:

```json
{ "hooks": {
  "PreToolUse":  [{ "matcher": "Edit|Write|Bash", "hooks": [{ "type": "command", "command": "rattle-guard hook", "timeout": 20 }] }],
  "PostToolUse": [{ "matcher": "Edit|Write|Bash", "hooks": [{ "type": "command", "command": "rattle-guard hook", "timeout": 30 }] }],
  "Stop":        [{ "hooks": [{ "type": "command", "command": "rattle-guard hook", "timeout": 60 }] }]
} }
```

For Gemini CLI, put this into `.gemini/settings.json`. It counts in milliseconds:

```json
{ "hooks": {
  "BeforeTool": [{ "hooks": [{ "type": "command", "command": "rattle-guard hook", "timeout": 20000 }] }],
  "AfterTool":  [{ "hooks": [{ "type": "command", "command": "rattle-guard hook", "timeout": 30000 }] }],
  "AfterAgent": [{ "hooks": [{ "type": "command", "command": "rattle-guard hook", "timeout": 60000 }] }]
} }
```

Neither lets a hook ask you, so where Claude Code would ask, these two are told no, and to show you what they wanted to write. We built this from their documentation and test it with the messages that it describes. We haven't tried it inside of either yet, so [tell us](https://github.com/ProofGap/rattle-guard/issues/new/choose) if something is off.

Any other agent can run `rattle-guard scan . --diff HEAD --new-only --fail-on medium` before it says that it's done.

## Judge code that strangers send

For a site or a package registry that takes uploads, and has to decide by itself:

```sh
rattle-guard registry ./upload --seconds 30
```

It prints one line of JSON, and nothing else:

```json
{"tool":"rattle-guard","version":"0.16.0","decision":"block","reasons":[{"rule":"RG003","severity":"critical","confidence":"sure","file":"BUILD.bazel","line":9,"message":"…"}],"more_reasons":0,"score":49,"covered_pct":100,"findings":{"critical":1,"high":0,"medium":2,"low":4,"info":0},"files":12,"bytes":20480,"files_sha256":"…","in_tests":0,"settings_set_aside":[],"seconds":0.02,"means":"…"}
```

| `decision` | When | Exit code |
| :--- | :--- | ---: |
| `pass` | Nothing below | 0 |
| `review` | A finding of high, foreign code, a file that couldn't be read, nothing to judge, or no answer in time | 1 |
| `block` | A Critical finding, such as a skipped proof or a contract that any code meets, unless it's only foreign code or its rule is [a guess](#how-sure-a-finding-is) | 1 |

- **The sender has no say.** It sets aside their `rattle-guard.toml`, their list of approved contracts and [comments that allow a finding](#allow-a-finding-with-a-reason), reads folders that look like build output, and runs no `git`. `settings_set_aside` names what was there.
- **There is always an answer.** Over 20,000 files, over 256 MB or over the time limit is `review`. Treat any other exit code, or no output, the same way.
- **`files_sha256` ties the verdict to the files.** It is the SHA-256 of a list with one line for each file, `HASH  PATH`, in the order of their paths.
- **`in_tests` counts what only tests have.** A folder called `tests` or `violations` counts as tests, and whoever sends code picks its names. If the number isn't 0, have a look.

On 1,238 public projects, 625 pass, 300 are for a person to look at, and 313 are blocked, 296 of those for a target that turns its proofs off. The slowest took 3.7 seconds.

**A pass is no proof.** This reads text. To know that the code is proved, build it with [`verify`](verify.md), and do that in a container, since a build runs what the sender wrote. Limit the memory there and here too, which a program can't do for itself.

## GitHub Action

`rattle-guard init` writes the workflow for you. To write it by hand:

```yaml
name: Rattle contracts
on: [push, pull_request]
permissions:
  contents: read
  pull-requests: write        # only for `comment` and `suggestions`
jobs:
  audit:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
        with:
          fetch-depth: 0
      - uses: ProofGap/rattle-guard@v0.16.0
        with:
          fail-on: "high"
          comment: "true"
          suggestions: "true"
```

On a pull request, it reports only what the change adds or weakens, so old problems don't bury new ones. That needs `fetch-depth: 0`. Without it, or with `changes-only: "false"`, it reports the whole project.

Findings show up on the changed lines and in the job's summary. With `comment`, the pull request also gets one comment with the wrong answers that it lets through, which each push updates. With `verify: "true"` as well, it says what Rattle proved, and names each function without a proof. If a change makes a crate trust something new, it names the other crates that now rest on it. It stays quiet if there is nothing to say. A pull request from a fork gets no comment, since GitHub gives it no right to write one. For [pre-commit](https://pre-commit.com), use this repo with the hook `rattle-guard`. For GitLab and other services, see [their settings](ci.md).

With `suggestions`, it puts [the changes that `fix` would make](#have-it-write-the-change) on the lines of the pull request, each with GitHub's **Commit suggestion** button. Only for lines that the pull request adds, at most ten at a time, and each only once. A contract that comes from the code says so, since it says what the code does, right or wrong. Rattle has to prove it after you take it.

## A badge with your score

[The website makes one](https://proofgap.github.io/rattle-guard/#badge) for a public repository, and gives you the text to paste. A click on the badge runs the check again in the reader's browser, so nobody has to take the score on trust.

- **Every change is checked.** `rattle-guard init --badge` sets up the check of each pull request and adds this one. It is the easiest, and starts out green, since only new findings fail.
- **One that stays up to date with your score.** Set `badge: "true"` on the Action, in a job for pushes with `contents: write`. After each push to the default branch, it saves the score as one small file on a branch of its own, `rattle-guard-badge`, and the badge reads that. It never touches your code, and a problem with the badge doesn't fail the job. The score is of the whole repository, and findings in your baseline count too.
- **The score of one day.** `rattle-guard badge .` prints it, with its date, since it doesn't change when your code does.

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
      - uses: ProofGap/rattle-guard@v0.16.0
        with:
          badge: "true"
          min-score: "0"
          fail-on: "none"
```

The badge has both numbers, such as `92/100 (A), 64% covered`. The score is what rattle-guard found, and not a proof that the contracts are right.

### Can a badge be faked?

Yes. It's a picture in a README, so anyone can write one by hand, or keep an old one. Nothing that runs in their own repository can stop that. So don't go by the picture:

- **Click it.** That checks the code as it is now, on [the website](https://proofgap.github.io/rattle-guard/). If the badge in the README says something else, the report says so at the top.
- **See what was left out.** A project can leave out files and turn off rules in its `rattle-guard.toml`. The badge that the Action keeps says so, and so does the report.
- **Check that the link is right.** It should lead to `proofgap.github.io/rattle-guard` with the name of the repository that you're looking at.
- **Or run it yourself:** `rattle-guard scan .` in a copy of the code.

## What stays the same between versions

Until 1.0, a new version can change things, and [the changelog](https://github.com/ProofGap/rattle-guard/blob/main/CHANGELOG.md) says so. These we keep:

- **The number of a rule** never means something else, and is never used again.
- **Exit codes:** 0 passed, 1 a gate failed, 2 couldn't run.
- **JSON:** fields are added, and not renamed or taken out, unless a new minor version says so under "Changed".
- **What a finding says** can change in any version. Go by its rule, file and line, and not by its text. A baseline holds a hash of the text, so write it again after an update.

A new rule can find something in code that passed before. In CI, name the version that you want, as in `@v0.16.0`, and update when you have time to look.

## Written in Rattle too

The tool is Rust, so Rattle can't prove it. Its scoring rule is also written in Rattle, in [`proved/score`](../proved), with proofs that:

- a critical finding always keeps the score at 49 or below,
- more findings never raise a score, and
- the program makes no system calls, doesn't panic, and exits with the score it promises.

A test compares that code with the Rust scoring. The [Prove workflow](../.github/workflows/prove.yml) checks the proofs with Rattle, and [`proved/README.md`](../proved/README.md) says what they don't cover.

