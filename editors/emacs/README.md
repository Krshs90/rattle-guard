# rattle-guard for Emacs

Shows findings while you write Rattle, through Eglot. It needs Emacs 29.1 or later, and [`rattle-guard`](../../README.md#install) on your PATH.

In Emacs 30 or later:

```elisp
(use-package rattle-guard
  :vc (:url "https://github.com/ProofGap/rattle-guard" :lisp-dir "editors/emacs" :rev :newest)
  :config (rattle-guard-setup))
```

Or download [`rattle-guard.el`](rattle-guard.el) and run `M-x package-install-file` on it.

| Command | What it does |
| :--- | :--- |
| `M-x rattle-guard-scan` | Checks the whole project. Each line of the result leads to the code. With `C-u`, only what is new since a commit or branch |
| `M-x rattle-guard-strength` | How much of what is wrong each contract refuses |
| `M-x rattle-guard-fix` | A patch that writes stronger contracts. It changes nothing by itself |

It has a plain mode for `.rt` files, `rattle-guard-rattle-mode`. If you use another one, add it to `eglot-server-programs` with `("rattle-guard" "lsp")`.
