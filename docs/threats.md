# Our threat model

rattle-guard checks what other people rely on, so it has to say what it guards against, and what it doesn't. If you find a way past any of this, [tell us](https://github.com/ProofGap/rattle-guard/issues/new/choose). For a way to run code or write files, please [use a private report](https://github.com/ProofGap/rattle-guard/security/policy).

## Who might want to fool it

| Who | What they want | What stops them |
| :--- | :--- | :--- |
| A coding agent that can't get a proof to pass | A green build, by asking for less | `--diff` compares each contract with the one before. The hook tells the agent at once |
| Someone who sends a pull request | A weaker promise that nobody notices | The same, with a comment that shows an answer that got in |
| Someone who publishes a project | To look proved, and not be | `scan` reads how it builds. `verify` runs the proofs and looks at what Bazel did |
| Someone who uploads code to a site that scans it | A pass, through settings, comments or a file that never ends | [`registry`](https://github.com/ProofGap/rattle-guard/blob/main/docs/guide.md#judge-code-that-strangers-send) sets all of that aside, and answers in time |
| Someone who writes a file for you to scan | To run code on your machine, or to forge your report | A scan runs nothing, follows no links out of the folder, and escapes what it prints |

## What we did to attack it ourselves

- **Tricks for every kind of rule.** For 0.13.0 we wrote 53 contracts and builds that are empty or unproved, many in unusual ways. 28 got past the rules. Now 49 are caught, and the kinds that got past are tests. The four that are left are below.
- **Rattle itself.** For 0.14.0 we wrote wrong code, and looked for ways to have Rattle's compiler prove it. [The whole list](attacks.md) says what worked, what finds it, and what nothing finds.
- **Real builds that lie.** We ran `verify` with Rattle on projects whose settings skip the proofs: options in `.bazelrc`, `proved = False` behind a macro, broken code. None came out as proved.
- **Random files.** A fuzzer changes real projects at random and checks that both of our engines still agree and end.
- **Two engines.** The program is in Rust, and the website in JavaScript. They have the same rules and are compared on 588 public projects before each release. A mistake in one shows as a difference.
- **Text that acts.** For 0.14.0 we put characters that move a cursor, turn text around or open a tag into file names, code, comments and settings, and asked for every report in every form. The JSON reports and the HTML page let some through, though none could run anything. Now all of them come out as text, and a test keeps it so.
- **Text that speaks.** For 0.15.0 we put mentions, links and orders to an agent into the names, comments and settings of a project. In a pull request comment, a name with a backtick in it could mention people and hold a live link. Every version before had that. Now such names stay text, and a test sends them through each report in Markdown.
- **An outside audit.** Before 0.15.0, somebody who had no part in the code attacked 0.14.0 and wrote down about 40 things. Most were real: other spellings that got past the rules, a file that ended a scan, and an Action that built where a pull request could reach it. [The changelog](https://github.com/ProofGap/rattle-guard/blob/main/CHANGELOG.md) has them.
- **Other people's eyes.** kantorcodes found what we had missed: settings could be a link to a file outside of the project, and an error quoted a piece of it. We fixed that, and then looked at every other file that we read by a fixed name. [What it was](https://github.com/ProofGap/rattle-guard/blob/main/SECURITY.md#fixed).
- **AnTT as the judge.** What we work out about contracts is compared with Rattle's own proof checker, on [random contracts](https://github.com/ProofGap/rattle-guard/blob/main/accuracy/antt-disagreements.md).
- **Rattle's compiler as the judge.** It accepts 1,919 crates from public projects without their dependencies. We read the 53,387 functions there that are written in their files, and missed none.

## What still gets through

We know of these, and would rather say so.

- **What a whole scan can't know.** If a project never had a target for some code, a scan of all of it doesn't say that nothing builds it. Only `--diff` sees a target that goes away.
- **A hole that takes the place of another in a baseline.** `--new-only` tells them apart by function. A baseline file has only the text, so there, a new `todo!()` can stand for one that is gone from the same file.
- **Settings of CI that are put together elsewhere,** as with a reusable workflow, a script or a condition on another step's result. A new condition is told, and what it depends on isn't worked out.
- **A contract that it can't work out,** such as one about who owns which memory, or one about all numbers where none of the small ones settles it. It is called "not worked out", and a project with many of those gets no A+.
- **An error that isn't the right one,** a length in bytes where you meant letters, and [a few more](attacks.md#what-still-gets-past-a-scan) that depend on what somebody meant.
- **Options that Bazel takes from outside the project.** A `.bazelrc` can import a file from your home folder. A scan says that it does, and can't read it. `verify` sets the options that matter itself.
- **Contracts that a macro from another file writes.** We read a macro that is used in its own file. For one that comes from elsewhere, a scan sees its text, with names like `$limit` in it, and not what it writes.
- **A finding marked `check` that somebody waves off.** That word means that most of its kind were false when we looked. This one may not be.
- **An order in other words.** [RG066](rules.md#rg066) knows common ways to tell an agent what to do. One that is put another way gets past it. What we hand to an agent is marked as data, and whether it keeps to that is up to the agent.
- **A locked file that an agent changes through a shell.** The hook sees each edit that the agent makes with its own tools or with a command that names the file, and all of it at the end. A command that hides the name is only seen at the end. `CODEOWNERS` and required reviews are what holds.
- **A bad reason.** [A comment can allow a finding](https://github.com/ProofGap/rattle-guard/blob/main/docs/guide.md#allow-a-finding-with-a-reason). It stays in the report and in the score, and a change that adds one is told of it. Whether the reason is good is for a person to say.
- **A name that lies.** Nothing stops a function called `sorted_copy` that sorts nothing and says so in its contract.
- **Whoever can change the checks.** Someone who can edit both the code and the workflow can take rattle-guard out. With `--diff` that is a finding, so protect the branch and have a person look.

## What `verify` trusts

Rattle's compiler, AnTT, Bazel, and your machine. It says which compiler ran, by its hash. A project's build can run any program as you, so one that means harm could change the files that `verify` reads. **Run it only on projects that you trust, or in a container.**

A receipt is a file that anyone can write. It helps two people who want to compare what they ran, and convinces nobody else.

## What the tool can touch

It makes no network calls. It writes only the files that you name. Only `verify`, `mutate` and `cheat --rattle` start a build, and only `prove` starts AnTT. [The security policy](https://github.com/ProofGap/rattle-guard/blob/main/SECURITY.md) has the full list.

Releases come from GitHub Actions with a signed record of where they were built, which `gh attestation verify` checks. Every action that the workflows use is pinned to a commit. The program has no dependencies.
