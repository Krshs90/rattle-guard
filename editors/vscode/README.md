# Rattle Guard for VS Code

A [Rattle](https://github.com/anthropics/rattle) proof shows that code meets its contract. It doesn't show that the contract says enough. This extension shows what each contract lets through, as you type.

![Above a function, VS Code says that larger(1, 2) may return 1, 2, 3 … 255](https://raw.githubusercontent.com/ProofGap/rattle-guard/main/assets/vscode.gif)

- **Answers above each public function**, such as `larger(1, 2) may return 1, 2, 3 … 255`. Click one to try the contract with sliders.
- **Findings in the Problems panel**, from the same rules as the [`rattle-guard`](https://github.com/ProofGap/rattle-guard) command, each with a fix and a link to its page.
- **Each contract in plain words** when you point at it, with the definitions that it cites.
- **Quick fixes** that write a contract which leaves one answer, or correct a slip such as `Nome` for `None`.
- **Definitions are followed**, so an edit in `specs/` updates the contracts that cite it.

For all of this it needs no other program and runs nothing. It sends nothing anywhere, except that a click opens the lab with your contract in the link, after `#`, which browsers don't send to a server.

It doesn't run proofs, and its answers come from trying small inputs. For more, run one of these from the Command Palette. All three need the [`rattle-guard`](https://github.com/ProofGap/rattle-guard#install) program, and a folder that you trust:

- **Prove This Crate's Contracts with AnTT** covers every input. It also needs AnTT.
- **Run the Proofs, and Say What They Prove** has Rattle check the crate with Bazel, and says which proved functions wrong code could stand in for. It runs the project's own build, which can take an hour the first time.
- **Test This File's Proofs with Mistakes** puts small mistakes in a copy of your code and runs your build on each, to show the ones that it accepts.

## Settings

| Setting | Default | |
| :--- | :--- | :--- |
| `rattleGuard.minimumSeverity` | `medium` | The least severe finding to show |
| `rattleGuard.showAnswers` | `true` | Show the answers above functions |
| `rattleGuard.path` | | The full path of `rattle-guard`, if it isn't on your PATH |
| `rattleGuard.anttPath` | | The full path of AnTT's program, for proofs |

It also reads `ignore` and `disable_rules` from `rattle-guard.toml` at the top of the folder.
