# rattle-guard for Sublime Text

A build system that lists findings, a syntax for `.rt` files, and settings for the language server. They **haven't been tried in Sublime Text yet**. If you try them, please [say how it went](https://github.com/ProofGap/rattle-guard/issues).

1. Install [`rattle-guard`](../../README.md#install).
2. Choose **Preferences | Browse Packages**, and copy [`Rattle.sublime-syntax`](Rattle.sublime-syntax) and [`Rattle Guard.sublime-build`](<Rattle Guard.sublime-build>) into the folder `User`.
3. For findings while you write, install the package **LSP** from Package Control, and put [these settings](LSP.sublime-settings) in **Preferences | Package Settings | LSP | Settings**.

**Tools | Build With** then has **Rattle Guard**, and `F4` goes to the next finding.
