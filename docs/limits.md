# What rattle-guard can and can't do

A tool that checks proofs should say where it stops. This is the whole list.

## What it can do

| Question | How | How sure |
| :--- | :--- | :--- |
| Are the proofs checked at all? | `scan` reads the build and CI files. `verify` runs the build and looks at what it did | `verify` goes by what Bazel says ran |
| Does this contract say something? | It tries small inputs and answers in the contract, and knows the ways to write one that is empty | Each answer that it shows is one that the contract allows. Finding none proves nothing |
| Would Rattle prove wrong code against it? | `cheat --rattle` writes that code into a copy, and Rattle builds it with its proofs | A proof by Rattle itself, and a control beside each one that Rattle has to refuse |
| Does the contract fit the function's name? | For about 40 names such as `max` and `sort`, it works out the right answer and tries it | Only for those names |
| Did this change weaken a promise? | It compares the old contract with the new one, with each definition below | [809 of 810 on changes that it had never seen](comparison.md) |
| Is that true for every input? | `scan --prove` and `prove` ask AnTT, Rattle's proof checker | A proof, about the contract and not the code |
| Is the code proved? | `verify` has Rattle and AnTT prove it | As sure as Rattle is |

## What it can't do

- **It can't know what you meant.** For a name that isn't on its list, a contract can be exact and wrong. A person has to read it, and `review` prints what to read.
- **`scan` doesn't check your code against its contract.** That is Rattle's job. `NO_FINDINGS` means that no rule matched.
- **It reads part of the language of contracts.** It works out claims about numbers, booleans, options and short lists. That goes for `let`, `λ`, what a `&mut` holds afterwards, and "for all" or "for some" number too. On 588 public projects it works out 12,113 of 25,820 public contracts, or 47%. What says more, such as who owns which memory, it calls "not worked out". It never guesses. A project with many of those gets no A+.
- **It reads macros only in the file that uses them.** There it writes out what `macro_rules!` makes and checks that. It doesn't follow a macro into another file, or run one that is a program. `verify` still proves that code, since Rattle does.
- **It doesn't work out contracts about structs.** We measured what that would add on 1,238 public projects: about 400 more of 42,577 contracts, or 1%.
- **It doesn't look into C, Rust or assembly code.** It says where a proof rests on such code.
- **It can be fooled.** The rules are public, and someone who wants to hide a weak contract from them can try. [Our threat model](threats.md) says what we did about that.

## Next to other tools

| | Rattle and AnTT | rattle-guard | A general code reviewer |
| :--- | :--- | :--- | :--- |
| Proves that code meets its contract | Yes | Has Rattle do it, with `verify` | No |
| Says if the contract is worth proving | No, that is up to you | Yes | Sometimes, and not the same each time |
| Says if a change made it weaker | No | Yes, with an answer that got in | Sometimes |
| Needs a build | Yes | Only for `verify`, `mutate` and `cheat --rattle` | No |
| Sends your code somewhere | No | No | Often |

You want the first two together. Neither replaces a person who reads the contracts.

## How often it is wrong

We measure that, and publish what we get:

- [On single changes](comparison.md), against 14 other tools
- [On changes to builds, CI and tests](builds.md)
- [On whole projects](audit.md), by hand
- [On contracts that are built to mislead](accuracy.md)

If it missed something of yours, [tell us](https://github.com/ProofGap/rattle-guard/issues/new/choose). It takes two minutes, and the next release catches it.
