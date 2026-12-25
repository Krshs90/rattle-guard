# How rattle-guard compares

rattle-guard {version} and six other public checkers for Rattle, run on the same code on {date}. The other tools are Tool A to Tool F here, in the order of their results. This page is about how well each approach works, and not about their authors.

**We wrote rattle-guard and this test.** So that it could go against us, we picked and locked the changes before we touched the rules of this release. [The bottom of this page](#check-it-yourself) says how to check that. We still had one advantage: [we knew what kinds of change to expect](#what-our-own-score-is-worth).

## Does it notice when a contract gets weaker?

This is the question that a check on pull requests has to answer. A script made {count} small changes at random to {projects} public projects that no test of rattle-guard had used. {weaker_count} of them weaken what is promised, such as a dropped clause or proofs that are turned off. {harmless_count} don't, such as two clauses that change places.

<img src="../assets/comparison.png" alt="{alt}" width="820" />

{score}

The range is where the true share would be with 95% confidence, if each change were a separate draw. Many come from the same project, so the real range is somewhat wider.

{failed}

### The changes that weaken

{weaker}

### The harmless ones

{harmless}

A tool reports a change if one of its rules finds more than before, or if its own mode for comparing versions says something. What a tool calls info or a note doesn't count, so nobody loses for saying that something got stronger. We settled this after the changes were locked, and before we looked at any result on them. It is the same for each tool. "A demand on callers is gone" makes a contract stronger.

### What our own score is worth

**We had practice, and the others didn't.** For this release we worked on changes that the same script made to 14 *other* projects. So the result shows that rattle-guard handles these kinds of change in code that it had never seen. It doesn't show how it does on kinds that the script doesn't make. The last row of the first table is the fairer match: v0.7.0, which came before any of that. It caught fewer than Tools A and B, with fewer false alarms.

Its {missed} misses are all definitions that became always true, in files outside `specs/`. No other tool saw those either. Its one false alarm is a function that adds 1 to a number and no longer refuses 255. It says that nothing can meet that contract for 255, which is so, but the promise didn't get weaker.

Most false alarms of Tools A, B and C are contracts that say the same in another way: `b ≡ a` for `a ≡ b`, or one clause split in two. A team that wants to look at every edit to a contract may like that. Tools E and F look at builds and unsafe code, and compare no contracts, so this test asks for something that they don't try to do. They raised no false alarm.

## Cases written by hand

These are easier to read, and a weaker test. Most of our own cases shaped our rules, so a high score there is no surprise. The second set is the mistakes that the other tools look for and that ours left out. rattle-guard 0.7.0 caught 7 of those 24. We then added rules for the ones that matter, so that set isn't a blind test of rattle-guard any more either.

{cases}

"New on the fixed versions" counts the cases where a rule finds more in the fixed version than in the misleading one. "Findings above low" and the time are for 14 public projects. More findings aren't better. The time is the best of three runs, added up.

Another tool catches these, and rattle-guard doesn't:

{lost}

<details>
<summary>Every case</summary>

{lists}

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

The changes were locked in [`accuracy/held-out.json`](../accuracy/held-out.json) before any rule of v0.8.0 was written. It has the commit of each project, the seed `{seed}`, and this SHA-256 of all {count} changes:

```text
{sha}
```

`git log accuracy/held-out.json` shows when. A date in git is only our word, but the seed and the script make the same changes for you. To run it all, you need Docker and the projects in one folder, each as `owner__name` at its commit:

```bash
python3 scripts/rivals/changes.py FOLDER --seed {seed} --each 20 > changes.json
python3 scripts/rivals/compare.py --projects FOLDER --changes changes.json
python3 scripts/rivals/compare.py --projects OTHER_FOLDER
python3 scripts/rivals/report.py target/rivals/changes.json CHANGES_OF_THE_LAST_RELEASE.json
```

The other tools are other people's code, so they run in a container with no network, no rights and a read-only disk. The scripts have to name the tools to fetch them, and the last one prints which letter is which.

If one of them is yours and we run it wrongly, please [open an issue](https://github.com/Krshs90/rattle-guard/issues) and we'll run it again.
