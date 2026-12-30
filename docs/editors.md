# In your editor

`rattle-guard` shows findings while you write, and which answers each contract lets a function return. Point at a function's header to read its contract in plain words. Quick fixes write a stronger contract or correct a slip in a name.

| Editor | How | Tested |
| :--- | :--- | :--- |
| VS Code | [Extension](../editors/vscode) | Yes, 1.151 |
| Cursor, Windsurf, VSCodium, Antigravity and other editors built on VS Code | The same extension | No |
| Neovim | [Plugin](../editors/neovim) | Yes, 0.13 |
| Helix | Language server | Yes, 25.07 |
| Emacs | [Package](../editors/emacs), with Eglot | Yes, 29.3 |
| Zed | [Extension](../editors/zed), for the language server | Only compiled |
| JetBrains IDEs | [Template](../editors/jetbrains) for the plugin LSP4IJ | No |
| Sublime Text | [Syntax, build system and settings](../editors/sublime) | No |
| Others that speak LSP | Language server | No |

If you use one that isn't tested, please [say how it went](https://github.com/ProofGap/rattle-guard/issues).

## VS Code and editors built on it

In VS Code, install [Rattle Guard](https://marketplace.visualstudio.com/items?itemName=krshs90.rattle-guard) from the Marketplace. In the others, download the `.vsix` from the [latest release](https://github.com/ProofGap/rattle-guard/releases/latest). Open the Extensions panel, choose **Install from VSIX** in its `…` menu, and pick the file. It needs nothing else for findings, answers and fixes.

The shield in the activity bar opens a panel for the whole folder: its score, its findings, and each contract by how much of what is wrong it refuses, weakest first. A click leads to the code.

Three commands need the `rattle-guard` program, and a folder that you trust. **Prove This Crate's Contracts with AnTT** runs `prove`. **Test This File's Proofs with Mistakes** asks for your build command and runs `mutate`. **Run the Proofs, and Say What They Prove** runs [`verify`](verify.md).

## The language server

The rest use `rattle-guard lsp`, so [install `rattle-guard`](../README.md#install) first, version 0.7.0 or later. It works beside other Rattle language servers, such as one that completes code.

It reads the files that you have open and the `specs/` of their crates, with edits that you haven't saved. It runs nothing, changes a file only when you pick a fix, and makes no network calls. It takes `ignore` and `disable_rules` from `rattle-guard.toml`.

It shows findings of medium severity and up. To change that, send `{ "minimumSeverity": "low" }` as `initializationOptions`.

### Neovim

[The plugin](../editors/neovim) needs Neovim 0.11 or later. It starts the language server, and adds `:RattleGuard`, which checks the whole project and fills the quickfix list. Its README says how to install it. Without the plugin, put this in `init.lua`:

```lua
vim.filetype.add({ extension = { rt = "rattle", antt = "antt" } })
vim.lsp.config("rattle_guard", {
  cmd = { "rattle-guard", "lsp" },
  filetypes = { "rattle", "antt" },
  root_markers = { "MODULE.bazel", ".git" },
})
vim.lsp.enable("rattle_guard")
```

Findings show up at once. The answers are code lenses, which Neovim leaves off. In 0.12 or later, turn them on with:

```lua
vim.lsp.codelens.enable(true)
```

<img src="../assets/neovim.png" alt="In Neovim, the line above larger says that larger(1, 2) may return 1, 2, 3 … 255. A finding marks ensures { true }." width="820" />

### Helix

In `~/.config/helix/languages.toml`:

```toml
[language-server.rattle-guard]
command = "rattle-guard"
args = ["lsp"]

[[language]]
name = "rattle"
scope = "source.rattle"
file-types = ["rt"]
comment-token = "//"
roots = ["MODULE.bazel"]
language-servers = ["rattle-guard"]
```

If you already have a `rattle` language there, add `"rattle-guard"` to its `language-servers`. The answers are inlay hints, so in `config.toml`:

```toml
[editor.lsp]
display-inlay-hints = true
```

### Emacs

[The package](../editors/emacs) needs Emacs 29.1 or later. It has a mode for `.rt` files, starts the language server through Eglot, and adds `M-x rattle-guard-scan` for the whole project. In Emacs 30:

```elisp
(use-package rattle-guard
  :vc (:url "https://github.com/ProofGap/rattle-guard" :lisp-dir "editors/emacs" :rev :newest)
  :config (rattle-guard-setup))
```

If you have another mode for `.rt` files, you only need this, with its name:

```elisp
(with-eval-after-load 'eglot
  (add-to-list 'eglot-server-programs '(rattle-mode "rattle-guard" "lsp")))
(add-hook 'rattle-mode-hook #'eglot-ensure)
```

### JetBrains

IntelliJ IDEA, RustRover, CLion and the others use a language server through the free plugin [LSP4IJ](https://plugins.jetbrains.com/plugin/23257-lsp4ij). [This folder](../editors/jetbrains) has a template that it can import.

### Sublime Text

[This folder](../editors/sublime) has a syntax for `.rt` files, a build system that lists the findings of a project, and settings for the [LSP](https://packagecontrol.io/packages/LSP) package.

### Zed

Zed takes a language server only from an extension. [Ours](../editors/zed) isn't in Zed's list yet, so install it from a copy of this repository: run **zed: install dev extension** and pick the folder `editors/zed`. It needs Rust.
