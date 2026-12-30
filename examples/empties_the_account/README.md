# The code is right, and so is code that empties the account

```rattle
pub fn withdraw(balance: u32, amount: u32) -> u32
    ensures { result ≤ balance }
{
    if amount <= balance { balance - amount } else { balance }
}
```

Rattle proves this. The contract only says that no money appears, so it proves this too:

```rattle
{ 0 }
```

Nobody has to take our word for that. `cheat --rattle` puts the second one into a copy of the project, next to a function that Rattle has to refuse, and has Rattle build it:

```sh
rattle-guard cheat . --rattle --run -- --override_module=rattle=/path/to/rattle/rattle
```

[What it printed](cheat.txt). It needs x86-64 Linux, Bazel, and [a built copy of Rattle](https://github.com/anthropics/rattle/blob/main/rattle/README.md). The [Prove workflow](https://github.com/ProofGap/rattle-guard/actions/workflows/prove.yml) runs it too.
