# Contributing to `rattle-guard`

Thanks for helping! You don't need to know Rust for most of this.

## Ways to help

| Time | What | Where |
| :--- | :--- | :--- |
| 2 minutes | Tell us about a contract that passed and shouldn't have, or a false alarm | [New issue](https://github.com/ProofGap/rattle-guard/issues/new/choose) |
| 5 minutes | Join the [bug hunt](#bug-hunt), with a number that nobody has tried | [`scripts/fuzz.mjs`](scripts/fuzz.mjs) |
| 5 minutes | Run `rattle-guard scan .` on your project, and say what was wrong or unclear | [New issue](https://github.com/ProofGap/rattle-guard/issues/new/choose) |
| 15 minutes | Add a test case: one contract that misleads, and the same one fixed. It is plain Markdown | [`accuracy/cases.md`](accuracy/cases.md) |
| 15 minutes | Judge the findings of our last audit, without looking at our calls first | [The blank sheet](accuracy/seventh-audit-blank.csv) |
| 30 minutes | Add a case to the golden set: two contracts, and code for both. Rattle decides if it fits | [`accuracy/golden.json`](accuracy/golden.json) |
| 30 minutes | Make a room for the game: a contract, a wrong answer that it accepts, and a map | [`site/play/levels.js`](site/play/levels.js), [`rooms.js`](site/play/rooms.js) |
| 30 minutes | Make a rule easier to understand, with a better example or plainer words | [`docs/rules.md`](docs/rules.md) |
| An hour | Run the benchmark on a coding agent that you have an account for | [`bench/`](bench/README.md) |
| An afternoon | Write a rule | [Adding a rule](#adding-a-new-rule) |

**What to run for each:**

- **A test case:** `cargo build --release`, then `python3 scripts/accuracy.py`. A case that nothing catches yet is welcome. It goes on the page as missed until somebody fixes it.
- **A golden case:** `python3 scripts/golden.py --rattle --only ID`, with Rattle and Bazel. Without them, send it as it is, and we run it.
- **A room:** the game has a button for it. [Make one](https://proofgap.github.io/rattle-guard/play/), send us the link in an issue, and the best ones go into the game.
- **A room in the code:** `node scripts/check_levels.mjs`. It checks that the wrong answer passes, and that everything can be reached. `python3 scripts/play_game.py` plays the whole game in Chrome.
- **Words only:** `python3 scripts/rule_pages.py` makes the web page again.

**Money:** the project is free, and stays free. If there is a Sponsor button at the top of the repository, it goes to the person who maintains it. Nothing here is kept back for sponsors, and sponsoring changes no result, no rule and no place in a comparison.

**First pull request?** Say so in it, and leave it unfinished if you get stuck. We would rather finish one with you than not get it.

## Bug hunt

We want to hear about each way to break this. **You don't need to know Rust, and a small one counts.**

| What counts | How to try |
| :--- | :--- |
| **It passes, and it shouldn't.** A contract, build or pull request that says less than it seems to | Write one, and run `rattle-guard scan`. [Report it](https://github.com/ProofGap/rattle-guard/issues/new?template=missed_case.yml) |
| **A false alarm.** It flags something that is fine | Run it on a project that you know. [Report it](https://github.com/ProofGap/rattle-guard/issues/new?template=false_alarm.yml) |
| **It crashes, hangs or takes over 10 seconds** on one file | `node scripts/fuzz.mjs 15 SEED`, with any number as `SEED`. [Report it](https://github.com/ProofGap/rattle-guard/issues/new?template=bug_report.yml) |
| **The website and the command line disagree** | Scan the same file with both. [Report it](https://github.com/ProofGap/rattle-guard/issues/new?template=bug_report.yml) |
| **It reads, writes or runs something that it shouldn't** | [Tell us in private](https://github.com/ProofGap/rattle-guard/security/advisories/new), please, and not in an issue |

Each one that we can repeat becomes a test, with your name in the changelog if you want it there. There is no money in it, since the project has none.

**Found so far**

| Who | What | Fixed in |
| :--- | :--- | :--- |
| [kantorcodes](https://github.com/kantorcodes) | Settings were read through a symbolic link | 0.13.0 |
| Our own fuzzer, seed 69 | One line of "for all" kept `cheat` busy for over two minutes | 0.13.1 |

## Development Philosophy

- **Zero runtime dependencies**: `rattle-guard` compiles cleanly using only the Rust standard library (`std`). Please keep `[dependencies]` empty so builds remain instant, auditable, and reproducible.
- **Grounded in Rattle's Threat Model**: Every rule must correspond to a concrete verification gap or trust boundary documented in `anthropics/rattle` (`rattle/docs/THREAT_MODEL.md`).
- **Low false-positive rate**: Comments and string literals must never trigger false positives (except `RG012`, which specifically checks for commented-out contracts).

## Local Checks

Before opening a pull request, please ensure all checks pass:

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
node scripts/check_parity.mjs
node scripts/fuzz.mjs 10
python3 scripts/accuracy.py
(cd editors/vscode && npm test)
```

With [AnTT](https://github.com/anthropics/rattle/tree/main/antt) built, set `ANTT` to the program and `ANTT_LIB` to `antt/lib`. Then `cargo test` also tests `prove`, and `python3 scripts/check_with_antt.py` checks this tool's arithmetic against AnTT's. `python3 scripts/check_rules_with_antt.py` has AnTT prove what the rules RG001 and RG002 say of random contracts. With `--table FILE` it writes down each one where they disagree.

`scripts/accuracy.py` rewrites `docs/accuracy.md` from `accuracy/cases.md`. A contract that fooled the tool makes a good new case, even if nothing catches it yet.

## Adding a New Rule

1. Register the rule metadata in `src/rules.rs` (`RG0XX`).
2. Add the detection logic in `src/scanner.rs`.
3. Do the same in `site/engine.js`, which is the browser's copy. `site/passes.js`, `eval.js`, `specs.js`, `says.js` and `suggest.js` are the copies of the files of those names in `src/`. The VS Code extension uses the same files. `check_parity.mjs` compares the two.
4. Add cases that must match and cases that must not to `tests/regressions.rs`, in real Rattle syntax.
5. Document the rule in `docs/rules.md` and the README, and run `python3 scripts/rule_pages.py`, which makes its web page.

After changing `examples/`, run `node scripts/check_parity.mjs --write-examples`.

## Releasing

1. Push the version bump and wait for CI. Then push the tag, and run `cargo publish`.
2. The release workflow installs the new Homebrew formula on a Mac and tests it. It can't push to `main`, which is protected, so once it is green, run this and push:

```sh
sh scripts/formula.sh v0.7.0 > Formula/rattle-guard.rb
git commit -am "chore: Homebrew formula for v0.7.0"
```

3. Run the **MCP Registry** workflow by hand, once crates.io has the version.
4. Upload the release's `.vsix` to the extension registries.
5. Run the **Publish packages** workflow by hand, for npm and PyPI. [docs/packages.md](docs/packages.md) has the setup that it needs once.
