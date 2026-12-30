# rattle-guard

A proof shows that Rattle code meets its contract. `rattle-guard` finds the contracts that say too little, the builds that skip their proofs, and the wrong code that would still pass.

```sh
npx rattle-guard scan .      # with Node.js
uvx rattle-guard scan .      # with uv, or `pipx run rattle-guard scan .`
```

It reads text and makes no network calls. This package holds the same programs as [the release](https://github.com/ProofGap/rattle-guard/releases), for Linux, macOS and Windows, so installing it downloads and runs nothing else.

- [Guide](https://proofgap.github.io/rattle-guard/guide/)
- [Try it in your browser](https://proofgap.github.io/rattle-guard/)
- [Source](https://github.com/ProofGap/rattle-guard)

MIT license. It isn't made by Anthropic.
