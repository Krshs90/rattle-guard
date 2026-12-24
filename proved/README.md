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

## Check it

The [Prove workflow](https://github.com/Krshs90/rattle-guard/actions/workflows/prove.yml) builds it with an unofficial prebuilt compiler. A pass means that Rattle accepted the proofs. To do it yourself, you need x86-64 Linux and [a built copy of Rattle](https://github.com/anthropics/rattle/blob/main/rattle/README.md):

```sh
cd proved/score
bazel build --override_module=rattle=/path/to/rattle/rattle //:score
```

## What this doesn't show

- The Rust tool isn't proved. A test compares its score with this code's on 3,840 combinations of findings.
- Nothing here says that the scanner finds the right things, or that 25 points is the right cost of a critical finding.
- Rattle's own [threat model](https://github.com/anthropics/rattle/blob/main/rattle/docs/THREAT_MODEL.md) applies. For example, the step from source to MIR is trusted, not proved.
