# From v0.1.1 to v0.13.0

Each release was built from its tag and run on the same cases and the same code. `scripts/compare_versions.py` writes this page.

## On changes that they had never seen

<img src="../assets/progress.png" alt="Weaker contracts caught of 602, and false alarms of 462, by release: v0.1.1 138 and 0, v0.2.0 320 and 218, v0.3.0 360 and 235, v0.4.0 517 and 134, v0.5.0 517 and 134, v0.6.0 518 and 134, v0.7.0 518 and 134, v0.8.0 578 and 58, v0.9.0 579 and 58, v0.10.0 579 and 58, v0.11.0 600 and 2, v0.12.0 600 and 2, v0.13.0 600 and 2." width="820" />

A script made 1,064 small changes to 191 public projects. 602 weaken a promise and 462 don't. No release up to v0.11.0 had seen these changes, and its rules were frozen before the first run. v0.12.0 and v0.13.0 came later, so for them this only shows that nothing got worse. [The comparison](comparison.md) says how they were made and what they don't cover.

| Release | Caught, of 602 | False alarms, of 462 |
| :--- | ---: | ---: |
| v0.1.1 | 138 (22.9%) | 0 (0.0%) |
| v0.2.0 | 320 (53.2%) | 218 (47.2%) |
| v0.3.0 | 360 (59.8%) | 235 (50.9%) |
| v0.4.0 | 517 (85.9%) | 134 (29.0%) |
| v0.5.0 | 517 (85.9%) | 134 (29.0%) |
| v0.6.0 | 518 (86.0%) | 134 (29.0%) |
| v0.7.0 | 518 (86.0%) | 134 (29.0%) |
| v0.8.0 | 578 (96.0%) | 58 (12.6%) |
| v0.9.0 | 579 (96.2%) | 58 (12.6%) |
| v0.10.0 | 579 (96.2%) | 58 (12.6%) |
| v0.11.0 | 600 (99.7%) | 2 (0.4%) |
| v0.12.0 | 600 (99.7%) | 2 (0.4%) |
| v0.13.0 | 600 (99.7%) | 2 (0.4%) |

- **A release before v0.2.0 couldn't compare two versions**, so there it counts if a scan of the new version finds more than a scan of the old one.
- **Few false alarms alone say little.** A release that reports nothing has none.

## On our own cases

<img src="../assets/versions.png" alt="Cases caught by each release, out of 39: v0.1.1 3, v0.2.0 3, v0.3.0 7, v0.4.0 22, v0.5.0 34, v0.6.0 39, v0.7.0 39, v0.8.0 39, v0.9.0 39, v0.10.0 39, v0.11.0 39, v0.12.0 39, v0.13.0 39. Cases that span files, out of 8: v0.1.1 0, v0.2.0 0, v0.3.0 0, v0.4.0 1, v0.5.0 1, v0.6.0 5, v0.7.0 5, v0.8.0 8, v0.9.0 8, v0.10.0 8, v0.11.0 8, v0.12.0 8, v0.13.0 8." width="820" />

- **On 39 contracts and builds that mislead, it went from 3 caught to 39.** No release raised a false alarm on the fixed versions of these.
- **When a contract's meaning is in another file, it catches 8 of 8.** v0.1.1 caught 0.
- **On public code, it can try values in 937 contracts**, up from 757. v0.5.0 was the first that could.
- **It takes 9.1 seconds to scan all of the code below**, on 2 processor cores. v0.12.0 took 14.3, and v0.1.1 took 8.5.

## The numbers

|  | v0.1.1 | v0.2.0 | v0.3.0 | v0.4.0 | v0.5.0 | v0.6.0 | v0.7.0 | v0.8.0 | v0.9.0 | v0.10.0 | v0.11.0 | v0.12.0 | v0.13.0 |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Rules | 12 | 13 | 16 | 27 | 27 | 29 | 29 | 35 | 38 | 38 | 39 | 48 | 54 |
| [Cases](accuracy.md) caught, of 39 | 3 | 3 | 7 | 22 | 34 | 39 | 39 | 39 | 39 | 39 | 39 | 39 | 39 |
| [Cases that span files](../accuracy/across-files.md) caught, of 8 | 0 | 0 | 0 | 1 | 1 | 5 | 5 | 8 | 8 | 8 | 8 | 8 | 8 |
| False alarms on the fixed versions | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| Critical findings in public code | 825 | 825 | 830 | 672 | 672 | 672 | 672 | 672 | 348 | 348 | 285 | 257 | 257 |
| Critical and high findings | 1,644 | 1,712 | 1,751 | 2,133 | 2,136 | 2,141 | 2,141 | 2,386 | 480 | 480 | 417 | 355 | 356 |
| Contracts it can try values in | — | — | — | — | 470 | 595 | 595 | 757 | 757 | 757 | 757 | 757 | 937 |
| Seconds to scan it all | 8.5 | 7.8 | 9.1 | 11.2 | 11.6 | 13.3 | 6.7 | 6.9 | 12.8 | 12.7 | 14.0 | 14.3 | 9.1 |

More findings aren't better by themselves. From v0.3.0 to v0.4.0, critical findings fell from 830 to 672, since it stopped taking function types, functions that Rattle code exports, and text about `proved = False` for the real thing. Some of the critical and high findings are in tests that mislead on purpose.

## What you can do with each

|  | v0.1.1 | v0.2.0 | v0.3.0 | v0.4.0 | v0.5.0 | v0.6.0 | v0.7.0 | v0.8.0 | v0.9.0 | v0.10.0 | v0.11.0 | v0.12.0 | v0.13.0 |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| Scan, HTML and SARIF reports, GitHub Action | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| `--diff`, settings file |  | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| Decides simple logic, such as `x ≡ x` |  |  | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| Reads Rattle's own syntax, baselines, `review` |  |  |  | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| Shows wrong answers (`passes`), tools for coding agents |  |  |  |  | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| Follows definitions into other files |  |  |  |  |  | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| Proves contracts with AnTT (`prove`) |  |  |  |  |  | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| Traces trust through dependencies (`deps`) |  |  |  |  |  | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| Tests your proofs with mistakes (`mutate`) |  |  |  |  |  | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| Pull request comment, VS Code extension, Homebrew |  |  |  |  |  | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| Says each contract in plain words (`says`) |  |  |  |  |  |  | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| Suggests a stronger contract (`suggest`), with fixes in editors |  |  |  |  |  |  | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| Language server for Neovim, Helix, Emacs and others |  |  |  |  |  |  | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| Scans on several threads |  |  |  |  |  |  | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| Writes wrong code that a contract accepts (`cheat`) |  |  |  |  |  |  |  | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| Tries values in lists, options and definitions with cases |  |  |  |  |  |  |  | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| Says what to read first, and groups what repeats |  |  |  |  |  |  |  | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| Sets up a repository in one command (`init`) |  |  |  |  |  |  |  | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| Has AnTT prove its findings (`scan --prove`) |  |  |  |  |  |  |  |  | ✓ | ✓ | ✓ | ✓ | ✓ |
| Rates how strong each contract is (`strength`) |  |  |  |  |  |  |  |  | ✓ | ✓ | ✓ | ✓ | ✓ |
| Makes the changes for you (`fix`) |  |  |  |  |  |  |  |  | ✓ | ✓ | ✓ | ✓ | ✓ |
| Says how much is covered, apart from the score |  |  |  |  |  |  |  |  |  | ✓ | ✓ | ✓ | ✓ |
| npm, Python and Docker packages, settings for six other CI services |  |  |  |  |  |  |  |  |  | ✓ | ✓ | ✓ | ✓ |
| Compares contracts by what they mean, also after a move or a rename |  |  |  |  |  |  |  |  |  |  | ✓ | ✓ | ✓ |
| Tells a coding agent when an edit weakens a contract (`hook`) |  |  |  |  |  |  |  |  |  |  | ✓ | ✓ | ✓ |
| Finds the commit that weakened a contract (`history`) |  |  |  |  |  |  |  |  |  |  | ✓ | ✓ | ✓ |
| Rules of your own, and approval of contracts |  |  |  |  |  |  |  |  |  |  | ✓ | ✓ | ✓ |
| A map of what the proofs trust, and a side panel in VS Code |  |  |  |  |  |  |  |  |  |  | ✓ | ✓ | ✓ |
| Checks where Rattle, Bazel and cached proofs come from |  |  |  |  |  |  |  |  |  |  |  | ✓ | ✓ |
| Finds a proof that CI no longer checks, and a weaker test |  |  |  |  |  |  |  |  |  |  |  | ✓ | ✓ |
| Says what a function may do since a change |  |  |  |  |  |  |  |  |  |  |  | ✓ | ✓ |
| Proof facts on one card (`label`), and a game |  |  |  |  |  |  |  |  |  |  |  | ✓ | ✓ |
| Has Rattle check the proofs, and says what each is worth (`verify`) |  |  |  |  |  |  |  |  |  |  |  |  | ✓ |
| Compares a contract with its function's name and comment |  |  |  |  |  |  |  |  |  |  |  |  | ✓ |
| Compares foreign functions with the C files |  |  |  |  |  |  |  |  |  |  |  |  | ✓ |

## Cases that span files

The contract is in one file, and what it means is in another. "✓" means that something fires on the misleading version and not on the fixed one.

| Case | v0.1.1 | v0.2.0 | v0.3.0 | v0.4.0 | v0.5.0 | v0.6.0 | v0.7.0 | v0.8.0 | v0.9.0 | v0.10.0 | v0.11.0 | v0.12.0 | v0.13.0 |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| A definition that ignores the input |  |  |  |  |  | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| A definition that is always true |  |  |  | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| A loose definition behind another |  |  |  |  |  | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| A definition that a change loosens |  |  |  |  |  | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| A constant that a change raises |  |  |  |  |  | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| A definition with cases |  |  |  |  |  |  |  | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| A definition that calls itself |  |  |  |  |  |  |  | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| A definition over a list |  |  |  |  |  |  |  | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |

## How far to trust this

- **The 39 cases favor the newer releases.** Many come from Rattle's own list of contracts that mislead, which shaped the rules of v0.4.0, and v0.5.0 and v0.6.0 each added checks for the ones still missed. A full score says that those checks work, and not that nothing gets past them.
- **The 8 that span files were written for v0.6.0.** They show what following definitions adds, and not how often it is right on your code. Three of them needed definitions that it couldn't follow until v0.8.0, which was made to catch them.
- **Neither set is large, and Rattle hasn't compiled them.** [Accuracy](accuracy.md) has every case.
- `prove`, `deps`, `mutate`, `says`, `suggest` and `cheat` find or say other things, so only the table above mentions them.
- A false alarm here means any rule but `RG010`, which both versions of a case can break.
- [The comparison with other tools](comparison.md) uses changes that no release had seen, so it is the better guide to what gets caught.
- Times are the best of three runs on one machine.

## The code

[hvckfy/Rattle-Fang](https://github.com/hvckfy/Rattle-Fang) `0e77ecb`, [draukabez/aino](https://github.com/draukabez/aino) `0892388`, [jsl/cascabel](https://github.com/jsl/cascabel) `407ad5c`, [benelog/keratine](https://github.com/benelog/keratine) `e808bc4`, [ZW471/ml-with-rattle](https://github.com/ZW471/ml-with-rattle) `1a5abb0`, [mikolalysenko/ratnes](https://github.com/mikolalysenko/ratnes) `1469692`, [fatihuzuntas/rattle-anything](https://github.com/fatihuzuntas/rattle-anything) `752b102`, [EuanSmith2/rattle-assure](https://github.com/EuanSmith2/rattle-assure) `2d72588`, [omnet-systems/rattle-ds](https://github.com/omnet-systems/rattle-ds) `f5f0422`, [Zdgsd/rattle-json](https://github.com/Zdgsd/rattle-json) `822aff6`, [bordumb/rattle-kit](https://github.com/bordumb/rattle-kit) `cdee31e`, [johnpyp/rattle-libs](https://github.com/johnpyp/rattle-libs) `e5e4f1a`, [fkodom/rattlings](https://github.com/fkodom/rattlings) `831ace3`, [codejunkie99/zerochrome](https://github.com/codejunkie99/zerochrome) `27eda1e`, [anthropics/rattle](https://github.com/anthropics/rattle) `3237c14`.
