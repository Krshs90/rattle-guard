# Run the proofs, and see what they prove

`rattle-guard verify` has Rattle check a project's proofs, and says of each public function what that is worth. Rattle and AnTT do the proving. rattle-guard makes sure that they did, and reads the contracts beside it.

```sh
rattle-guard verify .                          # what it would run. Nothing runs yet
rattle-guard verify . --run                    # run it
rattle-guard verify . --run -- --jobs=2        # what comes after -- goes to Bazel
```

## Why a green build isn't enough

This `max` always returns 255, and [Rattle proves it](https://github.com/ProofGap/rattle-guard/tree/main/examples/proved_and_wrong):

```rattle
pub fn max(a: u8, b: u8) -> u8
    ensures { (result ≥ a) × (result ≥ b) }
{
    255
}
```

The proof is right, and the contract isn't what anyone meant. `verify` puts both in one answer:

<img src="../assets/verify.gif" alt="This max always returns 255. rattle-guard verify has Rattle prove it, and says that the contract is weak: max(1, 2) is 2, and the contract also lets it return 3." width="820" />

```text
What Rattle and AnTT proved

  //:numbers  library, proved

Proved, but the contract is weak
  max  src/lib.rt:4
      RG055: By its name, `max(1, 2)` is 2, and this contract also lets it return 3. Code that is wrong can have this proof.

Proved, and one answer fits
  min  src/lib.rt:11

1 proved with one answer, 1 proved but weak, 0 proved and not worked out, 0 not proved
Compiler: sha256 f33002fbf311…, the same as others built from Rattle 3237c14
```

## What it says of each function

| Group | What it means |
| :--- | :--- |
| Proved, and one answer fits | Rattle checked the proof. For each small input tried, the contract allows one answer. |
| Proved, but the contract is weak | Rattle checked the proof, and wrong code could have it too. |
| Proved, and this can't tell how much the contract says | Rattle checked the proof, and a person has to read the contract. |
| Not proved | The build failed, left the proofs out, or never asked for them. |

It exits with 0 if everything here is proved, 1 if not, 2 if it couldn't run, and 3 if you left out `--run`. With `--strict`, a weak contract is a 1 too.

## What it checks about the build

A project's own settings can make a build pass without a proof. So `verify`

- sets the options that decide whether proofs run, after those in `.bazelrc`,
- asks Bazel which steps the rules really made, and doesn't go by what a build file seems to say,
- skips a `tools/bazel` script, which would run in place of Bazel,
- turns remote caches off, and says when a result came from a cache on this machine (`--fresh` runs all of it again, so no old result can pass for a new one),
- says which steps took longest, by crate,
- hashes the compiler, and says if it is one that several people have built from Rattle's sources,
- says when a rule comes from somewhere else than Rattle,
- lists each axiom behind a program's verdict, and
- hashes every file before and after, so that nothing changes while it runs.

## Is it safe to run?

**Only for a project that you trust, or in a container.** A Bazel build runs programs that the project picks, as you. That goes for every Rattle build, and is why `verify` shows what it would do first. Bazel gets only the environment variables that it needs, so a token in your shell stays there. `--minutes 30` stops a build that takes longer.

Everything else in rattle-guard, apart from `mutate`, only reads files.

## A receipt

```sh
rattle-guard verify . --run --receipt proof.json    # write down what was proved
rattle-guard verify . --check proof.json            # are these still the same files?
rattle-guard label . --receipt proof.json --svg     # put it on the card of proof facts
```

The receipt has the commit, the compiler's SHA-256, each target with its result and axioms, each function with a hash of its contract, and the SHA-256 of each file, with the C code, headers and patches that a build may use. Checking it takes a moment and builds nothing.

**It is a claim and not a proof.** Anyone can write such a file. It says what somebody ran, so that you can run the same and compare.

### Sign it

On GitHub, a workflow can sign the receipt. Then it can't have been written by hand: anyone can check that a workflow of your repository made it, and from which commit. For a public repository this is free.

```yaml
permissions:
  contents: read
  id-token: write
  attestations: write
# after the step that runs `verify`
      - uses: actions/attest-build-provenance@v4
        with:
          subject-path: rattle-guard.receipt.json
```

```sh
gh attestation verify rattle-guard.receipt.json --repo you/your-project   # who made it, and from what
rattle-guard verify . --check rattle-guard.receipt.json                   # is it about these files?
```

A signature says who ran it and where. What the workflow did is in its file at that commit, so look there too: one that builds something else can sign that as well.

## In CI

```yaml
      - uses: ProofGap/rattle-guard@v0.15.1
        with:
          verify: true
          verify-options: --override_module=rattle=/path/to/rattle
```

It needs Bazel and Rattle in the job. The result is in the job's summary, with `comment: true` also in the comment on the pull request, and the receipt in `rattle-guard.receipt.json`. A program that uses the standard library needs about 16 GB of memory for its first proof.

## What it needs

x86-64 Linux, since Rattle runs only there, with [Rattle set up](https://github.com/anthropics/rattle/blob/main/rattle/README.md), Bazel or Bazelisk, and a `MODULE.bazel`. The rest of rattle-guard runs on macOS and Windows too. For a library, Rattle runs some checks only once a program uses it, and `verify` says so.
