# rattle-guard for Neovim

Shows findings while you write Rattle, and above each function, which answers its contract lets through. It needs Neovim 0.11 or later, and [`rattle-guard`](../../README.md#install) on your PATH.

With [lazy.nvim](https://github.com/folke/lazy.nvim):

```lua
{
  "ProofGap/rattle-guard",
  config = function(plugin)
    vim.opt.rtp:append(plugin.dir .. "/editors/neovim")
    vim.cmd.runtime("ftdetect/rattle.lua")
    vim.cmd.runtime("plugin/rattle_guard.lua")
    require("rattle_guard").setup({ minimum_severity = "medium" })
  end,
}
```

With [vim-plug](https://github.com/junegunn/vim-plug): `Plug 'ProofGap/rattle-guard', { 'rtp': 'editors/neovim' }`.

| Command | What it does |
| :--- | :--- |
| `:RattleGuard` | Checks the whole project, and puts the findings in the quickfix list |
| `:RattleGuard scan --diff main --new-only` | The same, only for what you changed |
| `:RattleGuard strength`, `passes`, `cheat`, `suggest`, `says`, `prove`, `deps` | Shows what that command prints |
| `:RattleGuard fix --contracts` | Shows a patch. Add `--write` to make the changes, then `:checktime` |

Settings for `setup`: `cmd` is the program if it isn't on your PATH, `minimum_severity` the least severe finding to show while you write, and `answers = false` leaves out the answers above each function.
