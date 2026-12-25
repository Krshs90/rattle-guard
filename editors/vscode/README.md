# Rattle Guard for VS Code

A [Rattle](https://github.com/anthropics/rattle) proof shows that code meets its contract. It doesn't show that the contract says enough. This extension shows what each contract lets through, as you type.

![Above a function, VS Code says that larger(1, 2) may return 1, 2, 3 … 255](https://raw.githubusercontent.com/Krshs90/rattle-guard/main/assets/vscode.gif)

- **Answers above each public function**, such as `larger(1, 2) may return 1, 2, 3 … 255`. Click one to try the contract with sliders.
- **Findings in the Problems panel**, from the same rules as the [`rattle-guard`](https://github.com/Krshs90/rattle-guard) command, each with a fix and a link to its page.
- **Definitions are followed**, so an edit in `specs/` updates the contracts that cite it.

It needs no other program. It runs nothing, and sends nothing anywhere, except that a click opens the lab with your contract in the link, after `#`, which browsers don't send to a server.

It doesn't run proofs, and its answers come from trying small inputs. For a proof of every input, run `rattle-guard prove`.

## Settings

| Setting | Default | |
| :--- | :--- | :--- |
| `rattleGuard.minimumSeverity` | `medium` | The least severe finding to show |
| `rattleGuard.showAnswers` | `true` | Show the answers above functions |

It also reads `ignore` and `disable_rules` from `rattle-guard.toml` at the top of the folder.
