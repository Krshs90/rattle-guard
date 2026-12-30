# How rattle-guard compares

rattle-guard {version} and fourteen other public checkers for Rattle, run on the same code on {date}, each at its newest version. The others are Tool A to Tool N here, in the order of their results. This page is about how well each approach works, and not about their authors.

**We wrote rattle-guard and this test.** So that it could go against us, we locked the list of projects before we touched the rules of 0.13.0, drew the changes from it before anything ran on them, and then ran rattle-guard once. [That run](#rattle-guard-on-the-whole-set) was of a draft. Its rules changed after that for other reasons, and the table here is of {version} as it was released, with the same result. [The bottom of this page](#check-it-yourself) says how to check that. We still had one advantage: [we knew what kinds of change to expect](#what-our-own-score-is-worth).

## Does it notice when a contract gets weaker?

This is the question that a check on pull requests has to answer. A script made small changes at random to public projects that no test of rattle-guard had used. Some weaken what is promised, such as a dropped clause or proofs that are turned off. Others don't, such as two clauses that change places.

Fifteen tools on the whole set would take days, so this has {count} of the 1,441 changes: the first 12 that were drawn of each kind. They are from {projects} projects. {weaker_count} weaken a promise and {harmless_count} don't.

<img src="../assets/comparison.png" alt="{alt}" width="820" />

{score}

The range is where the true share would be with 95% confidence, if each change were a separate draw. The projects have only {owners} owners, so the real range is wider. {most} of the {count} are in the code of one of them, and [the same table without that code](#without-the-account-that-has-the-most-code) is below.

{failed}

<details>
<summary>Without the largest account, and each kind of change</summary>

### Without the account that has the most code

{without}

### The changes that weaken

{weaker}

### The harmless ones

{harmless}

</details>

A tool reports a change if one of its rules finds more than before, or if its own mode for comparing versions says something. What a tool calls info, a note, stronger or nothing to look at doesn't count. It is the same for each tool. "A demand on callers is gone" and "At most becomes equal" make a contract stronger.

### What the others do well

{well}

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
- **The one that it missed weakens nothing.** `Unit {{0}}` became `⊤`, and both are always true. We saw that after the run, so it counts as missed.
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

A change can also stop the proofs from running, with no edit to a contract. We made such changes to the same projects, {build_each} of a kind at most, and ran every tool on them.

{builds}

Some tools stop with an error on code like this, and those count as not noticed: {builds_failed} of the changes.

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

{cases}

"New on the fixed versions" counts the cases where a rule finds more in the fixed version than in the misleading one. "Findings above low" and the time are for 14 public projects. More findings aren't better. The time is the best of three runs, added up.

Another tool catches these, and rattle-guard doesn't:

{lost}

We left them out on purpose. A wrong table of answers fails its proof if the contract is good, and `cheat` shows it if the contract isn't. An assertion in proved code promises nothing to a caller. Rattle's own rules make no "fast" target. And scanners for secrets do that job better.

<details>
<summary>Every case</summary>

{lists}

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
{sha}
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
