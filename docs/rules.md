# Rule Reference

The examples use Rattle's own notation: `×` is "and", `⊎` is "or", `→` is "implies" and `⊤` is always true. `RG017` and `RG018` are reserved for open proposals.

Every rule in `rattle-guard` maps to a trust assumption or loophole documented in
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

Flags `todo!` and `unimplemented!` in `.rt` files, and AnTT's holes in `.antt` files: `?`, `?name` and the probe `{! e !}`. It also flags a leftover `sorry` or `admit`, which AnTT doesn't have but agents carry over from Lean and Rocq.

An operator such as `≤?`, or a variable that is called `admit`, doesn't count.

---

## `RG007` — Active Verdict Axioms Artifact (**HIGH**)

Flags every non-empty, non-comment entry inside `*.verdict.axioms` files generated during Rattle verification.

---

## `RG008` — Unsafe Block or Impl Surface (**MEDIUM**)

Flags `unsafe` blocks, `unsafe fn`, and `unsafe impl` in `.rt` files so reviewers can inspect separation-logic invariants.

---

## `RG009` — Public Function Missing Contract (**MEDIUM**)

Flags truly public functions (`pub fn`, `pub unsafe fn`, `pub const fn`, `pub async fn`) that omit an `ensures { ... }` or `spec { ... }`, and a program's `main` that also has no `always`. Restricted-visibility helpers (`pub(crate)`, `pub(super)`) are excluded.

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

In `--diff <BASE_REF>` mode, compares modified `.rt` files against the same file at the merge base and flags existing `pub fn` declarations that:
- removed `#[total]` (or module `#![total]`),
- removed `ensures` completely,
- dropped postcondition conjuncts (joined by `×`),
- no longer say what `result` equals, or
- added a new `requires` precondition.

---

## `RG016` — Redundant Unsigned Type Bound (**MEDIUM**)

Flags postconditions on unsigned integer return types (`u8`, `u16`, `u32`, `u64`, `u128`, `usize`) that only assert bounds already guaranteed by the type system (e.g. `ensures { result >= 0 }` or `ensures { result <= 255 }` on `-> u8`).

---

## `RG019` — Unproved Library Modules (**HIGH**)

Flags a non-empty `unproved = [...]` in a Bazel target. The library still builds as proved, but nothing checks the contracts in those modules.

---

## `RG020` — Trivial Spec Definition (**MEDIUM**)

Flags a top-level definition in `specs/` whose every equation is `⊤` or `Unit`. A contract that cites it looks specific and says nothing.

**Bad:**
```
abbrev pub IsSafe : ℕ → Type 0
IsSafe _ = ⊤
```

A definition that is `⊤` in one case and says more in another is fine.

---

## `RG021` — Misleading Constructor Pattern (**HIGH**)

Flags names that look like a test and only bind a new variable, so they match anything:

- `Some LIMIT`, `Some 1u8`, `Some -1` and `Some 'a'`, and the same after `Ok` and `Err`
- `x∷[]` or `n+1` in a pattern, since an operator without spaces is part of a name
- `let Hue::Warm = ..`
- a parameter's own name in a pattern or a `let`, as in `Some x`, which no longer means the parameter
- `Some Hue::Warm` where the result holds a reference

Rattle accepts it without a warning. See "Contracts that mislead" in [THREAT_MODEL_DETAILS.md](https://github.com/anthropics/rattle/blob/main/rattle/docs/THREAT_MODEL_DETAILS.md).

**Good:** `ensures { result ≡ Some types.LIMIT }`

---

## `RG022` — Rewritten Contract in Diff (**MEDIUM**)

In `--diff` mode, flags a `pub fn` whose `ensures` changed in a way that `RG015` can't call weaker. The new clause may be stronger, weaker or the same, so a person should compare the two.

---

## `RG023` — Unscanned Source (**MEDIUM**)

Flags a source that a build could use and this scan didn't read: a symbolic link that leads out of the scan, a file over 16 MB, or a folder nested more than 64 deep. A link to something else in the same scan is fine, and so are Bazel's own `bazel-*` links.

---

## `RG024` — Hidden or Look-alike Text (**HIGH**)

Flags text that may not mean what it shows:

- text-direction marks anywhere, even in comments, since they can reorder what a reader sees
- zero-width and other invisible characters in code
- a name that mixes Latin and Cyrillic letters, such as `specs.dоuble` with a Cyrillic `о`

Greek letters are normal in AnTT and are fine.

---

## `RG025` — Unspecified Mutation (**LOW**)

Flags a `pub fn` that takes a `&mut` when no `ensures` says what it is afterwards. `x.new` counts, and so does passing the whole `x` to a spec. `x.old` alone doesn't.

**Bad:**
```rattle
pub fn push(&mut self, value: u8) -> usize
    ensures { result ≡ length self.old }
```

**Good:** add `ensures { self.new ≡ self.old ++ [ value ] }`.

It's low because a cache or a scratch buffer often needs no promise. Parameters that start with `_`, and a `&mut F` for a closure, don't count.

---

## `RG026` — Unlimited IO (**MEDIUM**)

Flags a `pub fn` that is `#[unconfined]`, or has a `requires io` or `ensures io`, with no `always io` or `spec`. As Rattle's docs put it, such a contract allows any IO.

---

## `RG027` — Equality on an Opaque Type (**MEDIUM**)

Flags `result ≡ x` where both are a `Cell`, `RefCell`, `Mutex`, `RwLock`, atomic, `Weak` or the like. Clauses can't see inside these, so any two are equal, and a function that returns another one still meets the contract.

---

## `RG028` — Meaning Changed Beneath a Contract (**MEDIUM**)

In `--diff` mode, flags a definition in `specs/` whose text changed, and a constant with a new value that a contract in the same file cites as `types.NAME`. The contracts themselves look untouched in the diff. Comments and spacing don't count as a change.

---

## `RG029` — Audit Settings Changed (**HIGH**)

In `--diff` mode, flags a `rattle-guard.toml` that was added or edited, since it can turn rules off or leave files out. `disable_rules` can't turn this rule off.
