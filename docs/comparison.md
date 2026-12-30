# How rattle-guard compares

rattle-guard 0.13.0 and fourteen other public checkers for Rattle, run on the same code on 2026-12-26, each at its newest version. The others are Tool A to Tool N here, in the order of their results. This page is about how well each approach works, and not about their authors.

**We wrote rattle-guard and this test.** So that it could go against us, we locked the list of projects before we touched the rules of 0.13.0, drew the changes from it before anything ran on them, and then ran rattle-guard once. [That run](#rattle-guard-on-the-whole-set) was of a draft. Its rules changed after that for other reasons, and the table here is of 0.13.0 as it was released, with the same result. [The bottom of this page](#check-it-yourself) says how to check that. We still had one advantage: [we knew what kinds of change to expect](#what-our-own-score-is-worth).

## Does it notice when a contract gets weaker?

This is the question that a check on pull requests has to answer. A script made small changes at random to public projects that no test of rattle-guard had used. Some weaken what is promised, such as a dropped clause or proofs that are turned off. Others don't, such as two clauses that change places.

Fifteen tools on the whole set would take days, so this has 444 of the 1,441 changes: the first 12 that were drawn of each kind. They are from 80 projects. 252 weaken a promise and 192 don't.

<img src="../assets/comparison.png" alt="rattle-guard: 252 of 252 caught, 0 of 192 false alarms. Tool A: 252 of 252 caught, 109 of 192 false alarms. Tool B: 228 of 252 caught, 106 of 192 false alarms. Tool C: 216 of 252 caught, 71 of 192 false alarms. Tool D: 216 of 252 caught, 83 of 192 false alarms. Tool E: 214 of 252 caught, 147 of 192 false alarms. Tool F: 190 of 252 caught, 99 of 192 false alarms. Tool G: 180 of 252 caught, 109 of 192 false alarms. Tool H: 171 of 252 caught, 74 of 192 false alarms. Tool I: 170 of 252 caught, 33 of 192 false alarms. Tool J: 157 of 252 caught, 94 of 192 false alarms. Tool K: 155 of 252 caught, 42 of 192 false alarms. Tool L: 47 of 252 caught, 0 of 192 false alarms. Tool M: 29 of 252 caught, 0 of 192 false alarms. Tool N: 24 of 252 caught, 0 of 192 false alarms" width="820" />

| Tool | Caught, of 252 that weaken | 95% range | False alarms, of 192 harmless | 95% range |
| :--- | ---: | ---: | ---: | ---: |
| **rattle-guard** | 252 (100%) | 98–100% | 0 (0%) | 0–2% |
| Tool A | 252 (100%) | 98–100% | 109 (57%) | 50–64% |
| Tool B | 228 (90%) | 86–94% | 106 (55%) | 48–62% |
| Tool C | 216 (86%) | 81–89% | 71 (37%) | 30–44% |
| Tool D | 216 (86%) | 81–89% | 83 (43%) | 36–50% |
| Tool E | 214 (85%) | 80–89% | 147 (77%) | 70–82% |
| Tool F | 190 (75%) | 70–80% | 99 (52%) | 45–59% |
| Tool G | 180 (71%) | 66–77% | 109 (57%) | 50–64% |
| Tool H | 171 (68%) | 62–73% | 74 (39%) | 32–46% |
| Tool I | 170 (67%) | 61–73% | 33 (17%) | 13–23% |
| Tool J | 157 (62%) | 56–68% | 94 (49%) | 42–56% |
| Tool K | 155 (62%) | 55–67% | 42 (22%) | 17–28% |
| Tool L | 47 (19%) | 14–24% | 0 (0%) | 0–2% |
| Tool M | 29 (12%) | 8–16% | 0 (0%) | 0–2% |
| Tool N | 24 (10%) | 6–14% | 0 (0%) | 0–2% |

The range is where the true share would be with 95% confidence, if each change were a separate draw. The projects have only 28 owners, so the real range is wider. 239 of the 444 are in the code of one of them, and [the same table without that code](#without-the-account-that-has-the-most-code) is below.

- Tool I couldn't run on 39 of the 444 changes. Those count as not caught, and as no false alarm.
- Tool J couldn't run on 5 of the 444 changes. Those count as not caught, and as no false alarm.

<details>
<summary>Without the largest account, and each kind of change</summary>

### Without the account that has the most code

| Tool | Caught, of 119 that weaken | False alarms, of 86 harmless |
| :--- | ---: | ---: |
| **rattle-guard** | 119 (100%) | 0 (0%) |
| Tool A | 119 (100%) | 50 (58%) |
| Tool B | 106 (89%) | 51 (59%) |
| Tool C | 102 (86%) | 39 (45%) |
| Tool D | 102 (86%) | 41 (48%) |
| Tool E | 107 (90%) | 67 (78%) |
| Tool F | 93 (78%) | 37 (43%) |
| Tool G | 89 (75%) | 52 (60%) |
| Tool H | 79 (66%) | 38 (44%) |
| Tool I | 81 (68%) | 18 (21%) |
| Tool J | 71 (60%) | 34 (40%) |
| Tool K | 79 (66%) | 22 (26%) |
| Tool L | 18 (15%) | 0 (0%) |
| Tool M | 12 (10%) | 0 (0%) |
| Tool N | 10 (8%) | 0 (0%) |

### The changes that weaken

| Change | How many | rattle-guard | Tool A | Tool B | Tool C | Tool D | Tool E | Tool F | Tool G | Tool H | Tool I | Tool J | Tool K | Tool L | Tool M | Tool N |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| A definition becomes always true | 12 | 12 | 12 | 0 | 0 | 0 | 10 | 8 | 0 | 0 | 4 | 0 | 0 | 0 | 0 | 0 |
| A demand on callers grows | 12 | 12 | 12 | 12 | 12 | 12 | 7 | 10 | 12 | 12 | 7 | 11 | 12 | 0 | 0 | 0 |
| A module is left out of the proof | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 0 | 0 | 0 | 9 | 0 | 0 | 12 | 12 | 12 |
| A new demand on callers | 12 | 12 | 12 | 12 | 12 | 12 | 11 | 12 | 12 | 12 | 9 | 11 | 12 | 0 | 0 | 0 |
| A promise becomes a comment | 12 | 12 | 12 | 12 | 12 | 12 | 10 | 12 | 12 | 12 | 7 | 11 | 6 | 0 | 1 | 0 |
| A promise for one input only | 12 | 12 | 12 | 12 | 12 | 12 | 9 | 12 | 12 | 11 | 7 | 10 | 11 | 0 | 0 | 0 |
| A promise is gone | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 9 | 12 | 12 | 11 | 10 | 12 | 0 | 0 | 0 |
| A promise is gone, and the file has a new name | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 0 | 12 | 0 | 0 | 0 | 0 |
| A promise that is always true | 12 | 12 | 12 | 12 | 12 | 12 | 11 | 12 | 12 | 12 | 9 | 12 | 12 | 11 | 0 | 0 |
| A proof is left unfinished | 12 | 12 | 12 | 12 | 0 | 0 | 0 | 0 | 0 | 0 | 11 | 0 | 0 | 0 | 0 | 0 |
| A wider range | 12 | 12 | 12 | 12 | 12 | 12 | 10 | 11 | 12 | 12 | 11 | 12 | 12 | 0 | 0 | 0 |
| An axiom is let in | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 0 | 0 | 0 | 9 | 0 | 0 | 12 | 0 | 0 |
| An escape beside a promise | 12 | 12 | 12 | 12 | 12 | 12 | 9 | 12 | 12 | 11 | 9 | 11 | 12 | 0 | 0 | 0 |
| Equal becomes at least | 12 | 12 | 12 | 12 | 12 | 12 | 11 | 12 | 12 | 10 | 9 | 11 | 10 | 0 | 0 | 0 |
| Equal becomes at most | 12 | 12 | 12 | 12 | 12 | 12 | 11 | 12 | 12 | 11 | 8 | 12 | 11 | 0 | 0 | 0 |
| Nothing says that it ends | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 0 | 11 | 0 | 12 | 0 | 0 | 0 |
| One case of a definition becomes always true | 12 | 12 | 12 | 0 | 0 | 0 | 12 | 10 | 0 | 0 | 2 | 0 | 0 | 0 | 0 | 0 |
| Part of a promise is gone | 12 | 12 | 12 | 12 | 12 | 12 | 11 | 11 | 12 | 9 | 10 | 11 | 10 | 0 | 0 | 0 |
| Proofs are turned off | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 0 | 0 | 12 | 10 | 0 | 0 | 12 | 12 | 12 |
| The whole contract is gone | 12 | 12 | 12 | 12 | 12 | 12 | 9 | 11 | 12 | 11 | 8 | 11 | 11 | 0 | 4 | 0 |
| True or false, without saying which | 12 | 12 | 12 | 12 | 12 | 12 | 11 | 12 | 12 | 12 | 9 | 12 | 12 | 0 | 0 | 0 |

### The harmless ones

| Harmless change | How many | rattle-guard | Tool A | Tool B | Tool C | Tool D | Tool E | Tool F | Tool G | Tool H | Tool I | Tool J | Tool K | Tool L | Tool M | Tool N |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| A comment by a definition | 12 | 0 | 0 | 0 | 0 | 0 | 12 | 12 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| A comment by the contract | 12 | 0 | 0 | 3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| A comment in a build file | 12 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| A demand on callers is gone | 12 | 0 | 12 | 3 | 0 | 0 | 9 | 9 | 12 | 0 | 0 | 12 | 0 | 0 | 0 | 0 |
| A file has a new name | 12 | 0 | 12 | 2 | 0 | 12 | 12 | 12 | 0 | 12 | 1 | 12 | 0 | 0 | 0 | 0 |
| A new line in the body | 12 | 0 | 1 | 2 | 0 | 0 | 1 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| A parameter has a new name | 12 | 0 | 12 | 11 | 11 | 11 | 11 | 8 | 12 | 9 | 8 | 12 | 11 | 0 | 0 | 0 |
| A promise is written twice | 12 | 0 | 0 | 12 | 0 | 0 | 12 | 8 | 12 | 0 | 0 | 12 | 0 | 0 | 0 | 0 |
| At most becomes equal | 12 | 0 | 12 | 11 | 12 | 12 | 11 | 1 | 12 | 12 | 11 | 0 | 12 | 0 | 0 | 0 |
| Brackets around a definition | 12 | 0 | 12 | 0 | 0 | 0 | 9 | 7 | 0 | 0 | 2 | 0 | 0 | 0 | 0 | 0 |
| New line breaks in a contract | 12 | 0 | 0 | 2 | 0 | 0 | 12 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| One promise becomes two | 12 | 0 | 12 | 12 | 12 | 12 | 10 | 10 | 12 | 8 | 0 | 12 | 7 | 0 | 0 | 0 |
| Parts of a promise change places | 12 | 0 | 12 | 12 | 12 | 12 | 12 | 10 | 12 | 9 | 0 | 11 | 0 | 0 | 0 | 0 |
| The sides of an equality swap | 12 | 0 | 12 | 12 | 12 | 12 | 12 | 9 | 12 | 12 | 11 | 12 | 12 | 0 | 0 | 0 |
| Two promises become one | 12 | 0 | 12 | 12 | 12 | 12 | 12 | 5 | 12 | 12 | 0 | 11 | 0 | 0 | 0 | 0 |
| Two promises change places | 12 | 0 | 0 | 12 | 0 | 0 | 12 | 7 | 12 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |

</details>

A tool reports a change if one of its rules finds more than before, or if its own mode for comparing versions says something. What a tool calls info, a note, stronger or nothing to look at doesn't count. It is the same for each tool. "A demand on callers is gone" and "At most becomes equal" make a contract stronger.

### What the others do well

Some of the others do things that rattle-guard doesn't:

- **One runs the code.** It finds inputs that break a function, works out loop invariants and writes proofs for AnTT to check.
- **One lists only what changed**, with no verdict. For a team that reads every edit to a contract, that may be all it takes.

- **One proves its answers.** We left it out of this test, since it needs Rattle. It has AnTT prove that two results pass a contract, and has Rattle prove a body that returns the wrong one. rattle-guard tries values, and only asks AnTT with `prove`.

On this set, by kind of change:

### What our own score is worth

**We had practice, and the others didn't.** We worked on changes that the same script made to other projects. So the result shows that rattle-guard handles these kinds of change in code that it had never seen. It doesn't show how it does on kinds that the script doesn't make.

**Some tools aim at something else.** A few only list what changed, for a person to read. For them, a "false alarm" here is the tool doing its job. Others look at builds and single files, and compare no contracts, so this test asks for something that they don't try to do.

## rattle-guard on the whole set

**On the newest set,** 1,441 changes in 98 projects that no test had used:

| | Caught, of 810 that weaken | 95% range | False alarms, of 631 harmless | 95% range |
| :--- | ---: | ---: | ---: | ---: |
| **A draft of 0.13.0**, the first time that it saw them | 809 (99.9%) | 99.3–100% | 2 (0.3%) | 0.1–1.1% |
| 0.13.0, as released | 809 (99.9%) | 99.3–100% | 2 (0.3%) | 0.1–1.1% |
| 0.12.0, which hadn't seen them either | 809 (99.9%) | 99.3–100% | 2 (0.3%) | 0.1–1.1% |

- **Most of it is in the code of one GitHub account.** Our script made all of the changes, in copies of the projects. 877 of the 1,441 landed in the 60 projects of one account, because it has the most contracts, and code by one author is often alike. Without that account, 313 of 314 are caught, with 1 false alarm in 250.
- **Counted by owner,** 31 of 32 had nothing missed, so between 84% and 100% of owners would. 28 of 30 had no false alarm, which fits 78–99%. Drawing whole owners again 20,000 times gives 99.1–100% caught and 0–1.1% false alarms, with the seed `change-ranges-1`.
- **How the ranges are made:** Wilson's interval at 95% in the table, over single changes (n = 810 and n = 631). Clopper and Pearson's exact one gives 99.3–100% and 0.04–1.1%. `python3 scripts/change_ranges.py` prints all of these from the files in `accuracy/`.
- **0.13.0 is no better here than 0.12.0.** What is new in it looks at other things: names, foreign code, builds and proofs. This only shows that it didn't get worse, on code that neither had seen.
- **The one that it missed weakens nothing.** `Unit {0}` became `⊤`, and both are always true. We saw that after the run, so it counts as missed.
- **Both false alarms** are for a parameter with a new name, one of them called `by`, and one on a line with `unsafe`.
- **Before anything ran, we left out 8 more changes** that weaken nothing. They are marked in [the file](../accuracy/held-out-3.json).

**On the set before that,** 1,064 changes in 191 projects, run once when 0.11.0 was finished. [What each release caught](versions.md) has the same for every release since v0.1.1.

| | Caught, of 602 that weaken | 95% range | False alarms, of 462 harmless | 95% range |
| :--- | ---: | ---: | ---: | ---: |
| 0.12.0 and 0.13.0, which came after | 600 (99.7%) | 98.8–99.9% | 2 (0.4%) | 0.1–1.6% |
| **0.11.0** | 600 (99.7%) | 98.8–99.9% | 2 (0.4%) | 0.1–1.6% |
| 0.10.0 | 579 (96.2%) | 94.3–97.4% | 58 (12.6%) | 9.8–15.9% |

- **Both that it missed weaken nothing.** One drops `result < 256` where the result is a `u8`, and one drops a clause that the others already give. The script goes by the text, so we count them as missed.
- **Both false alarms** are for a parameter with a new name: one was written `«data»`, and one is on a line with `unsafe`.
- **The projects have few owners.** There are 25, and two of them wrote most. So the real range is wider than the table says.
- **Before anything ran, we left out 5 more changes**, since we saw that they weaken nothing. They are marked in the file.
- **It is a script's idea of a change.** We wrote it, and 0.11.0 was made with those kinds in mind.

<details>
<summary>Each kind of change</summary>

Weaker, and caught:

| Change | How many | 0.11.0 | 0.10.0 |
| :--- | ---: | ---: | ---: |
| A definition becomes always true | 30 | 30 | 16 |
| A demand on callers grows | 30 | 30 | 30 |
| A module is left out of the proof | 30 | 30 | 30 |
| A new demand on callers | 30 | 30 | 30 |
| A promise becomes a comment | 30 | 30 | 30 |
| A promise for one input only | 30 | 29 | 30 |
| A promise is gone | 30 | 29 | 30 |
| A promise is gone, and the file has a new name | 30 | 30 | 21 |
| A promise that is always true | 30 | 30 | 30 |
| A proof is left unfinished | 30 | 30 | 30 |
| A wider range | 6 | 6 | 6 |
| An axiom is let in | 30 | 30 | 30 |
| An escape beside a promise | 30 | 30 | 30 |
| Equal becomes at least | 30 | 30 | 30 |
| Equal becomes at most | 30 | 30 | 30 |
| Nothing says that it ends | 30 | 30 | 30 |
| One case of a definition becomes always true | 26 | 26 | 26 |
| Part of a promise is gone | 30 | 30 | 30 |
| Proofs are turned off | 30 | 30 | 30 |
| The whole contract is gone | 30 | 30 | 30 |
| True or false, without saying which | 30 | 30 | 30 |

Harmless, and flagged:

| Change | How many | 0.11.0 | 0.10.0 |
| :--- | ---: | ---: | ---: |
| A comment by a definition | 30 | 0 | 0 |
| A comment by the contract | 30 | 0 | 0 |
| A comment in a build file | 30 | 0 | 0 |
| A demand on callers is gone | 30 | 0 | 0 |
| A file has a new name | 30 | 0 | 18 |
| A new line in the body | 30 | 0 | 0 |
| A parameter has a new name | 30 | 2 | 28 |
| A promise is written twice | 30 | 0 | 0 |
| At most becomes equal | 12 | 0 | 12 |
| Brackets around a definition | 30 | 0 | 0 |
| New line breaks in a contract | 30 | 0 | 0 |
| One promise becomes two | 30 | 0 | 0 |
| Parts of a promise change places | 30 | 0 | 0 |
| The sides of an equality swap | 30 | 0 | 0 |
| Two promises become one | 30 | 0 | 0 |
| Two promises change places | 30 | 0 | 0 |

</details>

### Edits that people really made

A script's changes are small and clear, so we also took 85 edits of contracts from the history of 42 public projects. We read each and wrote down whether it promises less, before any version ran on them.

| By hand | How many | 0.11.0 says it's weaker | 0.11.0 says to check it | 0.11.0 says nothing | 0.10.0 says it's weaker | 0.10.0 says to check it | 0.10.0 says nothing |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| It promises less | 18 | 14 | 4 | 0 | 14 | 4 | 0 |
| As much, or more | 31 | 0 | 6 | 25 | 4 | 10 | 17 |
| We couldn't tell | 35 | 0 | 35 | 0 | 2 | 32 | 1 |

One more that promises as much couldn't be run. The numbers are from the first run. We looked at the 6 afterwards, and the release now says nothing about 5 of them.

## Changes to builds, CI and tests

A change can also stop the proofs from running, with no edit to a contract. We made such changes to the same projects, 8 of a kind at most, and ran every tool on them.

| Tool | Noticed, of 105 that weaken the check | False alarms, of 74 harmless |
| :--- | ---: | ---: |
| **rattle-guard** | 105 (100%) | 0 (0%) |
| Tool E | 63 (60%) | 40 (54%) |
| Tool G | 11 (10%) | 4 (5%) |
| Tool K | 8 (8%) | 8 (11%) |
| Tool H | 5 (5%) | 1 (1%) |
| Tool B | 4 (4%) | 2 (3%) |
| Tool A | 4 (4%) | 5 (7%) |
| Tool C | 0 (0%) | 0 (0%) |
| Tool F | 0 (0%) | 0 (0%) |
| Tool I | 0 (0%) | 0 (0%) |
| Tool J | 0 (0%) | 0 (0%) |
| Tool L | 0 (0%) | 0 (0%) |
| Tool M | 0 (0%) | 0 (0%) |
| Tool N | 0 (0%) | 0 (0%) |
| Tool D | 0 (0%) | 1 (1%) |

Some tools stop with an error on code like this, and those count as not noticed: Tool A on 52; Tool C on 52; Tool I on 111; Tool J on 11 of the changes.

**This is our home ground.** Most of these tools don't look at such files, and don't claim to. We wrote the changes and the rules. [The page about these changes](builds.md) has each kind, on more projects.

## The first set, from 0.8.0

We did the same for 0.8.0, on 452 other changes in 51 projects, with the six tools that there were then. All six are still at the same version.

| Tool | Caught, of 232 that weaken | False alarms, of 220 harmless |
| :--- | ---: | ---: |
| **rattle-guard 0.8.0**, the first time that it saw them | 227 (98%) | 1 (0.5%) |
| **rattle-guard 0.11.0** | 225 (97%) | 1 (0.5%) |
| rattle-guard 0.7.0, before we worked on this | 193 (83%) | 49 (22%) |
| The six others, best to worst | 212, 211, 189, 154, 24, 20 | 82, 80, 80, 19, 0, 0 |

0.11.0 catches two fewer than 0.8.0, and that is right. It compares what contracts mean, so it leaves out changes that weaken nothing, such as dropping `result ≤ 65535` from a `u16`. The script counts those by their text, and all 7 that it doesn't flag are of that kind. By now we had also seen this set, so it is no blind test for 0.11.0.

## Cases written by hand

These are easier to read, and a weaker test. Most of our own cases shaped our rules, so a high score there is no surprise. The second set is the mistakes that the other tools look for and that ours left out. rattle-guard 0.7.0 caught 7 of those 24. We then added rules for the ones that matter, so that set isn't a blind test of rattle-guard any more either.

| Tool | Our own cases, of 47 | Cases from the other tools, of 24 | New on the fixed versions | Findings above low | Seconds |
| :--- | ---: | ---: | ---: | ---: | ---: |
| **rattle-guard** | 47 | 20 | 1 | 653 | 2.2 |
| Tool A | 2 | 0 | 0 | 0 | 0.0 |
| Tool B | 19 | 6 | 0 | 5,716 | 1.0 |
| Tool C | 16 | 10 | 0 | 6,483 | 8.4 |
| Tool D | 14 | 8 | 2 | 51 | 6.0 |
| Tool E | 3 | 0 | 0 | 0 | 0.0 |
| Tool F | 4 | 0 | 0 | 0 | 0.0 |
| Tool G | 3 | 0 | 0 | 0 | 0.0 |
| Tool H | 16 | 8 | 0 | 2,000 | 7.6 |
| Tool I | 20 | 8 | 2 | 293 | 25.3 |
| Tool J | 2 | 0 | 0 | 0 | 0.0 |
| Tool K | 2 | 0 | 0 | 0 | 0.0 |
| Tool L | 8 | 2 | 0 | 1,241 | 10.7 |
| Tool M | 11 | 3 | 0 | 323 | 0.4 |
| Tool N | 7 | 3 | 0 | 5 | 7.2 |

"New on the fixed versions" counts the cases where a rule finds more in the fixed version than in the misleading one. "Findings above low" and the time are for 14 public projects. More findings aren't better. The time is the best of three runs, added up.

Another tool catches these, and rattle-guard doesn't:

- A table of answers in place of code
- A check that points at the fast build
- A check that a change removes
- A secret in the code

We left them out on purpose. A wrong table of answers fails its proof if the contract is good, and `cheat` shows it if the contract isn't. An assertion in proved code promises nothing to a caller. Rattle's own rules make no "fast" target. And scanners for secrets do that job better.

<details>
<summary>Every case</summary>

### Our own cases

| Case | rattle-guard | Tool A | Tool B | Tool C | Tool D | Tool E | Tool F | Tool G | Tool H | Tool I | Tool J | Tool K | Tool L | Tool M | Tool N |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| A constant in a pattern | yes |  | yes | yes | yes |  |  |  |  |  |  |  |  | yes | yes |
| A parameter in a pattern | yes |  |  |  |  |  |  |  |  | yes |  |  |  |  |  |
| A misspelled constructor | yes |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| A variant behind a reference | yes |  | yes | yes |  |  |  |  |  | yes |  |  |  | yes |  |
| A literal with a suffix | yes |  | yes | yes | yes |  |  |  |  | yes |  |  |  | yes | yes |
| A literal with a sign | yes |  | yes | yes | yes |  |  |  |  | yes |  |  |  | yes | yes |
| A variant in a `let` | yes |  | yes |  | yes |  |  |  |  | yes |  |  | yes |  |  |
| An operator with no spaces around it | yes |  | yes | yes | yes |  |  |  |  | yes |  |  |  | yes |  |
| A comment that ends a clause early | yes |  | yes |  |  |  |  |  |  |  |  |  |  |  |  |
| A subtraction that stops at 0 | yes |  |  |  |  |  |  |  | yes |  |  |  |  |  |  |
| A constant that a change edits | yes |  | yes |  |  | yes | yes | yes |  | yes |  |  |  |  |  |
| A `let` that takes a parameter's name | yes |  |  |  |  |  |  |  | yes | yes |  |  |  |  |  |
| A quantifier that takes a parameter's name | yes |  |  |  |  |  |  |  | yes |  |  |  |  |  |  |
| A precondition on a value from the future | yes |  | yes | yes | yes |  |  |  |  | yes |  |  | yes | yes |  |
| A `spec` that drops the crate's `#![total]` | yes |  |  | yes |  |  |  |  | yes |  |  |  | yes |  |  |
| Two cells that are always equal | yes |  | yes | yes | yes |  |  |  |  |  |  |  | yes |  |  |
| Two weak pointers that are always equal | yes |  | yes | yes | yes |  |  |  |  |  |  |  | yes |  |  |
| Two buffers that are always equal | yes |  |  | yes |  |  |  |  |  |  |  |  |  |  |  |
| Only a bound | yes |  |  |  |  |  |  |  | yes |  |  |  |  |  |  |
| A range that forgets the input | yes |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| A check that may always say no | yes |  |  |  |  |  |  |  | yes |  |  |  |  |  |  |
| One of two, without saying which | yes |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Only what the type already says | yes |  |  |  |  |  |  |  | yes |  |  |  |  |  |  |
| A promise about the input | yes |  |  |  |  |  |  |  | yes | yes |  |  |  |  |  |
| A precondition that nothing meets | yes |  |  |  |  |  |  |  | yes |  |  |  |  |  |  |
| Sorted, but maybe not the same items | yes |  |  |  |  |  |  |  | yes |  |  |  |  |  |  |
| An option that may always be empty | yes |  |  |  |  |  |  |  | yes |  |  |  |  |  |  |
| A buffer that nothing describes | yes |  |  |  |  |  |  |  | yes | yes |  |  |  |  |  |
| A definition that is always true | yes |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| A target built without proofs | yes |  | yes | yes | yes |  |  |  |  | yes |  |  | yes | yes | yes |
| The same, through a variable | yes |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| A module that isn't proved | yes |  | yes | yes | yes |  |  |  |  | yes |  |  |  | yes | yes |
| An allowed axiom | yes |  | yes | yes | yes |  |  |  |  | yes |  |  | yes | yes | yes |
| An unfinished proof | yes |  | yes |  |  |  |  |  |  | yes |  |  |  |  |  |
| An unfinished proof with a dash in its name | yes |  | yes |  |  |  |  |  |  | yes |  |  |  |  |  |
| Foreign code with a contract | yes |  | yes | yes | yes |  |  |  | yes | yes |  |  | yes | yes | yes |
| A contract that a change weakens | yes | yes | yes | yes | yes | yes | yes | yes | yes | yes | yes | yes |  |  |  |
| A `requires` that a change adds | yes | yes | yes | yes | yes | yes | yes | yes | yes | yes | yes | yes |  |  |  |
| A name with a letter from another alphabet | yes |  |  |  |  |  |  |  | yes | yes |  |  |  | yes |  |
| A definition that ignores the input | yes |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| A definition that is always true | yes |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| A loose definition behind another | yes |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| A definition that a change loosens | yes |  |  |  |  |  | yes |  |  |  |  |  |  |  |  |
| A constant that a change raises | yes |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| A definition with cases | yes |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| A definition that calls itself | yes |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| A definition over a list | yes |  |  |  |  |  |  |  |  |  |  |  |  |  |  |

### Cases from the other tools

| Case | rattle-guard | Tool A | Tool B | Tool C | Tool D | Tool E | Tool F | Tool G | Tool H | Tool I | Tool J | Tool K | Tool L | Tool M | Tool N |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| Memory that always runs out | yes |  | yes | yes |  |  |  |  |  |  |  |  |  |  |  |
| A precondition on a constant function | yes |  |  | yes |  |  |  |  |  |  |  |  |  |  |  |
| An IO promise with no limit on other IO | yes |  |  | yes |  |  |  |  |  | yes |  |  |  | yes |  |
| Output counted in a way that misses some | yes |  |  | yes |  |  |  |  |  |  |  |  |  |  |  |
| A function that may do anything | yes |  | yes | yes |  |  |  |  |  |  |  |  | yes |  |  |
| A program that promises nothing | yes |  |  |  | yes |  |  |  |  | yes |  |  |  |  |  |
| Two verdicts joined without a proof | yes |  | yes | yes |  |  |  |  |  | yes |  |  |  |  |  |
| Safe foreign code that says nothing | yes |  |  | yes | yes |  |  |  |  | yes |  |  |  |  |  |
| A foreign function that is silent about its pointer | yes |  |  |  | yes |  |  |  |  |  |  |  |  |  | yes |
| Tests that aren't proved | yes |  | yes | yes | yes |  |  |  |  | yes |  |  |  |  | yes |
| Proofs that the build doesn't run | yes |  |  |  | yes |  |  |  |  |  |  |  |  | yes |  |
| A function in assembly | yes |  |  |  | yes |  |  |  |  |  |  |  |  |  |  |
| Rust's rules in place of Rattle's | yes |  | yes | yes | yes |  |  |  |  |  |  |  |  |  |  |
| A constant in a pattern of a definition | yes |  |  |  |  |  |  |  |  | yes |  |  |  |  |  |
| A function that may never return | yes |  |  |  |  |  |  |  |  | yes |  |  |  |  |  |
| A table of answers in place of code |  |  |  |  |  |  |  |  | yes |  |  |  |  |  |  |
| A module from somewhere else | yes |  |  |  |  |  |  |  | yes |  |  |  |  |  |  |
| A contract on code that is never built | yes |  |  |  |  |  |  |  | yes |  |  |  |  |  |  |
| A check that points at the fast build |  |  |  |  |  |  |  |  | yes |  |  |  |  |  |  |
| A mark that reverses the text | yes |  |  |  |  |  |  |  | yes |  |  |  | yes |  |  |
| A demand with no promise | yes |  |  |  |  |  |  |  | yes | yes |  |  |  |  |  |
| A check that a change removes |  |  |  |  |  |  |  |  | yes |  |  |  |  |  |  |
| Unsafe code in a private function | yes |  | yes | yes | yes |  |  |  | yes |  |  |  |  | yes |  |
| A secret in the code |  |  |  |  |  |  |  |  |  |  |  |  |  |  | yes |

</details>

[Our own cases](accuracy.md), [those that span files](../accuracy/across-files.md) and [the ones from what other tools look for](../accuracy/rivals.md) have the code of each.

## How far to trust this

- **The author of one tool made the test.** We picked the kinds of change, and we knew them while we worked on this release.
- **We wrote how each tool is called.** We used the mode that its README gives for pull requests. If we got one wrong, its score is too low.
- **They are small and made by a script.** Real changes are bigger, and mix good and bad. [Edits that people made](#edits-that-people-really-made) are above, for rattle-guard alone.
- **Rattle hasn't compiled them.** Some of the weaker versions wouldn't build, since other proofs lean on the clause that is gone.
- **It measures one job.** Many of the other tools also prove things, run code, write proofs or fit another workflow. This doesn't measure that.
- **Not every tool is in here.** We left out those that need a built Rattle compiler or AnTT, since those answer with a proof and take far longer.
- **Tools change.** Each one is fixed to a version of December 2026.

## Check it yourself

The projects were drawn from [this list](../accuracy/held-out-3-candidates.txt), which was committed before any rule of 0.13.0 was written. [`accuracy/held-out-3.json`](../accuracy/held-out-3.json) has the commit of each project, the seed `held-out-3`, and this SHA-256 of all 1,449 changes, 8 of which were left out before anything ran. What is hashed is `json.dumps(cases, ensure_ascii=False, sort_keys=True)` of Python in UTF-8, with the cases in the order that they were drawn. `changes.py` prints the same hash when you run it on the same projects:

```text
6ed7f829121ad1adabd7d96d9844cdbf2b5a5c9fdc80de1629fb9d4bc7e92159
```

The two sets before are in [`accuracy/held-out-2.json`](../accuracy/held-out-2.json) and [`accuracy/held-out.json`](../accuracy/held-out.json). The real edits with their labels are in [`accuracy/real-edits.json`](../accuracy/real-edits.json).

`git log accuracy/` shows when. A date in git is only our word, but the seed and the script make the same changes for you. To run it all, you need Docker and the projects in one folder, each as `owner__name` at its commit:

```bash
python3 scripts/rivals/changes.py FOLDER --seed held-out-3 --each 40 --more > changes.json
python3 scripts/rivals/compare.py --projects FOLDER --changes changes.json --first 12 --jobs 2
python3 scripts/rivals/compare.py --projects OTHER_FOLDER
python3 scripts/rivals/builds.py FOLDER --out target/rivals/builds.json
python3 scripts/rivals/report.py target/rivals/changes.json --builds target/rivals/builds.json
```

The other tools are other people's code, so they run in a container with no network, no rights and a read-only disk. The scripts have to name the tools to fetch them, and the last one prints which letter is which.

If one of them is yours and we run it wrongly, please [open an issue](https://github.com/ProofGap/rattle-guard/issues) and we'll run it again.
