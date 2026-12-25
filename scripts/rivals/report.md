# Seven tools on the same cases

rattle-guard and six other tools that check Rattle contracts, run on the same files on {date}. `scripts/rivals/compare.py` writes this page, so you can run it yourself:

```bash
python3 scripts/rivals/compare.py --projects FOLDER_OF_PUBLIC_PROJECTS
```

It needs Docker. The other tools are other people's code, so they run in a container with no network, no rights and a read-only disk.

## Score sheet

{table}

{projects}**We wrote rattle-guard and picked the cases, so read our own column with that in mind.** rattle-guard was changed until it caught what it could of the first set, and the other tools weren't. The second set tests it better: each case is a mistake that another tool looks for and that our set left out. There, four of the others catch more than rattle-guard does.

rattle-guard's row counts `scan` and `passes` together. The row below it has `scan` alone. On public projects it reports far more than the others. Most of that is RG009, once for each public function with no `ensures`. In a terminal it shows a few of these and counts the rest.

## How a case is scored

Each case has a version that misleads and a fixed one. A tool catches the case if one of its rules finds more in the misleading version. When a case is a change, the tool also gets the version before it, if it can compare the two.

*New on the fixed versions* counts the cases where a rule finds more in the fixed version. That isn't always wrong. Foreign code with a contract is better than foreign code without one, and several tools go on to say that the contract is taken on trust.

A tool can catch a case for another reason than the one in its title. rattle-specguard often does: it sees that the body returns a constant, and not that the contract allows it. That still counts.

- [Our own cases](accuracy.md), and [those that span files](../accuracy/across-files.md)
- [Cases from the other tools](../accuracy/rivals.md)

## Every case

{lists}

## What didn't run

{failures}

## Not measured here

- **Whether a finding is worth reading.** More findings aren't better. The script writes a random 50 from each tool to `target/rivals/judge.md`, for a person to judge.
- **What the tools do beyond scanning**, such as proving that a contract isn't weaker, mutation testing or editor support.
- **Newer versions.** Each tool is fixed to the commit that its name links to, and this is rattle-guard {version}.

If a tool of yours is here and the script calls it wrongly, please [open an issue](https://github.com/Krshs90/rattle-guard/issues).
