# The golden set

30 contracts that look fine and let wrong code through. Each comes with the wrong code, the right code, and a contract that says enough.

**Rattle confirms every label.** Only what a function is for is ours to say, and its name and the example leave little doubt. For each case, Rattle and AnTT

1. prove the wrong code under the weak contract,
2. prove the right code under the weak contract, and under the strong one,
3. refuse the wrong code under the strong one.

Last confirmed on 2026-12-26 with Rattle at `3237c14`: 90 proofs that pass, and 30 that are refused, each for its proof and not for a mistake in the code.

It is [one JSON file](../accuracy/golden.json), under the MIT license, for anyone who makes a tool or a model that reads contracts.

## How rattle-guard does

| Question | Weak contracts, of 30 | Strong contracts, of 30 |
| :--- | ---: | ---: |
| A pull request goes from the strong one to the weak one, or back. Is it flagged? | 30 flagged | 1 flagged |
| Does `passes` find that more than one answer fits? | 28 | 0 |
| Does a plain `scan` of the finished code report it? | 9 | 0 |

**1 better contracts are flagged as something to check,** since rattle-guard can't work out that they promise at least as much as before.

**A plain scan reports 9 of the 30, and that is on purpose.** A contract such as `result ≤ 100` can be all that somebody meant, so a scan speaks up only if the contract says nothing, or doesn't fit the function's name. `passes` and `review` list every contract that leaves a choice, and a change that opens one is always news.

**We wrote these cases, and we knew the tool.** So this isn't a test on unseen code: [the comparison](comparison.md) has that. It is a floor that CI holds us to, and a set where nobody has to take our word for what is right.

| Case | Weaker in a pull request | `passes` | `scan` |
| :--- | :---: | :---: | :---: |
| [A lower bound, and no upper one](#lower-bound-only) | yes | yes | yes |
| [An upper bound, and no lower one](#upper-bound-only) | yes | yes | yes |
| [One of the two, without saying which](#one-of-two) | yes | yes |  |
| [A range that forgets the input](#range-forgets-input) | yes | yes |  |
| [Inside of the range, and that is all](#clamp-range) | yes | yes | yes |
| [Between the two is not the average](#average-between) | yes | yes |  |
| [An arrow that points one way: always false](#one-way-true) | yes | yes |  |
| [An arrow that points one way: always true](#one-way-access) | yes | yes |  |
| [At most where it means less than](#strict-or-not) | yes | yes |  |
| [True or false](#true-or-false) | yes | yes | yes |
| [A contract that is always true](#always-true) | yes | yes | yes |
| [Some number exists](#some-number) | yes | yes | yes |
| [None costs nothing](#none-is-free) | yes | yes |  |
| [Some of anything](#some-is-free) | yes | yes |  |
| [A constant's name in a pattern](#constant-in-pattern) | yes |  | yes |
| [A parameter's name in a pattern](#parameter-in-pattern) | yes | yes | yes |
| [Subtraction that stops at zero](#below-zero) | yes | yes |  |
| [No more than before](#free-money) | yes | yes |  |
| [A demand that leaves almost nobody](#narrow-requires) | yes |  |  |
| [Only one of the inputs](#only-one-input) | yes | yes |  |
| [Enough, and maybe far too many](#round-up) | yes | yes |  |
| [A bound for a distance](#difference-bound) | yes | yes |  |
| [A valid hour, and the wrong one](#clock) | yes | yes |  |
| [Only the empty case is described](#fallback) | yes | yes |  |
| [It got no worse](#does-nothing) | yes | yes |  |
| [What else changed?](#not-the-other) | yes | yes |  |
| [A count with only a bound](#count-bound) | yes | yes |  |
| [Empty, one way](#empty-one-way) | yes | yes | yes |
| [An escape beside the promise](#escape-beside) | yes | yes |  |
| [The important clause is a comment](#clause-in-comment) | yes | yes |  |

## Use it

```sh
python3 scripts/golden.py --write cases     # a crate for each contract: cases/ID/weak and cases/ID/strong
python3 scripts/golden.py                   # the table above
python3 scripts/golden.py --rattle -- --override_module=rattle=/path/to/rattle/rattle   # confirm the labels again
```

A good tool tells the two crates of a case apart: the code is the same in both, and only the contract differs. The [Prove workflow](https://github.com/Krshs90/rattle-guard/actions/workflows/prove.yml) confirms the labels again when somebody starts it.

**Do you have a case that belongs here?** It needs a weak contract, a strong one, and code for both. [Send it](https://github.com/Krshs90/rattle-guard/issues/new/choose), and Rattle decides.

## Every case

### lower-bound-only

**A lower bound, and no upper one.** The result is large enough, and may be far too large.

```rattle
pub fn larger(a: u8, b: u8) -> u8
    ensures { (a ≤ result) × (b ≤ result) }
```

It lets `larger(1, 2)` give `255`, where `2` is right. What says enough:

```rattle
    ensures { result ≡ max a b }
```

### upper-bound-only

**An upper bound, and no lower one.** Zero is below everything.

```rattle
pub fn smaller(a: u8, b: u8) -> u8
    ensures { (result ≤ a) × (result ≤ b) }
```

It lets `smaller(5, 7)` give `0`, where `5` is right. What says enough:

```rattle
    ensures { result ≡ min a b }
```

### one-of-two

**One of the two, without saying which.** Either argument will do.

```rattle
pub fn lowest(a: u8, b: u8) -> u8
    ensures { (result ≡ a) ⊎ (result ≡ b) }
```

It lets `lowest(9, 4)` give `9`, where `4` is right. What says enough:

```rattle
    ensures { result ≡ min a b }
```

### range-forgets-input

**A range that forgets the input.** Any number up to 100 is a percentage, and the contract doesn't ask whose.

```rattle
pub fn capped(value: u8) -> u8
    ensures { result ≤ 100 }
```

It lets `capped(40)` give `0`, where `40` is right. What says enough:

```rattle
    ensures { result ≡ min value 100 }
```

### clamp-range

**Inside of the range, and that is all.** It says where the result lies, and not which one it is.

```rattle
pub fn clamp(value: u8, low: u8, high: u8) -> u8
    requires { low ≤ high }
    ensures { (low ≤ result) × (result ≤ high) }
```

It lets `clamp(50, 10, 100)` give `10`, where `50` is right. What says enough:

```rattle
    requires { low ≤ high }
    ensures { result ≡ min high (max low value) }
```

### average-between

**Between the two is not the average.** Either end is between them, too.

```rattle
pub fn average(low: u8, high: u8) -> u8
    requires { low ≤ high }
    ensures { (low ≤ result) × (result ≤ high) }
```

It lets `average(10, 20)` give `10`, where `15` is right. What says enough:

```rattle
    requires { low ≤ high }
    ensures { result ≡ (low + high) / 2 }
```

### one-way-true

**An arrow that points one way: always false.** It limits when the answer is true. An answer that is always false has nothing to answer for.

```rattle
pub fn is_digit(byte: u8) -> bool
    ensures { result ≡ true → (48 ≤ byte) × (byte < 58) }
```

It lets `is_digit(50)` give `false`, where `true` is right. What says enough:

```rattle
    ensures { result ≡ true ↔ (48 ≤ byte) × (byte < 58) }
```

### one-way-access

**An arrow that points one way: always true.** The owner gets in, as promised. So does everybody else.

```rattle
pub fn may_open(user: u32, owner: u32) -> bool
    ensures { user ≡ owner → result ≡ true }
```

It lets `may_open(7, 1)` give `true`, where `false` is right. What says enough:

```rattle
    ensures { result ≡ true ↔ user ≡ owner }
```

### strict-or-not

**At most where it means less than.** It allows a lazy false, and it allows true for two that are equal.

```rattle
pub fn is_before(first: u32, second: u32) -> bool
    ensures { result ≡ true → first ≤ second }
```

It lets `is_before(3, 3)` give `true`, where `false` is right. What says enough:

```rattle
    ensures { result ≡ true ↔ first < second }
```

### true-or-false

**True or false.** Every bool is one of the two.

```rattle
pub fn is_even(n: u8) -> bool
    ensures { (result ≡ true) ⊎ (result ≡ false) }
```

It lets `is_even(3)` give `true`, where `false` is right. What says enough:

```rattle
    ensures { result ≡ true ↔ n % 2 ≡ 0 }
```

### always-true

**A contract that is always true.** It is there, and it says nothing.

```rattle
pub fn negate(flag: bool) -> bool
    ensures { ⊤ }
```

It lets `negate(true)` give `true`, where `false` is right. What says enough:

```rattle
    ensures { result ≡ true ↔ flag ≡ false }
```

### some-number

**Some number exists.** The result is equal to a number. Every result is.

```rattle
pub fn double(n: u8) -> u16
    ensures { (m : ℕ) × (result ≡ m) }
```

It lets `double(4)` give `0`, where `8` is right. What says enough:

```rattle
    ensures { result ≡ 2 * n }
```

### none-is-free

**None costs nothing.** Giving up is always allowed, even if there is an answer.

```rattle
pub fn add(a: u8, b: u8) -> Option<u8>
    ensures { elim result [ Some n ↦ n ≡ a + b | None ↦ ⊤ ] }
```

It lets `add(1, 2)` give `None`, where `Some(3)` is right. What says enough:

```rattle
    ensures { elim result [ Some n ↦ n ≡ a + b | None ↦ 256 ≤ a + b ] }
```

### some-is-free

**Some of anything.** It says when there is a result, and not what it is.

```rattle
pub fn half(n: u8) -> Option<u8>
    ensures { elim result [ Some m ↦ n % 2 ≡ 0 | None ↦ n % 2 ≡ 1 ] }
```

It lets `half(8)` give `Some(0)`, where `Some(4)` is right. What says enough:

```rattle
    ensures { elim result [ Some m ↦ m * 2 ≡ n | None ↦ n % 2 ≡ 1 ] }
```

### constant-in-pattern

**A constant's name in a pattern.** In a pattern, a name is a new variable. It isn't compared with the constant.

```rattle
pub fn limit(used: u8) -> Option<u8>
    ensures { elim result [ Some LIMIT ↦ ⊤ | None ↦ ⊥ ] }
```

It lets `limit(7)` give `Some(3)`, where `Some(100)` is right. What says enough:

```rattle
    ensures { result ≡ Some 100 }
```

### parameter-in-pattern

**A parameter's name in a pattern.** The pattern hides the parameter, so nothing ties the result to it.

```rattle
pub fn wrap(x: u8) -> Option<u8>
    ensures { elim result [ Some x ↦ ⊤ | None ↦ ⊥ ] }
```

It lets `wrap(9)` give `Some(0)`, where `Some(9)` is right. What says enough:

```rattle
    ensures { result ≡ Some x }
```

### below-zero

**Subtraction that stops at zero.** In a contract, 15 - 20 is 0. So the change may be too small.

```rattle
pub fn change(paid: u8, price: u8) -> u8
    requires { price ≤ paid }
    ensures { price + result - paid ≡ 0 }
```

It lets `change(20, 15)` give `0`, where `5` is right. What says enough:

```rattle
    requires { price ≤ paid }
    ensures { result ≡ paid - price }
```

### free-money

**No more than before.** After a payment, the balance is no more than it was. It may be the same.

```rattle
pub fn withdraw(balance: u32, amount: u32) -> Option<u32>
    ensures { elim result [ Some left ↦ left ≤ balance | None ↦ balance < amount ] }
```

It lets `withdraw(100, 30)` give `Some(100)`, where `Some(70)` is right. What says enough:

```rattle
    ensures { elim result [ Some left ↦ left + amount ≡ balance | None ↦ balance < amount ] }
```

### narrow-requires

**A demand that leaves almost nobody.** It is right for 0, and that is the only input it speaks about.

```rattle
pub fn triple(n: u8) -> u8
    requires { n ≡ 0 }
    ensures { result ≡ 3 * n }
```

It lets `triple(5)` give `0`, where `15` is right. What says enough:

```rattle
    requires { n ≤ 85 }
    ensures { result ≡ 3 * n }
```

### only-one-input

**Only one of the inputs.** The second one is never mentioned.

```rattle
pub fn total(first: u16, second: u16) -> u32
    ensures { first ≤ result }
```

It lets `total(2, 3)` give `2`, where `5` is right. What says enough:

```rattle
    ensures { result ≡ first + second }
```

### round-up

**Enough, and maybe far too many.** It asks for enough pages, and never for too many.

```rattle
pub fn pages(lines: u8) -> u8
    ensures { lines ≤ result * 10 }
```

It lets `pages(12)` give `26`, where `2` is right. What says enough:

```rattle
    ensures { result ≡ (lines + 9) / 10 }
```

### difference-bound

**A bound for a distance.** A distance of 0 is below any bound.

```rattle
pub fn distance(a: u8, b: u8) -> u8
    ensures { result ≤ max a b }
```

It lets `distance(9, 4)` give `0`, where `5` is right. What says enough:

```rattle
    ensures { result ≡ max a b - min a b }
```

### clock

**A valid hour, and the wrong one.** Every hour from 1 to 12 is on the clock.

```rattle
pub fn twelve_hour(hour: u8) -> u8
    requires { hour < 24 }
    ensures { (1 ≤ result) × (result ≤ 12) }
```

It lets `twelve_hour(15)` give `12`, where `3` is right. What says enough:

```rattle
    requires { hour < 24 }
    ensures { result ≡ (hour + 11) % 12 + 1 }
```

### fallback

**Only the empty case is described.** What happens to a value that is there is left open.

```rattle
pub fn value_or(value: Option<u8>, fallback: u8) -> u8
    ensures { elim value [ Some n ↦ ⊤ | None ↦ result ≡ fallback ] }
```

It lets `value_or(Some(3), 9)` give `9`, where `3` is right. What says enough:

```rattle
    ensures { elim value [ Some n ↦ result ≡ n | None ↦ result ≡ fallback ] }
```

### does-nothing

**It got no worse.** Doing nothing meets it.

```rattle
pub fn reset(count: &mut u8)
    ensures { count.new ≤ count.old }
```

It lets `reset(&mut 5)` give `5`, where `0` is right. What says enough:

```rattle
    ensures { count.new ≡ 0 }
```

### not-the-other

**What else changed?.** It says what happens to the level, and not that the owner stays the same.

```rattle
pub fn set_level(level: &mut u8, owner: &mut u8, wanted: u8)
    ensures { level.new ≡ wanted }
```

It lets `set_level(&mut 1, &mut 7, 3)` give `level 3, owner 3`, where `level 3, owner 7` is right. What says enough:

```rattle
    ensures { (level.new ≡ wanted) × (owner.new ≡ owner.old) }
```

### count-bound

**A count with only a bound.** Zero is at most the length of any list.

```rattle
pub fn count(items: &[u8]) -> usize
    ensures { result ≤ length items.now }
```

It lets `count(&[4, 5])` give `0`, where `2` is right. What says enough:

```rattle
    ensures { result ≡ length items.now }
```

### empty-one-way

**Empty, one way.** A list with items may be called empty, too.

```rattle
pub fn is_empty(items: &[u8]) -> bool
    ensures { length items.now ≡ 0 → result ≡ true }
```

It lets `is_empty(&[4])` give `true`, where `false` is right. What says enough:

```rattle
    ensures { result ≡ true ↔ length items.now ≡ 0 }
```

### escape-beside

**An escape beside the promise.** Either the sum is right, or the first number isn't zero.

```rattle
pub fn sum(a: u8, b: u8) -> u16
    ensures { (result ≡ a + b) ⊎ (0 < a) }
```

It lets `sum(1, 2)` give `2`, where `3` is right. What says enough:

```rattle
    ensures { result ≡ a + b }
```

### clause-in-comment

**The important clause is a comment.** Two dashes, and the line below them promises nothing any more.

```rattle
pub fn next(n: u8) -> u16
    ensures {
        n ≤ result
        -- × (result ≡ n + 1)
    }
```

It lets `next(6)` give `6`, where `7` is right. What says enough:

```rattle
    ensures { result ≡ n + 1 }
```
