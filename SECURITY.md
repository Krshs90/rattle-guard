# Security Policy

## Scope

`rattle-guard` is a read-only static analyzer for Rattle (`.rt`), AnTT (`.antt`), Bazel (`BUILD.bazel`, `BUILD`, `*.bzl`), and verdict axiom (`*.verdict.axioms`) files. It never executes scanned code, invokes a compiler, or performs network requests.

## Important Note on Rattle

Anthropic explicitly releases `anthropics/rattle` as an unmaintained research preview that is not security audited. `rattle-guard` helps surface specification loopholes, opted-in axioms, FFI boundaries, and unproved build targets—it does not replace formal proof checking or manual review of functional specifications.

## Reporting a Vulnerability

If you discover a security issue or parser bypass (e.g., a way to evade `RG001`–`RG012` on a real Rattle crate), please open a private security advisory on GitHub or report it via the repository's Security tab.
