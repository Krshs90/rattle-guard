# Proved with Rattle

`rattle-guard` is written in Rust, so Rattle can't prove the tool itself. This folder has the one part that is worth proving, its scoring rule, written again in Rattle.

| What | Where |
| :--- | :--- |
| The code and its contracts | [`score/src/main.rt`](score/src/main.rt) |
| What a score means | [`score/specs/Lib.antt`](score/specs/Lib.antt) |
| What follows from that, for any number of findings | [`score/proofs/Facts.antt`](score/proofs/Facts.antt) |
| The claim about the executable | [`score/proofs/Guarantee.antt`](score/proofs/Guarantee.antt) |

The facts are:

- No findings score 100, and no score is higher.
- With a critical finding, a score is never above 49.
- More findings never raise a score.

The program exits with the score of one critical finding, which is 49. It uses no `unsafe`, foreign code or axioms.

## How far the proof reaches

| Step | For `proved/score` | Why |
| :--- | :--- | :--- |
| Contract | Proved | Each function has an `ensures`, and `main` has one for the whole program. |
| MIR | Proved | AnTT checks each contract against MIR, Rattle's intermediate code. |
| x86 bytes | Proved | [The backend's theorem](https://github.com/anthropics/rattle/blob/main/rattle/compiler/backend/refinement/README.md) carries that to the executable. It covers programs with no foreign code, and this has none. |
| x86 model | **Proved on the model** | The theorem is about how the executable runs on Rattle's formal model of x86-64 and Linux. There, any run that ends normally exits with 49, and the program makes no system calls of its own. |

**Two things aren't proved.** The front end that turns source into MIR is trusted, and so is the match between the model and a real processor or Linux, which Rattle's authors tested. The theorem also lets a program stop early if it has no stack left. So the [Prove workflow](https://github.com/ProofGap/rattle-guard/actions/workflows/prove.yml) runs the executable too, and checks that it exits with 49.

What is proved about this program:

- **Functional correctness:** `score` returns what [`specs/Lib.antt`](score/specs/Lib.antt) says, for all inputs.
- **Termination:** the crate is `#![total]`.
- **Memory safety:** a verified build has [no undefined behavior](https://github.com/anthropics/rattle/blob/main/rattle/docs/THREAT_MODEL.md#what-a-verified-build-guarantees), and this one has no `unsafe` code or axioms.
- **No panics and no IO:** [`Guarantee.antt`](score/proofs/Guarantee.antt) says so, and the build fails if that stops being true.

We haven't run the executable on the Lean version of the model.

## Check it

The [Prove workflow](https://github.com/ProofGap/rattle-guard/actions/workflows/prove.yml) builds it with an unofficial prebuilt compiler. A pass means that Rattle accepted the proofs. To do it yourself, you need x86-64 Linux and [a built copy of Rattle](https://github.com/anthropics/rattle/blob/main/rattle/README.md):

```sh
cd proved/score
bazel build --override_module=rattle=/path/to/rattle/rattle //:score
```

## What this doesn't show

- The Rust tool isn't proved. A test compares its score with this code's on 3,840 combinations of findings.
- Nothing here says that the scanner finds the right things, or that 25 points is the right cost of a critical finding.
- Rattle's own [threat model](https://github.com/anthropics/rattle/blob/main/rattle/docs/THREAT_MODEL.md) applies. It lists everything that is trusted.
