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
```

`scripts/accuracy.py` rewrites `docs/accuracy.md` from `accuracy/cases.md`. A contract that fooled the tool makes a good new case, even if nothing catches it yet.

## Adding a New Rule

1. Register the rule metadata in `src/rules.rs` (`RG0XX`).
2. Add the detection logic in `src/scanner.rs`.
3. Do the same in `site/engine.js`, which is the browser's copy. `site/passes.js` is the copy of `src/passes.rs`. `check_parity.mjs` compares the two.
4. Add cases that must match and cases that must not to `tests/regressions.rs`, in real Rattle syntax.
5. Document the rule in `docs/rules.md` and the README.

After changing `examples/`, run `node scripts/check_parity.mjs --write-examples`.
