# Contributing to `rattle-guard`

Thank you for your interest in contributing to `rattle-guard`!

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
