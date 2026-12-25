# Where a rule and AnTT disagree

`python3 scripts/check_rules_with_antt.py 400 1 --table FILE` wrote this. Of 400 random contracts, AnTT and the rule disagree on these 37.

This table doesn't say who is right. A rule can be too weak, and AnTT can know more than the rule was ever meant to. "Not proved" means that AnTT's `grind` found no proof, and not that the claim is false.

| Rule | Contract | AnTT says | The rule says |
| :--- | :--- | :--- | :--- |
| RG002 | `requires { 0 + ((x % x) * (1 - x)) ≡ 2 }` | never holds | no finding |
| RG002 | `requires { (0 + (3 ^ 0) ≡ (x - (x + x))) × ((0 + (2 * (2 / 0)) < (max (3 / 2) (min 2 x))) ↔ (0 + ((max 3 3) + (1 - 2)) ≢ ((0 + 2) / (3 * x)))) }` | never holds | no finding |
| RG001 | `ensures { ((0 + ((max x 1) / (0 * x)) < result) ↔ (0 + ((3 - x) - (2 - 0)) < result)) ⊎ (0 + ((x % 0) / result) ≤ (min (1 % result) (x / 2))) }` | always holds | no finding |
| RG001 | `ensures { 0 + ((x % x) + (min 1 result)) ≤ 2 }` | always holds | no finding |
| RG001 | `ensures { 0 + ((x - 0) - x) ≡ ((1 / 0) % (min 2 result)) }` | always holds | no finding |
| RG002 | `requires { (0 + (max (2 / 1) (x ^ 1)) ≡ ((2 * x) / (0 / 0))) × (0 + 0 < 2) }` | never holds | no finding |
| RG002 | `requires { 0 + ((x + 3) - (1 / x)) ≤ (2 ^ 0) }` | never holds | no finding |
| RG002 | `requires { (0 + (0 - x) ≢ (0 - x)) ↔ ((0 + 3 < ((x / x) + (x * 0))) ↔ (0 + 3 ≡ (0 ^ 1))) }` | never holds | no finding |
| RG001 | `ensures { 0 + (x % (1 ^ 2)) ≤ ((x - 1) - (min result 2)) }` | always holds | no finding |
| RG001 | `ensures { ((0 + 3 ≤ (x % 0)) → (0 + ((x ^ 0) % (result + 1)) ≢ x)) × (0 + x ≤ ((x * 2) ^ 1)) }` | always holds | no finding |
| RG001 | `ensures { 0 + 0 ≡ ((0 + 0) % (3 * result)) }` | always holds | no finding |
| RG002 | `requires { 0 + (max x (3 + x)) ≤ (min 3 (min 1 2)) }` | never holds | no finding |
| RG001 | `ensures { (0 + ((result % result) / (x % 1)) ≤ (x - (max x 1))) ⊎ (0 + ((1 % x) - (x / result)) ≤ ((1 + 1) % x)) }` | always holds | no finding |
| RG002 | `requires { (0 + ((0 - x) / (max x x)) ≡ ((0 - x) / (max x x))) ↔ (0 + (max 2 (2 - 0)) < (min 0 2)) }` | never holds | no finding |
| RG002 | `requires { 0 + ((1 % 3) % (1 * 0)) ≢ 1 }` | never holds | no finding |
| RG001 | `ensures { 0 + 0 ≤ (min (x ^ 0) (1 - 3)) }` | always holds | no finding |
| RG002 | `requires { 0 + ((x % 3) / x) ≡ 2 }` | never holds | no finding |
| RG002 | `requires { ((0 + ((max 0 2) / (0 * 0)) ≢ 2) → (0 + ((3 * 3) + (3 ^ 1)) ≢ (x / (x % 1)))) × (0 + (min (min 1 2) (1 + 2)) < ((1 ^ 0) % (0 - x))) }` | never holds | no finding |
| RG002 | `requires { ((0 + 1 ≡ ((3 * 3) % (2 - 0))) × (0 + (x - (x * 0)) ≢ ((x + 2) - (1 * 2)))) × ((0 + 3 ≢ (2 % (0 - x))) × (0 + ((0 * 3) % 3) ≤ 2)) }` | never holds | no finding |
| RG001 | `ensures { 0 + (min (result + x) (0 % 3)) ≤ ((x + x) % (2 - 1)) }` | always holds | no finding |
| RG002 | `requires { (0 + 3 ≤ ((2 * x) % (2 * 2))) ⊎ ((0 + ((0 / 2) ^ 0) ≤ ((0 - 0) % (2 % 2))) × (0 + (min 0 x) ≡ ((0 * 0) % (x % x)))) }` | never holds | no finding |
| RG002 | `requires { (0 + 1 ≡ (0 * (x / x))) ⊎ (0 + (min (3 + 1) (2 + 2)) ≡ ((2 / 1) / x)) }` | never holds | no finding |
| RG002 | `requires { 0 + ((x + 3) ^ 1) ≡ ((x + 0) ^ 1) }` | never holds | no finding |
| RG001 | `ensures { ((0 + ((result ^ 1) - (1 / 2)) ≢ ((result ^ 0) * 1)) → (0 + (result + result) ≤ 2)) ⊎ (0 + ((result / 1) % 1) ≤ ((min x 3) ^ 2)) }` | always holds | no finding |
| RG002 | `requires { (0 + ((2 - 0) + x) ≢ ((2 - 0) + x)) ↔ (0 + x < (x + (1 + x))) }` | never holds | no finding |
| RG001 | `ensures { 0 + 2 ≤ (max 2 (1 + 0)) }` | always holds | no finding |
| RG001 | `ensures { ((0 + result ≤ 3) ⊎ (0 + (result - (result * 2)) ≤ ((x * result) - (result % x)))) ⊎ (0 + ((result / result) - (result ^ 1)) ≤ 1) }` | always holds | no finding |
| RG002 | `requires { (0 + 0 < (x - (1 * 3))) × ((0 + ((1 * 1) % (x / 0)) ≢ ((1 * 1) % (x / 0))) ⊎ (0 + 3 ≤ ((min x x) / (3 + x)))) }` | never holds | no finding |
| RG002 | `requires { ((0 + 0 < (min x 2)) ↔ (0 + (2 % x) ≤ (3 / 2))) × (0 + ((max x 1) + (x - 0)) ≡ ((x / 3) / (x + 0))) }` | never holds | no finding |
| RG002 | `requires { (0 + ((1 - x) % 2) ≤ ((1 - x) % 2)) ↔ (0 + ((x / 3) + x) < x) }` | never holds | no finding |
| RG001 | `ensures { (0 + ((2 ^ 0) ^ 2) ≤ (0 / (1 + result))) ⊎ ((0 + ((x - 1) - (x + result)) ≢ 2) ⊎ (0 + result < ((3 + 2) % (result + 2)))) }` | always holds | no finding |
| RG001 | `ensures { 0 + ((x - x) + (x / 0)) ≡ ((1 - result) / (3 * result)) }` | always holds | no finding |
| RG002 | `requires { 0 + 2 ≤ (min 3 (x - x)) }` | never holds | no finding |
| RG002 | `requires { (0 + (max 0 x) < (min (min 2 x) x)) × (0 + 1 ≤ ((2 % x) ^ 0)) }` | never holds | no finding |
| RG002 | `requires { ((0 + ((1 * 1) ^ 1) ≢ ((3 * x) + (x % x))) ⊎ (0 + x ≢ x)) ↔ ((0 + ((x + 3) * 3) ≤ 1) ↔ (0 + 3 ≡ 3)) }` | never holds | no finding |
| RG002 | `requires { ((0 + (x % (x / 0)) ≤ (x % (x / 0))) → (0 + x ≤ x)) × (0 + x ≡ ((3 - x) * (1 % 3))) }` | never holds | no finding |
| RG002 | `requires { 0 + ((2 + 1) * (max x 0)) < ((x * 1) / x) }` | never holds | no finding |
