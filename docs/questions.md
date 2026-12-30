# Fair questions

What people ask about rattle-guard, and what they ought to ask. The short answers are here, and each links to where you can check it.

## About what it does

**Rattle proves my code. Why would I need this?**
A proof shows that code keeps its contract. It doesn't show that the contract says enough. [Thirty small examples](golden.md) have wrong code that Rattle proves. Rattle's own [threat model](https://github.com/anthropics/rattle/blob/main/rattle/docs/THREAT_MODEL.md) says that a person has to review the contracts.

**So does it prove anything?**
Rattle and AnTT do the proving. `verify` has them do it, and looks at whether they did. `scan` reads files as text and proves nothing. [What it can and can't do](limits.md) has the whole list.

**I don't know Rattle. Can I still use it?**
Yes. [Eight short lessons](learn.md) start from zero, and [the game](https://proofgap.github.io/rattle-guard/play/) needs no lesson at all.

**Will it bury me in findings?**
A first scan of an old project can have many. `rattle-guard init` keeps a list of what is there today, so only new ones fail a build. The report starts with what to read first.

## About whether it is right

**How often is it right?**
On changes, very often. On a scan of a whole project, about half of what it reports at medium or above was right in our last check. These are different jobs, so we measure them apart: [the comparison](comparison.md) and [the audit](audit.md).

**You wrote the tool and the test. Why should I believe it?**
You shouldn't have to. The list of projects was committed before the rules were touched. The changes come from a script with a fixed seed, and have a SHA-256. The scripts are in the repository, so you can run all of it. For [the golden set](golden.md), Rattle decides who is right.

**Who judged the findings in the audit?**
Claude, an AI assistant that also helped to write rattle-guard. That isn't independent, and we say so there. Every call links to the code. [A blank sheet](../accuracy/seventh-audit-blank.csv) is there for anyone who wants to judge them without seeing ours.

**Are the ranges honest, with so many projects by the same person?**
We give both: a range over single findings or changes, and a wider one that draws whole owners again, with its seed. Where one account wrote most of the code, we show the result without it.

**What does it get wrong?**
[The audit](audit.md) lists each wrong finding with the reason, and [the threat model](threats.md) lists the tricks that still get through.

**Did you leave out results that look bad?**
What we left out is written down with the reason: 8 changes that weaken nothing, and 8 findings in two projects that are checkers themselves. With those findings put back, the audit's first draw is 37% and not 47%. That is on the page too.

## About trusting it

**Is it safe to run on code that I don't trust?**
A scan builds and runs nothing, makes no network call and follows no link out of the folder. Only `verify` and `mutate` start a build, and only when you ask.

**Does my code go anywhere?**
No. The program and the editors run where your code is. [The website](https://proofgap.github.io/rattle-guard/) works in your browser, and only fetches public files from GitHub.

**How do I know that the program is the one in the repository?**
Releases are built by GitHub and have SHA-256 files and signed provenance: `gh attestation verify FILE --repo ProofGap/rattle-guard`, or `--repo Krshs90/rattle-guard` for 0.15.1 and older, which were built before the project moved there. It has no dependencies, so there is nothing else to check. You can also build it with `cargo install rattle-guard`.

**Could somebody fool it?**
Yes. The rules are public. [We tried it ourselves](threats.md), fixed most of what got past, and list the rest. That is why `review` prints what a person still has to read.

## About the project

**Is this from Anthropic?**
No. Anthropic makes Rattle and AnTT. rattle-guard is an independent project.

**What does it cost?**
Nothing. It is under the MIT license, there is no paid version, and nothing is kept back for sponsors.

**What if I stop using it?**
Nothing breaks. It changes no code unless you run `fix`, and your proofs don't depend on it.

**You compare it with other tools, and don't name them. Why?**
The page is about how well each approach works, and not about their authors. The scripts have to name them, so you can see which is which when you run it.

**Is your question missing?** [Ask it](https://github.com/ProofGap/rattle-guard/issues/new/choose), and the answer will be here.
