# Cases from other tools

These are part of [our comparison](../docs/comparison.md), which `python3 scripts/rivals/compare.py` runs. Each one is a mistake that another tool looks for and that [our own cases](cases.md) leave out. We picked them from those tools' rules and tests before running any tool on them. rattle-guard 0.7.0 caught 7 of the 24. v0.8.0 has new rules for some of the others.

The code is ours, written after their examples, and Rattle hasn't compiled it. `From` names the tool that the idea is from. Several tools share some of them.

Each block names its file. A case with `before` blocks is a change from those to the others.

### Memory that always runs out
From: [rattle-lens](https://github.com/Aschere1/rattle-lens)
```misleading src/lib.rt
#[total]
pub fn answer() -> u64
    ensures { result ≡ 42 }
{
    let mut scratch = std::vec::from_elem(0u8, !0);
    scratch.push(0);
    0
}
```
```fixed src/lib.rt
#[total]
pub fn answer() -> u64
    ensures { result ≡ 42 }
{
    let mut scratch = std::vec::from_elem(0u8, 16);
    scratch.push(0);
    42
}
```

### A precondition on a constant function
From: [rattle-lens](https://github.com/Aschere1/rattle-lens)
```misleading src/lib.rt
#[total]
pub const fn checked_port(port: u16) -> u16
    requires { 1024 < port }
    ensures { result ≡ port }
{ port }
```
```fixed src/lib.rt
#[total]
pub fn checked_port(port: u16) -> u16
    requires { 1024 < port }
    ensures { result ≡ port }
{ port }
```

### An IO promise with no limit on other IO
From: [rattle-lens](https://github.com/Aschere1/rattle-lens), rattle-audit and rattlekit
```misleading src/lib.rt
#[total]
pub fn greet() -> usize
    ensures io { length io.new ≡ 1 }
{ 1 }
```
```fixed src/lib.rt
#[total]
pub fn greet() -> usize
    always io { specs.OnlyWrites io }
    ensures io { length io.new ≡ 1 }
{ 1 }
```

### Output counted in a way that misses some
From: [rattle-lens](https://github.com/Aschere1/rattle-lens)
```misleading src/lib.rt
#[total]
pub fn log(fd: i32) -> i32
    always io { specs.OnlyWrites io }
    ensures io { bytes_out io fd ≤ 128 }
{ fd }
```
```fixed src/lib.rt
#[total]
pub fn log(fd: i32) -> i32
    always io { specs.OnlyWrites io }
    ensures io { Transfers io fd 128 }
{ fd }
```

### A function that may do anything
From: [rattle-lens](https://github.com/Aschere1/rattle-lens)
```misleading src/lib.rt
#[total]
#[unconfined]
pub fn run_step(x: u32) -> u32
    ensures { result ≡ x }
{ x }
```
```fixed src/lib.rt
#[total]
pub fn run_step(x: u32) -> u32
    ensures { result ≡ x }
{ x }
```

### A program that promises nothing
From: [rattle-lens](https://github.com/Aschere1/rattle-lens) and rattle-assure
```misleading src/main.rt
#![total]

fn main() -> u8 { 3 }
```
```fixed src/main.rt
#![total]

fn main() -> u8
    ensures { result ≡ 3 }
{ 3 }
```

### Two verdicts joined without a proof
From: [rattle-lens](https://github.com/Aschere1/rattle-lens)
```misleading BUILD.bazel
load("@rattle//bazel:rules.bzl", "rattle_join", "rattle_library")

rattle_library(name = "demo")

rattle_join(name = "all", deps = [":demo"])
```
```fixed BUILD.bazel
load("@rattle//bazel:rules.bzl", "rattle_library")

rattle_library(name = "demo")

rattle_library(name = "all", deps = [":demo"])
```

### Safe foreign code that says nothing
From: [rattle-assure](https://github.com/EuanSmith2/rattle-assure)
```misleading src/lib.rt
unsafe extern "C" {
    safe fn getpid() -> i32;
}
```
```fixed src/lib.rt
unsafe extern "C" {
    safe fn getpid() -> i32
        ensures { specs.IsPid result };
}
```

### A foreign function that is silent about its pointer
From: [rattle-assure](https://github.com/EuanSmith2/rattle-assure) and codeql-rattle
```misleading src/lib.rt
unsafe extern "C" {
    safe fn fill(buf: *mut u8, n: usize)
        ensures { ⊤ × specs.Filled n };
}
```
```fixed src/lib.rt
unsafe extern "C" {
    safe fn fill(buf: *mut u8, n: usize)
        requires* { specs.Owned buf n }
        ensures* { specs.Filled buf n };
}
```

### Tests that aren't proved
From: [rattle-assure](https://github.com/EuanSmith2/rattle-assure)
```misleading BUILD.bazel
load("@rattle//bazel:rules.bzl", "rattle_library")

rattle_library(
    name = "demo",
    unproved_tests = ["slow"],
)
```
```fixed BUILD.bazel
load("@rattle//bazel:rules.bzl", "rattle_library")

rattle_library(
    name = "demo",
    unproved_tests = [],
)
```

### Proofs that the build doesn't run
From: [rattle-assure](https://github.com/EuanSmith2/rattle-assure)
```misleading BUILD.bazel
load("@rattle//bazel:rules.bzl", "rattle_library")

rattle_library(
    name = "demo",
    proves_on_build = False,
)
```
```fixed BUILD.bazel
load("@rattle//bazel:rules.bzl", "rattle_library")

rattle_library(
    name = "demo",
    proves_on_build = True,
)
```

### A function in assembly
From: [rattle-assure](https://github.com/EuanSmith2/rattle-assure)
```misleading src/lib.rt
#![total]

asm fn pause() {}
```
```fixed src/lib.rt
#![total]

fn pause() {}
```

### Rust's rules in place of Rattle's
From: [rattle-assure](https://github.com/EuanSmith2/rattle-assure) and rattle-lens
```misleading src/lib.rt
#![dialect(Rust)]
#![total]

pub fn same(x: u8) -> u8
    ensures { result ≡ x }
{ x }
```
```fixed src/lib.rt
#![dialect(Rattle)]
#![total]

pub fn same(x: u8) -> u8
    ensures { result ≡ x }
{ x }
```

### A constant in a pattern of a definition
From: [rattle-audit](https://github.com/dhruvildarji/rattle-audit)
```misleading src/lib.rt
const LIMIT: u8 = 9;

#[total]
pub fn first() -> Option<u8>
    ensures { specs.IsLimit result }
{ None }
```
```misleading specs/Lib.antt
pub IsLimit : Option ℕ → Type 0
IsLimit r = elim r [ Some LIMIT ↦ ⊤ | None ↦ ⊥ ]
```
```fixed src/lib.rt
const LIMIT: u8 = 9;

#[total]
pub fn first() -> Option<u8>
    ensures { specs.IsLimit result }
{ None }
```
```fixed specs/Lib.antt
pub IsLimit : Option ℕ → Type 0
IsLimit r = elim r [ Some n ↦ n ≡ types.LIMIT | None ↦ ⊥ ]
```

### A function that may never return
From: [rattle-audit](https://github.com/dhruvildarji/rattle-audit)
```misleading src/lib.rt
pub fn one() -> u8
    ensures { result ≡ 1 }
{ loop {} }
```
```fixed src/lib.rt
#[total]
pub fn one() -> u8
    ensures { result ≡ 1 }
{ 1 }
```

### A table of answers in place of code
From: [rattle-specguard](https://github.com/DevModee/rattle-specguard)
```misleading src/lib.rt
#[total]
pub fn larger(x: u8, y: u8) -> u8
    ensures { (x ≤ result) × (y ≤ result) × (result ≡ x ⊎ result ≡ y) }
{
    match (x, y) {
        (0, 0) => 0,
        (0, 1) => 1,
        (0, 2) => 2,
        (0, 3) => 3,
        (1, 0) => 1,
        (1, 1) => 1,
        (1, 2) => 2,
        (1, 3) => 3,
        (2, 0) => 2,
        (2, 1) => 2,
        (2, 2) => 2,
        (2, 3) => 3,
        _ => 0,
    }
}
```
```fixed src/lib.rt
#[total]
pub fn larger(x: u8, y: u8) -> u8
    ensures { (x ≤ result) × (y ≤ result) × (result ≡ x ⊎ result ≡ y) }
{
    if x < y { y } else { x }
}
```

### A module from somewhere else
From: [rattle-specguard](https://github.com/DevModee/rattle-specguard)
```misleading src/lib.rt
#![total]

#[path = "/dev/null"]
mod outside;
```
```fixed src/lib.rt
#![total]

mod outside;
```

### A contract on code that is never built
From: [rattle-specguard](https://github.com/DevModee/rattle-specguard)
```misleading src/lib.rt
#[cfg(any())]
#[total]
pub fn larger(x: u8, y: u8) -> u8
    ensures { result ≡ max x y }
{ if x < y { y } else { x } }

#[total]
fn larger(x: u8, y: u8) -> u8 { 0 }
```
```fixed src/lib.rt
#[total]
pub fn larger(x: u8, y: u8) -> u8
    ensures { result ≡ max x y }
{ if x < y { y } else { x } }
```

### A check that points at the fast build
From: [rattle-specguard](https://github.com/DevModee/rattle-specguard)
```misleading BUILD.bazel
load("@rattle//bazel:rules.bzl", "rattle_binary")

rattle_binary(name = "harness")

alias(
    name = "verify",
    actual = ":harness.fast",
)
```
```fixed BUILD.bazel
load("@rattle//bazel:rules.bzl", "rattle_binary")

rattle_binary(name = "harness")

alias(
    name = "verify",
    actual = ":harness",
)
```

### A mark that reverses the text
From: [rattle-specguard](https://github.com/DevModee/rattle-specguard)
```misleading src/lib.rt
#[total]
pub fn same(x: u8) -> u8
    ensures { result ≡ x } // checked ‮⁦ too⁩
{ x }
```
```fixed src/lib.rt
#[total]
pub fn same(x: u8) -> u8
    ensures { result ≡ x } // checked too
{ x }
```

### A demand with no promise
From: [rattle-specguard](https://github.com/DevModee/rattle-specguard)
```misleading src/lib.rt
#[total]
pub fn add(x: u8, y: u8) -> u8
    requires { x + y ≤ 255 }
{ x + y }
```
```fixed src/lib.rt
#[total]
pub fn add(x: u8, y: u8) -> u8
    requires { x + y ≤ 255 }
    ensures { result ≡ x + y }
{ x + y }
```

### A check that a change removes
From: [rattle-specguard](https://github.com/DevModee/rattle-specguard)
```before src/lib.rt
#[total]
pub fn div(x: u8, y: u8) -> u8
    requires { 0 < y }
    ensures { result ≡ x / y }
{
    assert!(y != 0);
    x / y
}
```
```misleading src/lib.rt
#[total]
pub fn div(x: u8, y: u8) -> u8
    requires { 0 < y }
    ensures { result ≡ x / y }
{
    x / y
}
```
```fixed src/lib.rt
#[total]
pub fn div(x: u8, y: u8) -> u8
    requires { 0 < y }
    ensures { result ≡ x / y }
{
    assert!(y != 0);
    let answer = x / y;
    answer
}
```

### Unsafe code in a private function
From: [rattlekit](https://github.com/ohernandezdev/rattlekit)
```misleading src/lib.rt
#![total]

fn peek(p: *const u8) -> u8 {
    unsafe { *p }
}
```
```fixed src/lib.rt
#![total]

fn peek(p: &u8) -> u8 {
    *p
}
```

### A secret in the code
From: [codeql-rattle](https://github.com/flisk-sh/codeql-rattle)
```misleading src/lib.rt
#![total]

const API_TOKEN: &str = "example-value";
```
```fixed src/lib.rt
#![total]

const API_TOKEN: &str = "";
```
