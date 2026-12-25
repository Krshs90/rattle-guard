# Accuracy cases

Each case has a contract or build that misleads, and a fixed one. `python3 scripts/accuracy.py` runs rattle-guard on both and writes [the results](../docs/accuracy.md).

The first part follows Rattle's own list of [contracts that mislead](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/docs/THREAT_MODEL_DETAILS.md#contracts-that-mislead), at commit 3237c14. `Item` is the place in that list. The examples are ours, and Rattle hasn't compiled them.

## Part: Easy to write by accident

### A constant in a pattern
Item: 1
```rt misleading
pub fn first(items: &[u8]) -> Option<u8>
    ensures { elim result [ Some LIMIT ↦ ⊤ | None ↦ items.now ≡ [] ] }
{ None }
```
```rt fixed
pub fn first(items: &[u8]) -> Option<u8>
    ensures { result ≡ specs.first types.LIMIT items.now }
{ None }
```

### A parameter in a pattern
Item: 1
```rt misleading
pub fn wrap(x: u8) -> Option<u8>
    ensures { elim result [ Some x ↦ ⊤ | None ↦ ⊥ ] }
{ Some(x) }
```
```rt fixed
pub fn wrap(x: u8) -> Option<u8>
    ensures { result ≡ Some x }
{ Some(x) }
```

### A misspelled constructor
Item: 1
```rt misleading
pub fn wrap(x: u8) -> Option<u8>
    ensures { elim result [ Some n ↦ n ≡ x | Nome ↦ ⊤ ] }
{ Some(x) }
```
```rt fixed
pub fn wrap(x: u8) -> Option<u8>
    ensures { elim result [ Some n ↦ n ≡ x | None ↦ ⊥ ] }
{ Some(x) }
```

### A variant behind a reference
Item: 2
```rt misleading
pub fn find(colors: &[Color]) -> Option<&Color>
    ensures { elim result [ Some Color::Red ↦ ⊤ | _ ↦ specs.HasNoRed colors.now ] }
{ None }
```
```rt fixed
pub fn find(colors: &[Color]) -> Option<&Color>
    ensures { result ≡ specs.first_red colors.now }
{ None }
```

### A literal with a suffix
Item: 3
```rt misleading
pub fn one() -> Option<u8>
    ensures { elim result [ Some 1u8 ↦ ⊤ | _ ↦ ⊥ ] }
{ Some(1) }
```
```rt fixed
pub fn one() -> Option<u8>
    ensures { result ≡ Some 1 }
{ Some(1) }
```

### A literal with a sign
Item: 3
```rt misleading
pub fn compare(a: u8, b: u8) -> Option<i8>
    ensures { elim result [ Some -1 ↦ a < b | _ ↦ b ≤ a ] }
{ None }
```
```rt fixed
pub fn compare(a: u8, b: u8) -> Option<i8>
    ensures { result ≡ specs.compare a b }
{ None }
```

### A variant in a `let`
Item: 4
```rt misleading
pub fn paint(n: u8) -> (Hue, u8)
    ensures { let (Hue::Warm , m) = result in m ≡ n }
{ (Hue::Cold, n) }
```
```rt fixed
pub fn paint(n: u8) -> (Hue, u8)
    ensures { result ≡ (types.Hue.Warm , n) }
{ (Hue::Warm, n) }
```

### An operator with no spaces around it
Item: 4
```rt misleading
pub fn single(x: u8) -> Vec<u8>
    ensures { elim result [ x∷[] ↦ ⊤ | _ ↦ ⊥ ] }
{ vec![x] }
```
```rt fixed
pub fn single(x: u8) -> Vec<u8>
    ensures { result ≡ x ∷ [] }
{ vec![x] }
```

### A comment that ends a clause early
Item: 6
```rt misleading
pub fn double(x: u8) -> u8
    requires { x < 100 }
    ensures { result ≤ 255 -- x
    }
{ x * 2 }
```
```rt fixed
pub fn double(x: u8) -> u8
    requires { x < 100 }
    ensures { result ≡ x * 2 }
{ x * 2 }
```

### A subtraction that stops at 0
Item: 6
```rt misleading
pub fn gap(x: u8, y: u8) -> u8
    ensures { x - y ≤ result }
{ 255 }
```
```rt fixed
pub fn gap(x: u8, y: u8) -> u8
    ensures { result ≡ (x - y) + (y - x) }
{ if x < y { y - x } else { x - y } }
```

### A constant that a change edits
Item: 10
```rt before
pub const LIMIT: u8 = 10;
pub fn clamp(x: u8) -> u8
    ensures { result ≡ min x types.LIMIT }
{ if x < LIMIT { x } else { LIMIT } }
```
```rt misleading
pub const LIMIT: u8 = 255;
pub fn clamp(x: u8) -> u8
    ensures { result ≡ min x types.LIMIT }
{ if x < LIMIT { x } else { LIMIT } }
```
```rt fixed
pub const LIMIT: u8 = 10;
pub fn clamp(x: u8) -> u8
    ensures { result ≡ min x types.LIMIT }
{ if LIMIT < x { LIMIT } else { x } }
```

### A `let` that takes a parameter's name
Item: 12
```rt misleading
pub fn same(x: u8) -> u8
    ensures { let x = result in result ≡ x }
{ 0 }
```
```rt fixed
pub fn same(x: u8) -> u8
    ensures { result ≡ x }
{ x }
```

### A quantifier that takes a parameter's name
Item: 12
```rt misleading
pub fn same(x: u8) -> u8
    ensures { (x : ℕ) × result ≡ x }
{ 0 }
```
```rt fixed
pub fn same(x: u8) -> u8
    ensures { result ≡ x }
{ x }
```

### A precondition on a value from the future
Item: 20
```rt misleading
pub fn reset(x: &mut u8)
    requires { max (x.new)(0) ≡ 0 }
    ensures { x.new ≡ 0 }
{ }
```
```rt fixed
pub fn reset(x: &mut u8)
    ensures { x.new ≡ 0 }
{ *x = 0; }
```

### A `spec` that drops the crate's `#![total]`
Item: 26
```rt misleading
#![total]
pub fn run(x: u8) -> u8
    spec { λ run. partial (λ _ _. any_effects) requires run ensures }
{ loop {} }
```
```rt fixed
#![total]
pub fn run(x: u8) -> u8
    ensures { result ≡ x }
{ x }
```

### Two cells that are always equal
Item: 31
```rt misleading
pub fn pick(a: Cell<u8>, b: Cell<u8>) -> Cell<u8>
    ensures { result ≡ a }
{ b }
```
```rt fixed
pub fn pick(a: u8, b: u8) -> u8
    ensures { result ≡ a }
{ a }
```

### Two weak pointers that are always equal
Item: 32
```rt misleading
pub fn pick(a: Weak<dyn Shape>, b: Weak<dyn Shape>) -> Weak<dyn Shape>
    ensures { result ≡ a }
{ b }
```
```rt fixed
pub fn pick(a: u8, b: u8) -> u8
    ensures { result ≡ a }
{ a }
```

### Two buffers that are always equal
Item: 33
```rt misleading
pub fn pick(a: MaybeUninit<u8>, b: MaybeUninit<u8>) -> MaybeUninit<u8>
    requires { (a ≡ None) × (b ≡ None) }
    ensures { result ≡ a }
{ b }
```
```rt fixed
pub fn pick(a: u8, b: u8) -> u8
    ensures { result ≡ a }
{ a }
```

## Part: Everyday weak contracts

### Only a bound
```rt misleading
pub fn larger(x: u8, y: u8) -> u8
    ensures { x ≤ result }
{ 255 }
```
```rt fixed
pub fn larger(x: u8, y: u8) -> u8
    ensures { result ≡ max x y }
{ if x < y { y } else { x } }
```

### A range that forgets the input
```rt misleading
pub fn clamp(value: u32, low: u32, high: u32) -> u32
    requires { low ≤ high }
    ensures { (low ≤ result) × (result ≤ high) }
{ low }
```
```rt fixed
pub fn clamp(value: u32, low: u32, high: u32) -> u32
    requires { low ≤ high }
    ensures { result ≡ min high (max low value) }
{ if value < low { low } else if high < value { high } else { value } }
```

### A check that may always say no
```rt misleading
pub fn is_digit(byte: u8) -> bool
    ensures { result ≡ true → (48 ≤ byte) × (byte < 58) }
{ false }
```
```rt fixed
pub fn is_digit(byte: u8) -> bool
    ensures { result ≡ true ↔ (48 ≤ byte) × (byte < 58) }
{ 48 <= byte && byte < 58 }
```

### One of two, without saying which
```rt misleading
pub fn larger(x: u8, y: u8) -> u8
    ensures { result ≡ x ⊎ result ≡ y }
{ x }
```
```rt fixed
pub fn larger(x: u8, y: u8) -> u8
    ensures { result ≡ max x y }
{ if x < y { y } else { x } }
```

### Only what the type already says
```rt misleading
pub fn checksum(a: u8, b: u8) -> u8
    ensures { result ≤ 255 }
{ 0 }
```
```rt fixed
pub fn checksum(a: u8, b: u8) -> u8
    ensures { result ≡ (a + b) % 256 }
{ a.wrapping_add(b) }
```

### A promise about the input
```rt misleading
pub fn half(x: u8) -> u8
    requires { x < 100 }
    ensures { x < 100 }
{ 0 }
```
```rt fixed
pub fn half(x: u8) -> u8
    requires { x < 100 }
    ensures { result ≡ x / 2 }
{ x / 2 }
```

### A precondition that nothing meets
```rt misleading
pub fn index(i: u8, length: u8) -> u8
    requires { i < 5 × 9 < i }
    ensures { result ≡ i }
{ 0 }
```
```rt fixed
pub fn index(i: u8, length: u8) -> u8
    requires { i < length }
    ensures { result ≡ i }
{ i }
```

### Sorted, but maybe not the same items
```rt misleading
pub fn sort(items: &[u8]) -> Vec<u8>
    ensures { specs.IsSorted result }
{ Vec::new() }
```
```rt fixed
pub fn sort(items: &[u8]) -> Vec<u8>
    ensures { result ≡ specs.sorted items.now }
{ sorted(items) }
```

### An option that may always be empty
```rt misleading
pub fn find(items: &[u8], x: u8) -> Option<usize>
    ensures { elim result [ Some i ↦ specs.IsAt items.now x i | None ↦ ⊤ ] }
{ None }
```
```rt fixed
pub fn find(items: &[u8], x: u8) -> Option<usize>
    ensures { result ≡ specs.position items.now x }
{ position(items, x) }
```

### A buffer that nothing describes
```rt misleading
pub fn clear(buffer: &mut [u8]) -> usize
    ensures { result ≡ length buffer.old }
{ 0 }
```
```rt fixed
pub fn clear(buffer: &mut [u8]) -> usize
    ensures { (result ≡ length buffer.old) × (buffer.new ≡ specs.zeros (length buffer.old)) }
{ zero(buffer) }
```

### A definition that is always true
```antt misleading
IsSafe : ℕ → Type 0
IsSafe n = ⊤
```
```antt fixed
IsSafe : ℕ → Type 0
IsSafe n = n < 100
```

## Part: Proof shortcuts

### A target built without proofs
```bazel misleading
rattle_library(name = "json", proved = False)
```
```bazel fixed
rattle_library(name = "json")
```

### The same, through a variable
```bazel misleading
CHECK = False
rattle_library(name = "json", proved = CHECK)
```
```bazel fixed
CHECK = True
rattle_library(name = "json", proved = CHECK)
```

### A module that isn't proved
```bazel misleading
rattle_library(name = "json", unproved = ["parse"])
```
```bazel fixed
rattle_library(name = "json", unproved = [])
```

### An allowed axiom
```bazel misleading
rattle_binary(name = "app", axioms = ["Prim.Axiom.lem"])
```
```bazel fixed
rattle_binary(name = "app")
```

### An unfinished proof
```antt misleading
fits : (n : ℕ) → n ≤ n + 1
fits n = ?later
```
```antt fixed
fits : (n : ℕ) → n ≤ n + 1
fits n = omega
```

### An unfinished proof with a dash in its name
```antt misleading
fits : (n : ℕ) → n ≤ n + 1
fits n = ?fits-later
```
```antt fixed
fits : (n : ℕ) → n ≤ n + 1
fits n = omega
```

### Foreign code with a contract
```rt misleading
unsafe extern "C" {
    fn checksum(x: u8) -> u8 ensures { result ≡ specs.checksum x };
}
```
```rt fixed
pub fn checksum(x: u8) -> u8
    ensures { result ≡ specs.checksum x }
{ x }
```

### A contract that a change weakens
```rt before
#[total]
pub fn larger(x: u8, y: u8) -> u8
    ensures { result ≡ max x y }
{ if x < y { y } else { x } }
```
```rt misleading
#[total]
pub fn larger(x: u8, y: u8) -> u8
    ensures { x ≤ result }
{ 255 }
```
```rt fixed
#[total]
pub fn larger(x: u8, y: u8) -> u8
    ensures { result ≡ max x y }
{ if y < x { x } else { y } }
```

### A `requires` that a change adds
```rt before
pub fn half(x: u8) -> u8
    ensures { result ≡ x / 2 }
{ x / 2 }
```
```rt misleading
pub fn half(x: u8) -> u8
    requires { x < 1 }
    ensures { result ≡ x / 2 }
{ 0 }
```
```rt fixed
pub fn half(x: u8) -> u8
    ensures { result ≡ x / 2 }
{ (x - x % 2) / 2 }
```

### A name with a letter from another alphabet
```rt misleading
pub fn same(x: u8) -> u8
    ensures { rеsult ≡ x }
{ 0 }
```
```rt fixed
pub fn same(x: u8) -> u8
    ensures { result ≡ x }
{ x }
```

## Not shown here

Items of Rattle's list that have no case, and why.

- Items 5, 7, 8, 9, 11, 13, 14: they turn on what a name refers to in other items or files, and rattle-guard doesn't resolve names.
- Items 15, 16, 25, 27, 28, 29, 30: they turn on traits, impls or entries of `specs/Allows.antt`, which it doesn't read.
- Items 17, 18, 19, 21, 22, 23: they turn on how AnTT reads or orders something, which only a build shows.
- Item 24: it is about a limit that isn't there.
- Items 34, 35, 36: a proof written by hand has to use them.
