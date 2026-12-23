# Rule Reference (`RG001`–`RG013`)

Every rule in `rattle-guard` maps directly to a trust assumption or loophole documented in
[`anthropics/rattle/rattle/docs/THREAT_MODEL.md`](https://github.com/anthropics/rattle/blob/main/rattle/docs/THREAT_MODEL.md).

---

## `RG001` — Vacuous Postcondition (**CRITICAL**)

Flags `ensures { true }`, `ensures { ⊤ }`, `ensures { () ≡ () }`, `ensures { () == () }`, or `ensures { () }` (including named clauses such as `ensures ok { true }`).

**Bad:**
```rust
#[total]
pub fn validate(buf: &[u8]) -> bool
    ensures { true }
{
    true
}
```

**Good:**
```rust
#[total]
pub fn is_empty(&self) -> bool
    ensures { result ≡ (self.len == 0) }
{
    self.len == 0
}
```

---

## `RG002` — Contradictory Precondition (**CRITICAL**)

Flags `requires { false }`, `requires { ⊥ }`, `requires { 0 ≡ 1 }`, or `requires { 0 == 1 }`. A contradictory precondition makes the function vacuously proved for any body.

**Bad:**
```rust
#[total]
pub fn parse(len: usize) -> usize
    requires { false }
    ensures { result ≡ len }
{
    len
}
```

---

## `RG003` — Unproved Build Target (**CRITICAL**)

Flags `proved = False`, `--unproved`, or `--output_groups=code` in production Bazel files (`BUILD.bazel`, `BUILD`, `*.bzl`).

> **Note:** Under `tests/` or `test/` directories, `proved = False` is automatically downgraded to **`RG012` (INFO)** so negative/refusal test harnesses do not trigger critical failures.

---

## `RG004` — Foreign FFI Axiom Boundary (**CRITICAL**)

Flags `extern` declarations in `.rt` files. Per Rattle's threat model, each foreign function contract becomes an unverified axiom—one false axiom voids every guarantee including memory safety—and drops verification from x86-64 machine code back to MIR.

---

## `RG005` — Opted-In Proof Axiom (**HIGH**)

Flags non-empty `axioms = [...]` in Bazel build rules and `axiom` / `postulate` declarations in `.antt` files.

---

## `RG006` — Incomplete Proof Hole (**HIGH**)

Flags `todo!` / `unimplemented!` in `.rt` files and standalone `sorry` / `admit` tactics in `.antt` files.

> **Smart scoping:** Using `admit` as a variable or constructor argument name (e.g., `(KernelReq.receive call admit is_released)`) does **not** trigger `RG006`.

---

## `RG007` — Active Verdict Axioms Artifact (**HIGH**)

Flags every non-empty, non-comment entry inside `*.verdict.axioms` files generated during Rattle verification.

---

## `RG008` — Unsafe Block or Impl Surface (**MEDIUM**)

Flags `unsafe` blocks, `unsafe fn`, and `unsafe impl` in `.rt` files so reviewers can inspect separation-logic invariants.

---

## `RG009` — Public Function Missing Contract (**MEDIUM**)

Flags truly public functions (`pub fn`, `pub unsafe fn`, `pub const fn`, `pub async fn`) that omit an `ensures { ... }` postcondition. Restricted-visibility helpers (`pub(crate)`, `pub(super)`) are excluded.

---

## `RG010` — Public Function Missing `#[total]` (**LOW**)

Flags public functions that omit `#[total]` (either directly on the function or via a module-level `#![total]` attribute).

---

## `RG011` — Prechecked Proof Trust (**MEDIUM**)

Flags `prechecked_proofs` in Bazel build rules, which shifts trust to the external artifact producer.

---

## `RG012` — Commented-Out Contract, Test Unproved Target, or Suppression (**INFO**)

Flags:
- Commented-out `// requires ...` or `// ensures ...` lines
- `rattle-guard:ignore` or `allow(unverified)` suppressions
- `proved = False` inside `tests/` or `test/` Bazel directories

---

## `RG013` — Vacuous `panics_only_if` Clause (**HIGH**)

Flags `panics_only_if { true }`, `panics_only_if { ⊤ }`, `panics_only_if { () ≡ () }`, or named variants in `.rt` files that effectively waive panic freedom.

**Bad:**
```rust
#[total]
pub fn always_may_panic(x: usize) -> usize
    ensures { result ≡ x }
    panics_only_if { true }
{
    x
}
```

**Good:**
```rust
pub fn each_chunk<T, F>(items: &mut [T], size: usize, work: &F)
    panics_only_if { (call : _) × (it : _) × F-Fn.call-allows call work it panic }
```

---

## `RG014` — Result-Disconnected Postcondition (**HIGH**)

Flags a pure `pub fn` (no `&mut` parameters) with an explicit non-unit return type (`-> T`, `T != ()`) whose non-vacuous `ensures` contract never references `result`.

---

## `RG015` — Weakened Contract in Diff (**HIGH**)

In `--diff <BASE_REF>` mode, compares modified `.rt` files against `git show <BASE_REF>:<path>` and flags existing `pub fn` declarations that:
- removed `#[total]` (or module `#![total]`),
- removed `ensures` completely,
- dropped postcondition conjuncts (`&&` / `∧`), or
- added a new `requires` precondition.

---

## `RG016` — Redundant Unsigned Type Bound (**MEDIUM**)

Flags postconditions on unsigned integer return types (`u8`, `u16`, `u32`, `u64`, `u128`, `usize`) that only assert bounds already guaranteed by the type system (e.g. `ensures { result >= 0 }` or `ensures { result <= 255 }` on `-> u8`).
