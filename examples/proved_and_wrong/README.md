# Proved, and wrong

`max` here always returns 255. Rattle proves it, since its contract asks only for a number that is no smaller than either argument:

```rattle
pub fn max(a: u8, b: u8) -> u8
    ensures { (result ≥ a) × (result ≥ b) }
{
    255
}
```

The proof is right. The contract isn't what anyone meant. `min` below it says what it is, and only the right code can keep that.

```sh
rattle-guard verify . --run -- --override_module=rattle=/path/to/rattle/rattle
```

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

It needs x86-64 Linux, Bazel, and [a built copy of Rattle](https://github.com/anthropics/rattle/blob/main/rattle/README.md). The [Prove workflow](https://github.com/ProofGap/rattle-guard/actions/workflows/prove.yml) runs it too.
