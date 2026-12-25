# Where a rule and AnTT disagree

RG001 says that a postcondition always holds, and RG002 that a precondition never does. This is how often that is right on 400 random contracts, going by AnTT, Rattle's own proof assistant.

| | Contracts |
| :--- | ---: |
| **The rule fires, and AnTT has no proof** | **0 of 66** |
| The rule is silent, and AnTT has a proof | 37 of 103 |

The first row is the one that must stay at zero, and the script fails if it doesn't. The second row is what the rules miss:

| Why the rule is silent | RG001 | RG002 | Meant to see it? | What to do |
| :--- | ---: | ---: | :--- | :--- |
| Divides by zero | 0 | 1 | Yes | Fix the rule. Dividing by 0 gives 0 in AnTT, and the rule gives up there |
| `min` or `max` of two numbers | 1 | 3 | Yes | Fix the rule. It never works these out |
| Has a `min` or `max` of something unknown | 8 | 9 | Yes | Extend the rule, then look again. Some of these need the next row too |
| Needs algebra with `x` or `result`, such as `x - y ≤ x` | 5 | 10 | Not in general | Known limitation, since AnTT is the prover. A few are easy to add, such as `0 % x ≡ 0` |

The script finds the reason by making the contract simpler until the rule fires. Whether the rule was meant to see it is our own call.

## Run it again

```sh
python3 scripts/check_rules_with_antt.py 400 1 --table FILE
```

- **Seed:** 1. The same seed gives the same contracts.
- **AnTT:** `antt 0.0.0 (build src-11fdca45bc2d75a2233dd26fe760d6c604b2dfcb9729c7ab63c1e4a4672b0cfc.bid-8e56699eed850715b9aa9d20efc6702d938f3f3c)`

## What the contracts are

- **None is malformed.** A grammar builds them, AnTT reads and types every one, and the script fails if it can't.
- **None is realistic.** Each compares sums of `x`, `result` and the numbers 0 to 3, with `+ - * / % ^ min max`, up to two deep. Half join two or more of those with `×`, `⊎`, `→` or `↔`. People don't write contracts like that, and far fewer of theirs are useless, so these shares say nothing about real projects. [The audit](../docs/audit.md) does.
- **AnTT gives up on some.** It shows that 286 of the 297 without a proof don't follow, and leaves 11 undecided.
- **Not covered:** definitions, lists, options, `elim`, quantifiers, and signs that the rules also read and AnTT may not, such as `==` and `&&`.

## Every disagreement

| Rule | Contract | AnTT says | The rule says | Why |
| :--- | :--- | :--- | :--- | :--- |
| RG002 | `requires { 0 + ((1 % 3) % (1 * 0)) ≢ 1 }` | never holds | no finding | Divides by zero |
| RG002 | `requires { (0 + ((0 - x) / (max x x)) ≡ ((0 - x) / (max x x))) ↔ (0 + (max 2 (2 - 0)) < (min 0 2)) }` | never holds | no finding | `min` or `max` of two numbers |
| RG002 | `requires { ((0 + ((max 0 2) / (0 * 0)) ≢ 2) → (0 + ((3 * 3) + (3 ^ 1)) ≢ (x / (x % 1)))) × (0 + (min (min 1 2) (1 + 2)) < ((1 ^ 0) % (0 - x))) }` | never holds | no finding | `min` or `max` of two numbers |
| RG002 | `requires { (0 + 1 ≡ (0 * (x / x))) ⊎ (0 + (min (3 + 1) (2 + 2)) ≡ ((2 / 1) / x)) }` | never holds | no finding | `min` or `max` of two numbers |
| RG001 | `ensures { 0 + 2 ≤ (max 2 (1 + 0)) }` | always holds | no finding | `min` or `max` of two numbers |
| RG002 | `requires { (0 + (3 ^ 0) ≡ (x - (x + x))) × ((0 + (2 * (2 / 0)) < (max (3 / 2) (min 2 x))) ↔ (0 + ((max 3 3) + (1 - 2)) ≢ ((0 + 2) / (3 * x)))) }` | never holds | no finding | Has a `min` or `max` of something unknown |
| RG001 | `ensures { ((0 + ((max x 1) / (0 * x)) < result) ↔ (0 + ((3 - x) - (2 - 0)) < result)) ⊎ (0 + ((x % 0) / result) ≤ (min (1 % result) (x / 2))) }` | always holds | no finding | Has a `min` or `max` of something unknown |
| RG001 | `ensures { 0 + ((x % x) + (min 1 result)) ≤ 2 }` | always holds | no finding | Has a `min` or `max` of something unknown |
| RG001 | `ensures { 0 + ((x - 0) - x) ≡ ((1 / 0) % (min 2 result)) }` | always holds | no finding | Has a `min` or `max` of something unknown |
| RG002 | `requires { (0 + (max (2 / 1) (x ^ 1)) ≡ ((2 * x) / (0 / 0))) × (0 + 0 < 2) }` | never holds | no finding | Has a `min` or `max` of something unknown |
| RG001 | `ensures { 0 + (x % (1 ^ 2)) ≤ ((x - 1) - (min result 2)) }` | always holds | no finding | Has a `min` or `max` of something unknown |
| RG002 | `requires { 0 + (max x (3 + x)) ≤ (min 3 (min 1 2)) }` | never holds | no finding | Has a `min` or `max` of something unknown |
| RG001 | `ensures { (0 + ((result % result) / (x % 1)) ≤ (x - (max x 1))) ⊎ (0 + ((1 % x) - (x / result)) ≤ ((1 + 1) % x)) }` | always holds | no finding | Has a `min` or `max` of something unknown |
| RG001 | `ensures { 0 + 0 ≤ (min (x ^ 0) (1 - 3)) }` | always holds | no finding | Has a `min` or `max` of something unknown |
| RG001 | `ensures { 0 + (min (result + x) (0 % 3)) ≤ ((x + x) % (2 - 1)) }` | always holds | no finding | Has a `min` or `max` of something unknown |
| RG002 | `requires { (0 + 3 ≤ ((2 * x) % (2 * 2))) ⊎ ((0 + ((0 / 2) ^ 0) ≤ ((0 - 0) % (2 % 2))) × (0 + (min 0 x) ≡ ((0 * 0) % (x % x)))) }` | never holds | no finding | Has a `min` or `max` of something unknown |
| RG001 | `ensures { ((0 + ((result ^ 1) - (1 / 2)) ≢ ((result ^ 0) * 1)) → (0 + (result + result) ≤ 2)) ⊎ (0 + ((result / 1) % 1) ≤ ((min x 3) ^ 2)) }` | always holds | no finding | Has a `min` or `max` of something unknown |
| RG002 | `requires { (0 + 0 < (x - (1 * 3))) × ((0 + ((1 * 1) % (x / 0)) ≢ ((1 * 1) % (x / 0))) ⊎ (0 + 3 ≤ ((min x x) / (3 + x)))) }` | never holds | no finding | Has a `min` or `max` of something unknown |
| RG002 | `requires { ((0 + 0 < (min x 2)) ↔ (0 + (2 % x) ≤ (3 / 2))) × (0 + ((max x 1) + (x - 0)) ≡ ((x / 3) / (x + 0))) }` | never holds | no finding | Has a `min` or `max` of something unknown |
| RG002 | `requires { 0 + 2 ≤ (min 3 (x - x)) }` | never holds | no finding | Has a `min` or `max` of something unknown |
| RG002 | `requires { (0 + (max 0 x) < (min (min 2 x) x)) × (0 + 1 ≤ ((2 % x) ^ 0)) }` | never holds | no finding | Has a `min` or `max` of something unknown |
| RG002 | `requires { 0 + ((2 + 1) * (max x 0)) < ((x * 1) / x) }` | never holds | no finding | Has a `min` or `max` of something unknown |
| RG002 | `requires { 0 + ((x % x) * (1 - x)) ≡ 2 }` | never holds | no finding | Needs algebra with `x` or `result`, such as `x - y ≤ x` |
| RG002 | `requires { 0 + ((x + 3) - (1 / x)) ≤ (2 ^ 0) }` | never holds | no finding | Needs algebra with `x` or `result`, such as `x - y ≤ x` |
| RG002 | `requires { (0 + (0 - x) ≢ (0 - x)) ↔ ((0 + 3 < ((x / x) + (x * 0))) ↔ (0 + 3 ≡ (0 ^ 1))) }` | never holds | no finding | Needs algebra with `x` or `result`, such as `x - y ≤ x` |
| RG001 | `ensures { ((0 + 3 ≤ (x % 0)) → (0 + ((x ^ 0) % (result + 1)) ≢ x)) × (0 + x ≤ ((x * 2) ^ 1)) }` | always holds | no finding | Needs algebra with `x` or `result`, such as `x - y ≤ x` |
| RG001 | `ensures { 0 + 0 ≡ ((0 + 0) % (3 * result)) }` | always holds | no finding | Needs algebra with `x` or `result`, such as `x - y ≤ x` |
| RG002 | `requires { 0 + ((x % 3) / x) ≡ 2 }` | never holds | no finding | Needs algebra with `x` or `result`, such as `x - y ≤ x` |
| RG002 | `requires { ((0 + 1 ≡ ((3 * 3) % (2 - 0))) × (0 + (x - (x * 0)) ≢ ((x + 2) - (1 * 2)))) × ((0 + 3 ≢ (2 % (0 - x))) × (0 + ((0 * 3) % 3) ≤ 2)) }` | never holds | no finding | Needs algebra with `x` or `result`, such as `x - y ≤ x` |
| RG002 | `requires { 0 + ((x + 3) ^ 1) ≡ ((x + 0) ^ 1) }` | never holds | no finding | Needs algebra with `x` or `result`, such as `x - y ≤ x` |
| RG002 | `requires { (0 + ((2 - 0) + x) ≢ ((2 - 0) + x)) ↔ (0 + x < (x + (1 + x))) }` | never holds | no finding | Needs algebra with `x` or `result`, such as `x - y ≤ x` |
| RG001 | `ensures { ((0 + result ≤ 3) ⊎ (0 + (result - (result * 2)) ≤ ((x * result) - (result % x)))) ⊎ (0 + ((result / result) - (result ^ 1)) ≤ 1) }` | always holds | no finding | Needs algebra with `x` or `result`, such as `x - y ≤ x` |
| RG002 | `requires { (0 + ((1 - x) % 2) ≤ ((1 - x) % 2)) ↔ (0 + ((x / 3) + x) < x) }` | never holds | no finding | Needs algebra with `x` or `result`, such as `x - y ≤ x` |
| RG001 | `ensures { (0 + ((2 ^ 0) ^ 2) ≤ (0 / (1 + result))) ⊎ ((0 + ((x - 1) - (x + result)) ≢ 2) ⊎ (0 + result < ((3 + 2) % (result + 2)))) }` | always holds | no finding | Needs algebra with `x` or `result`, such as `x - y ≤ x` |
| RG001 | `ensures { 0 + ((x - x) + (x / 0)) ≡ ((1 - result) / (3 * result)) }` | always holds | no finding | Needs algebra with `x` or `result`, such as `x - y ≤ x` |
| RG002 | `requires { ((0 + ((1 * 1) ^ 1) ≢ ((3 * x) + (x % x))) ⊎ (0 + x ≢ x)) ↔ ((0 + ((x + 3) * 3) ≤ 1) ↔ (0 + 3 ≡ 3)) }` | never holds | no finding | Needs algebra with `x` or `result`, such as `x - y ≤ x` |
| RG002 | `requires { ((0 + (x % (x / 0)) ≤ (x % (x / 0))) → (0 + x ≤ x)) × (0 + x ≡ ((3 - x) * (1 % 3))) }` | never holds | no finding | Needs algebra with `x` or `result`, such as `x - y ≤ x` |
