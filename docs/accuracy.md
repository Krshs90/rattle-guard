# Accuracy

What `rattle-guard` 0.15.1 catches, and what it misses. `scripts/accuracy.py` writes this page from [these cases](../accuracy/cases.md), and CI fails if it is out of date.

**It caught 39 of 39 cases, and raised no false alarms on the 39 fixed versions.**

| Cases | Caught | Missed |
| :--- | ---: | ---: |
| Easy to write by accident | 18 | 0 |
| Everyday weak contracts | 11 | 0 |
| Proof shortcuts | 10 | 0 |

The first run, in December 2026, caught 28 of these 39. Each miss led to a new check, so a full score here says that the checks do what they were written for. **It isn't a score out of 100 for your code, and doesn't mean that nothing gets past it.** To keep them honest, each check was also tried on about 50,000 files of public Rattle code, and `tests/regressions.rs` has ways of writing the same mistakes that these cases don't use.

A case counts as caught if something fires on the misleading version and not on the fixed one. `passes` means that `rattle-guard passes` shows a wrong answer that the contract allows.

## How far to trust this

- **These cases don't measure how often it is right on your code.** Many of its rules were written from the same list that the first part follows, so expect it to do worse on ways to mislead that nobody has listed.
- **The examples are small and ours.** Rattle hasn't compiled them.
- **Rattle's list has 78 items, and this covers its first two groups, which have 36.** The [cases](../accuracy/cases.md#not-shown-here) name the ones without an example. rattle-guard misses nearly all of those, since they turn on names, traits or proofs that it doesn't follow.

If it gets something wrong, [open an issue](https://github.com/ProofGap/rattle-guard/issues) with the contract. It can become a case here.

## Easy to write by accident

| Case | Caught by |
| :--- | :--- |
| A constant in a pattern (item 1) | RG021, RG044 |
| A parameter in a pattern (item 1) | RG021, RG044, `passes` |
| A misspelled constructor (item 1) | RG021 |
| A variant behind a reference (item 2) | RG021, RG044 |
| A literal with a suffix (item 3) | RG021, RG044 |
| A literal with a sign (item 3) | RG021 |
| A variant in a `let` (item 4) | RG021 |
| An operator with no spaces around it (item 4) | RG021 |
| A comment that ends a clause early (item 6) | RG016, RG055, `passes` |
| A subtraction that stops at 0 (item 6) | `passes` |
| A constant that a change edits (item 10) | RG028, `passes` |
| A `let` that takes a parameter's name (item 12) | RG021, `passes` |
| A quantifier that takes a parameter's name (item 12) | RG021, `passes` |
| A precondition on a value from the future (item 20) | RG030 |
| A `spec` that drops the crate's `#![total]` (item 26) | RG010 |
| Two cells that are always equal (item 31) | RG027 |
| Two weak pointers that are always equal (item 32) | RG027 |
| Two buffers that are always equal (item 33) | RG027 |

## Everyday weak contracts

| Case | Caught by |
| :--- | :--- |
| Only a bound | RG055, `passes` |
| A range that forgets the input | RG055, `passes` |
| A check that may always say no | RG057, `passes` |
| One of two, without saying which | RG055, `passes` |
| Only what the type already says | RG016, `passes` |
| A promise about the input | RG014, `passes` |
| A precondition that nothing meets | RG002 |
| Sorted, but maybe not the same items | RG031 |
| An option that may always be empty | RG057, `passes` |
| A buffer that nothing describes | RG025, `passes` |
| A definition that is always true | RG020 |

## Proof shortcuts

| Case | Caught by |
| :--- | :--- |
| A target built without proofs | RG003 |
| The same, through a variable | RG003 |
| A module that isn't proved | RG019 |
| An allowed axiom | RG005 |
| An unfinished proof | RG006 |
| An unfinished proof with a dash in its name | RG006 |
| Foreign code with a contract | RG004, RG008 |
| A contract that a change weakens | RG015, RG055, `passes` |
| A `requires` that a change adds | RG015 |
| A name with a letter from another alphabet | RG014, RG024 |
