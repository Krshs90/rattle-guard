# Cases that span files

`python3 scripts/compare_versions.py` runs each release on these. The contract is in one file and what it means is in another. They were written for v0.6.0, which follows definitions, so they show what that adds and not how often it is right. The last three need definitions that it can't follow.

Each block names its file. A case with `before` blocks is a change from those to the others.

### A definition that ignores the input
```antt specs/Lib.antt
pub IsLarger : ℕ → ℕ → ℕ → Type 0
IsLarger x y r = r ≤ 255
```
```fixed specs/Lib.antt
pub IsLarger : ℕ → ℕ → ℕ → Type 0
IsLarger x y r = r ≡ max x y
```
```both src/lib.rt
#[total]
pub fn larger(x: u8, y: u8) -> u8
    ensures { specs.IsLarger x y result }
{ if x < y { y } else { x } }
```

### A definition that is always true
```antt specs/Lib.antt
pub IsSafe : ℕ → Type 0
IsSafe r = ⊤
```
```fixed specs/Lib.antt
pub IsSafe : ℕ → Type 0
IsSafe r = r ≡ 7
```
```both src/lib.rt
#[total]
pub fn level() -> u8
    ensures { specs.IsSafe result }
{ 7 }
```

### A loose definition behind another
```antt specs/Deep.antt
pub Fits : ℕ → ℕ → Type 0
Fits x r = x ≤ r
```
```fixed specs/Deep.antt
pub Fits : ℕ → ℕ → Type 0
Fits x r = r ≡ x + 1
```
```both specs/Lib.antt
pub mod Deep
from Deep use Fits

pub IsNext : ℕ → ℕ → Type 0
IsNext x r = Fits x r
```
```both src/next.rt
#[total]
pub fn next(x: u8) -> u8
    requires { x < 255 }
    ensures { specs.IsNext x result }
{ x + 1 }
```

### A definition that a change loosens
```before specs/Lib.antt
pub IsDouble : ℕ → ℕ → Type 0
IsDouble x r = r ≡ 2 * x
```
```antt specs/Lib.antt
pub IsDouble : ℕ → ℕ → Type 0
IsDouble x r = x ≤ r
```
```fixed specs/Lib.antt
pub IsDouble : ℕ → ℕ → Type 0
IsDouble x r = r ≡ x + x
```
```both src/lib.rt
#[total]
pub fn double(x: u8) -> u16
    ensures { specs.IsDouble x result }
{ 2 * x as u16 }
```

### A constant that a change raises
```before src/lib.rt
pub const LIMIT: u8 = 9;
```
```rt src/lib.rt
pub const LIMIT: u8 = 90;
```
```fixed src/lib.rt
pub const LIMIT: u8 = 8 + 1;
```
```both src/digit.rt
#[total]
pub fn digit(x: u8) -> u8
    ensures { result ≤ types.LIMIT }
{ x % 10 }
```

### A definition with cases
```antt specs/Lib.antt
pub Found : Option ℕ → Type 0
Found None = ⊤
Found (Some n) = n ≡ 1
```
```fixed specs/Lib.antt
pub Found : Option ℕ → Type 0
Found None = ⊥
Found (Some n) = n ≡ 1
```
```both src/lib.rt
#[total]
pub fn find() -> Option<u8>
    ensures { specs.Found result }
{ Some(1) }
```

### A definition that calls itself
```antt specs/Lib.antt
pub Below : ℕ → ℕ → Type 0
Below zero r = ⊤
Below (suc n) r = Below n r
```
```fixed specs/Lib.antt
pub Below : ℕ → ℕ → Type 0
Below zero r = r ≡ 0
Below (suc n) r = Below n r
```
```both src/lib.rt
#[total]
pub fn clear(n: u8) -> u8
    ensures { specs.Below n result }
{ 0 }
```

### A definition over a list
```antt specs/Lib.antt
from RattleGenerated.Prelude use List, length, ℕ, ◌≡◌

pub Same : List ℕ → List ℕ → Type 0
Same xs ys = length xs ≡ length ys
```
```fixed specs/Lib.antt
from RattleGenerated.Prelude use List, length, ℕ, ◌≡◌

pub Same : List ℕ → List ℕ → Type 0
Same xs ys = xs ≡ ys
```
```both src/lib.rt
#[total]
pub fn copy(xs: Vec<u8>) -> Vec<u8>
    ensures { specs.Same xs result }
{ xs }
```
