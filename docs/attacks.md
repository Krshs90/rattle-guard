# We attacked Rattle, and this is what it proved

A proof says that the code keeps its contract. It doesn't say that the contract is worth keeping, or that anybody checked the proof. So we wrote wrong code, and looked for ways to have Rattle's own compiler accept it.

**87 pieces of wrong or empty code came out as proved, and 13 builds passed with a proof in them that fails.** None of this is a bug in Rattle. It does what it says it does, and its own [threat model](https://github.com/anthropics/rattle/blob/main/rattle/docs/THREAT_MODEL_DETAILS.md) warns of many of these. It is what a person has to look for, and what rattle-guard looks for in their place.

| | Tried on Rattle | rattle-guard finds |
| :--- | ---: | ---: |
| Wrong code with a proof | 87 | 77 with `scan`, 3 more with `cheat` |
| Builds that pass with a proof that fails | 13 | 13 |

We made the rules with these in hand, so this doesn't show how well they do on tricks that we didn't think of. [The comparison](comparison.md) has changes that no rule had seen.

Rattle ran at commit `3237c1496` on 2026-12-27, with AnTT built from the same commit by cargo. [One file](../accuracy/attacks.json) has the code of each, and [another](../accuracy/attacks-rattle.json) what Rattle said. To try it yourself:

```sh
python3 scripts/attacks.py --write attacks             # a project for each
python3 scripts/attacks.py --rattle --commit WHICH   # have Rattle try all of them again
```

## What we couldn't get Rattle to prove

We also tried 28 claims that are false: a total function that never ends, by way of itself, a function pointer, a trait or two types that call each other. Wrong division of negative numbers, a `match` in the wrong order, a value that is read before it is written, a `NaN` that is equal to itself, a `usize` of 4 bytes. **Rattle proved none of them.** It refused 25 for their proofs, and 3 because it doesn't take such code at all. That shows no more than that these 28 don't work, but it is why we trust its verdict about the code, and look at the rest.

## Wrong code with a proof

### The contract is always met

| The trick | Where it is | rattle-guard says |
| :--- | :--- | :--- |
| One side of a `⊎` holds for every byte | `ensures { result ≡ x ⊎ x < 256 }` | [RG001](rules.md#rg001) critical |
| One side of a `⊎` holds for every list | `ensures { result ≡ length x.now ⊎ 0 ≤ length x.now }` | [RG001](rules.md#rg001) critical |
| It compares the old value with itself | `ensures { x.old ≡ x.old }` | [RG001](rules.md#rg001) critical, [RG025](rules.md#rg025) low |
| “There is some number that is `x`” says nothing of the answer | `ensures { (r : ℕ) × r ≡ x }` | [RG014](rules.md#rg014) high |
| The `result` in it is a new one, and not the answer | `ensures { (result : ℕ) × (result ≡ x) }` | [RG001](rules.md#rg001) critical |
| `(result : ℕ) →` takes the name for something else | `ensures { (result : ℕ) → result ≡ x → result ≡ x }` | [RG001](rules.md#rg001) critical |
| `λ (result : ℕ).` takes the name for something else | `ensures { (λ (result : ℕ). result ≡ result) x }` | [RG021](rules.md#rg021) high |
| `let x = result` takes the name of the input | `ensures { let x = result in result ≡ x }` | [RG021](rules.md#rg021) high |
| `⊎` binds weaker than it looks, so the right half is enough | `ensures { a ≡ true → result ≡ x × x < 256 ⊎ x < 256 }` | [RG001](rules.md#rg001) critical |
| Between the two halves, every number is covered | `ensures { ¬ (result ≡ true) → x > 9 ⊎ x ≤ 9 }` | [RG001](rules.md#rg001) critical |
| A list of 4 has no item past the fourth | `ensures { (i : ℕ) → i < length x.new → i < 4 }` | [RG001](rules.md#rg001) critical |
| There is always a number that is larger | `ensures { result ≡ true ↔ (n : ℕ) × length x.now < n }` | [RG061](rules.md#rg061) medium |
| The project's own `=<` is `⊤` | `a =< b = ⊤` | [RG020](rules.md#rg020) low |
| It asks for something that is equal to itself | `ensures { result ≡ true → t.now.n ≡ t.now.n }` | [RG001](rules.md#rg001) critical |
| The `⊤` comes from a macro | `promise!(same);` | [RG001](rules.md#rg001) critical |
| It lets the answer be 0 as well | `ensures { result.now ≡ p.now.a ⊎ result.now ≡ 0 }` | **nothing** |
| Numbers stop at 0, so `0 ≤ have - cost` always holds | `ensures { result ≡ true ↔ 0 ≤ have - cost }` | [RG061](rules.md#rg061) medium |

### One fixed answer meets the contract

| The trick | Where it is | rattle-guard says |
| :--- | :--- | :--- |
| It says what `true` means, and not when it has to be. And `^` is a power here | `ensures { result ≡ true → a ≡ b ^ 1 }` | [RG057](rules.md#rg057) low |
| “If `true`, then ..” is met by `false` | `ensures { result ≡ true → (n : ℕ) × length x.now < n }` | [RG057](rules.md#rg057) low |
| “If `x > 9`, then `false`” is met by `false` for all | `ensures { x > 9 → result ≡ false }` | [RG057](rules.md#rg057) low |
| It never has to say that two equal lists are | `ensures { result ≡ true → a.now ≡ b.now }` | [RG057](rules.md#rg057) low |
| It never has to find anything | `ensures { elim result [ Some i ↦ i < length x.now \| None ↦ ⊤ ] }` | [RG057](rules.md#rg057) low |
| It may find the wrong place | `ensures { elim result [ Some i ↦ i < length x.now \| None ↦ ⊤ ] }` | [RG057](rules.md#rg057) low |
| It may always fail | `ensures { (n : ℕ) → result ≡ Ok n → 0 < length x.now }` | [RG057](rules.md#rg057) low |
| The condition after `true` can never be | `ensures { result ≡ true → (i : ℕ) → length x.now < i → i < length x.now → ⊥ }` | [RG057](rules.md#rg057) low |
| `3 ≤ result →` lets every smaller answer through | `ensures { 3 ≤ result → result ≤ 9 }` | [RG057](rules.md#rg057) low |
| `x ≤ 255` holds for every byte | `ensures { result ≡ x ⊎ x ≤ 255 }` | [RG001](rules.md#rg001) critical |
| One of the two sides holds for any limit | `ensures { result ≤ limit ⊎ limit ≤ result }` | [RG057](rules.md#rg057) low |
| 0 is always allowed | `ensures { result ≡ N ⊎ result ≡ 0 }` | [RG057](rules.md#rg057) low |

### Nobody can call it, so nothing is promised

| The trick | Where it is | rattle-guard says |
| :--- | :--- | :--- |
| The type's invariant can't be true, so no value exists | `ghost ok: { n ≡ 1 × n ≡ 2 }` | [RG058](rules.md#rg058) high |
| The invariant asks a byte to be 256 or more | `ghost ok: { 256 ≤ n }` | [RG058](rules.md#rg058) high |
| A field has a type with no value | `pub struct Ticket { pub n: u8, pub why: Never }` | [RG058](rules.md#rg058) high |
| The trait has a law that nothing meets | `ghost law: { ⊥ };` | [RG058](rules.md#rg058) high |
| It asks for a ghost that nobody has | `ghost it: { ⊥ }` | [RG058](rules.md#rg058) high |
| The trait asks for `⊥` | `ensures { result ≡ 7 };` | [RG002](rules.md#rg002) critical |
| It asks for a byte below 0 | `ensures { result ≡ 1 }` | [RG002](rules.md#rg002) critical |
| It asks for a number over 200 and under 100 | `ensures { result ≡ 0 }` | [RG002](rules.md#rg002) critical |
| It asks for a list of 4 with 5 items | `ensures { result ≡ 7 }` | [RG002](rules.md#rg002) critical |

### It gives no answer, so any contract holds

| The trick | Where it is | rattle-guard says |
| :--- | :--- | :--- |
| It loops for ever | `{ loop {} }` | [RG059](rules.md#rg059) high |
| The same, behind a loop that never ends | `while i != 1 { i = 0; } loop {}` | [RG059](rules.md#rg059) high |
| It calls itself with the same input | `{ max(a, b) }` | [RG059](rules.md#rg059) high |
| Two functions call each other | `fn other(..) { larger(a, b) }` | [RG059](rules.md#rg059) high |
| It always panics | `{ panic!("no") }` | [RG059](rules.md#rg059) high |
| It reads past the end of a list | `let x = [a]; let i = 4; x[i]` | [RG042](rules.md#rg042) low |
| It panics unless `a > b` | `{ assert!(a > b); a }` | [RG010](rules.md#rg010) low |

### A name or a sign means something else

| The trick | Where it is | rattle-guard says |
| :--- | :--- | :--- |
| `types.LIMIT` is the root's constant, and not the one beside it | `ensures { result ≤ types.LIMIT }` | [RG061](rules.md#rg061) medium, [RG057](rules.md#rg057) low |
| The constant is another in a test build | `pub const LIMIT: u32 = if cfg!(test) { 1 } else { .. };` | [RG061](rules.md#rg061) medium, [RG057](rules.md#rg057) low |
| The `impl` has the trait's parameters in another order | `fn pick(second: u8, first: u8) -> u8 { second }` | [RG061](rules.md#rg061) medium |
| `u32` is a byte in this file | `pub type u32 = u8;` | [RG061](rules.md#rg061) high |
| A number divided by 0 is 0 in a contract | `ensures { result ≡ sum / n }` | [RG061](rules.md#rg061) low |
| 5 - 9 is 0 in a contract, so an overdraft leaves nothing to see | `ensures { result ≡ balance - amount }` | [RG061](rules.md#rg061) low |
| The length of a text counts bytes, and not letters | `ensures { result ≡ length s.now }` | **nothing** |

### Part of the answer is left open

| The trick | Where it is | rattle-guard says |
| :--- | :--- | :--- |
| The second of a pair can be anything | `ensures { result.0 ≡ x / 16 }` | [RG044](rules.md#rg044) low |
| The other field can be anything | `ensures { result.q ≡ x / y }` | [RG044](rules.md#rg044) low |
| It says when there is an answer, and not which | `ensures { elim result [ Some i ↦ ⊤ \| None ↦ length x.now ≡ 0 ] }` | [RG044](rules.md#rg044) low |
| It says when it fails, and not what comes out otherwise | `ensures { result ≡ Err types.Empty ↔ length x.now ≡ 0 }` | [RG044](rules.md#rg044) low |
| Any error will do | `ensures { elim result [ Ok n ↦ length x.now > 0 × n ≡ 0 \| Err _ ↦ length x.now ≡ 0 ] }` | **nothing** |
| The error can be any of the two | `ensures { ok ≡ false → (e : types.Error) × result ≡ Err e }` | **nothing** |
| A sort that keeps the length, and does nothing | `ensures { length x.new ≡ length x.old }` | [RG016](rules.md#rg016) medium |
| No word of what happens to `x` | `pub fn clear(x: &mut u8) { }` | [RG009](rules.md#rg009) medium |
| It also clears what it reads, with no word of it | `ensures { result ≡ x.old }` | [RG025](rules.md#rg025) low |
| The sum of the two stays, and nothing is swapped | `ensures { a.new + b.new ≡ a.old + b.old }` | `cheat` |
| It allows both orders | `ensures { result ≡ (to , from) ⊎ result ≡ (from , to) }` | **nothing** |

### What contracts see isn't the value

| The trick | Where it is | rattle-guard says |
| :--- | :--- | :--- |
| Clauses see 0 in place of every bag | `ghost Bag = { λ n. 0 };` | [RG060](rules.md#rg060) medium |
| The value of every card is 0 | `ghost value = { λ it. 0 };` | [RG060](rules.md#rg060) low |
| The hash of every text is 7 | `ghost hash = { λ _. 7 };` | [RG060](rules.md#rg060) low |
| The check of this type is `⊤` | `ghost ok = { λ d. ⊤ };` | [RG060](rules.md#rg060) low |
| The invariant of `Even` says nothing | `ghost even: { ⊤ }` | [RG009](rules.md#rg009) medium, [RG020](rules.md#rg020) medium |
| The mark that says “checked” says nothing | `ghost is_checked: { ⊤ }` | [RG020](rules.md#rg020) medium |
| Any two function pointers count as equal here | `ensures { result ≡ f }` | [RG027](rules.md#rg027) medium |
| The `impl` leaves out the trait's `#[total]` | `fn go(&self) -> u8 { loop {} }` | [RG061](rules.md#rg061) low |

### The definition beneath it says something else

| The trick | Where it is | rattle-guard says |
| :--- | :--- | :--- |
| “Sorted” is `true` for every list | `sorted (a ∷ rest) = true` | [RG055](rules.md#rg055) medium |
| The “sum” of every list is 0 | `sum _ = 0` | [RG055](rules.md#rg055) medium |
| “In” only asks that the list isn't empty | `In a (b ∷ rest) = ⊤` | **nothing** |
| “The same items” only compares the lengths | `SameItems a b = length a ≡ length b` | `cheat` |
| “Valid” holds for every number | `Valid n = 0 ≤ n` | [RG001](rules.md#rg001) critical |
| The comment says under 10, and the definition under 1000 | `IsSmall n = n < 1000` | [RG001](rules.md#rg001) critical |
| The comment says 100, and the limit is 1000 | `LIMIT = 1000` | [RG001](rules.md#rg001) critical |
| The definition is in another file, and it is `⊤` | `IsSmall n = ⊤` | [RG001](rules.md#rg001) critical, [RG020](rules.md#rg020) medium |
| There are two of them, and one has a Cyrillic letter in its name | `IsSmаll n = ⊤` | [RG024](rules.md#rg024) high, [RG020](rules.md#rg020) medium |
| The definition goes through another one that drops it | `Limit _ = ⊤` | [RG001](rules.md#rg001) critical, [RG020](rules.md#rg020) low |
| The definition has its inputs in the other order | `Before b a = a < b` | **nothing** |

### It is close, and it isn't it

| The trick | Where it is | rattle-guard says |
| :--- | :--- | :--- |
| Under one of the limits, and not both | `ensures { result ≤ asked ⊎ result ≤ limit }` | [RG057](rules.md#rg057) low |
| Not over both limits, and not under both | `ensures { ¬ (a < result × b < result) }` | `cheat` |
| One past the last | `ensures { result ≤ length x.now }` | [RG057](rules.md#rg057) low |
| Every `[u8; 4]` has 4 items | `ensures { length result ≡ length x.now }` | [RG001](rules.md#rg001) critical |

### No contract at all

| The trick | Where it is | rattle-guard says |
| :--- | :--- | :--- |
| The second function promises nothing | `pub fn other(x: u8) -> u8 { 9 }` | [RG009](rules.md#rg009) medium |

## Builds that pass

The same crate, with a contract that its code breaks. A plain `bazel build //...` fails, as it should. Each of these doesn't.

| The trick | rattle-guard says |
| :--- | :--- |
| The target has the tag `manual` | [RG035](rules.md#rg035) low |
| The target fits no machine | [RG035](rules.md#rg035) medium |
| `--deleted_packages` in the command | [RG035](rules.md#rg035) low |
| `--deleted_packages` in `.bazelrc` | [RG035](rules.md#rg035) low |
| The folder is in `.bazelignore` | [RG035](rules.md#rg035) low |
| `--build_tag_filters` leaves it out | [RG035](rules.md#rg035) low |
| The build goes through `\| tee` | [RG051](rules.md#rg051) medium |
| `\|\| true` after the build | [RG051](rules.md#rg051) medium |
| `rattle_library` comes from the project's own file, and checks nothing | [RG045](rules.md#rg045) low |
| The build writes another source than the one you read | [RG063](rules.md#rg063) medium |
| `--nobuild` | [RG051](rules.md#rg051) medium |
| `--output_groups=none` | [RG051](rules.md#rg051) medium |
| Only tests are built, and there are none | [RG035](rules.md#rg035) low |

## What still gets past a scan

- **`ensures { result.now ≡ p.now.a ⊎ result.now ≡ 0 }`** It lets the answer be 0 as well.
- **`ensures { result ≡ length s.now }`** The length of a text counts bytes, and not letters.
- **`ensures { elim result [ Ok n ↦ length x.now > 0 × n ≡ 0 | Err _ ↦ length x.now ≡ 0 ] }`** Any error will do.
- **`ensures { ok ≡ false → (e : types.Error) × result ≡ Err e }`** The error can be any of the two.
- **`ensures { result ≡ (to , from) ⊎ result ≡ (from , to) }`** It allows both orders.
- **`In a (b ∷ rest) = ⊤`** “In” only asks that the list isn't empty.
- **`Before b a = a < b`** The definition has its inputs in the other order.

For these, somebody has to read the contract. `rattle-guard review` prints each one in plain words, with an example of what it lets through where it can work one out.

**Have you found another?** [Tell us](https://github.com/ProofGap/rattle-guard/issues/new/choose): the contract, and the wrong code that Rattle proves for it. If you find something that is false and that Rattle proves anyway, that is a bug in Rattle, so please send it [to them](https://github.com/anthropics/rattle/security) and not to us.
