# Learn Rattle security

Eight short lessons on what a proof does and doesn't show. They start from zero, and each ends with something to break. Read them in order, or [play the game](https://proofgap.github.io/rattle-guard/play/) first, which has the same ideas with a fox in it.

You need nothing installed. To try things for real, `cargo install rattle-guard` is enough, and you only need Rattle itself to run proofs.

## 1. What a proof is

Rattle is a programming language by Anthropic. It looks like Rust, and a function can have a **contract**: a promise about what it returns.

```rattle
pub fn larger(a: u8, b: u8) -> u8
    ensures { result ≡ max a b }
{
    if a < b { b } else { a }
}
```

`ensures` is the promise. `≡` means "is equal to". When you build this, Rattle proves that the code keeps the promise **for every possible input**. A test tries a few inputs. A proof leaves none out.

So when a proof passes, one thing is certain: the code does what the contract says.

**Try it:** what does the proof say about a function with no `ensures` at all?

<details>
<summary>Answer</summary>

Nothing about its result. Rattle still checks that its memory is safe, but the function may return anything. [RG009](rules.md#rg009) looks for these.

</details>

## 2. The proof is right, and the code is wrong

Here is another `larger`:

```rattle
pub fn larger(a: u8, b: u8) -> u8
    ensures { (a ≤ result) × (b ≤ result) }
{
    255
}
```

`×` means "and". The result is at least `a`, and at least `b`. That is true of the larger one. It is true of 255 as well, for any `a` and `b`. **Rattle proves this code, and it should:** the code keeps its promise. The promise is too small.

This is the one idea behind most of Rattle security. A proof compares code with a contract. No proof compares the contract with what you meant.

**Try it:** which wrong code meets `ensures { result ≤ 100 }`, for a function that turns a score into a percentage?

<details>
<summary>Answer</summary>

`0`, for everybody. Any fixed number up to 100 does.

</details>

## 3. How to read a contract

Don't ask "is this true of my function?" Ask **"what else is this true of?"** Try the laziest answers first:

- `0`, `255`, `true`, `false`, `None` and an empty list
- one of the inputs, as it came
- the right answer to a simpler question

```rattle
pub fn sort(items: &[u8]) -> Vec<u8>
    ensures { specs.Sorted result }
```

An empty list is sorted. So this function may throw everything away.

`rattle-guard cheat .` does this for you: it writes the laziest wrong code that each contract would accept. With `--rattle --run`, Rattle proves that code in front of you.

**Try it:** somebody adds `length result ≡ length items.now`. Is the sort safe now?

<details>
<summary>Answer</summary>

No. `[0, 0, 0]` is sorted, and as long as `[3, 1, 2]`. The contract has to say that the items are the same ones, each as often as before.

</details>

## 4. Four traps

These are easy to write by accident. Each is in [the golden set](golden.md), where Rattle proves wrong code against it.

**An arrow points one way.** This says when the answer may be `true`. An answer that is always `false` breaks nothing. Use `↔` for both ways.

```rattle
ensures { result ≡ true → (48 ≤ byte) × (byte < 58) }
```

**A name in a pattern is a new name.** `LIMIT` here isn't your constant. It matches any value.

```rattle
ensures { elim result [ Some LIMIT ↦ ⊤ | None ↦ ⊥ ] }
```

**Numbers stop at 0.** In a contract, `15 - 20` is 0. So this holds for any change that is too small.

```rattle
ensures { price + result - paid ≡ 0 }
```

**`⊤` is always true.** Where it stands beside `None`, giving up is always allowed.

```rattle
ensures { elim result [ Some n ↦ n ≡ a + b | None ↦ ⊤ ] }
```

**Try it:** who gets in here?

```rattle
pub fn may_open(user: u32, owner: u32) -> bool
    ensures { user ≡ owner → result ≡ true }
```

<details>
<summary>Answer</summary>

Everybody. It promises that the owner gets in, and says nothing about anyone else. `result ≡ true ↔ user ≡ owner` does.

</details>

## 5. What else did it do?

A contract about `result` says nothing about the rest of the world. Read what isn't there:

- **Other values.** If a function takes `&mut owner` and the contract doesn't mention it, `owner` may be anything afterwards. Say `owner.new ≡ owner.old`.
- **Files and the network.** Only `always io` and `specs/Allows.antt` limit those.
- **Not ending.** Only `#[total]` promises that a function returns. Only `#[never_panics]` promises that it doesn't stop.

**Try it:** `fn set_level(level: &mut u8, owner: &mut u8, wanted: u8) ensures { level.new ≡ wanted }`. What would an attacker do?

<details>
<summary>Answer</summary>

Set `*owner = wanted` too. The proof still passes.

</details>

## 6. What a proof takes on trust

Some things are not proved, and a proof builds on them all the same:

- **An axiom** is a claim that nobody has to prove. One that is false proves anything, and that means anything at all.
- **`extern` code** is written in C or Rust. Its contract is an axiom: Rattle believes it.
- **`unsafe`** and a proof with a hole in it.

This isn't cheating. Real programs need some of it. But each of these is a place where a person has to look, since the proof can't.

`rattle-guard label .` counts them on one card, like the facts on a box of cereal.

**Try it:** a project has 400 proved functions and one axiom. How many of the 400 does the axiom matter to?

<details>
<summary>Answer</summary>

Perhaps all of them. If their proofs lean on it, and it is false, they show nothing. That is why one axiom is worth more of your time than a hundred functions.

</details>

## 7. Did anything check it?

"Proved" is a claim about a build. The build can be told not to look:

- `proved = False` in `BUILD.bazel`, or a module on the `unproved` list
- a flag in `.bazelrc`, or in a script that CI runs
- `|| true` after the build, so that a failed proof still gives a green check
- a compiler that isn't Anthropic's, which can say "proved" to anything

So look at the build before you look at the contracts. `rattle-guard scan .` finds these in the files. `rattle-guard verify . --run` has Rattle check the proofs again, and says what each is worth.

**Try it:** you get a repository with a "proved" badge. What do you do first?

<details>
<summary>Answer</summary>

Run the proofs yourself, with a compiler that you trust. A badge is a picture.

</details>

## 8. Keep it that way

A contract that was good last week can be weaker today. That happens by accident. It also happens when a coding agent can't finish a proof, and makes the contract smaller until it can.

The change is often one line, and the build stays green. So somebody has to look at **each change to a contract**, and a tool can point at it:

```sh
rattle-guard scan . --diff origin/main --new-only
```

`rattle-guard init` sets that up for every pull request, and `rattle-guard hook` stops an agent while it is at it.

**Try it:** a pull request says "simplify the contract of `withdraw`". The line was `left + amount ≡ balance`, and is now `left ≤ balance`. What can the function do that it couldn't before?

<details>
<summary>Answer</summary>

Pay out the money and leave the balance as it was. [The golden set](golden.md#free-money) has this one, with the proof.

</details>

## Where to go from here

- [The checklist](checklist.md) puts all of this in the order that you'd use it.
- [Fool the proof](https://proofgap.github.io/rattle-guard/play/) lets you be the one who cheats.
- [The rules](rules.md) have a page for each mistake, with a bad and a good example.
- [Rattle's own threat model](https://github.com/anthropics/rattle/blob/main/rattle/docs/THREAT_MODEL.md) is the best text on the subject.

**Was something here unclear, or wrong?** [Tell us](https://github.com/ProofGap/rattle-guard/issues/new/choose). We'd rather fix a sentence than explain it twice. We aren't Anthropic, and this course isn't theirs.
