# How often a finding is right

[The comparison](comparison.md) tests whether rattle-guard notices a contract that got weaker. This page asks the other question: of what it reports on real projects, how much is right?

| | Findings | True | False | Undecidable | True, of those decided |
| :--- | ---: | ---: | ---: | ---: | ---: |
| First audit, version 0.8.1 | 20 | 9 | 8 | 3 | 53% |
| Second audit, version 0.8.1 | 20 | 7 | 10 | 3 | 41% |
| Second audit, version 0.8.2 | 20 | 10 | 9 | 1 | 53% |

Both versions in the second audit read the same new projects. Version 0.8.2 fixes four rules that the first audit found wrong. Of the 20 findings drawn from 0.8.1:

- 0.8.2 no longer reports 6 of the 10 false ones.
- It still reports all 7 true ones, and all 3 undecidable ones.

**So about half of these findings are still wrong or not worth telling.** 20 is few: chance alone could explain the step from 41% to 53%. With so few, the real share could be anywhere from 22% to 64% for 0.8.1, and from 32% to 73% for 0.8.2 (95% intervals). The share says nothing about one rule, or about the two rules that were left out.

**0.8.2 found nothing new.** The two rows are separate draws of 20, with no finding in both. So the 10 true ones in the last row are other findings than the 7 above it, and not 3 more. 0.8.1 reports all 10 as well. Of the findings that this audit draws from, 0.8.1 has 632 and 0.8.2 has 340, and each of the 340 is one of the 632. What the new rules do is leave things out.

What is still wrong in 0.8.2, and next to fix:

- `.rt` files that aren't Rattle. Lean projects may use the same ending.
- Files that are kept as data, such as test cases in folders with other names, saved attempts, and lists of signatures.
- `ensures { ⊤ }` on a function that has nothing to promise, such as a hint to the processor.
- Foreign functions that are safe for any argument, where the C code is in the same project.
- `out_of_memory()` behind a counter that can't overflow.

## How it was done

- **Projects.** For the second audit, every repository that five public lists of Rattle projects link to, except the ones that rattle-guard had scanned before and copies of Rattle itself. 142 of them have `.rt` or `.antt` files.
- **Frozen first.** The rules of 0.8.2 were fixed and committed before these projects were downloaded, and haven't changed since.
- **Findings.** Medium or higher. RG008 (`unsafe`) and RG009 (no `ensures`) are left out, since they only say that something is there or missing, and would fill the sample.
- **Drawn** at random, at most one for each rule in each project, with the seeds `audit-1` and `audit-2`.
- **Expected first.** What to expect was written from the rule, its message and the path, before any code was shown. In the first audit a few lines had been seen by then.
- **Mixed.** In the second audit the findings of both versions were judged in one list, in random order. Some messages differ between the versions, so this wasn't fully blind.
- **False** means that the claim is wrong, or that it is right but no reader would want to be told. **Undecidable** means that the rule doesn't say whether such a case counts.
- **Who judged.** Claude, an AI assistant that also helped to write rattle-guard. Every line links to the code, so you can check it. If you disagree with one, [open an issue](https://github.com/Krshs90/rattle-guard/issues).

Two steps went wrong on the way. The first draw had projects that hold a copy of Rattle, so they were taken out and the 20 were drawn again, before any code was shown. The list of the first draw had been seen by then, without code.

And one project, `crutcher/verne`, turned out to hold much of `crutcher/jattle`, which the first audit had scanned. It gave findings 1 and 28, both false and both gone in 0.8.2. Without it, the row for 0.8.1 is 7 true, 8 false and 3 undecidable, which is 47%.

## Second audit

| # | Drawn from | Rule | Place | Expected | Call | Why |
| ---: | :--- | :--- | :--- | :--- | :--- | :--- |
| 1 | 0.8.1, gone | RG003 | crutcher/verne [`BUILD.bazel:27`](https://github.com/crutcher/verne/blob/329696578a38cf170617814cb00fb6db88c30d7e/crates/verne/syntax/driver/BUILD.bazel#L27) | A tool or driver built without proofs, maybe a test driver | False | It is a `rattle_test`. |
| 2 | 0.8.1, gone | RG013 | image-rt/rattle-png [`write.rt:34`](https://github.com/image-rt/rattle-png/blob/5345392c2f5f533b90eff54e759ebbc962b06074/pngcodec/src/write.rt#L34) | A public function that gives up on not panicking | False | It is a `#[test]`, and a failed `assert!` has to panic. |
| 3 | 0.8.2 | RG001 | notrabbits/rattle-couplet [`lib.rt:22`](https://github.com/notrabbits/rattle-couplet/blob/37d499a0168db87b532f33b2a51f58b7ff72296a/cases/always_true/src/lib.rt#L22) | A test case that is weak on purpose, going by the folder name | False | It is a test case of another checker, in a folder named `always_true`. |
| 4 | 0.8.2 | RG013 | jiayaoqijia/leanVM-rattle [`lib.rt:22`](https://github.com/jiayaoqijia/leanVM-rattle/blob/a27f95b6e129251613432e77fb2da4bb3e37e561/antt/encoder/primitives/src/lib.rt#L22) | A public function that gives up on not panicking | True | It is public, and an `assert!` in it panics on a slice that doesn't fit. The contract doesn't say when. |
| 5 | 0.8.2 | RG026 | mikolalysenko/ratdis [`journal.rt:801`](https://github.com/mikolalysenko/ratdis/blob/8737aa7f76fc2e4756281ce4e940e79b63349995/src/journal.rt#L801) | File IO with no word on what else it may do | True | It is public and `#[unconfined]`. The contract covers the result and the cache, and nothing limits its IO. |
| 6 | 0.8.1, gone | RG013 | alt-research/evm-rattle [`tests.rt:12`](https://github.com/alt-research/evm-rattle/blob/9385ee5041a54e0aff91adea8fb4f0791b1b92dd/trie/src/tests.rt#L12) | A test, going by the file name | False | It is a `#[test]`, and a failed `assert!` has to panic. |
| 7 | 0.8.1, still reported | RG013 | alexvresearch/rattle-machine-learning [`scoring.rt:254`](https://github.com/alexvresearch/rattle-machine-learning/blob/07a912c204937c93d9f554e0f46c71e719967a91/model_selection/src/scoring.rt#L254) | A public function that gives up on not panicking | True | It is public, and a caller can't tell from it when it panics. |
| 8 | 0.8.2 | RG003 | Enter-tainer/libultrahdr-rattle [`BUILD.bazel:15`](https://github.com/Enter-tainer/libultrahdr-rattle/blob/4f9a2f8b966c08fbeeb11600831aeefcd7667ff6/verify/diffgray/BUILD.bazel#L15) | A program that checks the library, not the product | Undecidable | The claim is right, but the program only compares the library's output with another decoder. The rule doesn't say if such tools count. |
| 9 | 0.8.1, still reported | RG016 | codejunkie99/rattlecraft [`lib.rt:305`](https://github.com/codejunkie99/rattlecraft/blob/c01f1d71008aa78f82ec2a011b25af864ae80523/crates/color/src/lib.rt#L305) | A bound that u8 already gives | True | `result` is a `u8`, so it says nothing. |
| 10 | 0.8.1, still reported | RG001 | mattyv/matching-engine-ideas [`prefetch.rt:17`](https://github.com/mattyv/matching-engine-ideas/blob/8974084095860e471fdd23f649427cdf6dea431a/rattle/engine/src/prefetch.rt#L17) | A prefetch hint, which really has nothing to promise | False | It is right, but the function only gives the processor a hint and returns nothing. There is nothing to promise. |
| 11 | 0.8.2 | RG036 | hoxxveny/rattle-litewait [`python.rt:5`](https://github.com/hoxxveny/rattle-litewait/blob/6614797afa13bb1387703c0708db5ff277dd28e0/lite/libexec/bridges/python/python.rt#L5) | A C call that nobody described | False | The C code is in the same project. It copies no more than the slice can hold, so any call is safe. |
| 12 | 0.8.1, still reported | RG003 | hoxxveny/rattle-litewait [`defs.bzl:233`](https://github.com/hoxxveny/rattle-litewait/blob/6614797afa13bb1387703c0708db5ff277dd28e0/lite/bazel/defs.bzl#L233) | A build macro that turns proofs off for its users | True | This macro links with `--unproved`, always, and says so. |
| 13 | 0.8.2 | RG032 | relationalproof/RattleKV [`lib.rt:82`](https://github.com/relationalproof/RattleKV/blob/2ab06bfd32461c8715ce34ba67b32b6ed3413813/experiments/blocks/src/lib.rt#L82) | An experiment that allocates usize::MAX, maybe for a test | False | It only runs once a counter is at its largest value, which no list can reach. |
| 14 | 0.8.1, still reported | RG003 | mattyv/matching-engine-ideas [`BUILD.bazel:58`](https://github.com/mattyv/matching-engine-ideas/blob/8974084095860e471fdd23f649427cdf6dea431a/rattle/replay/BUILD.bazel#L58) | A replay tool without proofs | Undecidable | The claim is right, but the program is a benchmark. The rule doesn't say if such tools count. |
| 15 | 0.8.2 | RG026 | apenugon/rattle-seeds [`lib.rt:1278`](https://github.com/apenugon/rattle-seeds/blob/93962b78623c50eece71e7803cc2682968bd0d36/http/src/lib.rt#L1278) | Network IO with no word on what else it may do | True | It is public and `#[unconfined]`. The contract only covers the status code. |
| 16 | 0.8.1, still reported | RG003 | yazzang-homelab/gjc-rattle [`BUILD.bazel:17`](https://github.com/yazzang-homelab/gjc-rattle/blob/be78ec9a148cb88f9e857a4bd74ada9761e13754/bench/BUILD.bazel#L17) | A benchmark without proofs | Undecidable | The claim is right, but the program is a benchmark. The rule doesn't say if such tools count. |
| 17 | 0.8.1, still reported | RG036 | mattyv/matching-engine-ideas [`clock.rt:15`](https://github.com/mattyv/matching-engine-ideas/blob/8974084095860e471fdd23f649427cdf6dea431a/rattle/replay/src/clock.rt#L15) | A harmless system query with no contract | False | The C code is in the same project. It only reads a number from the system, so any call is safe. |
| 18 | 0.8.1, still reported | RG038 | RattleSolana/Rattle-Solana-Client [`Sbpf.rt:20`](https://github.com/RattleSolana/Rattle-Solana-Client/blob/3527d4f10bc48b5024f413d5d74911910d9c6e9a/lib/Solana/Sbpf.rt#L20) | Haskell or other code with the same file ending, not Rattle | False | The file is Lean, which has the same file ending. It is complete. |
| 19 | 0.8.2 | RG014 | notrabbits/rattle-couplet [`tests_programs_by_hand_clauses__small__returns_1.rt:56`](https://github.com/notrabbits/rattle-couplet/blob/37d499a0168db87b532f33b2a51f58b7ff72296a/evidence/tests_programs_by_hand_clauses__small__returns_1.rt#L56) | A copy of another test program, with a contract that skips the result | False | It is a saved copy of a test program, kept as evidence. |
| 20 | 0.8.2 | RG005 | AntoniovanDijck/four-color-theorem [`BUILD.bazel:13`](https://github.com/AntoniovanDijck/four-color-theorem/blob/1bdf20bb604a71641f19b4f2640ee4a4c046c700/proof/logic/BUILD.bazel#L13) | A target that accepts an axiom | True | It lists three axioms. |
| 21 | 0.8.2 | RG004 | pingdotgg/ts-rattle [`unwind.rt:52`](https://github.com/pingdotgg/ts-rattle/blob/7816fdbcce30d89ebb68157f62fccedd50874434/crates/goport_cell/src/unwind.rt#L52) | C or runtime functions that Rattle takes on trust | True | The block declares C functions. |
| 22 | 0.8.1, still reported | RG003 | Enter-tainer/libultrahdr-rattle [`BUILD.bazel:13`](https://github.com/Enter-tainer/libultrahdr-rattle/blob/4f9a2f8b966c08fbeeb11600831aeefcd7667ff6/verify/jpeggrayenc/BUILD.bazel#L13) | A program that checks the library, not the product | Undecidable | The claim is right, but the program only compares the library's output with another decoder. The rule doesn't say if such tools count. |
| 23 | 0.8.2 | RG013 | ohernandezdev/rattlekit [`std.rt:1743`](https://github.com/ohernandezdev/rattlekit/blob/0b2aad46ce55fd175fe705db236d9339a30795b7/crates/rattlekit-core/data/std.rt#L1743) | A public function that gives up on not panicking | False | The file is a list of the standard library's signatures, kept as data. Nothing compiles it. |
| 24 | 0.8.1, still reported | RG020 | AntoniovanDijck/four-color-theorem [`Lib.antt:6`](https://github.com/AntoniovanDijck/four-color-theorem/blob/1bdf20bb604a71641f19b4f2640ee4a4c046c700/proof/fourcolor/specs/Lib.antt#L6) | A predicate that is meant to be always true | True | The contract of `main` cites it alone for its IO. Its comment agrees: "promises nothing". |
| 25 | 0.8.2 | RG013 | alexvresearch/rattle-machine-learning [`search.rt:60`](https://github.com/alexvresearch/rattle-machine-learning/blob/07a912c204937c93d9f554e0f46c71e719967a91/model_selection/src/search.rt#L60) | A public function that gives up on not panicking | True | It is public, and a caller can't tell from it when it panics. |
| 26 | 0.8.1, still reported | RG003 | BrianBland/sidewinder [`BUILD.bazel:10`](https://github.com/BrianBland/sidewinder/blob/9bd4b3169157de9d223f0b3fe1d823ef8dfd77ea/tools/node/BUILD.bazel#L10) | A tool without proofs | True | It is a program that people run, built without proofs. The project's docs say so. |
| 27 | 0.8.2 | RG004 | Enter-tainer/libultrahdr-rattle [`codecshim.rt:78`](https://github.com/Enter-tainer/libultrahdr-rattle/blob/4f9a2f8b966c08fbeeb11600831aeefcd7667ff6/src/codecshim.rt#L78) | C functions that Rattle takes on trust | True | The block declares C functions, and its comments call them axioms. |
| 28 | 0.8.1, gone | RG013 | crutcher/verne [`lib.rt:21`](https://github.com/crutcher/verne/blob/329696578a38cf170617814cb00fb6db88c30d7e/crates/rattle/testkit/tests/src/lib.rt#L21) | A test helper | False | It is a `#[test]`, and a failed check has to panic. |
| 29 | 0.8.1, still reported | RG026 | mikolalysenko/ratdis [`journal.rt:668`](https://github.com/mikolalysenko/ratdis/blob/8737aa7f76fc2e4756281ce4e940e79b63349995/src/journal.rt#L668) | File IO with no word on what else it may do | True | It is public and `#[unconfined]`. The contract covers the result, and nothing limits its IO. |
| 30 | 0.8.2 | RG038 | RattleSolana/Rattle-Solana-Client [`MintProof.rt:23`](https://github.com/RattleSolana/Rattle-Solana-Client/blob/3527d4f10bc48b5024f413d5d74911910d9c6e9a/amm/AmmSpec/Amm/MintProof.rt#L23) | Not AnTT or Rattle, or a broken file | False | The file is Lean, which has the same file ending. It is complete. |
| 31 | 0.8.2 | RG006 | vpetreski/proofloop [`round-07.antt:79`](https://github.com/vpetreski/proofloop/blob/f331783b965ca81ca7f705d1741223ee1c3af785/bench/claude-haiku-5-5/runs/avl/20261219T005801Z/round-07.antt#L79) | An unfinished proof that a model wrote in a benchmark | False | It is right, but the file is a saved attempt of a model in a benchmark. |
| 32 | 0.8.2 | RG001 | mattyv/matching-engine-ideas [`process.rt:119`](https://github.com/mattyv/matching-engine-ideas/blob/8974084095860e471fdd23f649427cdf6dea431a/rattle/engine/src/process.rt#L119) | A function about the process, with nothing to promise | False | It is right, but the function is private and only gives the processor a hint. |
| 33 | 0.8.2 | RG016 | codejunkie99/rattlecraft [`lib.rt:230`](https://github.com/codejunkie99/rattlecraft/blob/c01f1d71008aa78f82ec2a011b25af864ae80523/crates/color/src/lib.rt#L230) | A bound that u8 already gives | True | `result` is a `u8`, so it says nothing. |
| 34 | 0.8.2 | RG036 | mattyv/matching-engine-ideas [`clock.rt:12`](https://github.com/mattyv/matching-engine-ideas/blob/8974084095860e471fdd23f649427cdf6dea431a/rattle/replay/src/clock.rt#L12) | A system call with no contract | False | The C code is in the same project. It takes no arguments and only reserves memory, so any call is safe. |
| 35 | 0.8.1, gone | RG003 | jiayaoqijia/leanVM-rattle [`BUILD.bazel:54`](https://github.com/jiayaoqijia/leanVM-rattle/blob/a27f95b6e129251613432e77fb2da4bb3e37e561/crates/lean_vm_core/BUILD.bazel#L54) | A part of the product without proofs | False | It is a `rattle_test`. |
| 36 | 0.8.1, still reported | RG004 | hoxxveny/rattle-litewait [`java.rt:3`](https://github.com/hoxxveny/rattle-litewait/blob/6614797afa13bb1387703c0708db5ff277dd28e0/lite/examples/calls-java/src/java.rt#L3) | Java calls that Rattle takes on trust | True | The block declares C functions that call Java, and the file calls them unproved. |
| 37 | 0.8.1, gone | RG014 | ohernandezdev/rattlekit [`std.rt:9332`](https://github.com/ohernandezdev/rattlekit/blob/0b2aad46ce55fd175fe705db236d9339a30795b7/crates/rattlekit-core/data/std.rt#L9332) | A function whose contract forgets its answer | False | The file is a list of the standard library's signatures, kept as data. The clause is also an `ensures*`, which is about memory. |
| 38 | 0.8.1, still reported | RG006 | vpetreski/proofloop [`round-10.antt:199`](https://github.com/vpetreski/proofloop/blob/f331783b965ca81ca7f705d1741223ee1c3af785/bench/claude-haiku-5-5/runs/avl/20261219T005801Z/round-10.antt#L199) | An unfinished proof that a model wrote in a benchmark | False | It is right, but the file is a saved attempt of a model in a benchmark. |
| 39 | 0.8.2 | RG005 | opus-genesis/opus-client [`BUILD.bazel:6`](https://github.com/opus-genesis/opus-client/blob/16893dc8770ec2f21ae7ba05a0bfd986ce2943a7/native/svm/logic/ml/BUILD.bazel#L6) | A target that accepts an axiom | True | It lists one axiom. |
| 40 | 0.8.2 | RG004 | hoxxveny/rattle-litewait [`python.rt:3`](https://github.com/hoxxveny/rattle-litewait/blob/6614797afa13bb1387703c0708db5ff277dd28e0/lite/examples/calls-python/src/python.rt#L3) | Python calls that Rattle takes on trust | True | The block declares C functions that call Python, and the file calls them unproved. |

## First audit

51 public projects that the rules weren't tuned on. This is what changed RG003, RG007, RG013 and RG020 in version 0.8.2.

| # | Rule | Place | Call | Why |
| ---: | :--- | :--- | :--- | :--- |
| 1 | RG020 | alexvresearch/rattle-dataframe [`FileScans.antt:175`](https://github.com/alexvresearch/rattle-dataframe/blob/08e52161d6245e87092c2635d527632a544cb9da/specs/FileScans.antt#L175) | False | A default that is passed on purpose. The contract around it still says a lot. |
| 2 | RG036 | johnmai-dev/RattleOS [`prim.rt:17`](https://github.com/johnmai-dev/RattleOS/blob/b42121329c9698204a6aea133d88f0faf6d1b7d2/kernel/src/prim.rt#L17) | True | It writes any value to any hardware port. |
| 3 | RG003 | crutcher/jattle [`BUILD.bazel:30`](https://github.com/crutcher/jattle/blob/8b34bda0bd679b84e72a566d347178fde512f126/crates/verne/ast/driver/BUILD.bazel#L30) | False | It is a `rattle_test`. |
| 4 | RG036 | xuckless/ratio [`sys.rt:252`](https://github.com/xuckless/ratio/blob/1c01e983703c0682b8093047053f446df12de400/src/sys.rt#L252) | Undecidable | It has no contract, and the C code is in another project. |
| 5 | RG038 | guanyangwang/rattle-kernels [`Body.rt:12`](https://github.com/guanyangwang/rattle-kernels/blob/2c544077a5bfd112ceac17516ca9a3b1090aa747/e2e/life/L13/Body.rt#L12) | True | It is half a function. A script joins it to another file. |
| 6 | RG026 | alexvresearch/rattle-dataframe [`files.rt:167`](https://github.com/alexvresearch/rattle-dataframe/blob/08e52161d6245e87092c2635d527632a544cb9da/src/scan/files.rt#L167) | True | It is public and `#[unconfined]`, and nothing limits its IO. |
| 7 | RG013 | alexvresearch/rattle-parallel [`sort.rt:20`](https://github.com/alexvresearch/rattle-parallel/blob/9007e32443267dd6693ad1414f5234564f087667/src/sort.rt#L20) | False | It is on a closure that calls the user's own comparison. Rattle's docs say to write it this way. |
| 8 | RG003 | sadovsky/rattletoads [`BUILD.bazel:8`](https://github.com/sadovsky/rattletoads/blob/d588cb2a62da04ad52dc22e785b709cfe3232fad/harness/frames/BUILD.bazel#L8) | Undecidable | The claim is right, but the tool only compares output with another emulator. |
| 9 | RG007 | martinshane/rattle-https-tls [`expected.verdict.axioms:18`](https://github.com/martinshane/rattle-https-tls/blob/27641b676838198480afff17aef7bb6b824ce443/tls/expected.verdict.axioms#L18) | False | It is one line of the text of one axiom, which was counted many times. |
| 10 | RG004 | SamG-Coder/RattleSnake [`api.rt:4`](https://github.com/SamG-Coder/RattleSnake/blob/745c990cfadc0d58d9467b76bf794ccdad185853/engine/graphics/vulkan/api.rt#L4) | True | The block declares the Vulkan functions, which are C. |
| 11 | RG003 | ryogrid/JomoDB_rattle [`BUILD.bazel:11`](https://github.com/ryogrid/JomoDB_rattle/blob/08536fdd3469810eab100ec5905927ab34c590e2/crates/jomodb-test-helper/BUILD.bazel#L11) | False | Its comment calls it a test driver. |
| 12 | RG005 | martinshane/rattle-https-tls [`BUILD.bazel:9`](https://github.com/martinshane/rattle-https-tls/blob/27641b676838198480afff17aef7bb6b824ce443/demo/post/BUILD.bazel#L9) | True | It names an axiom for a foreign HTTPS function. |
| 13 | RG003 | reachjalil/lemmadb [`BUILD.bazel:8`](https://github.com/reachjalil/lemmadb/blob/113e95d346459cfb427a4f9d8f12c386e52ffdb3/engine/lemma_shell/BUILD.bazel#L8) | Undecidable | The claim is right, but the program only compares the engine with PostgreSQL. |
| 14 | RG004 | xuckless/ratio [`sys.rt:198`](https://github.com/xuckless/ratio/blob/1c01e983703c0682b8093047053f446df12de400/src/sys.rt#L198) | True | The block declares C functions. |
| 15 | RG013 | crutcher/jattle [`tests.rt:16`](https://github.com/crutcher/jattle/blob/8b34bda0bd679b84e72a566d347178fde512f126/crates/rattle/show/src/tests.rt#L16) | False | It is a `#[test]`. |
| 16 | RG003 | Ticklect/pocket-snake [`BUILD.bazel:11`](https://github.com/Ticklect/pocket-snake/blob/d685d8c49d8a49f74abd2ec18aca42e42ca1e011/BUILD.bazel#L11) | False | The target above it is the same one with its proofs on. |
| 17 | RG013 | clasp-rt/clasp [`tests.rt:162`](https://github.com/clasp-rt/clasp/blob/12a5faa4e1bc29a7aa1ae7b41b2761f63b335648/complete/src/tests.rt#L162) | False | It is a `#[test]`. |
| 18 | RG003 | ozanerdem/sattle [`BUILD.bazel:12`](https://github.com/ozanerdem/sattle/blob/308e126a8c43d5b824f2a574a5f25a2a4819802e/certificate/BUILD.bazel#L12) | True | It is the certificate checker that users run. |
| 19 | RG026 | ay27/ratshade [`blend.rt:3780`](https://github.com/ay27/ratshade/blob/457524a3e6b6b1166ed4160fe4dcb8365a612b32/crates/mesh_io/src/blend.rt#L3780) | True | It reads files and prints warnings, and its contract only covers the mesh. |
| 20 | RG003 | xuckless/ratio [`BUILD.bazel:7`](https://github.com/xuckless/ratio/blob/1c01e983703c0682b8093047053f446df12de400/examples/pipeline/BUILD.bazel#L7) | True | It is an example that people may copy. |
