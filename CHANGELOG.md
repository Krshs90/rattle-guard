# Changelog

All notable changes to `rattle-guard` are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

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
