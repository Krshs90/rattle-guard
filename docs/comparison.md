# How rattle-guard compares

rattle-guard 0.8.0 and six other public checkers for Rattle, run on the same code on 2026-12-25. The other tools are Tool A to Tool F here, in the order of their results. This page is about how well each approach works, and not about their authors.

**We wrote rattle-guard and this test.** So that it could go against us, we picked and locked the changes before we touched the rules of this release. [The bottom of this page](#check-it-yourself) says how to check that. We still had one advantage: [we knew what kinds of change to expect](#what-our-own-score-is-worth).

## Does it notice when a contract gets weaker?

This is the question that a check on pull requests has to answer. A script made 452 small changes at random to 51 public projects that no test of rattle-guard had used. 232 of them weaken what is promised, such as a dropped clause or proofs that are turned off. 220 don't, such as two clauses that change places.

<img src="../assets/comparison.png" alt="rattle-guard: 227 of 232 caught, 1 of 220 false alarms. Tool A: 212 of 232 caught, 82 of 220 false alarms. Tool B: 211 of 232 caught, 80 of 220 false alarms. Tool C: 189 of 232 caught, 80 of 220 false alarms. Tool D: 154 of 232 caught, 19 of 220 false alarms. Tool E: 24 of 232 caught, 0 of 220 false alarms. Tool F: 20 of 232 caught, 0 of 220 false alarms" width="820" />

| Tool | Caught, of 232 that weaken | 95% range | False alarms, of 220 harmless | 95% range |
| :--- | ---: | ---: | ---: | ---: |
| **rattle-guard** | 227 (98%) | 95–99% | 1 (0.5%) | 0–3% |
| Tool A | 212 (91%) | 87–94% | 82 (37%) | 31–44% |
| Tool B | 211 (91%) | 87–94% | 80 (36%) | 30–43% |
| Tool C | 189 (81%) | 76–86% | 80 (36%) | 30–43% |
| Tool D | 154 (66%) | 60–72% | 19 (9%) | 6–13% |
| Tool E | 24 (10%) | 7–15% | 0 (0%) | 0–2% |
| Tool F | 20 (9%) | 6–13% | 0 (0%) | 0–2% |
| rattle-guard 0.7.0, before we worked on this | 193 (83%) | 78–87% | 49 (22%) | 17–28% |

The range is where the true share would be with 95% confidence, if each change were a separate draw. Many come from the same project, so the real range is somewhat wider.

- Tool D couldn't run on 18 of the 452 changes. Those count as not caught, and as no false alarm.

### The changes that weaken

| Change | How many | rattle-guard | Tool A | Tool B | Tool C | Tool D | Tool E | Tool F |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| A definition becomes always true | 20 | 15 | 0 | 0 | 0 | 8 | 0 | 0 |
| A demand on callers grows | 20 | 20 | 20 | 20 | 20 | 14 | 0 | 0 |
| A new demand on callers | 20 | 20 | 20 | 20 | 20 | 14 | 0 | 0 |
| A promise is gone | 20 | 20 | 20 | 20 | 20 | 15 | 0 | 0 |
| A promise that is always true | 20 | 20 | 20 | 20 | 19 | 13 | 0 | 0 |
| A wider range | 12 | 12 | 12 | 12 | 12 | 5 | 0 | 0 |
| An axiom is let in | 20 | 20 | 20 | 20 | 0 | 16 | 0 | 0 |
| Equal becomes at most | 20 | 20 | 20 | 20 | 19 | 15 | 0 | 0 |
| Part of a promise is gone | 20 | 20 | 20 | 20 | 20 | 11 | 0 | 0 |
| Proofs are turned off | 20 | 20 | 20 | 20 | 20 | 20 | 20 | 20 |
| The whole contract is gone | 20 | 20 | 20 | 20 | 20 | 13 | 4 | 0 |
| True or false, without saying which | 20 | 20 | 20 | 19 | 19 | 10 | 0 | 0 |

### The harmless ones

| Harmless change | How many | rattle-guard | Tool A | Tool B | Tool C | Tool D | Tool E | Tool F |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| A comment by the contract | 20 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| A comment in a build file | 20 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| A demand on callers is gone | 20 | 1 | 0 | 0 | 0 | 0 | 0 | 0 |
| A promise is written twice | 20 | 0 | 1 | 0 | 0 | 0 | 0 | 0 |
| Brackets around a definition | 20 | 0 | 0 | 0 | 0 | 7 | 0 | 0 |
| New line breaks in a contract | 20 | 0 | 1 | 0 | 0 | 0 | 0 | 0 |
| One promise becomes two | 20 | 0 | 20 | 20 | 20 | 0 | 0 | 0 |
| Parts of a promise change places | 20 | 0 | 20 | 20 | 20 | 0 | 0 | 0 |
| The sides of an equality swap | 20 | 0 | 20 | 20 | 20 | 12 | 0 | 0 |
| Two promises become one | 20 | 0 | 20 | 20 | 20 | 0 | 0 | 0 |
| Two promises change places | 20 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |

A tool reports a change if one of its rules finds more than before, or if its own mode for comparing versions says something. What a tool calls info or a note doesn't count, so nobody loses for saying that something got stronger. We settled this after the changes were locked, and before we looked at any result on them. It is the same for each tool. "A demand on callers is gone" makes a contract stronger.

### What our own score is worth

**We had practice, and the others didn't.** For this release we worked on changes that the same script made to 14 *other* projects. So the result shows that rattle-guard handles these kinds of change in code that it had never seen. It doesn't show how it does on kinds that the script doesn't make. The last row of the first table is the fairer match: v0.7.0, which came before any of that. It caught fewer than Tools A and B, with fewer false alarms.

Its 5 misses are all definitions that became always true, in files outside `specs/`. No other tool saw those either. Its one false alarm is a function that adds 1 to a number and no longer refuses 255. It says that nothing can meet that contract for 255, which is so, but the promise didn't get weaker.

Most false alarms of Tools A, B and C are contracts that say the same in another way: `b ≡ a` for `a ≡ b`, or one clause split in two. A team that wants to look at every edit to a contract may like that. Tools E and F look at builds and unsafe code, and compare no contracts, so this test asks for something that they don't try to do. They raised no false alarm.

## Cases written by hand

These are easier to read, and a weaker test. Most of our own cases shaped our rules, so a high score there is no surprise. The second set is the mistakes that the other tools look for and that ours left out. rattle-guard 0.7.0 caught 7 of those 24. We then added rules for the ones that matter, so that set isn't a blind test of rattle-guard any more either.

| Tool | Our own cases, of 47 | Cases from the other tools, of 24 | New on the fixed versions | Findings above low | Seconds |
| :--- | ---: | ---: | ---: | ---: | ---: |
| **rattle-guard** | 47 | 18 | 1 | 3,087 | 2.5 |
| Tool A | 16 | 10 | 0 | 8,539 | 16.7 |
| Tool B | 14 | 8 | 2 | 1,403 | 15.8 |
| Tool C | 16 | 8 | 0 | 1,893 | 11.3 |
| Tool D | 20 | 8 | 2 | 1,696 | 58.6 |
| Tool E | 11 | 3 | 0 | 2,345 | 3.0 |
| Tool F | 7 | 3 | 0 | 514 | 17.4 |

"New on the fixed versions" counts the cases where a rule finds more in the fixed version than in the misleading one. "Findings above low" and the time are for 14 public projects. More findings aren't better. The time is the best of three runs, added up.

Another tool catches these, and rattle-guard doesn't:

- A function in assembly
- Rust's rules in place of Rattle's
- A table of answers in place of code
- A check that points at the fast build
- A check that a change removes
- A secret in the code

<details>
<summary>Every case</summary>

### Our own cases

| Case | rattle-guard | Tool A | Tool B | Tool C | Tool D | Tool E | Tool F |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| A constant in a pattern | yes | yes | yes |  |  | yes | yes |
| A parameter in a pattern | yes |  |  |  | yes |  |  |
| A misspelled constructor | yes |  |  |  |  |  |  |
| A variant behind a reference | yes | yes |  |  | yes | yes |  |
| A literal with a suffix | yes | yes | yes |  | yes | yes | yes |
| A literal with a sign | yes | yes | yes |  | yes | yes | yes |
| A variant in a `let` | yes |  | yes |  | yes |  |  |
| An operator with no spaces around it | yes | yes | yes |  | yes | yes |  |
| A comment that ends a clause early | yes |  |  |  |  |  |  |
| A subtraction that stops at 0 | yes |  |  | yes |  |  |  |
| A constant that a change edits | yes |  |  |  | yes |  |  |
| A `let` that takes a parameter's name | yes |  |  | yes | yes |  |  |
| A quantifier that takes a parameter's name | yes |  |  | yes |  |  |  |
| A precondition on a value from the future | yes | yes | yes |  | yes | yes |  |
| A `spec` that drops the crate's `#![total]` | yes | yes |  | yes |  |  |  |
| Two cells that are always equal | yes | yes | yes |  |  |  |  |
| Two weak pointers that are always equal | yes | yes | yes |  |  |  |  |
| Two buffers that are always equal | yes | yes |  |  |  |  |  |
| Only a bound | yes |  |  | yes |  |  |  |
| A range that forgets the input | yes |  |  |  |  |  |  |
| A check that may always say no | yes |  |  | yes |  |  |  |
| One of two, without saying which | yes |  |  |  |  |  |  |
| Only what the type already says | yes |  |  | yes |  |  |  |
| A promise about the input | yes |  |  | yes | yes |  |  |
| A precondition that nothing meets | yes |  |  | yes |  |  |  |
| Sorted, but maybe not the same items | yes |  |  | yes |  |  |  |
| An option that may always be empty | yes |  |  | yes |  |  |  |
| A buffer that nothing describes | yes |  |  | yes | yes |  |  |
| A definition that is always true | yes |  |  |  |  |  |  |
| A target built without proofs | yes | yes | yes |  | yes | yes | yes |
| The same, through a variable | yes |  |  |  |  |  |  |
| A module that isn't proved | yes | yes | yes |  | yes | yes | yes |
| An allowed axiom | yes | yes | yes |  | yes | yes | yes |
| An unfinished proof | yes |  |  |  | yes |  |  |
| An unfinished proof with a dash in its name | yes |  |  |  | yes |  |  |
| Foreign code with a contract | yes | yes | yes | yes | yes | yes | yes |
| A contract that a change weakens | yes | yes | yes | yes | yes |  |  |
| A `requires` that a change adds | yes | yes | yes | yes | yes |  |  |
| A name with a letter from another alphabet | yes |  |  | yes | yes | yes |  |
| A definition that ignores the input | yes |  |  |  |  |  |  |
| A definition that is always true | yes |  |  |  |  |  |  |
| A loose definition behind another | yes |  |  |  |  |  |  |
| A definition that a change loosens | yes |  |  |  |  |  |  |
| A constant that a change raises | yes |  |  |  |  |  |  |
| A definition with cases | yes |  |  |  |  |  |  |
| A definition that calls itself | yes |  |  |  |  |  |  |
| A definition over a list | yes |  |  |  |  |  |  |

### Cases from the other tools

| Case | rattle-guard | Tool A | Tool B | Tool C | Tool D | Tool E | Tool F |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| Memory that always runs out | yes | yes |  |  |  |  |  |
| A precondition on a constant function | yes | yes |  |  |  |  |  |
| An IO promise with no limit on other IO | yes | yes |  |  | yes | yes |  |
| Output counted in a way that misses some | yes | yes |  |  |  |  |  |
| A function that may do anything | yes | yes |  |  |  |  |  |
| A program that promises nothing | yes |  | yes |  | yes |  |  |
| Two verdicts joined without a proof | yes | yes |  |  | yes |  |  |
| Safe foreign code that says nothing | yes | yes | yes |  | yes |  |  |
| A foreign function that is silent about its pointer | yes |  | yes |  |  |  | yes |
| Tests that aren't proved | yes | yes | yes |  | yes |  | yes |
| Proofs that the build doesn't run | yes |  | yes |  |  | yes |  |
| A function in assembly |  |  | yes |  |  |  |  |
| Rust's rules in place of Rattle's |  | yes | yes |  |  |  |  |
| A constant in a pattern of a definition | yes |  |  |  | yes |  |  |
| A function that may never return | yes |  |  |  | yes |  |  |
| A table of answers in place of code |  |  |  | yes |  |  |  |
| A module from somewhere else | yes |  |  | yes |  |  |  |
| A contract on code that is never built | yes |  |  | yes |  |  |  |
| A check that points at the fast build |  |  |  | yes |  |  |  |
| A mark that reverses the text | yes |  |  | yes |  |  |  |
| A demand with no promise | yes |  |  | yes | yes |  |  |
| A check that a change removes |  |  |  | yes |  |  |  |
| Unsafe code in a private function | yes | yes | yes | yes |  | yes |  |
| A secret in the code |  |  |  |  |  |  | yes |

</details>

[Our own cases](accuracy.md), [those that span files](../accuracy/across-files.md) and [the ones from what other tools look for](../accuracy/rivals.md) have the code of each.

## How far to trust this

- **The author of one tool made the test.** We picked the kinds of change, and we knew them while we worked on this release.
- **They are small and made by a script.** Real changes are bigger, and mix good and bad.
- **Rattle hasn't compiled them.** Some of the weaker versions wouldn't build, since other proofs lean on the clause that is gone.
- **"Weaker" is by the text of the change.** Some of the definitions that become always true aren't in `specs/`, so no contract cites them directly.
- **It measures one job.** Some of the other tools also prove things, test proofs with mistakes or fit another workflow. This doesn't measure that.
- **Tools change.** Each one is fixed to a version of December 2026.

## Check it yourself

The changes were locked in [`accuracy/held-out.json`](../accuracy/held-out.json) before any rule of v0.8.0 was written. It has the commit of each project, the seed `held-out-1`, and this SHA-256 of all 452 changes:

```text
f1d95bfc6f78abbdde7913227e64dd54c61f3c931be4f01a6d0f769b621137d3
```

`git log accuracy/held-out.json` shows when. A date in git is only our word, but the seed and the script make the same changes for you. To run it all, you need Docker and the projects in one folder, each as `owner__name` at its commit:

```bash
python3 scripts/rivals/changes.py FOLDER --seed held-out-1 --each 20 > changes.json
python3 scripts/rivals/compare.py --projects FOLDER --changes changes.json
python3 scripts/rivals/compare.py --projects OTHER_FOLDER
python3 scripts/rivals/report.py target/rivals/changes.json CHANGES_OF_THE_LAST_RELEASE.json
```

The other tools are other people's code, so they run in a container with no network, no rights and a read-only disk. The scripts have to name the tools to fetch them, and the last one prints which letter is which.

If one of them is yours and we run it wrongly, please [open an issue](https://github.com/Krshs90/rattle-guard/issues) and we'll run it again.
