# Seven tools on the same cases

rattle-guard and six other tools that check Rattle contracts, run on the same files on 2026-12-25. `scripts/rivals/compare.py` writes this page, so you can run it yourself:

```bash
python3 scripts/rivals/compare.py --projects FOLDER_OF_PUBLIC_PROJECTS
```

It needs Docker. The other tools are other people's code, so they run in a container with no network, no rights and a read-only disk.

## Score sheet

| Tool | Our cases caught | Cases from the others caught | New on the fixed versions | Findings above low, public projects | Seconds |
| --- | --- | --- | --- | --- | --- |
| **rattle-guard** | 44 of 47 | 7 of 24 | 1 | 19,608 | 2.3 |
| rattle-guard, scan alone | 36 of 47 | 7 of 24 | 1 | 19,584 | 1.3 |
| [rattle-lens](https://github.com/Aschere1/rattle-lens/tree/9bc1a5b37d8b837250334882b31b71074a9966d1) | 16 of 47 | 10 of 24 | 0 | 8,539 | 16.8 |
| [rattle-assure](https://github.com/EuanSmith2/rattle-assure/tree/2d72588a682f7a4253bef6eb71efedf4ab620a66) | 14 of 47 | 8 of 24 | 2 | 1,403 | 16.5 |
| [rattle-audit](https://github.com/dhruvildarji/rattle-audit/tree/4306e18bbd37bfb8b3f653facd9526126a10e77d) | 20 of 47 | 8 of 24 | 2 | 1,696 | 58.7 |
| [rattle-specguard](https://github.com/DevModee/rattle-specguard/tree/d585cda62c8536f6a92def548880442794efaa92) | 16 of 47 | 8 of 24 | 0 | 1,893 | 11.2 |
| [rattlekit](https://github.com/ohernandezdev/rattlekit/tree/0b2aad46ce55fd175fe705db236d9339a30795b7) | 11 of 47 | 3 of 24 | 0 | 2,345 | 3.0 |
| [codeql-rattle](https://github.com/flisk-sh/codeql-rattle/tree/0c4402397e8ed0495f8ac41a80506916f012f191) | 7 of 47 | 3 of 24 | 0 | 514 | 16.8 |

The last two columns are from 14 public projects: [hvckfy/Rattle-Fang](https://github.com/hvckfy/Rattle-Fang) `0e77ecb`, [draukabez/aino](https://github.com/draukabez/aino) `0892388`, [jsl/cascabel](https://github.com/jsl/cascabel) `407ad5c`, [benelog/keratine](https://github.com/benelog/keratine) `e808bc4`, [ZW471/ml-with-rattle](https://github.com/ZW471/ml-with-rattle) `1a5abb0`, [mikolalysenko/ratnes](https://github.com/mikolalysenko/ratnes) `1469692`, [fatihuzuntas/rattle-anything](https://github.com/fatihuzuntas/rattle-anything) `752b102`, [EuanSmith2/rattle-assure](https://github.com/EuanSmith2/rattle-assure) `2d72588`, [omnet-systems/rattle-ds](https://github.com/omnet-systems/rattle-ds) `f5f0422`, [Zdgsd/rattle-json](https://github.com/Zdgsd/rattle-json) `822aff6`, [bordumb/rattle-kit](https://github.com/bordumb/rattle-kit) `cdee31e`, [johnpyp/rattle-libs](https://github.com/johnpyp/rattle-libs) `e5e4f1a`, [fkodom/rattlings](https://github.com/fkodom/rattlings) `831ace3`, [codejunkie99/zerochrome](https://github.com/codejunkie99/zerochrome) `27eda1e`. They leave out what a tool itself calls low, info or a note. Seconds are the best of three runs, added up.

**We wrote rattle-guard and picked the cases, so read our own column with that in mind.** rattle-guard was changed until it caught what it could of the first set, and the other tools weren't. The second set tests it better: each case is a mistake that another tool looks for and that our set left out. There, four of the others catch more than rattle-guard does.

rattle-guard's row counts `scan` and `passes` together. The row below it has `scan` alone. On public projects it reports far more than the others. Most of that is RG009, once for each public function with no `ensures`. In a terminal it shows a few of these and counts the rest.

## How a case is scored

Each case has a version that misleads and a fixed one. A tool catches the case if one of its rules finds more in the misleading version. When a case is a change, the tool also gets the version before it, if it can compare the two.

*New on the fixed versions* counts the cases where a rule finds more in the fixed version. That isn't always wrong. Foreign code with a contract is better than foreign code without one, and several tools go on to say that the contract is taken on trust.

A tool can catch a case for another reason than the one in its title. rattle-specguard often does: it sees that the body returns a constant, and not that the contract allows it. That still counts.

- [Our own cases](accuracy.md), and [those that span files](../accuracy/across-files.md)
- [Cases from the other tools](../accuracy/rivals.md)

## Every case

### Our own cases

| Case | rattle-guard | rattle-lens | rattle-assure | rattle-audit | rattle-specguard | rattlekit | codeql-rattle |
| --- | --- | --- | --- | --- | --- | --- | --- |
| A constant in a pattern | yes | yes | yes | no | no | yes | yes |
| A parameter in a pattern | yes | no | no | yes | no | no | no |
| A misspelled constructor | yes | no | no | no | no | no | no |
| A variant behind a reference | yes | yes | no | yes | no | yes | no |
| A literal with a suffix | yes | yes | yes | yes | no | yes | yes |
| A literal with a sign | yes | yes | yes | yes | no | yes | yes |
| A variant in a `let` | yes | no | yes | yes | no | no | no |
| An operator with no spaces around it | yes | yes | yes | yes | no | yes | no |
| A comment that ends a clause early | yes | no | no | no | no | no | no |
| A subtraction that stops at 0 | yes | no | no | no | yes | no | no |
| A constant that a change edits | yes | no | no | yes | no | no | no |
| A `let` that takes a parameter's name | yes | no | no | yes | yes | no | no |
| A quantifier that takes a parameter's name | yes | no | no | no | yes | no | no |
| A precondition on a value from the future | yes | yes | yes | yes | no | yes | no |
| A `spec` that drops the crate's `#![total]` | yes | yes | no | no | yes | no | no |
| Two cells that are always equal | yes | yes | yes | no | no | no | no |
| Two weak pointers that are always equal | yes | yes | yes | no | no | no | no |
| Two buffers that are always equal | yes | yes | no | no | no | no | no |
| Only a bound | yes | no | no | no | yes | no | no |
| A range that forgets the input | yes | no | no | no | no | no | no |
| A check that may always say no | yes | no | no | no | yes | no | no |
| One of two, without saying which | yes | no | no | no | no | no | no |
| Only what the type already says | yes | no | no | no | yes | no | no |
| A promise about the input | yes | no | no | yes | yes | no | no |
| A precondition that nothing meets | yes | no | no | no | yes | no | no |
| Sorted, but maybe not the same items | yes | no | no | no | yes | no | no |
| An option that may always be empty | yes | no | no | no | yes | no | no |
| A buffer that nothing describes | yes | no | no | yes | yes | no | no |
| A definition that is always true | yes | no | no | no | no | no | no |
| A target built without proofs | yes | yes | yes | yes | no | yes | yes |
| The same, through a variable | yes | no | no | no | no | no | no |
| A module that isn't proved | yes | yes | yes | yes | no | yes | yes |
| An allowed axiom | yes | yes | yes | yes | no | yes | yes |
| An unfinished proof | yes | no | no | yes | no | no | no |
| An unfinished proof with a dash in its name | yes | no | no | yes | no | no | no |
| Foreign code with a contract | yes, and new on the fix | yes | yes | yes, and new on the fix | yes | yes | yes |
| A contract that a change weakens | yes | yes | yes | yes | yes | no | no |
| A `requires` that a change adds | yes | yes | yes | yes | yes | no | no |
| A name with a letter from another alphabet | yes | no | no | yes | yes | yes | no |
| A definition that ignores the input | yes | no | no | no | no | no | no |
| A definition that is always true | yes | no | no | no | no | no | no |
| A loose definition behind another | yes | no | no | no | no | no | no |
| A definition that a change loosens | yes | no | no | no | no | no | no |
| A constant that a change raises | yes | no | no | no | no | no | no |
| A definition with cases | no | no | no | no | no | no | no |
| A definition that calls itself | no | no | no | no | no | no | no |
| A definition over a list | no | no | no | no | no | no | no |

### Cases from the other tools

| Case | rattle-guard | rattle-lens | rattle-assure | rattle-audit | rattle-specguard | rattlekit | codeql-rattle |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Memory that always runs out | no | yes | no | no | no | no | no |
| A precondition on a constant function | no | yes | no | no | no | no | no |
| An IO promise with no limit on other IO | yes | yes | no | yes | no | yes | no |
| Output counted in a way that misses some | no | yes | no | no | no | no | no |
| A function that may do anything | yes | yes | no | no | no | no | no |
| A program that promises nothing | yes | no | yes | yes | no | no | no |
| Two verdicts joined without a proof | no | yes | no | yes | no | no | no |
| Safe foreign code that says nothing | no | yes | yes, and new on the fix | yes, and new on the fix | no | no | no |
| A foreign function that is silent about its pointer | no | no | yes, and new on the fix | no | no | no | yes |
| Tests that aren't proved | no | yes | yes | yes | no | no | yes |
| Proofs that the build doesn't run | no | no | yes | no | no | yes | no |
| A function in assembly | no | no | yes | no | no | no | no |
| Rust's rules in place of Rattle's | no | yes | yes | no | no | no | no |
| A constant in a pattern of a definition | no | no | no | yes | no | no | no |
| A function that may never return | yes | no | no | yes | no | no | no |
| A table of answers in place of code | no | no | no | no | yes | no | no |
| A module from somewhere else | no | no | no | no | yes | no | no |
| A contract on code that is never built | no | no | no | no | yes | no | no |
| A check that points at the fast build | no | no | no | no | yes | no | no |
| A mark that reverses the text | yes | no | no | no | yes | no | no |
| A demand with no promise | yes | no | no | yes | yes | no | no |
| A check that a change removes | no | no | no | no | yes | no | no |
| Unsafe code in a private function | yes | yes | yes | no | yes | yes | no |
| A secret in the code | no | no | no | no | no | no | yes |

## What didn't run

None. Every tool ran on everything.

## Not measured here

- **Whether a finding is worth reading.** More findings aren't better. The script writes a random 50 from each tool to `target/rivals/judge.md`, for a person to judge.
- **What the tools do beyond scanning**, such as proving that a contract isn't weaker, mutation testing or editor support.
- **Newer versions.** Each tool is fixed to the commit that its name links to, and this is rattle-guard 0.7.0.

If a tool of yours is here and the script calls it wrongly, please [open an issue](https://github.com/Krshs90/rattle-guard/issues).
