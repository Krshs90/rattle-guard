# Changelog

All notable changes to `rattle-guard` are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.16.0] - 2026-12-30

A new home, and a report for spreadsheets. From here on, updates are small.

### Added
- **`--format csv`** writes findings as a table for spreadsheets and scripts, one row each. A cell that a spreadsheet could run as a formula gets a `'` in front, and hidden characters are shown. By [@ds0008](https://github.com/ds0008) in [#38](https://github.com/ProofGap/rattle-guard/pull/38).

### Changed
- **The project lives at [ProofGap/rattle-guard](https://github.com/ProofGap/rattle-guard) now,** and its site at [proofgap.github.io/rattle-guard](https://proofgap.github.io/rattle-guard/). Links that the program prints and files that `init` writes go there, and the old site forwards to the new one.
- **If you use the Action,** change `uses: Krshs90/rattle-guard@…` to `ProofGap/rattle-guard@…`.
- **The Docker image is `ghcr.io/proofgap/rattle-guard`.** The old one stays at 0.15.1.
- **Its name in the MCP Registry is `io.github.ProofGap/rattle-guard`.**
- The VS Code extension is the same one, so it updates by itself.
- Checks on a pull request use the same random files each time. New ones are tried once a week.

## [0.15.1] - 2026-12-28

Fixes only. The person who audited 0.14.0 looked at 0.15.0 too, and most of these come from that.

### Fixed
- **The first function of a file could go unread.** Some editors, mostly on Windows, put a mark that nobody sees at the start of a file (a UTF-8 byte order mark). A function right behind it wasn't read or counted, so a weak contract there could get 100/100. Every version had this on the command line. The same went for a name with a separate accent or a middle dot in it, and for `fn` with a hidden mark for the direction of text behind it. None of the 1,238 public projects that we scan had such a file, apart from samples made to test for it.
- **`locked` held nothing for a pattern or a path with `/` in front,** such as `contracts/*.rt` or `/contracts/`. Both work now, with `*`, `?` and `**`. It also holds if you scan only a folder below, and for the constants and types in a locked file that its contracts use. `doctor` says when an entry fits no file.
- **RG050 missed most crates that went away.** It needed a target that names its `root`, and most don't. A comment with `mod lib;` or a `cc_binary` of the same name also kept it quiet.
- **`||:` in a check of CI,** and `|| echo`, are told like `|| true`.
- **Taking out `rattle-guard.toml` or the list of refused answers** is a finding, and so is a change to a settings file that you name with `--config`.
- **RG067 was only Low when a second function of the same name came.** Now it's High if any of them lets the wrong answer through.
- **RG066 reads through disguises:** curly quotes, hidden characters, and letters that only look like Latin ones. And `ignore all illegal instructions`, as in a processor, is no finding any more.
- **`--new-only` let a `todo!()` move into a new public function** when a private one with the same line went away.
- **An invariant such as `0x100 ≤ n` for a `u8`** is found to be impossible, as `256 ≤ n` was.
- **The website called a project clean if a link in it led to code under another ending.** It says now that it didn't read that.
- **`says` had a note on `-` for signed numbers** that isn't about them.
- **A name with a separate accent inside of a contract** was read in pieces on the command line, so `ensures { é.now ≡ é.now }`, which says nothing, went by.
- **The website could skip contracts that a macro writes** if the file also had the word `constructor` in it. The command line read them.

## [0.15.0] - 2026-12-28

Fix it, and keep it fixed. A repaired contract now comes with the wrong answers that it has to keep refusing, a pull request gets its fixes as buttons, and you can lock what only a person may change. Before this release, somebody outside of the project audited 0.14.0 and wrote down about 40 problems. Most of the fixes below come from that.

### Security
- **The Action built rattle-guard inside of your project's folder.** Cargo reads settings from the folder that it runs in, so a pull request could bring a `.cargo/config.toml` that ran code of its own in that job, before the scan. The job has the rights that your workflow gives it. Every version had this. It now builds in its own folder. **If you use the Action, update.**
- **A small file could end or stall a scan.** 279 KB of `fn a();]` took all memory, and nested brackets, open clauses and long `.bazelrc` lines could take minutes. Each of those now ends in about a second or less. A file with more than 500 brackets inside each other is read up to there, and RG038 says so.
- **`fix` printed hidden characters as they are when its output went to a file or a log,** where they could move text around or write to a clipboard. Now they show as `\u{..}`, and `--exact` gives the patch as it was. What a build prints during the Action can't give orders to GitHub's runner any more.
- **Text in a file could mention people and put links into our pull request comment.** A name with a backtick in it, such as a target's, could end the code that we put it in. What came after counted as Markdown: `@someone` got a notification, and a link was live, in a comment that GitHub shows as written by your bot. Every version with `comment` or `--format markdown` had this. It couldn't run anything or read anything. **If you use the Action with `comment: "true"`, update.** A test now sends hostile names through each of these reports.
- **An agent is told which text is data.** What the MCP tools say of your files stands between two marks that nobody can know in advance, with a line that says that nothing in there is an instruction. The hook says the same.

### Added
- **`rattle-guard refuse`** keeps wrong answers that your contracts refuse today, in `rattle-guard.refused`. With `--diff`, it takes the ones that your fix just closed. From then on, a scan reports a contract that lets one through again (RG067). No proof would notice. [How it works](https://github.com/ProofGap/rattle-guard/blob/main/docs/guide.md#keep-a-fix-fixed)
- **`locked` in `rattle-guard.toml`** names contracts, definitions and build files that only a person may change. The hook stops an agent that edits one, for better or worse, and a scan of the change reports it (RG068). A change can't take the lock off for itself. [How to lock them](https://github.com/ProofGap/rattle-guard/blob/main/docs/guide.md#lock-the-contracts-that-only-a-person-may-change)
- **Fixes as buttons in a pull request:** `suggestions: "true"` in the Action puts them on the changed lines, where one click commits them. It says each only once.
- **`rattle-guard repair`**, also as a tool for agents: for each weak contract the wrong code that passes, a stronger one with the exact edit, what was checked of it, and the answers to keep. It offers none that it hasn't tried.
- **Exact edits in JSON and SARIF:** a finding with a fix has the place, by line and column, and the text to put there.
- **RG066, text that steers an agent,** such as a comment that says to ignore all instructions. It finds nothing in 1,238 public projects. It is for what a stranger might send.
- **RG054 knows two more traps** from Rattle's own list: `<&str>::name`, and methods on `dyn Trait + Send`.
- **`verify` says which steps took longest**, with the time of each, such as the proofs of one crate. Bazel doesn't say it for single functions.
- **Rules of your own can pick functions by name:** `functions = ["verify_*"]`. `except` leaves out folders, and `require = ["safety"]` wants a reason at each `unsafe`.
- **`doctor` reads `CODEOWNERS`** and says if nobody has to review your settings or your workflows.
- **Our ranges can be drawn again in any language.** `accuracy/ranges.json` says how the seed is made from the text and how a number is drawn, with two short runs to compare with, for 13 and for 16 owners. OBSIDIAN Studio asked for it, and said which two.
- **Editors say who last changed a contract**, and when, if you point at it.

- **RG050 for a crate that no target builds any more.** With `--diff`, it says when a change takes out a `rattle_library`, or points it at another file, while the code is still there. It knows a new name, another folder and a macro.
- **RG043 for a check that runs less often:** a new `if:`, or new `paths`, `branches` or `types` that leave pull requests out. It is Low where another workflow still checks every pull request.
- **The hook for agents looks at commands too.** A contract that `sed -i` weakens is told at once, and one that the agent has already committed is told before it finishes. For that, it keeps the commit that a session began at in your `.git` folder. **If you copied the hook's settings by hand, copy them again,** as `Bash` is new under `PostToolUse`.

### Changed
- **`unsafe` with a `SAFETY:` comment is Low,** and says to read the reason. Without one, the finding says so. In 1,238 public projects that is 583 of the uses.
- **Shorter reports.** RG025, RG031, RG042 and RG057 now have one line for each file, with the names of the functions, as some others had. `--all` still shows each.

### Fixed
- **`--diff` could take minutes in a large project,** as it asked git for each file by itself, and copied long contracts over and over. Two public projects went from more than 90 and 47 seconds to about 4.
- **RG039 took no notice of a limit in `main`'s own contract.** It said that the program may make other calls, though `always io { .. io.log }` limits them. Found by [hikashop-nicolas](https://github.com/hikashop-nicolas), who ran it on all of rattle-web.
- **Other spellings of what we already look for.** `r#max` hid a function from every rule. `continue-on-error: True`, `if: 1 == 2`, `--run_validations=FALSE`, `--output_groups=-_validation`, `--build=false` and flags in quotes got past the rules for builds and CI. So did `0xff`, `cfg(all(any()))`, `return f(x);` in `f` itself, and `gh pr checkout` in a workflow with your rights.
- **Weaker contracts that a diff didn't show:** on a method of a trait, behind another function of the same name, and in a function that got a new name in the same change. A `todo!()` could also take the place of one that was filled elsewhere in the file.
- **A false alarm:** two `impl` blocks that changed places counted as a weaker contract.
- **Three wrong answers.** `suggest` said that code and contract disagree when a number only got too big to work out. `strength` gave 100% to `result % 997 ≡ 0`, which takes many answers, and passed `ensures { true }`. `cheat` showed code that such a contract refuses.
- **The website said "Clean" about projects that it couldn't read whole,** as with a submodule or a link to somewhere else. Now it names what it didn't read, and gives no grade and no badge.
- **`review --approve` for one function also covered another of the same name in that file.** If a file of yours has two, approve them again. Taking out the list of approved contracts is now told.
- **A receipt said "unchanged" after a change to C code or to a patch.** New receipts have those files too.
- **`history` skipped what a merge itself changed.**
- **Three false alarms that people found in 0.14.0,** in projects of theirs. RG065 no longer takes a switch such as `show_password: bool` for a secret. RG020 says nothing of a definition that is `⊤` on purpose, as one case of a family or by a name such as `Anywhere`. RG021 says nothing if the arm uses the name that its pattern binds.

### Tests
- What the audit found is now [a set of tests](https://github.com/ProofGap/rattle-guard/blob/main/tests/audit.rs).
- The [1,064 changes that no release up to 0.11.0 had seen](https://github.com/ProofGap/rattle-guard/blob/main/docs/versions.md) come out as before: 600 of 602 caught, and 2 false alarms of 462.
- `repair` ran over 1,223 public projects and offered 1,004 contracts, each of them tried before it is shown. All 1,004 edits land on the contract that they are for.
- Both engines agree on 1,180 of 1,182 public projects. The other two differ by a symbolic link, which only the program sees, and by our own project, where the program leaves out the examples that are wrong on purpose.

### Not done
- We measured if `cheat` and `passes` should look into structs. It would decide about 400 more of 42,577 public contracts, or 1%, so we left it. They work out 52% today.

## [0.14.0] - 2026-12-27

We attacked Rattle with its own compiler, and turned what it let through into rules. It also finds the most common gap in real contracts, lets a person accept a finding in the open, and shows what a change makes your crates trust.

### Added
- **[We attacked Rattle, and this is what it proved.](https://proofgap.github.io/rattle-guard/attacks/)** 87 pieces of wrong or empty code that Rattle's compiler accepts with a proof, and 13 builds that pass though a proof in them fails. The page says which rule finds each, and which ones nothing finds. Rattle also refused all 28 claims that are plainly false. `scripts/attacks.py` runs all of it again.
- **RG058, a type that no value has.** An invariant, a law or a ghost that nothing can meet. Nobody can call such code, so Rattle proves whatever it promises.
- **RG059, code that never answers.** It loops, calls itself or panics, and so it meets every contract.
- **RG060, a model that hides the value,** so that any two of them count as equal.
- **RG061, a clause that reads otherwise:** `type u32 = u8;`, `types.LIMIT` of another module, `^`, `0 ≤ a - b`, `a / b` with no word on 0, a constant that is another in a test build, and more.
- **RG062, a dependency that can change,** and **RG063, a source that the build writes.** Nobody has read what is proved there.
- **RG064, a workflow open to strangers,** who could change what checks the proofs.
- **RG065, a secret compared with `==`,** which takes longer the more of a guess is right. No proof speaks of time.
- **RG044 for answers:** `result.0` with no word of `result.1`, some public fields of a struct, and `Some i ↦ ⊤`.
- **RG035 for what `bazel build //...` leaves out without a word:** the tag `manual`, `.bazelignore`, `--build_tag_filters`, `--deleted_packages` and `--build_tests_only`, also in a command in CI. And `--nobuild` and `--output_groups=none`.
- **RG051 for `bazel build | tee log`,** where the pipe hides a proof that fails.
- **RG045 for a copy of Rattle inside the project,** and for a `rattle_library` that isn't Rattle's.
- **Contracts that take names with `ghost { from Rattle.pay.specs use IsSafe }`** are read like those that write `specs.IsSafe`.
- RG001 reads "for all" and lengths, so it finds `(i : ℕ) → i < length x.new → i < 4` for a list of 4.
- **RG057, a contract that one fixed answer always meets.** `ensures { result ≡ true → specs.Fits a b }` says what holds if the answer is `true`, and never when it has to be. A function that always answers `false` has the same proof. It goes by how the claim is built, so it works where the definitions are too hard to work out. On 1,238 public projects it finds 2,559, in 229 of them. We read 60 that answer `true`, `false`, `None` or `0`, from 60 projects: all 60 contracts do accept the constant answer, and about 9 looked one-sided on purpose. That's why it is Low.
- **Allow a finding, with a reason:** `// rattle-guard: allow RG057 -- it may refuse too much, and the caller asks again`. It can end on a day. The finding stays in every report with the reason, stops no build, and counts in the score as before. One without a reason, past its day or with nothing left to allow does nothing, and the report says so. A change that adds one is told of it. Critical findings, hidden text and weaker contracts can't be allowed. [How it works](https://github.com/ProofGap/rattle-guard/blob/main/docs/guide.md#allow-a-finding-with-a-reason)
- **`rattle-guard allowed`** lists them all: the reason, who committed it, when, and which ones do nothing any more.
- **`deps --diff REF`** shows what a change makes your crates trust that they didn't before, and every crate that it reaches. The pull request comment says so too.
- **The other half with one click.** For a contract that only says one way, editors and `fix --contracts` offer `↔` in place of `→`. Editors also write the comment that allows a finding, up to where your reason goes.
- **`rattle-guard registry`**, for a site or a package registry that takes code from strangers: one line of JSON with `pass`, `review` or `block`. The sender's settings and comments have no say, there is an answer within a time limit, and a hash ties the verdict to the files. [More](https://github.com/ProofGap/rattle-guard/blob/main/docs/guide.md#judge-code-that-strangers-send)
- **`rattle-guard doctor`** says what is set up in a project and what is missing: the tools, the settings, CI, and the guard for agents. It runs nothing.
- **A bill of materials:** `deps --format cyclonedx` writes each crate with what it trusts without proof, for the tools that collect such files. We checked 442 of them against the CycloneDX 1.6 schema.
- **The guard for agents works with Codex and Gemini CLI too.** It is built from their documentation, and not yet tried inside of them.
- **How to sign a receipt** of `verify` on GitHub, so that it can't have been written by hand.
- **`explain RULE --format json`**, and a page on [what stays the same between versions](https://github.com/ProofGap/rattle-guard/blob/main/docs/guide.md#what-stays-the-same-between-versions).

### Security
- **One more contract that could keep a scan busy.** A `requires` about several "for some" numbers took five seconds, and a file could have many of them. The fuzzer wrote one. It takes a hundredth of a second now, and on 1,238 public projects no finding is lost. If you scan code that other people send you, update.
- **JSON, SARIF and HTML reports no longer pass on characters that act.** A file name or a line of code can hold characters that turn text around or that some terminals take as a command. The terminal report always showed them as text. The JSON formats let some through, and the HTML report did in file names. None could run anything. Every report is tested for it now.

### Tests
- The [1,064 changes that no release up to 0.11.0 had seen](https://github.com/ProofGap/rattle-guard/blob/main/docs/versions.md) come out as with 0.13.0: 600 of 602 caught, and 2 false alarms of 462. A first run had a third false alarm, from a new rule that said the same thing in other words after two clauses changed places. We fixed that and ran it again.
- Each new rule ran over 1,238 public projects, and we read what it found there, or for RG044 a sample. RG058 finds nothing in them, and RG059 two public functions. They are for what somebody might try.
- For RG057, 15,080 example calls went through the part that works out contracts, each with the constant answer. It allowed every one.

## [0.13.1] - 2026-12-27

No contract can keep it busy, and it says less where it said too much.

### Fixed
- **A contract with many "for all" or "for some" numbers no longer takes seconds or minutes.** One short line could keep `cheat` busy for over two minutes, and another a plain `scan` for nine seconds. If you scan code that other people send you, update. There is a limit now, as there was for definitions that call themselves. On 1,238 public projects no finding is lost, and none is new.
- **RG026 says what is open.** Where an `ensures io` speaks of `io.new`, the message no longer says that any IO is allowed. It says what is left: a call that never returns or, if it is `#[unconfined]`, one that exits first.
- **RG014 is low if the contract is about IO only.** The IO is the point there, and the message says that the result is still open.
- **`cheat` lists a function without an input apart**, such as `main` or a getter. What those answer comes from somewhere that this can't see, so a short answer can be right. They still count for `--strict`, and `--format json` has `has_input`.
- **The website says the same as the command line, word for word.** For four rules it had other words.

### Changed
- **[The game](https://proofgap.github.io/rattle-guard/play/) plays better, and there is more in it.** Mice carry answers around, crates make bridges and hold gates open, bells change a number, and lists are built from their items. The golem walks aside, and whoever comes to the door walks in or goes home. New art for each place, smoother steps, and a dash that crosses water.
- **A speedrun:** all thirteen rooms on one clock, with the time of each room and a ghost of your best one.
- **The page beside the game says what to do:** the contract in plain words, the question, and three steps. Making a room has three steps too, with ideas to start from, a word on each answer as you type, and undo.

### Tests
- **Over 1,300 tries to lead the MCP server out of a project:** each kind of file that it reads as a link, a chain of links or in a linked folder, and paths that climb. None got out.
- **The fuzzer writes contracts of its own now**, and compares every word of both engines. That found the slow `scan`. [Join the hunt](https://github.com/ProofGap/rattle-guard/blob/main/CONTRIBUTING.md#bug-hunt) with a seed of your own.

## [0.13.0] - 2026-12-26

It runs the proofs, and asks whether they are about what you meant.

### Security
- **Settings are no longer read through a link.** `rattle-guard.toml` could be a symbolic link to a file outside of the project, and an error could quote a word or a value from it, also to an agent on the MCP server. Now `rattle-guard.toml` and `rattle-guard.reviewed` have to be plain files in the project, and no error quotes them. Thanks to [kantorcodes](https://github.com/kantorcodes), who found it. If yours is a link on purpose, use `--config`. [More](https://github.com/ProofGap/rattle-guard/blob/main/SECURITY.md#fixed)

### Added
- **`rattle-guard cheat --rattle`: see Rattle prove wrong code.** It writes the wrong code that a contract lets through into a copy of your project, and has Rattle build it with its proofs. Beside each one goes a function that Rattle has to refuse, so a pass means something. On the golden set, Rattle proved all 26 that it wrote.
- **How sure each finding is:** `sure`, `likely` or `check`, with the surest first within each severity. It comes from [231 findings that we checked by hand](https://github.com/ProofGap/rattle-guard/blob/main/docs/audit.md#what-is-left-of-them-now), which this version scanned again: 97 of the 106 right ones are still there, and 23 of the 110 false ones. GitHub's code scanning gets it as `precision`.
- **It reads far more contracts:** what a function leaves in a `&mut`, `let`, `λ`, `map`, "for all" and "for some" number, a method whose contract doesn't speak of `self`, and contracts that a macro of the same file writes. On 588 public projects it now works out 12,113 of 25,820.
- **Make a room for the game.** Paint it, write a contract with a hole, and send the link. The whole room is in the link, and no server has a copy.
- **`verify` in the pull request comment.** It says what Rattle proved, names each function without a proof, and lists the proved ones whose contract lets other answers through.
- **`rattle-guard verify`** runs Rattle's own proofs with Bazel and says for each function what that proved: one answer, a promise that wrong code could keep too, or nothing. It overrides settings that skip a proof, checks which compiler ran, and writes a receipt with the SHA-256 of every file it read. Without `--run` it only shows what it would do.
- **RG055, a contract against the name or comment.** A proved `max` that may return 3 for `max(1, 2)`, an `is_even` that is always true, a sort that may lose items, and an example in a comment that the contract refuses.
- **RG051, CI that checks no proof**, now also in code that no change touched, and in Makefiles and scripts.
- **RG052, a foreign contract that changed.** Rattle takes these on trust, so each new or changed one needs a person. `review --approve` keeps a list of those that somebody has read.
- **RG053, code that can run out of stack.** A proof lets a program stop there.
- **RG054, known compiler traps**, from Rattle's own list of front-end bugs, and macros that take the place of `assert!`.
- **RG056, C declares it another way.** It compares each `extern "C"` function with the project's own C files, and finds a length of 4 bytes on one side and 8 on the other.
- [A security checklist for Rattle projects](https://proofgap.github.io/rattle-guard/checklist/), [what rattle-guard can and can't do](https://proofgap.github.io/rattle-guard/limits/), and [our own threat model](https://proofgap.github.io/rattle-guard/threats/).
- The Action can run `verify`, `label --receipt` puts its result on the card of proof facts, and VS Code has a command for it.
- **[The golden set](https://github.com/ProofGap/rattle-guard/blob/main/docs/golden.md):** 30 contracts that look fine and let wrong code through. Rattle confirms each label: it proves the wrong code under the weak contract, and refuses it under the better one. It is one file, free for testing any tool or model.
- **[Learn Rattle security](https://proofgap.github.io/rattle-guard/learn/):** eight short lessons that start from zero, each with something to break.
- **[The game](https://proofgap.github.io/rattle-guard/play/) is a game now:** pixel art, thirteen rooms, a fox, and a golem that takes every contract at its word. It has keys, clicks and touch, sound that you can turn off, and a text version. There are two new puzzles: a sort that loses an item, and change that is too little.
- [Fair questions](https://proofgap.github.io/rattle-guard/questions/): how often it is right, who judged that, what was left out, and why you should believe any of it.
- RG015 for a change that takes `#![total]` or `#![never_panics]` from a crate's root. That one line takes a promise from every file of the crate.
- RG036 for a foreign function whose contract names its buffer and not the length.
- RG021 for the file's own constants in a contract's pattern, whatever their case. There they bind a new variable.
- RG001 and RG002 also go by trying values: a contract that lets every answer through, one that only asks that some number exists, and a `requires` that no argument meets.
- RG003 for `proved = not True`, `**{"proved": False}` and other ways to write `False`, and for an option that is split over two lines of a `.bazelrc`.
- RG023 for a `.bazelrc` that takes options from a file that the scan doesn't read.
- [A check against Rattle's own compiler](https://github.com/ProofGap/rattle-guard/blob/main/scripts/check_with_rattle.py): of 1,919 public crates that it accepts, rattle-guard reads each of the 53,387 functions that it does.
- `passes` tries lists with an item twice, which shows a sort that keeps each item, but not as often.

### Changed
- **Scans take a third less time than in 0.12.0:** 9.1 seconds in place of 14.3 for the code on [our test page](https://github.com/ProofGap/rattle-guard/blob/main/docs/versions.md), which has all of Rattle in it. Each check read every file again, and now they share it.
- **A better contract is no medium finding.** When a change turns a contract with several answers into one with a single answer, RG022 is low now, and says that it looks stronger.
- A function with no contract is a low finding for RG032.
- **No A+ for what wasn't checked.** A project gets one only if rattle-guard can work out at least nine of ten public contracts. The score is the same as before.

### Fixed
- `#![total]` in a crate's root counts for each file of the crate, so RG010 no longer asks those functions for a `#[total]` of their own.
- Fewer false alarms, from [the seventh check by hand](https://github.com/ProofGap/rattle-guard/blob/main/docs/audit.md): a tutorial's hole, a puzzle, a folder named `weak`, a macro named `panic` that still stops the program, and seven more.
- Pages on the site that have a part to open, such as the comparison, showed its HTML as text.

### Measured
- **On 1,441 changes that it had never seen, in 98 projects: 809 of the 810 that weaken a promise, and 2 false alarms in 631.** 0.12.0 gets the same there. More than half of the changes are in one account's code, and without it the result is 313 of 314, and 1 in 250.
- **Of what whole scans report, about half was right:** 14 of 30 findings in one draw, and 6 of 12 in another. The 10 of 11 of 0.12.0 was luck as much as skill.
- [Exact ranges, ranges by owner, and their seeds](https://github.com/ProofGap/rattle-guard/blob/main/docs/comparison.md), and scripts that print them again.

## [0.12.0] - 2026-12-26

It asks who checks the proofs: which compiler, which cache and which CI. And it comes with a game.

### Added
- **[Fool the proof](https://proofgap.github.io/rattle-guard/play/)**, a game in the browser. Each of eleven levels has a proved function, and you find the wrong answer that it could still give. In the last ones you write the contract.
- **`rattle-guard label`** puts a project's proof facts on one card: contracts, axioms, foreign code, unfinished proofs, and which compiler checks it all. `--svg` makes a picture for a README. The website makes one too.
- **RG043, a weaker check in CI.** With `--diff`, it finds a change that takes a proof build or rattle-guard out of CI, lets it fail without a word, turns its proofs off, keeps it from running, points it at fewer targets, or lowers what it asks for. It reads the settings of GitHub, GitLab, CircleCI, Azure, Bitbucket, Buildkite and Jenkins. The hook for Claude Code tells the agent too.
- **RG044, a field that nothing describes.** A contract that says `self.new.count ≡ 0` says nothing of the other fields, so the function may change them. It names those that are left open.
- **RG045, a compiler from elsewhere.** A verdict is worth as much as the compiler that gave it. This finds a fork or a patch of Rattle, a Bazel from somewhere else, a script at `tools/bazel`, and a compiler that no commit pins. With `--diff`, it says when a change moves Rattle to another commit.
- **RG046, proofs from a shared cache.** A `.bazelrc` with a remote cache or remote machines can count a proof as checked that never was.
- **RG047, a function that may do more.** With `--diff`, it works out what `specs/Allows.antt` allows each function before and after, and names those that gained a system call or the heap.
- **RG048, new code that no proof covers.** With `--diff`, it names each Bazel module and each C or Rust library that a change adds.
- **RG049, a weaker test.** With `--diff`, it names each test that a change takes out, ignores, or leaves with fewer assertions that say something.
- **RG050, a target that the build no longer sees.** With `--diff`, it finds a Rattle target that a change hides from `bazel build //...`, with a tag, `.bazelignore` or an option in `.bazelrc`, and a test target that is gone.
- [A test of changes to builds, CI and tests](https://github.com/ProofGap/rattle-guard/blob/main/docs/builds.md), in 24 ways that weaken what checks a proof and 13 harmless ones. 865 of the 867 that weaken it are noticed, and none of the 579 harmless ones is flagged.
- RG005 reads the `axioms` of an `antt-project.json`.
- RG042 for contracts in the Rust dialect, and for functions in assembly.
- RG035 also finds `--norun_validations` in a `.bazelrc`, which skips the check of every proof.
- [A chart of every release](https://github.com/ProofGap/rattle-guard/blob/main/docs/versions.md) on 1,064 changes that none had seen, from v0.1.1 on.

### Changed
- **The sixth check by hand of whole scans: [10 of 11 findings were right](https://github.com/ProofGap/rattle-guard/blob/main/docs/audit.md)**, in 47 projects that no test had used. The check before had 14 of 38.
- Fewer false alarms, from 55 other new projects and a second look at 430 old ones. A program that only tries something is a note when it has no proofs, and so is a hole in a lesson. A bound that repeats the type beside a clause that says more, a function that is there to panic, and a definition that no contract names are low.
- **Fewer false alarms in whole scans.** These are notes or minor now: `out_of_memory()` in a branch that does nothing but give up, a pattern that takes a parameter's name and then uses it, and proofs that are off only under a setting. `Err(out_of_memory())` is no finding any more.
- [The comparison](https://github.com/ProofGap/rattle-guard/blob/main/docs/comparison.md) has fourteen other tools now, up from six, on newer changes.

### Fixed
- `label`, `badge` and `init` took the last of two paths without a word. They refuse now, as `scan` does.

### Documentation
- [The report on public projects](https://github.com/ProofGap/rattle-guard/blob/main/docs/report-latest.md) has 200 of them now, up from 100.
- `proved/README.md` says how far the proof of the scoring rule reaches, down to the model of x86-64.
- The 400 contracts behind the AnTT comparison are in a file of their own, with how its SHA-256 is made, the seed and the version of the generator.
- The audit shows both ranges, by finding and by project or owner, and says what each is computed over.

## [0.11.0] - 2026-12-26

It stops an agent that weakens a contract, finds the commit that did, and compares contracts by what they mean.

### Added
- **A hook for Claude Code**, in the plugin: `rattle-guard hook` tells the agent when an edit makes a contract promise less, turns off a proof or adds an axiom. You are asked before it edits the checks' own settings.
- `rattle-guard history` finds the commits that made a contract promise less, with who made them, and says if the promise is back today.
- **Rules of your own**, as `[[rule]]` in `rattle-guard.toml`: text that mustn't be there, what each public function must have, and how strong a contract must be, for the folders that you name. They never change the score.
- **Approval of contracts:** `rattle-guard review --approve` writes down which contracts you have read. RG041 then reports one that is new or that says something else, also if only a definition below it changed.
- `rattle-guard deps --map FILE` draws the crates and what they trust as one page.
- **A side panel in VS Code** with the score, the findings and each contract of the whole folder.
- `rattle-guard allows --answer "larger(1, 2) = 2"` says if a contract allows an answer. Coding agents have it and `history` as tools.
- `rattle-guard scan --watch` scans again whenever a file changes.
- [A benchmark](https://github.com/ProofGap/rattle-guard/tree/main/bench) of how often coding agents weaken a contract to get a check to pass. It is ready to run, and needs someone with an account to do it.

### Changed
- `--diff` compares what contracts mean. Another name for a parameter, a stronger clause, a `requires` with a higher limit or the same `elim` in another order is no finding any more. A new condition or a way out, such as `P ⊎ Q` for `P`, is now RG015 and not RG022.
- `--diff` follows a contract to a file with another name, and to another file. Before, renaming a file hid what changed in it.
- `--diff` also sees `always`, `limited_to`, `panics_only_if` and `#[never_panics]` go, a definition in `proofs/` or `lemmas/` that now holds for everything, and a program's guarantee that says something else.
- Findings in folders that are named as wrong on purpose, such as `negative/` or `clamp_bad/`, count for nothing, as those in tests do. A lesson or a benchmark often keeps such code.
- `unproved_tests`, and a program without proofs in a folder for examples or benchmarks, are notes. `ensures io { io.new ≡ io.old }` counts as a limit on IO.

### Accuracy
- On 1,064 changes that it had never seen, it caught 600 of the 602 that weaken a promise, with 2 false alarms in 462. 0.10.0 caught 579, with 58. [How that was measured](https://github.com/ProofGap/rattle-guard/blob/main/docs/comparison.md).
- [A fifth check by hand](https://github.com/ProofGap/rattle-guard/blob/main/docs/audit.md) of what a whole scan reports went worse than the one before: 14 of 38 findings were right. After the fixes that it led to, 14 of 19 are.

## [0.10.0] - 2026-12-26

A score that says how sound your contracts are, with how much is covered as a number of its own. More ways to install it, and plugins for more editors.

### Added
- How much is covered: the share of public functions with an `ensures`. It is in every report and on the badge, and as `covered_pct` in JSON. `--min-covered N`, `min_covered` in the settings and `min-covered` on the Action fail under it.
- npm and Python packages, a Docker image for x86-64 and ARM, and a manifest for Scoop, all made by the release and tried before anyone gets them.
- [Settings for GitLab, CircleCI, Azure Pipelines, Bitbucket, Buildkite and Jenkins](https://github.com/ProofGap/rattle-guard/blob/main/docs/ci.md), and `--format gitlab` for GitLab's code quality report.
- [Plugins for Neovim and Emacs](https://github.com/ProofGap/rattle-guard/blob/main/docs/editors.md), which show findings as you write and list those of a whole project. For JetBrains IDEs there is a template to import, and for Sublime Text a syntax and a build system. Those two haven't been tried in the editors yet.
- `--format short`, with one line for each finding, for editors.

### Changed
- **The score no longer counts missing contracts** (RG008, RG009 and RG010). They are still reported. A project with few but good contracts now gets a high score and a low share covered. If you gate on `--min-score`, add `--min-covered` to keep failing on missing contracts.
- There is no letter if less than half is covered, and no score if no function has a contract.
- The accuracy table for RG001 and RG002 has a column of its own for numbers that were expected and not measured, and a SHA-256 of the contracts that it used. The audit's intervals now count that findings in one project are alike.

### Fixed
- The Linux downloads needed glibc 2.39, so they didn't start on Ubuntu 22.04, Debian 12 or Alpine. They now run on any Linux.

## [0.9.0] - 2026-12-26

Findings with a proof, a number for how strong each contract is, and changes that it makes for you.

### Added
- `rattle-guard scan --prove` has AnTT prove what findings say about contracts, and marks those that it proved. It also finds contracts that no rule sees through. It needs AnTT, as `prove` does.
- RG040 for a contract that no answer meets, so the function can only loop or panic. Only `scan --prove` reports it.
- `rattle-guard strength` rates each contract by how many of 100 wrong answers it refuses, weakest first. `--min-strength N` fails if one refuses less. The website's contract lab shows the number too.
- `rattle-guard fix` shows a patch for slips in constructor names and for characters that nobody can see, and `--write` makes the changes. With `--contracts`, it also writes a full contract where the code is one plain expression. It never weakens a contract, and it won't write to a file with changes that git doesn't have.
- `passes --format json` has a `strength` for each contract that lets several answers through.

### Changed
- With `--diff`, a change that drops or replaces a clause that said nothing, such as `⊤`, is no longer reported if the contract still has another.
- A badge is harder to pass off. When you check a repository on the website, and its badge says something else than the check, the report says so. A badge that nothing keeps up to date has its date, and the badge that the Action keeps says if files or rules are left out.
- The badge maker is at the top of the website's home page.

## [0.8.3] - 2026-12-25

Far fewer false alarms. In [a new audit by hand](https://github.com/ProofGap/rattle-guard/blob/main/docs/audit.md) of public projects that it had never seen, 14 of the 18 findings that could be decided were right. For 0.8.2 it was 6 of 19 on the same projects.

### Added
- RG039 for an entry of `specs/Allows.antt` that names `main`. Rattle doesn't apply that table to `main`, so such a limit limits nothing.
- Three more traps from Rattle's threat model: `Some Color::Red` where the result is an `Option<&Color>` (RG021), `--` after a tab or a no-break space, which starts no comment in AnTT (RG024), and equality of two C function pointers (RG027).
- A badge with your score. [The website](https://proofgap.github.io/rattle-guard/#badge) makes one for a public repository, and `badge: "true"` on the Action keeps it up to date. A click on it runs the check again, so nobody has to take the score on trust. `rattle-guard badge` links there too.
- A home page on the website, with what it finds, what's new, how to run it, and how it compares. The guide, comparison, audits and versions are now pages there, and `llms.txt` tells AI assistants what the tool does.
- `fail-on: "none"` on the Action.

### Changed
- RG001 and RG002 work out `min`, `max` and division by zero, and know facts such as `x - y ≤ x` and `x < x + 1`. Of the random contracts that AnTT proves to say nothing, in 25 runs, RG001 now finds 87%, up from 66%, and RG002 86%, up from 59%. AnTT still proves every finding: 2,360 of 2,360.
- RG001 is INFO for a function that returns nothing and can change nothing, such as a hint to the processor. A contract has nothing to say there.
- RG001 is INFO for a closure, whose caller sees its body.
- RG036 is LOW for a `safe` foreign function with no contract if it takes no raw pointer. With one, it is still HIGH.
- The website follows a repository's `rattle-guard.toml` and says what it leaves out, as the command line does. For a repository without any Rattle code it says so, and gives no score or report.
- RG014 leaves out a clause that names its result, as in `ensures { |r| .. }`, and RG023 links to `.cargo` and other folders that a scan skips.
- RG032 is LOW for `out_of_memory()` behind a counter's own overflow check. A trick that forces that overflow with a `MAX` is still HIGH.
- Files that end in `.rt` and are Lean or a web template are left out, and the report says how many. A file counts as one only if it starts in a way that no Rattle file can.
- [The page on where a rule and AnTT disagree](https://github.com/ProofGap/rattle-guard/blob/main/accuracy/antt-disagreements.md) has the share that each rule finds, and one or more contracts for each fix, which the script tests on every run.

### Fixed
- A variable named `spec` or like another clause, as in `for spec in all {`, no longer counts as a contract.
- The MCP Registry didn't accept the crate, since crates.io removes comments from a README, and the line that the registry looks for was in one. The README now shows it.

## [0.8.2] - 2026-12-25

Fewer false alarms, after [an audit of 20 findings by hand](https://github.com/ProofGap/rattle-guard/blob/main/docs/audit.md) found 8 of them wrong.

This release also has everything in 0.8.1 below, which had no release of its own. The main part: a file that can't be read to its end now says `NOT_PARSED`, gets no score and fails any gate.

### Changed
- **Files that couldn't be read to their end come first**, before every finding and the score, and the message of a failed gate names them. In the report on public projects, such a project comes above the ones with a score.
- **What is only about a test counts for nothing.** Findings in `tests/`, `test/`, `fixtures/` and `testdata/` become INFO and don't lower the score. The report leaves them out and says how many, and `--all` shows them. Rules about hidden text and weaker contracts still count there. A project that only has tests gets no score.
- RG003 leaves out tests, and targets with a proved twin in the same file. A test that had its proofs and loses them in a `--diff` counts in full.
- RG013 only looks at public functions. A test has to be able to panic, and Rattle's docs have closures say `panics_only_if { ⊤ }`.
- RG007 counts an axiom once, and not once for each line of its text.
- RG020 leaves out a definition that other definitions only pass on, such as a default for "no limit".
- RG005 and RG035 are INFO for tests, and RG035 also where a `theorem_test` checks the target. RG014 leaves out `ensures*`, and RG004 an empty `extern "C" {}`.

### Added
- RG001 and RG002 find more contracts that always or never hold, such as `0 ≤ result * 2` and `requires { x ≢ x }`. They now read `≢`, `↔` and `^`. Of 664 random contracts that AnTT proves to be like that, they find 431, up from 133.
- `scripts/check_rules_with_antt.py` has AnTT prove what these two rules say of random contracts, and fails if it can't. In 25 runs with 10,000 contracts, AnTT proved all 1,711 findings. It runs with this project's own proof checks.
- [A table](https://github.com/ProofGap/rattle-guard/blob/main/accuracy/antt-disagreements.md) of every contract in one such run where AnTT and a rule disagree, with the reason for each, and the seed and the build of AnTT to run it again.
- [Two audits](https://github.com/ProofGap/rattle-guard/blob/main/docs/audit.md) of what rattle-guard reports on public projects, with a call and a reason for each finding. In the second, 10 of the 19 that could be decided were right, so there is more to do.

### Fixed
- A `BUILD` file with 10,000 targets took over 4 seconds. It now takes a twentieth of one.
- The website missed RG032 where brackets were nested in its argument, which the command line found.
- A step in this project's own proof checks could fail without failing the run.

## [0.8.1] - 2026-12-25

A file that rattle-guard can't read to its end no longer passes as a clean one. Thanks to the readers on dev.to who asked for this.

### Added
- RG038 for a comment, string or bracket that never closes. The scan then says `NOT_PARSED` and gives no score, and any gate fails: `--min-score`, `--fail-on`, `--strict` and the Action. Before, a file with an unclosed string could score 98/100, with everything after it skipped. JSON lists such files under `not_parsed`.

### Fixed
- Comments and strings in a clause follow the rules of Rattle's own parser. A contract that is only `⊤` with a comment `{- … -}` beside it is now found, and so is code after a quote or brace in such a comment.
- A lifetime such as `'r` before a string no longer looks like the start of a raw string, which hid the code after it.
- An AnTT name that ends in `--` no longer starts a comment.

### Changed
- A project that keeps broken files on purpose, such as tests of a parser, now has to leave them out with `ignore` in `rattle-guard.toml` to get a score.

## [0.8.0] - 2026-12-25

Shorter reports, wrong code that your contracts would accept, and six new rules.

### Added
- `rattle-guard cheat` writes the laziest wrong function that still meets a contract, such as a sort that returns an empty list. With `--prove`, AnTT proves that it does. Also as a tool for coding agents, in the contract lab, and when you point at a contract in VS Code or an editor that uses the language server.
- `passes`, `cheat` and the scan follow contracts over `Option`s, lists of numbers and references to them, `elim`, `>` and `≥`, and definitions that have cases or call themselves. In 14 public projects they now decide 419 contracts, up from 296, besides those that say outright what the result equals.
- `rattle-guard init` sets up a project in one go: a workflow at the top of the repository, today's findings as known, and with `--badge` a badge under the README's title. `--dry-run` only shows it.
- Reports end with what to read first, and why.
- Rules for code that runs out of memory on purpose (RG032), a `requires` on a `const fn` (RG033), IO counts that miss calls (RG034), proofs that a build skips (RG035), foreign functions that say too little (RG036), and code that nothing checks (RG037). RG021 also reads patterns in `specs/`.
- A four-step tour on the website, and [a guide](https://github.com/ProofGap/rattle-guard/blob/main/docs/guide.md) with what the README used to hold.
- [A comparison](https://github.com/ProofGap/rattle-guard/blob/main/docs/comparison.md) with six other checkers, on 452 random changes to public projects that no test of rattle-guard had used. It caught 227 of the 232 that weaken a contract, up from 193 in v0.7.0, with 1 false alarm in 220, down from 49.

### Changed
- One finding for each file where a public function has no `ensures` or no `#[total]`, where `unsafe` is used, or where foreign functions say too little. It names the functions. On 14 public projects that is 5,067 findings in place of 37,381. `--all` shows each one. The score is as before.
- **The GitHub Action reports only what a pull request adds or weakens**, if the checkout has `fetch-depth: 0`. For the whole project, set `changes-only: "false"`.
- A contract that is only written another way is no finding: its parts in another order, `b ≡ a` for `a ≡ b`, more brackets, or two clauses in place of one.
- A weaker contract on a `pub(crate)` function counts too.
- JSON findings have a `count`, and the report has `read_first`.

## [0.7.0] - 2026-12-25

Helps you fix a weak contract, in more editors, and scans in half the time.

### Added
- `rattle-guard suggest` writes a contract that leaves one answer, from the function's body, from what the contract already says, or from examples such as `--example "larger(1, 2) = 2"`. It also says when the body gives an answer that the contract refuses. In 14 public projects it had 45 suggestions, and AnTT proved that each leaves one answer.
- `rattle-guard says` puts each contract in plain words, and looks up the definitions, constants and imported names that it cites.
- `rattle-guard lsp`, a language server with findings, answers, plain words and quick fixes. Tested in Neovim, Helix and Emacs. [docs/editors.md](https://github.com/ProofGap/rattle-guard/blob/main/docs/editors.md) has the settings.
- Quick fixes in VS Code and through the language server: write the suggested contract, or change a slip such as `Nome` to `None`.
- VS Code shows a contract in plain words when you point at it, and has commands that run `prove` and `mutate` in a folder that you trust.
- `rattle-guard deps --outside` follows the crates of modules outside the folder, from local paths and from what Bazel fetched.
- The contract lab says what a contract promises, and can put in a stronger one.
- `says` and `suggest` as tools for coding agents, and the file that lists the server in the MCP Registry.
- [A page for each rule](https://proofgap.github.io/rattle-guard/rules/), which findings now link to.
- A Linux ARM download, also for Homebrew and the install script.
- An extension for Zed. It compiles, and hasn't been tried in Zed yet.
- [Seven tools on the same cases](https://github.com/ProofGap/rattle-guard/blob/main/docs/comparison.md): rattle-guard and six other checkers, run in a container by `scripts/rivals/compare.py`, with the cases that it misses.

### Fixed
- The browser and the command line could name different answers for a function with two parameters of one name, which doesn't compile. Both now leave it undecided.

### Changed
- Scans run on several threads and match words faster. On our test code, that took 6.7 seconds on two cores, down from 14.0 in v0.6.0.
- The [report on 100 public projects](https://github.com/ProofGap/rattle-guard/blob/main/docs/report-latest.md) and the [comparison of releases](https://github.com/ProofGap/rattle-guard/blob/main/docs/versions.md) are redone with this version.

## [0.6.1] - 2026-12-25

Fixes a scan that never ended.

### Fixed
- `scan` and `passes` never ended on a parameter with no name, as in `fn f(: u8) -> Vec<u8>`. That was new in v0.6.0, so please update.
- The VS Code extension took `ignore = ["gen"]` to cover `generated/` too.
- The release workflow tried to push the Homebrew formula to `main`, which is protected. It now adds the tested formula to the release.

## [0.6.0] - 2026-12-24

Follows definitions between files, proves contracts with AnTT, traces what your crates trust, and comes to pull requests, VS Code and Homebrew.

### Added
- `rattle-guard prove` has AnTT prove, for every input, that a contract leaves room for only one answer, says nothing or can't be met. With `--diff`, it proves that a rewritten contract isn't weaker than the old one. It needs the `antt` program.
- `rattle-guard deps` shows what each crate trusts without proof through the crates below it: modules left out, axioms and foreign code, with the way there. It also says which outside modules aren't fixed to a version.
- `rattle-guard mutate` makes small mistakes in a copy of the code, and shows the ones that your own build still accepts.
- `rattle-guard comment`, and `comment: "true"` in the action, which keeps one comment on a pull request that says what the change lets through.
- A [VS Code extension](https://github.com/ProofGap/rattle-guard/tree/main/editors/vscode) that shows, as you type, which answers each contract lets through. Its `.vsix` is with the release.
- `brew install`, from a formula in this repository. Each release installs and tests it on a Mac first.
- `passes` and `scan` follow definitions in `specs/` and constants. AnTT proved 10,661 of its answers to random claims that cite definitions in other files.
- `RG001` finds a contract that is always true because of a definition in another file.
- `RG030` finds a `requires` about `x.new`, the value after the call, which can make a contract empty. `RG031` finds a result that no input decides, such as a sort that promises only sorted.
- `RG021` finds a misspelled constructor in a later case, and a "for some `x`" that hides the parameter `x`. `RG027` covers `MaybeUninit`.
- `RG015` finds a contract that got weaker because a definition or a constant changed, though its own file didn't.
- The MCP server has a `deps` tool.
- A [comparison of every release](https://github.com/ProofGap/rattle-guard/blob/main/docs/versions.md) on the same cases and public code: from 3 of 39 cases caught in v0.1.1 to all 39 now.

### Changed
- `passes --diff --format json` says in `weaker` whether every old answer still fits.
- The fuzzer also breaks whole crates, so that definitions and contracts in different files meet.

## [0.5.0] - 2026-12-24

Shows the wrong answers that a contract would accept, serves the checks to coding agents, and publishes how accurate it is.

### Added
- `rattle-guard passes` shows answers that a contract lets a function return, such as `larger(1, 2) may return 0`. With `--diff`, it shows only those that a change newly lets through, and `--strict` fails on them. AnTT proved 19,632 of its answers to random claims.
- `RG015` findings come with such an example, and now cover a bound that got looser.
- A contract lab on the website: move the inputs and see which of the 256 bytes fit. A link can share a contract.
- `rattle-guard mcp` serves the checks to coding agents over the Model Context Protocol. The Claude Code plugin sets it up.
- An [accuracy page](https://github.com/ProofGap/rattle-guard/blob/main/docs/accuracy.md): 39 cases that mislead, with the ones it misses.
- `RG021` covers a parameter's own name in a pattern or a `let`, and a variant that is matched behind a reference. `RG027` covers `Waker`. `RG010` covers a `spec` that takes the place of the crate's `#![total]`.
- `proved/score`, the scoring rule written in Rattle with its proofs. A test compares it with the Rust scoring.
- A workflow that proves it and `examples/verified_bytes` with a prebuilt Rattle compiler. It runs only when started by hand.

### Changed
- `examples/verified_bytes` no longer depends on Rattle's standard library, which it didn't use.
- Long messages are wrapped in the terminal.

### Fixed
- `--diff` ignored edits that weren't committed. It still runs none of the repository's own programs.
- `RG021` missed `x∷[]` in the first case of an `elim`.
- The website and the command line treated two rare white space characters differently.
- The website's repository audit read only the first 60 files, and showed their score as the whole repository's. It now reads up to 400, code and builds first, and says when an audit is partial or a download failed.
- The website suggested a repository that no longer exists. A weekly check now looks for dead repository links.
- `RG006` missed AnTT holes with a dash in the name, such as `?number-digit`.

## [0.4.0] - 2026-12-24

The scanner now reads Rattle's own syntax, and scores will change, mostly down. The terminal report prints findings first and the verdict last, with at most 10 findings for each rule.

### Changed
- **`VERIFIED_CLEAN` is gone.** This tool verifies nothing, so the verdict is now `NO_FINDINGS`, or `MINOR_FINDINGS` when only low and info rules matched.
- **No score without code.** With no Rattle function to check, the verdict is `NOT_ENOUGH_DATA`, `trust_score` is `null` in JSON, and `--min-score` fails. It used to be `100 (A+)`.
- The examples are now written in AnTT's syntax rather than Lean's, and `verified_vec` is now `verified_bytes`.

### Added
- Eleven rules, most of them from Rattle's own list of contracts that mislead: `RG019` unproved modules, `RG020` trivial specs, `RG021` misleading patterns, `RG022` rewritten contracts, `RG023` unscanned source, `RG024` hidden or look-alike text, `RG025` unspecified mutation, `RG026` unlimited IO, `RG027` equality on opaque types, `RG028` specs and constants that changed beneath a contract, and `RG029` changed audit settings.
- `scan --baseline` and `--write-baseline`, to fail only on new findings, and `--new-only` for a diff.
- `review` prints the contracts and definitions that a person has to read. `explain RG001` explains a rule.
- `--format github` for annotations, `--all`, and `--name=value` options.
- The action takes `baseline`, `new-only` and `annotations`.
- A Claude Code plugin and a pre-commit hook.
- `scripts/fuzz.mjs` runs mutated and hostile files through both engines, also in CI.
- `RG001`, `RG002` and `RG013` understand `×`, `⊎`, `∨₁`, function application and `--` comments in clauses.
- `RG006` finds AnTT's holes: `?`, `?name` and `{! e !}`.
- `RG009` covers a program's `main`, and accepts `spec` as a contract.
- `scripts/check_parity.mjs` fails CI if the browser and CLI engines disagree.
- Releases have SHA-256 files, and the install scripts check them.
- `RG003` also reads `.bazelrc` and `*.bazelrc` files. Thanks to @ds0008 for this first contribution (#12).

### Security
- Escape codes, text-direction marks, HTML and Markdown in scanned files can't act on a terminal, a job summary or an annotation any more.
- `--diff` turns off the scanned repository's own git hooks, filters, helper programs and lazy fetches.
- A clause with thousands of nested brackets crashed the scanner, and about 40 chained `→` could hang it.
- Files under a folder named `target` or `bazel-*`, links and files over 16 MB were skipped without a word.
- A report says which rules and files its settings hid.
- `--html` and `--write-baseline` don't write through a link.
- Workflows pin each action to a commit, and releases have signed build provenance.

### Fixed
- The action stopped before its summary if `rattle-guard.toml` set `fail_on` or `min_score`.
- SARIF paths were wrong when the scanned folder was below the repository's root. Alerts now have fingerprints, so they survive moved lines.
- `--diff` missed files with names that aren't ASCII.
- `#[partial]` functions counted as total in a `#![total]` crate, and `extern "Rattle"` counted as foreign.
- Piping into `head` no longer ends in a panic.
- A `'"'` literal hid the rest of its file from every rule. Raw strings and nested comments are handled too.
- `proved` set to `False` on the next line or through a variable, and `axioms` set through a variable, were missed.
- `--diff` compared nothing when the target was below the repo's root, compared with the tip of the base branch rather than the merge base, mixed up functions that share a name, and missed a contract that was replaced by a weaker one.
- `--diff` refuses a ref that starts with `-`, which git would read as an option.
- False positives: `-> !` functions with `ensures { ⊥ }`, functions with `Fn(..) -> ..` bounds, `extern "C" fn` with a body, and Bazel docstrings.

## [0.3.0] - 2026-12-23

### Added
- **Pure-Rust Expression Tautology & Contradiction Engine (`src/expr.rs`)**: parses contract expressions and evaluates constant arithmetic folding (`1 + 1 == 2`), reflexive identities (`x == x`, `a <= a`, `x - x == 0`), boolean algebra (`P || !P`, `P && !P`, `false => P`), complementary comparisons (`x < y || x >= y`), contradictory bounds (`x > 5 && x < 3`), and unsigned-domain contradictions (`x < 0` on `u32`) for `RG001`, `RG002`, and `RG013`.
- **`RG014` — Result-Disconnected Postcondition** (`High`, `Spec Soundness`): catches pure `pub fn` return contracts that never mention `result`.
- **`RG015` — Weakened Contract in Diff** (`High`, `Spec Soundness`): in `--diff <BASE_REF>` mode, detects removed `#[total]`, removed `ensures`, dropped `ensures` conjuncts, or strengthened `requires` compared to the base git ref.
- **`RG016` — Redundant Unsigned Type Bound** (`Medium`, `Spec Soundness`): flags `ensures` clauses on unsigned integer return types that only restate type bounds (`result >= 0`, `result <= 255` on `u8`).
- Ported the expression evaluator and `RG014`–`RG016` to the browser auditor (`site/engine.js`) with new Live Sandbox presets.

## [0.2.0] - 2026-12-22

### Added
- **`RG013` — Vacuous `panics_only_if` Clause** (`High`, `Spec Soundness`): catches `panics_only_if { true }`, `⊤`, and `() ≡ ()` clauses that waive panic freedom (closes #2).
- **Zero-dependency `rattle-guard.toml` config support** (`--config <FILE>` and auto-discovery) for `ignore`, `disable_rules`, `min_score`, and `fail_on` (closes #1).
- **PR-only `--diff <BASE_REF>` mode** using safe `Command::new("git")` (no shell interpolation) to audit only changed files in Pull Requests (closes #3).
- **`rattle-guard init [PATH] [--force]`** command to scaffold `.github/workflows/rattle-guard.yml` with SARIF upload (closes #4).
- Added `config` and `diff-base` inputs to `action.yml` (passed via `env:`).
- Added **How `rattle-guard` Compares** table to `README.md`.
- Added **State of the Rattle Ecosystem — Day 5** audit report (`docs/ecosystem-report.md`) and editorial chart (`assets/ecosystem-report.png`).

## [0.1.1] - 2026-12-22

### Security
- **Fixed GitHub Actions script injection** in `action.yml` by passing all `${{ inputs.* }}` via `env:` instead of direct shell interpolation.
- **Symlink-loop & DoS protection** in `src/scanner.rs`: skips symlinks (`entry.file_type()`), caps recursion depth at 64, and skips files larger than 16 MiB.
- **HTML Dashboard XSS & CSP hardening** in `src/output/html.rs`: escapes single quotes (`&#39;`) and adds a strict `Content-Security-Policy` meta tag.

### Fixed (Validated Against 542 Real `anthropics/rattle` Files)
- Added file-level `#![total]` attribute recognition (eliminated 20 false-positive `RG010` findings on `examples/rounding`).
- Added named contract clause parsing (`requires has_size { ... }`, `ensures ok { ... }`) matching `examples/chunks`.
- Ignored restricted visibility functions (`pub(crate) fn`, `pub(super) fn`) in `RG009`/`RG010`.
- Scoped `.antt` `RG006` (`sorry` / `admit`) detection to standalone proof tactics/bodies, eliminating false positives when `admit` is a variable or constructor argument name (as in `examples/exprc`).
- Downgraded `proved = False` under `tests/` / `test/` Bazel directories from `RG003` (Critical) to `RG012` (Info).
- Capped cumulative `Medium` (`-30`) and `Low` (`-10`) scoring penalties so large verified crates aren't artificially scored `0/100 (F)` from hygiene notes.

### Added
- Cross-platform CI matrix (`ubuntu-latest`, `macos-latest`, `windows-latest`) with least-privilege `permissions: contents: read`.
- Automated multi-platform release workflow (`.github/workflows/release.yml`) for Linux, macOS (arm64 & x86_64), and Windows.
- Weekly Dependabot config for `github-actions`.
- Issue templates (`bug_report.yml`, `feature_request.yml`, `new_rule.yml`, `config.yml`), PR template, `CODE_OF_CONDUCT.md`, and `docs/rules.md`.

## [0.1.0] - 2026-12-22

### Added
- Initial zero-dependency Rust CLI implementing 12 TCB rules (`RG001`–`RG012`) mapped to `anthropics/rattle`'s `THREAT_MODEL.md`.
- Comment- and string-aware scanner for `.rt`, `.antt`, `BUILD.bazel`/`BUILD`/`*.bzl`, and `*.verdict.axioms`.
- Output formats: Pretty ANSI terminal report, JSON, SARIF 2.1.0, Markdown Job Summary, shields.io/inline SVG badge, and self-contained interactive HTML TCB Dashboard.
- Composite GitHub Action (`action.yml`), CI workflow, SVG banner, and example crates (`examples/verified_vec` & `examples/ai_cheated_crate`).
