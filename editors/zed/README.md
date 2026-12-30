# Rattle Guard for Zed

Shows findings, fixes and which answers each contract lets through, from `rattle-guard lsp`. [More on what it shows](../../docs/editors.md).

It hasn't been tried in Zed yet, only compiled. If you try it, please [say how it went](https://github.com/ProofGap/rattle-guard/issues).

1. [Install `rattle-guard`](../../README.md#install), version 0.7.0 or later.
2. In Zed, run **zed: install dev extension** and pick this folder. Zed builds it, which needs Rust from [rustup](https://rustup.rs).

To use a program that isn't on your PATH, or to show less severe findings, in Zed's settings:

```json
{
  "lsp": {
    "rattle-guard": {
      "binary": { "path": "/full/path/to/rattle-guard" },
      "initialization_options": { "minimumSeverity": "low" }
    }
  }
}
```

Colors come from Rust's grammar, since Rattle looks much like Rust. For better ones, use a Rattle language extension beside this one.
