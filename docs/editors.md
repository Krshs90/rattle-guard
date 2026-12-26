# In your editor

`rattle-guard` shows findings while you write, and which answers each contract lets a function return. Point at a function's header to read its contract in plain words. Quick fixes write a stronger contract or correct a slip in a name.

| Editor | How | Tested |
| :--- | :--- | :--- |
| VS Code | [Extension](../editors/vscode) | Yes, 1.151 |
| Cursor, Windsurf, VSCodium, Antigravity and other editors built on VS Code | The same extension | No |
| Neovim | Language server | Yes, 0.13 |
| Helix | Language server | Yes, 25.07 |
| Emacs | Language server, with Eglot | Yes, 29.3 |
| Zed | [Extension](../editors/zed), for the language server | Only compiled |
| Sublime Text, JetBrains and others that speak LSP | Language server | No |

If you use one that isn't tested, please [say how it went](https://github.com/Krshs90/rattle-guard/issues).

## VS Code and editors built on it

In VS Code, install [Rattle Guard](https://marketplace.visualstudio.com/items?itemName=krshs90.rattle-guard) from the Marketplace. In the others, download the `.vsix` from the [latest release](https://github.com/Krshs90/rattle-guard/releases/latest). Open the Extensions panel, choose **Install from VSIX** in its `…` menu, and pick the file. It needs nothing else for findings, answers and fixes.

Two commands need the `rattle-guard` program, and a folder that you trust. **Prove This Crate's Contracts with AnTT** runs `prove`. **Test This File's Proofs with Mistakes** asks for your build command and runs `mutate`.

## The language server

The rest use `rattle-guard lsp`, so [install `rattle-guard`](../README.md#install) first, version 0.7.0 or later. It works beside other Rattle language servers, such as one that completes code.

It reads the files that you have open and the `specs/` of their crates, with edits that you haven't saved. It runs nothing, changes a file only when you pick a fix, and makes no network calls. It takes `ignore` and `disable_rules` from `rattle-guard.toml`.

It shows findings of medium severity and up. To change that, send `{ "minimumSeverity": "low" }` as `initializationOptions`.

### Neovim

For 0.11 or later, in `init.lua`:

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

With Eglot, which comes with Emacs 29 and later. If you have a mode for `.rt` files, use its name in place of `rattle-mode` and leave out the first two lines:

```elisp
(define-derived-mode rattle-mode prog-mode "Rattle")
(add-to-list 'auto-mode-alist '("\\.rt\\'" . rattle-mode))
(with-eval-after-load 'eglot
  (add-to-list 'eglot-server-programs '(rattle-mode "rattle-guard" "lsp")))
(add-hook 'rattle-mode-hook #'eglot-ensure)
```

### Sublime Text

With the [LSP](https://packagecontrol.io/packages/LSP) package, in its settings. Use the scope of the Rattle syntax that you have installed as `selector`:

```json
{
  "clients": {
    "rattle-guard": {
      "enabled": true,
      "command": ["rattle-guard", "lsp"],
      "selector": "source.rattle"
    }
  }
}
```

### JetBrains

Install the [LSP4IJ](https://plugins.jetbrains.com/plugin/23257-lsp4ij) plugin. Add a language server with the command `rattle-guard lsp`, and map the file name pattern `*.rt` to it.

### Zed

Zed takes a language server only from an extension, and there is none for this yet.
