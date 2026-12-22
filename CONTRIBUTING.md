# Contributing to `rattle-guard`

Thank you for your interest in contributing to `rattle-guard`!

## Development Philosophy

- **Zero runtime dependencies**: `rattle-guard` compiles cleanly using only the Rust standard library (`std`). Please keep `[dependencies]` empty so builds remain instant, auditable, and reproducible.
- **Grounded in Rattle's Threat Model**: Every rule (`RG001`–`RG012` and beyond) must correspond to a concrete verification gap or trust boundary documented in `anthropics/rattle` (`rattle/docs/THREAT_MODEL.md`).
- **Low false-positive rate**: Comments and string literals must never trigger false positives (except `RG012`, which specifically checks for commented-out contracts).

## Local Checks

Before opening a pull request, please ensure all checks pass:

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
```

## Adding a New Rule

1. Register the rule metadata in `src/rules.rs` (`RG0XX`).
2. Add the detection logic in `src/scanner.rs`.
3. Add both positive and negative test cases in `tests/integration.rs`.
4. Document the rule in the README rule matrix.
