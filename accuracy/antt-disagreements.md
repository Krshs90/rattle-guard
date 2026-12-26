# Where a rule and AnTT disagree

RG001 says that a postcondition always holds, and RG002 that a precondition never does. This is how often that is right on 400 random contracts, going by AnTT, Rattle's own proof assistant.

| | Contracts |
| :--- | ---: |
| **The rule fires, and AnTT has no proof** | **0 of 89** |
| The rule is silent, and AnTT has a proof | 14 of 103 |

The first row is the one that must stay at zero, and the script fails if it doesn't. The second is what the rules miss. It is out of the 103 contracts that say nothing, going by AnTT. The other 297 aren't for these rules to find, so 14 of 400 is no error rate.

For each rule, to compare between releases:

| Rule | Release | Seed | Fires | Fires with no proof | AnTT has a proof | Found | Expected from the size of one fix, not measured |
| :--- | :--- | ---: | ---: | ---: | ---: | ---: | :--- |
| RG001 | v0.8.2 | 1 | 42 | 0 | 56 | 75% | – |
| RG001 | v0.8.3 | 1 | 51 | 0 | 56 | 91% | 1 of 56, for `min` and `max` of plain numbers |
| RG001 | v0.11.0 | 1 | 51 | 0 | 56 | 91% | – |
| RG002 | v0.8.2 | 1 | 24 | 0 | 47 | 51% | – |
| RG002 | v0.8.3 | 1 | 38 | 0 | 47 | 81% | 3 of 47, for `min` and `max` of plain numbers |
| RG002 | v0.11.0 | 1 | 38 | 0 | 47 | 81% | – |

Read each rule on its own. The last column has how many contracts one fix had to find. The fixes in v0.8.3 went out together, so what each did alone was never measured.

Why the rules miss the rest:

| Why the rule is silent | RG001 | RG002 | Meant to see it? | What to do |
| :--- | ---: | ---: | :--- | :--- |
| Has a `min` or `max` of something unknown | 1 | 4 | In part | Look at each. Most need the next row too |
| Needs algebra with `x` or `result`, such as `x * 2 - x ≡ x` | 4 | 5 | No | Known limitation. This needs a prover, and AnTT is one |

The script finds the reason by making the contract simpler until the rule fires. Whether the rule was meant to see it is our own call.

## What was fixed

The script made each of these once, and a rule missed it. Now it fails if that happens again.

| Rule | Contract | What the rule didn't know |
| :--- | :--- | :--- |
| RG002 | `requires { 0 + ((1 % 3) % (1 * 0)) ≢ 1 }` | Divides by zero |
| RG001 | `ensures { 0 + 2 ≤ (max 2 (1 + 0)) }` | `max` of two numbers |
| RG002 | `requires { 0 + 2 ≤ (min 3 (x - x)) }` | `min` of something unknown |
| RG001 | `ensures { 0 + ((x % x) + (min 1 result)) ≤ 2 }` | `min` of something unknown |
| RG001 | `ensures { 0 + 0 ≡ ((0 + 0) % (3 * result)) }` | `0 % x` |
| RG002 | `requires { 0 + ((x + 3) ^ 1) ≡ ((x + 0) ^ 1) }` | `x + 3` against `x` |

## Run it again

```sh
python3 scripts/check_rules_with_antt.py 400 1 --table FILE
```

- **Seed:** 1. The same seed gives the same contracts.
- **Contracts:** `sha256:03694d106745bb67208b00423e481cd201571288e8d36ab6d1067c0c6f86edab`, 400 contracts on 400 lines, seed 1, generator v1. Another seed or generator changes the digest and this line with it.
- **What is hashed:** the bytes of [`antt-contracts.txt`](antt-contracts.txt), so `sha256sum accuracy/antt-contracts.txt` gives the same. It is UTF-8 text with one contract on each line, as `RULE CONTRACT` with one space between. The lines are in the order that the seed makes them, with LF between two lines and nothing after the last, so `wc -l` says 399. There are no keys to sort. To see if only the order changed, compare the digests of both files after `LC_ALL=C sort`.
- **AnTT:** `antt 0.0.0 (build src-11fdca45bc2d75a2233dd26fe760d6c604b2dfcb9729c7ab63c1e4a4672b0cfc.bid-8e56699eed850715b9aa9d20efc6702d938f3f3c)`

## What the contracts are

- **None is malformed.** A grammar builds them, AnTT reads and types every one, and the script fails if it can't.
- **26% are well-formed and say nothing**, going by AnTT. That is far more than in code that people write.
- **None is realistic.** Each compares sums of `x`, `result` and the numbers 0 to 3, with `+ - * / % ^ min max`, up to two deep. Half join two or more of those with `×`, `⊎`, `→` or `↔`. People don't write contracts like that, so these shares say nothing about real projects. [The audit](../docs/audit.md) does.
- **AnTT gives up on some.** It shows that 286 of the 297 without a proof don't follow, and leaves 11 undecided.
- **Not covered:** definitions, lists, options, `elim`, quantifiers, and signs that the rules also read and AnTT may not, such as `==` and `&&`.

## Every disagreement

| Release | Seed | Rule | Contract | AnTT says | The rule says | Why |
| :--- | ---: | :--- | :--- | :--- | :--- | :--- |
| v0.11.0 | 1 | RG002 | `requires { (0 + (3 ^ 0) ≡ (x - (x + x))) × ((0 + (2 * (2 / 0)) < (max (3 / 2) (min 2 x))) ↔ (0 + ((max 3 3) + (1 - 2)) ≢ ((0 + 2) / (3 * x)))) }` | never holds | no finding | Has a `min` or `max` of something unknown |
| v0.11.0 | 1 | RG001 | `ensures { ((0 + ((max x 1) / (0 * x)) < result) ↔ (0 + ((3 - x) - (2 - 0)) < result)) ⊎ (0 + ((x % 0) / result) ≤ (min (1 % result) (x / 2))) }` | always holds | no finding | Has a `min` or `max` of something unknown |
| v0.11.0 | 1 | RG002 | `requires { (0 + 3 ≤ ((2 * x) % (2 * 2))) ⊎ ((0 + ((0 / 2) ^ 0) ≤ ((0 - 0) % (2 % 2))) × (0 + (min 0 x) ≡ ((0 * 0) % (x % x)))) }` | never holds | no finding | Has a `min` or `max` of something unknown |
| v0.11.0 | 1 | RG002 | `requires { (0 + 0 < (x - (1 * 3))) × ((0 + ((1 * 1) % (x / 0)) ≢ ((1 * 1) % (x / 0))) ⊎ (0 + 3 ≤ ((min x x) / (3 + x)))) }` | never holds | no finding | Has a `min` or `max` of something unknown |
| v0.11.0 | 1 | RG002 | `requires { 0 + ((2 + 1) * (max x 0)) < ((x * 1) / x) }` | never holds | no finding | Has a `min` or `max` of something unknown |
| v0.11.0 | 1 | RG002 | `requires { (0 + (0 - x) ≢ (0 - x)) ↔ ((0 + 3 < ((x / x) + (x * 0))) ↔ (0 + 3 ≡ (0 ^ 1))) }` | never holds | no finding | Needs algebra with `x` or `result`, such as `x * 2 - x ≡ x` |
| v0.11.0 | 1 | RG001 | `ensures { ((0 + 3 ≤ (x % 0)) → (0 + ((x ^ 0) % (result + 1)) ≢ x)) × (0 + x ≤ ((x * 2) ^ 1)) }` | always holds | no finding | Needs algebra with `x` or `result`, such as `x * 2 - x ≡ x` |
| v0.11.0 | 1 | RG002 | `requires { 0 + ((x % 3) / x) ≡ 2 }` | never holds | no finding | Needs algebra with `x` or `result`, such as `x * 2 - x ≡ x` |
| v0.11.0 | 1 | RG002 | `requires { ((0 + 1 ≡ ((3 * 3) % (2 - 0))) × (0 + (x - (x * 0)) ≢ ((x + 2) - (1 * 2)))) × ((0 + 3 ≢ (2 % (0 - x))) × (0 + ((0 * 3) % 3) ≤ 2)) }` | never holds | no finding | Needs algebra with `x` or `result`, such as `x * 2 - x ≡ x` |
| v0.11.0 | 1 | RG001 | `ensures { ((0 + result ≤ 3) ⊎ (0 + (result - (result * 2)) ≤ ((x * result) - (result % x)))) ⊎ (0 + ((result / result) - (result ^ 1)) ≤ 1) }` | always holds | no finding | Needs algebra with `x` or `result`, such as `x * 2 - x ≡ x` |
| v0.11.0 | 1 | RG001 | `ensures { (0 + ((2 ^ 0) ^ 2) ≤ (0 / (1 + result))) ⊎ ((0 + ((x - 1) - (x + result)) ≢ 2) ⊎ (0 + result < ((3 + 2) % (result + 2)))) }` | always holds | no finding | Needs algebra with `x` or `result`, such as `x * 2 - x ≡ x` |
| v0.11.0 | 1 | RG001 | `ensures { 0 + ((x - x) + (x / 0)) ≡ ((1 - result) / (3 * result)) }` | always holds | no finding | Needs algebra with `x` or `result`, such as `x * 2 - x ≡ x` |
| v0.11.0 | 1 | RG002 | `requires { ((0 + ((1 * 1) ^ 1) ≢ ((3 * x) + (x % x))) ⊎ (0 + x ≢ x)) ↔ ((0 + ((x + 3) * 3) ≤ 1) ↔ (0 + 3 ≡ 3)) }` | never holds | no finding | Needs algebra with `x` or `result`, such as `x * 2 - x ≡ x` |
| v0.11.0 | 1 | RG002 | `requires { ((0 + (x % (x / 0)) ≤ (x % (x / 0))) → (0 + x ≤ x)) × (0 + x ≡ ((3 - x) * (1 % 3))) }` | never holds | no finding | Needs algebra with `x` or `result`, such as `x * 2 - x ≡ x` |
