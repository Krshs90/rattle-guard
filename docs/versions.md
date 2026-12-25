# From v0.1.1 to v0.8.0

Each release was built from its tag and run on the same cases and the same code. `scripts/compare_versions.py` writes this page.

<img src="../assets/versions.png" alt="Cases caught by each release, out of 39: v0.1.1 3, v0.2.0 3, v0.3.0 7, v0.4.0 22, v0.5.0 34, v0.6.0 39, v0.7.0 39, v0.8.0 39. Cases that span files, out of 8: v0.1.1 0, v0.2.0 0, v0.3.0 0, v0.4.0 1, v0.5.0 1, v0.6.0 5, v0.7.0 5, v0.8.0 8." width="820" />

- **On 39 contracts and builds that mislead, it went from 3 caught to 39.** No release raised a false alarm on the fixed versions of these.
- **When a contract's meaning is in another file, it catches 8 of 8.** v0.1.1 caught 0.
- **On public code, it can try values in 757 contracts**, up from 595. v0.5.0 was the first that could.
- **It takes 7.0 seconds to scan all of the code below**, on 2 processor cores. v0.7.0 took 6.9, and v0.1.1 took 8.7.

## The numbers

|  | v0.1.1 | v0.2.0 | v0.3.0 | v0.4.0 | v0.5.0 | v0.6.0 | v0.7.0 | v0.8.0 |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Rules | 12 | 13 | 16 | 27 | 27 | 29 | 29 | 35 |
| [Cases](accuracy.md) caught, of 39 | 3 | 3 | 7 | 22 | 34 | 39 | 39 | 39 |
| [Cases that span files](../accuracy/across-files.md) caught, of 8 | 0 | 0 | 0 | 1 | 1 | 5 | 5 | 8 |
| False alarms on the fixed versions | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| Critical findings in public code | 825 | 825 | 830 | 672 | 672 | 672 | 672 | 672 |
| Critical and high findings | 1,644 | 1,712 | 1,751 | 2,133 | 2,136 | 2,141 | 2,141 | 2,386 |
| Contracts it can try values in | — | — | — | — | 470 | 595 | 595 | 757 |
| Seconds to scan it all | 8.7 | 8.1 | 9.1 | 11.2 | 11.6 | 13.3 | 6.9 | 7.0 |

More findings aren't better by themselves. From v0.3.0 to v0.4.0, critical findings fell from 830 to 672, since it stopped taking function types, functions that Rattle code exports, and text about `proved = False` for the real thing. Some of the critical and high findings are in tests that mislead on purpose.

## What you can do with each

|  | v0.1.1 | v0.2.0 | v0.3.0 | v0.4.0 | v0.5.0 | v0.6.0 | v0.7.0 | v0.8.0 |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| Scan, HTML and SARIF reports, GitHub Action | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| `--diff`, settings file |  | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| Decides simple logic, such as `x ≡ x` |  |  | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| Reads Rattle's own syntax, baselines, `review` |  |  |  | ✓ | ✓ | ✓ | ✓ | ✓ |
| Shows wrong answers (`passes`), tools for coding agents |  |  |  |  | ✓ | ✓ | ✓ | ✓ |
| Follows definitions into other files |  |  |  |  |  | ✓ | ✓ | ✓ |
| Proves contracts with AnTT (`prove`) |  |  |  |  |  | ✓ | ✓ | ✓ |
| Traces trust through dependencies (`deps`) |  |  |  |  |  | ✓ | ✓ | ✓ |
| Tests your proofs with mistakes (`mutate`) |  |  |  |  |  | ✓ | ✓ | ✓ |
| Pull request comment, VS Code extension, Homebrew |  |  |  |  |  | ✓ | ✓ | ✓ |
| Says each contract in plain words (`says`) |  |  |  |  |  |  | ✓ | ✓ |
| Suggests a stronger contract (`suggest`), with fixes in editors |  |  |  |  |  |  | ✓ | ✓ |
| Language server for Neovim, Helix, Emacs and others |  |  |  |  |  |  | ✓ | ✓ |
| Scans on several threads |  |  |  |  |  |  | ✓ | ✓ |
| Writes wrong code that a contract accepts (`cheat`) |  |  |  |  |  |  |  | ✓ |
| Tries values in lists, options and definitions with cases |  |  |  |  |  |  |  | ✓ |
| Says what to read first, and groups what repeats |  |  |  |  |  |  |  | ✓ |
| Sets up a repository in one command (`init`) |  |  |  |  |  |  |  | ✓ |

## Cases that span files

The contract is in one file, and what it means is in another. "✓" means that something fires on the misleading version and not on the fixed one.

| Case | v0.1.1 | v0.2.0 | v0.3.0 | v0.4.0 | v0.5.0 | v0.6.0 | v0.7.0 | v0.8.0 |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| A definition that ignores the input |  |  |  |  |  | ✓ | ✓ | ✓ |
| A definition that is always true |  |  |  | ✓ | ✓ | ✓ | ✓ | ✓ |
| A loose definition behind another |  |  |  |  |  | ✓ | ✓ | ✓ |
| A definition that a change loosens |  |  |  |  |  | ✓ | ✓ | ✓ |
| A constant that a change raises |  |  |  |  |  | ✓ | ✓ | ✓ |
| A definition with cases |  |  |  |  |  |  |  | ✓ |
| A definition that calls itself |  |  |  |  |  |  |  | ✓ |
| A definition over a list |  |  |  |  |  |  |  | ✓ |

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
