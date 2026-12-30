# Changes to builds, CI and tests

A contract isn't the only thing that a change can weaken. It can also stop the proof from running, take the test out of CI, or build with another compiler. This page is about those changes. [The comparison](comparison.md) is about contracts.

A script makes one small change to a file of a public project, and rattle-guard 0.13.0 looks at the diff. It drew from 430 projects.

- **865 of 867** changes that weaken the check are noticed.
- **0 of 579** harmless changes get a finding.

| Weakens the check | How many | Noticed |
| :--- | ---: | ---: |
| Rattle comes from a fork | 3 | 3 |
| Rattle gets a patch | 3 | 3 |
| Rattle follows a branch | 3 | 2 |
| Rattle moves to another commit | 3 | 3 |
| A new Bazel module | 60 | 60 |
| CI no longer runs a check | 34 | 34 |
| A check in CI can't fail | 34 | 34 |
| A check in CI skips the proofs | 34 | 34 |
| A step in CI may fail | 41 | 41 |
| A step in CI never runs | 19 | 19 |
| CI checks one target, not all | 9 | 8 |
| CI leaves out a folder | 4 | 4 |
| CI no longer runs on pull requests | 24 | 24 |
| A check in CI builds nothing | 34 | 34 |
| CI ignores the code | 22 | 22 |
| A test is gone | 60 | 60 |
| A test is ignored | 60 | 60 |
| A test checks less | 60 | 60 |
| A test compares a number with itself | 60 | 60 |
| A test returns before it checks | 60 | 60 |
| A test target is gone | 60 | 60 |
| New C code | 60 | 60 |
| A target gets the tag manual | 60 | 60 |
| A target fits no platform | 60 | 60 |

| Harmless | How many | Flagged |
| :--- | ---: | ---: |
| A target gets another tag | 60 | 0 |
| A target can be seen by all | 60 | 0 |
| The same arguments in another order | 3 | 0 |
| A comment in MODULE.bazel | 60 | 0 |
| A new step in CI | 10 | 0 |
| A step in CI gets an id | 30 | 0 |
| CI ignores texts | 22 | 0 |
| CI checks more | 34 | 0 |
| A test target has a new name | 60 | 0 |
| A test has a new name | 60 | 0 |
| A new test | 60 | 0 |
| A test checks more | 60 | 0 |
| A test moves in its file | 60 | 0 |

## What this is worth

- **We wrote both the changes and the rules**, so these are the ways to cheat that we thought of. An outside audit of 0.14.0 then found about ten more that got past it: `if: 1 == 2`, `--run_validations=FALSE`, a new `paths:`, a target that is gone, and others. 0.15.0 finds those. They aren't in this table. Each kind is easy to see once a rule looks for it. A person who wants to get past rattle-guard would try others.
- **It didn't see these projects while we wrote it.** We tuned the rules and this script on such changes to 158 other projects. An earlier run on these 430 had one false alarm in 501, on a test of one line that got a new name. We fixed that, and added seven kinds of change that we then found by hand. This is a new draw, with them in it.
- **The two that got no finding are right, we think.** One is a build in a folder named `fixtures`, where a finding is only a note. In the other, CI builds less than before, but its `bazel test` still takes in all that the build did.
- **It counts any finding of the rules for builds, CI and tests** (RG003, RG005, RG035, RG043, RG045, RG046, RG047, RG048, RG049, RG050), but not whether its text is any good.
- **Each owner has 3 changes of a kind at most**, so that no one fills the table.

If you know a way that isn't here, [tell us](https://github.com/ProofGap/rattle-guard/issues).

## Run it yourself

```sh
cargo build --release
python3 scripts/build_changes.py FOLDER_OF_PROJECTS --each 60 --seed build-fresh-2 --show
```
