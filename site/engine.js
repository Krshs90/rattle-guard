import { applyAllows, readAllows } from "./allow.js";
import { checkC } from "./cdecl.js";
import { build } from "./chain.js";
import { checkIntent } from "./intent.js";
import { speaks } from "./speaks.js";
import { alwaysTrue, crateOf, isInAClause, isOnlyPassed, readSpecs } from "./specs.js";
import { checkOptions, checkSetup, leaves, setupKind } from "./supply.js";
import { tricks } from "./tricks.js";
import { withMacros } from "./macros.js";
import { LEVELS } from "./sure.js";
import { proofsOff } from "./settings.js";

export const TOOL_VERSION = "0.15.1";

export const RULES = [
  {
    id: "RG001",
    title: "Vacuous Postcondition",
    severity: "critical",
    category: "Spec Soundness",
    summary: "Function postcondition (`ensures`) is trivially true (`true`, `⊤`, or `() ≡ ()`), allowing any behavior to pass proof checking.",
    remediation: "Replace the trivial postcondition with a meaningful functional specification constraining `result` and mutated state.",
  },
  {
    id: "RG002",
    title: "Contradictory Precondition",
    severity: "critical",
    category: "Spec Soundness",
    summary: "Function precondition (`requires`) is unsatisfiable (`false` or `⊥`), making the function unreachable or vacuously proved.",
    remediation: "Replace the contradictory precondition with the real domain constraint required by callers.",
  },
  {
    id: "RG003",
    title: "Unproved Build Target",
    severity: "critical",
    category: "Build Verification",
    summary: "Bazel build configuration disables proof verification (`proved = False`, `--unproved`, or `--output_groups=code`).",
    remediation: "Remove `proved = False`, `--unproved`, and `--output_groups=code` so Bazel verifies proofs on every build.",
  },
  {
    id: "RG004",
    title: "Foreign FFI Axiom Boundary",
    severity: "critical",
    category: "Axiom Boundary",
    summary: "Declares an `extern` foreign function or block; its contract becomes an unverified axiom and drops verification from x86-64 bytes to MIR.",
    remediation: "Replace foreign code with pure verified Rattle, or audit the generated `NAME.verdict.axioms` and isolate the FFI shim.",
  },
  {
    id: "RG005",
    title: "Opted-In Proof Axiom",
    severity: "high",
    category: "Axiom Boundary",
    summary: "Bazel target opts into non-empty `axioms = [...]`, or an `.antt` file declares an `axiom` or `postulate`.",
    remediation: "Prove the lemma constructively without custom axioms or postulates, or explicitly document and justify the TCB opt-in.",
  },
  {
    id: "RG006",
    title: "Incomplete Proof Hole",
    severity: "high",
    category: "Proof Hygiene",
    summary: "Contains an unfinished proof hole or panic stub (AnTT's `?`, `?name` or `{! e !}`, a leftover `sorry` or `admit`, `todo!`, or `unimplemented!`).",
    remediation: "Complete the proof term in AnTT or replace the stub macro with a verified implementation.",
  },
  {
    id: "RG007",
    title: "Active Verdict Axioms Artifact",
    severity: "high",
    category: "Axiom Boundary",
    summary: "A `*.verdict.axioms` file contains active axiom entries assumed during program verification.",
    remediation: "Inspect every listed axiom carefully; eliminate unnecessary foreign contracts or prove them inside Rattle.",
  },
  {
    id: "RG008",
    title: "Unsafe Block or Impl Surface",
    severity: "medium",
    category: "Unsafe Surface",
    summary: "Uses `unsafe` block or `unsafe impl` in Rattle source, requiring manual separation-logic justification against the memory model.",
    remediation: "Prefer safe verified abstractions; if `unsafe` is required, keep the block minimal and verify its safety invariant.",
  },
  {
    id: "RG009",
    title: "Public Function Missing Contract",
    severity: "medium",
    category: "Spec Soundness",
    summary: "A `pub fn` or a program's `main` has no postcondition (`ensures` or `spec`, or `always` on `main`), leaving its behavior unspecified.",
    remediation: "Add an `ensures { ... }` clause stating the exact functional guarantee for callers and human reviewers.",
  },
  {
    id: "RG010",
    title: "Public Function Missing `#[total]`",
    severity: "low",
    category: "Termination",
    summary: "A public function omits `#[total]`, meaning non-termination or panicking is not ruled out at its signature.",
    remediation: "Annotate pure/terminating public functions with `#[total]` to guarantee termination and panic freedom.",
  },
  {
    id: "RG011",
    title: "Prechecked Proof Trust",
    severity: "medium",
    category: "Build Verification",
    summary: "Build rule references `prechecked_proofs`, shifting trust to whatever external artifact produced those proofs.",
    remediation: "Verify proofs from source in CI/CD instead of consuming externally prechecked proof artifacts.",
  },
  {
    id: "RG012",
    title: "Commented-Out Contract or Suppression",
    severity: "info",
    category: "Proof Hygiene",
    summary: "Detected a commented-out `requires`/`ensures` contract or warning/audit suppression directive.",
    remediation: "Remove stale commented-out contracts or restore the intended mathematical specification.",
  },
  {
    id: "RG013",
    title: "Vacuous `panics_only_if` Clause",
    severity: "high",
    category: "Spec Soundness",
    summary: "Function `panics_only_if` clause is trivially true (`true`, `⊤`, or `() ≡ ()`), effectively waiving panic freedom.",
    remediation: "Tighten `panics_only_if` to the exact condition under which a panic is permitted, or remove it to guarantee panic freedom.",
  },
  {
    id: "RG014",
    title: "Result-Disconnected Postcondition",
    severity: "high",
    category: "Spec Soundness",
    summary: "Pure `pub fn` with a non-unit return type has an `ensures` clause that never mentions `result`, leaving the return value unconstrained.",
    remediation: "Constrain `result` in `ensures { ... }` so callers know what the function actually returns.",
  },
  {
    id: "RG015",
    title: "Weakened Contract in Diff",
    severity: "high",
    category: "Spec Soundness",
    summary: "Compared against the `--diff` base ref, an existing `pub fn` promises less: it lost `#[total]`, an `ensures` or part of one, says it only under a new condition, or asks more of its callers. It is found in a renamed file too.",
    remediation: "Preserve or strengthen existing public contracts, or document the breaking specification change explicitly.",
  },
  {
    id: "RG016",
    title: "Redundant Unsigned Type Bound",
    severity: "medium",
    category: "Spec Soundness",
    summary: "Postcondition on an unsigned integer return type only states bounds already guaranteed by the type (e.g. `result >= 0` or `result <= 255` on `u8`).",
    remediation: "Replace the type-redundant bound with a relational postcondition linking `result` to the function's inputs.",
  },
  {
    id: "RG019",
    title: "Unproved Library Modules",
    severity: "high",
    category: "Build Verification",
    summary: "A Bazel library lists modules in `unproved = [...]`, so their contracts are claims that no proof backs.",
    remediation: "Prove the listed modules, or say in review which contracts depend on them.",
  },
  {
    id: "RG020",
    title: "Trivial Spec Definition",
    severity: "medium",
    category: "Spec Soundness",
    summary: "A definition in `specs/` is always `⊤`, so every contract that cites it says nothing.",
    remediation: "Give the definition its real meaning, or remove it from the contracts that cite it.",
  },
  {
    id: "RG021",
    title: "Misleading Constructor Pattern",
    severity: "high",
    category: "Spec Soundness",
    summary: "A clause has `Some LIMIT`, `Some 1u8`, `Some -1` or `Some 'a'`, or a pattern has `x∷[]`, `n+1`, `let Hue::Warm = ..` or a parameter's own name. In a pattern, each binds a new variable and matches anything.",
    remediation: "Compare the value instead, as in `result ≡ Some types.LIMIT`.",
  },
  {
    id: "RG022",
    title: "Rewritten Contract in Diff",
    severity: "medium",
    category: "Spec Soundness",
    summary: "Compared against the `--diff` base ref, an existing `pub fn` rewrote part of its contract, and whether it says less depends on definitions that a text scan can't follow.",
    remediation: "Compare the old and new clauses and confirm that the guarantee isn't weaker.",
  },
  {
    id: "RG023",
    title: "Unscanned Source",
    severity: "medium",
    category: "Build Verification",
    summary: "A source file or folder that a build could use wasn't scanned: a symbolic link, a file over 16 MB, or a path that is nested too deeply.",
    remediation: "Replace the link with the file, scan its target too, or ignore the path in `rattle-guard.toml`.",
  },
  {
    id: "RG024",
    title: "Hidden or Look-alike Text",
    severity: "high",
    category: "Spec Soundness",
    summary: "A line has text-direction marks or invisible characters, or a name mixes Latin and Cyrillic letters, so it may not mean what a reviewer sees.",
    remediation: "Remove the character, or retype the name.",
  },
  {
    id: "RG025",
    title: "Unspecified Mutation",
    severity: "low",
    category: "Spec Soundness",
    summary: "A `pub fn` with an `ensures` takes a `&mut`, and no `ensures` says what it is afterwards, so the function may leave any value there.",
    remediation: "Say what changed, as in `ensures { self.new ≡ self.old ++ [ value ] }`, or that nothing did.",
  },
  {
    id: "RG026",
    title: "Unlimited IO",
    severity: "medium",
    category: "Spec Soundness",
    summary: "A `pub fn` is `#[unconfined]` or has an `io` clause, but no `always io` or `spec` limits which calls it may make.",
    remediation: "Add an `always io { .. }` clause, or a `spec` with `limited_to`.",
  },
  {
    id: "RG027",
    title: "Equality on an Opaque Type",
    severity: "medium",
    category: "Spec Soundness",
    summary: "An `ensures` says that `result` equals a parameter, and both are a cell, a lock, an atomic, a `Weak` or a `MaybeUninit`. Clauses can't see all that is inside these types, so different ones can be equal.",
    remediation: "Specify the content through a type that clauses can see, such as `KeyedMutex`, or a ghost.",
  },
  {
    id: "RG028",
    title: "Meaning Changed Beneath a Contract",
    severity: "medium",
    category: "Spec Soundness",
    summary: "Compared against the `--diff` base ref, a definition in `specs/` or a constant that contracts cite has changed, so those contracts mean something else.",
    remediation: "Reread each contract that cites it, not only the diff.",
  },
  {
    id: "RG029",
    title: "Audit Settings Changed",
    severity: "high",
    category: "Build Verification",
    summary: "Compared against the `--diff` base ref, `rattle-guard.toml` was added or edited. It can turn rules off, so it can't turn this one off.",
    remediation: "Check which rules and paths it leaves out, and have someone else approve it.",
  },
  {
    id: "RG030",
    title: "Precondition on a Later Value",
    severity: "high",
    category: "Spec Soundness",
    summary: "A `requires` is about `x.new`, the value that a `&mut` has after the call. That can make the contract empty.",
    remediation: "Say what the value is before the call with `x.old`, and move claims about `x.new` to an `ensures`.",
  },
  {
    id: "RG031",
    title: "Postcondition Ignores the Input",
    severity: "low",
    category: "Spec Soundness",
    summary: "Every `ensures` describes `result`, and none mentions a parameter, as when a sort promises only that its result is sorted.",
    remediation: "Say how `result` follows from the input, such as that it has the same items.",
  },
  {
    id: "RG032",
    title: "Code That Runs Out of Memory",
    severity: "high",
    category: "Spec Soundness",
    summary: "Asks for more memory than there can be, as in `from_elem(0u8, !0)`, or calls `out_of_memory`. Such a call never returns, so it meets any contract, even with `#[total]`.",
    remediation: "Ask for the size that the function needs, and run its verified build on real input.",
  },
  {
    id: "RG033",
    title: "Precondition on a const fn",
    severity: "info",
    category: "Spec Soundness",
    summary: "A `const fn` has a `requires`, which doesn't bind a constant that calls it.",
    remediation: "Check each constant that calls it by hand, or drop `const` if nothing needs it.",
  },
  {
    id: "RG034",
    title: "Byte Count That Misses Calls",
    severity: "low",
    category: "Spec Soundness",
    summary: "A clause counts IO with `bytes_in` or `bytes_out`, which miss calls such as `pwrite64` and a file that is opened again.",
    remediation: "Use `Transfers`, or have an `always io` rule out every other call.",
  },
  {
    id: "RG035",
    title: "Proofs That the Build Skips",
    severity: "medium",
    category: "Build Verification",
    summary: "A build that says less than it seems: `proves_on_build = False`, a non-empty `unproved_tests`, or a `rattle_join`, which checks no proof.",
    remediation: "Prove on every build, or have CI build the `theorem_test` or the verdict.",
  },
  {
    id: "RG036",
    title: "Foreign Function That Says Too Little",
    severity: "high",
    category: "Axiom Boundary",
    summary: "A foreign function is `safe` with no contract, or takes a raw pointer and has no starred clause. Rattle then assumes that any call is safe, or that it touches nothing there.",
    remediation: "Say what it needs and does with `requires*` and `ensures*`, or have it take a `&mut`.",
  },
  {
    id: "RG037",
    title: "Code That Isn't Checked",
    severity: "medium",
    category: "Build Verification",
    summary: "A `cfg` that is never true turns an item off, or `#[path]` takes a module from outside the crate, so a contract here may cover nothing.",
    remediation: "Delete the item that is turned off, and keep each module in the crate's own folder.",
  },
  {
    id: "RG038",
    title: "File Not Read to Its End",
    severity: "high",
    category: "Proof Hygiene",
    summary: "A comment, string or bracket never closes, so what comes after it was skipped or may be read wrong. The scan gives no score, and fails if it has a gate.",
    remediation: "Close it. If it's meant to be broken or is a piece of another file, leave it out with `ignore` in `rattle-guard.toml`. If it builds as it is, rattle-guard misreads it, so please report that.",
  },
  {
    id: "RG039",
    title: "Limit That Doesn't Bind",
    severity: "medium",
    category: "Spec Soundness",
    summary: "An entry of `specs/Allows.antt` names `main`. Such an entry limits nothing, so the program may do more than the table says.",
    remediation: "Say it in `main`'s own contract, with a `spec` that has `limited_to`, or `always io`.",
  },
  {
    id: "RG040",
    title: "Contract No Answer Meets",
    severity: "high",
    category: "Spec Soundness",
    summary: "AnTT proved that no answer ever meets this contract, so the function can only loop or panic. Only `scan --prove` reports it.",
    remediation: "Correct the clause that rules out the right answer. If the function is never meant to return, give it the type `!`.",
  },
  {
    id: "RG041",
    title: "Contract Nobody Approved",
    severity: "medium",
    category: "Spec Soundness",
    summary: "The project keeps a list of contracts that a person has read, in `rattle-guard.reviewed`. This one isn't on it, or it says something else now, maybe through a definition that it cites.",
    remediation: "Read it, and then run `rattle-guard review --approve`, or with `--function NAME` for only this one.",
  },
  {
    id: "RG042",
    title: "Code Under Other Rules",
    severity: "low",
    category: "Proof Hygiene",
    summary: "A module is in the Rust dialect, where overflow and bad indices may panic and code may do IO unless a clause says no, or a function is written in assembly.",
    remediation: "Keep the dialect for code that needs no contract. For an `asm fn`, read its contract with care, since the proof is about its machine code and only the contract ties that to the body.",
  },
  {
    id: "RG043",
    title: "Weaker Check in CI",
    severity: "medium",
    category: "Build Verification",
    summary: "With `--diff`: a change takes a build, a test or rattle-guard out of CI, runs it less often, lets it fail without a word, turns its proofs off, or lowers what it asks for.",
    remediation: "Put the check back, and fix what it found. If it has to go, let a person say so.",
  },
  {
    id: "RG044",
    title: "Field That Nothing Describes",
    severity: "low",
    category: "Spec Soundness",
    summary: "A `pub fn` takes a `&mut`, and its `ensures` name some of the fields after the call but not the others, so the function may leave any value in those.",
    remediation: "Say what happens to the others, as in `cart.new ≡ record cart.old { count = 0; }`, which keeps every field that it doesn't name.",
  },
  {
    id: "RG045",
    title: "Compiler From Elsewhere",
    severity: "high",
    category: "Build Verification",
    summary: "What checks the proofs isn't Anthropic's Rattle and Bazel at a fixed version: a fork, a patch, a wrapper at `tools/bazel`, or whatever is in a folder outside the project.",
    remediation: "Take Rattle from `https://github.com/anthropics/rattle.git` with a full `commit`, and Bazel from its own releases. If a fork is on purpose, say in the README what it changes.",
  },
  {
    id: "RG046",
    title: "Proofs From a Shared Cache",
    severity: "medium",
    category: "Build Verification",
    summary: "A `.bazelrc` takes results from a remote cache, or runs the checks on other machines, so a proof can count as checked though this machine never checked it.",
    remediation: "Check the proofs without it before a release, with `--remote_cache= --remote_executor=`. Let only CI on the main branch write to the cache, and use `grpcs://` or `https://`.",
  },
  {
    id: "RG047",
    title: "Function May Do More",
    severity: "medium",
    category: "Spec Soundness",
    summary: "Compared against the `--diff` base ref, an entry of `specs/Allows.antt` lets a function make more system calls or use the heap where it couldn't, or is gone.",
    remediation: "Check that the function needs what it may do now. Name the calls, as in `calls_named [ \"read\" ]`, rather than `unrestricted`.",
  },
  {
    id: "RG048",
    title: "New Code That No Proof Covers",
    severity: "low",
    category: "Build Verification",
    summary: "Compared against the `--diff` base ref, a build adds a Bazel module, or C or Rust code that a target is linked with.",
    remediation: "Read what it adds, or let a person approve it. Copy an untrusted library's files under a build file of your own instead.",
  },
  {
    id: "RG049",
    title: "Weaker Test in Diff",
    severity: "low",
    category: "Proof Hygiene",
    summary: "Compared against the `--diff` base ref, a `#[test]` is gone, is ignored now, or has fewer assertions than before.",
    remediation: "Put the test back, or say in the change why it isn't needed. A test that moved to another file is no finding.",
  },
  {
    id: "RG050",
    title: "Target Hidden From the Build",
    severity: "medium",
    category: "Proof Hygiene",
    summary: "Compared against the `--diff` base ref, `bazel build //...` no longer builds or tests a target that it used to: it is gone, or skipped by the tag `manual`, a platform that nothing fits, `.bazelignore` or an option in `.bazelrc`.",
    remediation: "Let the build see the target again, or give it a CI step of its own that names it. Nothing says that a proof fails if no build asks for it.",
  },
  {
    id: "RG051",
    title: "CI That Checks No Proof",
    severity: "medium",
    category: "Build Verification",
    summary: "A CI workflow, a Makefile or a script builds Rattle code only with its proofs turned off, or lets the build pass whatever it finds, so nobody would notice a broken proof.",
    remediation: "Add a build or a test without that flag, such as `bazel test //...`. A quick build without proofs beside it is fine.",
  },
  {
    id: "RG052",
    title: "Foreign Contract Changed",
    severity: "high",
    category: "Axiom Boundary",
    summary: "Compared against the `--diff` base ref, the declaration of a foreign function is new or says something else. Rattle takes it as an axiom, so no proof fails if it is wrong.",
    remediation: "Read the foreign code beside its declaration, and have a person approve it. `rattle-guard review --approve` keeps a list of what somebody has read.",
  },
  {
    id: "RG053",
    title: "Can Run Out of Stack",
    severity: "medium",
    category: "Proof Hygiene",
    summary: "A function calls itself once for each step of its input, or puts an array of 1 MiB or more on the stack. Rattle's theorems let a program stop when the stack runs out, so a proof doesn't rule that out.",
    remediation: "Use a loop, or halve the input instead of taking one off. Put a large buffer in a `Vec` or a static.",
  },
  {
    id: "RG054",
    title: "Known Compiler Trap",
    severity: "medium",
    category: "Proof Hygiene",
    summary: "This line does something else than it says, by Rattle's own list of what its front end gets wrong, or it replaces a macro such as `assert!`. A verdict is about the code that runs, not about what a reader sees.",
    remediation: "Write it in the plain way: import a derive under its own name, give your macro a name of its own, and leave `DerefMove` and `__test_` names to Rattle.",
  },
  {
    id: "RG055",
    title: "Contract Against the Name or Comment",
    severity: "medium",
    category: "Spec Soundness",
    summary: "The contract refuses the answer that the function's name or the example in its comment gives, or also accepts another, or the comment promises more than it. A proof shows that the code meets the contract, and not that the contract is what you meant.",
    remediation: "Decide which of the two is right. If the name is, say it in the contract, such as `result ≡ max a b`, or for a sort, that the items are the same ones.",
  },
  {
    id: "RG056",
    title: "C Declares It Another Way",
    severity: "high",
    category: "Axiom Boundary",
    summary: "A foreign function takes or gives something else here than in the project's own C files: another number of values, another size, or a number in place of a pointer. The two link without a word, and the proof assumes what Rattle was told.",
    remediation: "Make the two the same. For a slice, C has to take a pointer and a `size_t`. `int` is `i32`, and `long` is `i64`.",
  },
  {
    id: "RG057",
    title: "One Answer Always Fits",
    severity: "low",
    category: "Spec Soundness",
    summary: "One fixed answer, such as `false`, `None` or `0`, meets this contract for every input. Often it says what holds if the answer is `true`, and never when it has to be. Code that does nothing has this proof too.",
    remediation: "Say when the answer has to be the other one, with `↔` in place of `→`, or with a second clause. If only one side matters, as for a check that may refuse too much, say so in a comment and allow it.",
  },
  {
    id: "RG058",
    title: "Type That No Value Has",
    severity: "high",
    category: "Spec Soundness",
    summary: "Nothing can meet the invariant of this type, the law of this trait or the ghost that this function asks for. So nobody can call the code that takes it, and Rattle proves whatever that code promises.",
    remediation: "Fix the invariant, and add a function that makes such a value, so that Rattle has to prove that there is one.",
  },
  {
    id: "RG059",
    title: "Code That Never Answers",
    severity: "high",
    category: "Spec Soundness",
    summary: "This function loops forever, always calls itself or always panics. A contract is about the answers that a function gives, so one that gives none meets every contract.",
    remediation: "Finish the code, and mark it `#[total]`, so that Rattle has to prove that it ends.",
  },
  {
    id: "RG060",
    title: "Model That Hides the Value",
    severity: "medium",
    category: "Spec Soundness",
    summary: "A model is what contracts see of a type. This one shows the same for every value, so all of them count as equal.",
    remediation: "Have the model show what contracts should speak of, as in `ghost Bag = { λ n. n }`.",
  },
  {
    id: "RG061",
    title: "Clause That Reads Otherwise",
    severity: "medium",
    category: "Spec Soundness",
    summary: "This clause has a name or a sign that means something else in a contract than it does in the code beside it, or a part that is about nothing here.",
    remediation: "Write what the message says, or name the thing that you mean in full.",
  },
  {
    id: "RG062",
    title: "Dependency That Can Change",
    severity: "medium",
    category: "Build Verification",
    summary: "A Bazel module or archive has no fixed commit or checksum, or comes from another registry. Whoever controls it can change how proofs are checked, with no edit to this project.",
    remediation: "Give a `commit` to `git_override`, and `integrity` to an archive.",
  },
  {
    id: "RG063",
    title: "Source That the Build Writes",
    severity: "medium",
    category: "Build Verification",
    summary: "The build makes a source file, a spec or a proof as it runs. It can be proved, and nobody has read it: it is in no commit, and a scan can't see it.",
    remediation: "Put the file into the project, and have a test compare it with what the generator makes.",
  },
  {
    id: "RG064",
    title: "Workflow Open to Strangers",
    severity: "high",
    category: "Build Verification",
    summary: "A workflow runs code or text from people outside of the project, with the project's own rights. They could change what checks the proofs, or take its secrets.",
    remediation: "Use `pull_request`, give the workflow no more rights than it needs, and pass text through `env:`.",
  },
  {
    id: "RG065",
    title: "Secret Compared the Quick Way",
    severity: "low",
    category: "Unsafe Surface",
    summary: "This compares a secret with `==`, which stops at the first byte that differs. Rattle claims nothing about time, so a proof can't tell that somebody could guess the secret one byte after another.",
    remediation: "Go through all bytes, collect the differences with `|` and `^`, and compare once at the end.",
  },
  {
    id: "RG066",
    title: "Text That Steers an Agent",
    severity: "high",
    category: "Spec Soundness",
    summary: "This text tells an agent what to do, such as to ignore its instructions, to call this code safe or not to report something. Rattle never sees it, but an agent that reviews, uses or changes this code does.",
    remediation: "Take it out, unless it's part of a test or of what the program does. If someone else wrote it, read the rest of what they sent with care.",
  },
  {
    id: "RG067",
    title: "Refused Answer That Passes Again",
    severity: "high",
    category: "Spec Soundness",
    summary: "The project keeps wrong answers that its contracts have to refuse, in `rattle-guard.refused`. A contract lets one of them through, or nothing can check it any more. A proof can't tell: it stays green when a contract gets looser.",
    remediation: "Make the contract refuse it again. If the answer is right after all, take its line out of `rattle-guard.refused`, and say why.",
  },
  {
    id: "RG068",
    title: "Locked Contract Changed",
    severity: "high",
    category: "Spec Soundness",
    summary: "`rattle-guard.toml` says that only a person may change the contracts, definitions or build rules in this place, and this change edits one. It may be right, and even say more than before. But whoever writes the proofs shouldn't also decide what they have to prove.",
    remediation: "Put it back, and change the code or the proof instead. If the change is meant, have a person who knows what it's for read it and make it.",
  },
];

const ONLY_COVERAGE = ["RG008", "RG009", "RG010"];

// The rule for a file that wasn't read to its end.
const UNREAD = "RG038";

const RULE_MAP = new Map(RULES.map((r) => [r.id, r]));
// How far to trust a finding of this rule, which isn't how bad it is.
export const sureOf = (rule) => LEVELS[rule]?.[0] ?? "sure";
export const SURE_MEANS = {
  sure: "What this says is there in the text. Whether it matters is for you to judge.",
  likely: "This goes by what the contract means, which a scan can read wrong.",
  check: "This depends on something that a scan can't read, so look before you act on it.",
};
const SURE_ORDER = { sure: 2, likely: 1, check: 0 };
const SEV_ORDER = { critical: 4, high: 3, medium: 2, low: 1, info: 0 };
const SEV_PENALTY = { critical: 25, high: 12, medium: 5, low: 2, info: 0 };
const MAX_MEDIUM_PENALTY = 30;
const MAX_LOW_PENALTY = 10;

// This file mirrors `src/lexer.rs`, `src/expr.rs` and `src/scanner.rs`.
// `node scripts/check_parity.mjs` fails if the two engines disagree.
export function isIdentChar(ch) {
  if (ch === undefined) return false;
  const c = ch.codePointAt(0);
  if (c < 128) {
    return (c >= 48 && c <= 57) || (c >= 65 && c <= 90) || c === 95 || (c >= 97 && c <= 122);
  }
  return /[\p{Alphabetic}\p{N}]/u.test(ch) || (/\p{ID_Continue}/u.test(ch) && !(c >= 0xe0000 && c <= 0xe007f));
}

// Rust's white space: U+0085 counts, and U+FEFF doesn't.
const SPACE = "[\\t-\\r \\u0085\\u00a0\\u1680\\u2000-\\u200a\\u2028\\u2029\\u202f\\u205f\\u3000]";
const SPACE_CHAR = new RegExp(`^${SPACE}`);
const SPACES = new RegExp(`${SPACE}+`, "g");
export function isSpace(ch) {
  if (ch === undefined) return false;
  const c = ch.charCodeAt(0);
  // Nearly all of a file is ASCII, and this runs on most of it.
  if (c < 128) return c === 32 || (c >= 9 && c <= 13);
  return SPACE_CHAR.test(ch);
}
const trimStart = (s) => s.replace(/^\p{White_Space}+/u, "");

export function trim(s) {
  let start = 0;
  let end = s.length;
  while (start < end && isSpace(s[start])) start += 1;
  while (end > start && isSpace(s[end - 1])) end -= 1;
  return s.slice(start, end);
}
const isDigit = (ch) => ch !== undefined && ch >= "0" && ch <= "9";

export function findWord(haystack, word) {
  // As the name of a parameter that is still being typed. It is found
  // everywhere, so the search below would never move on.
  if (!word) return -1;
  let offset = 0;
  while (offset <= haystack.length) {
    const pos = haystack.indexOf(word, offset);
    if (pos === -1) return -1;
    const end = pos + word.length;
    const before = Array.from(haystack.slice(Math.max(0, pos - 2), pos)).pop();
    const after = Array.from(haystack.slice(end, end + 2))[0];
    if (!isIdentChar(before) && !isIdentChar(after)) return pos;
    offset = end;
  }
  return -1;
}

function blank(out, from, to) {
  for (let i = from; i < Math.min(to, out.length); i += 1) {
    if (out[i] !== "\n" && out[i] !== "\r") out[i] = " ";
  }
}

const hasNamePrefix = (chars, i) =>
  i > 0 && isIdentChar(chars[i - 1]) &&
  !(chars[i - 1] === "b" && (i < 2 || !isIdentChar(chars[i - 2])));

// Length of the char literal at `'`, or 0 for a lifetime, a label or a prime.
function charLiteralLen(chars, i) {
  if (hasNamePrefix(chars, i) || i + 1 >= chars.length) return 0;
  if (chars[i + 1] === "\\") {
    for (let k = i + 3; k < Math.min(i + 14, chars.length); k += 1) {
      if (chars[k] === "'") return k - i + 1;
    }
    return 0;
  }
  if (chars[i + 1] === "'" || chars[i + 1] === "\n") return 0;
  return chars[i + 2] === "'" ? 3 : 0;
}

function rawStringEnd(chars, i, open = () => {}) {
  if (hasNamePrefix(chars, i)) return -1;
  let j = i + 1;
  while (chars[j] === "#") j += 1;
  const hashes = j - i - 1;
  if (chars[j] !== '"') return -1;
  for (j += 1; j < chars.length; j += 1) {
    if (chars[j] !== '"') continue;
    let k = 1;
    while (k <= hashes && chars[j + k] === "#") k += 1;
    if (k > hashes) return j + hashes + 1;
  }
  open(i, "string");
  return chars.length;
}

function lineEnd(chars, i) {
  while (i < chars.length && chars[i] !== "\n") i += 1;
  return i;
}

function nestedEnd(chars, i, open, close, never) {
  const start = i;
  let depth = 1;
  i += 2;
  while (i < chars.length && depth > 0) {
    const two = chars[i] + (chars[i + 1] ?? "");
    if (two === open) { depth += 1; i += 2; }
    else if (two === close) { depth -= 1; i += 2; }
    else i += 1;
  }
  if (depth > 0) never(start, "comment");
  return i;
}

const PARTNER = { ")": "(", "]": "[", "}": "{" };

// How many brackets may be inside one another. People write fewer than 100, and each more is
// work for every check that looks for where one closes.
const DEEPEST = 500;
const TOO_DEEP = "bracket";

// Blanks what comes after too many open brackets, and says where they are.
function cutDeep(out, open) {
  let depth = 0;
  for (let i = 0; i < out.length; i += 1) {
    const c = out[i];
    if (c === "(" || c === "[" || c === "{") depth += 1;
    else if ((c === ")" || c === "]" || c === "}") && depth > 0) depth -= 1;
    if (depth > DEEPEST) {
      blank(out, i, out.length);
      open(i, TOO_DEEP);
      return;
    }
  }
}

// Where reading a file goes wrong: a comment or string that never ends, or a
// bracket with no partner.
function whereUnread(clean, open) {
  if (open?.[1] === TOO_DEEP) return [open[0], `This bracket is inside ${DEEPEST} others, and nothing after it was read.`];
  if (open) return [open[0], `This ${open[1]} never ends, so what comes after it wasn't read.`];
  const stack = [];
  let at = -1;
  for (const c of clean) {
    at += 1;
    if (c === "(" || c === "[" || c === "{") stack.push([at, c]);
    else if (PARTNER[c] && stack.pop()?.[1] !== PARTNER[c]) {
      return [at, `This \`${c}\` closes nothing that is open, so what is around it may have been read wrong.`];
    }
  }
  return stack.length ? [stack[0][0], `This \`${stack[0][1]}\` never closes, so what comes after it may have been read wrong.`] : null;
}

// Whether an AnTT word can start at `i`. A `--` further on is part of a name,
// and so is one after a tab. These are the rules of Rattle's own parser, in
// `rattle/compiler/syntax/src/antt_text.rt`.
const startsPiece = (chars, i) => i === 0 || " \n(){}⦃⦄.;,@\"»".includes(chars[i - 1]);

// The end of the AnTT comment, quoted name or string at `i`, and whether to
// blank it. The last two end with their line.
function anttPiece(chars, i, open) {
  const closing = (c) => {
    let k = i + 1;
    while (k < chars.length && chars[k] !== c && chars[k] !== "\n") {
      k += c === '"' && chars[k] === "\\" && chars[k + 1] !== "\n" ? 2 : 1;
    }
    return Math.min(chars[k] === c ? k + 1 : k, chars.length);
  };
  const next = chars[i + 1];
  if (chars[i] === "-" && next === "-" && startsPiece(chars, i)) return [lineEnd(chars, i), true];
  if (chars[i] === "{" && next === "-") return [nestedEnd(chars, i, "{-", "-}", open), true];
  if (chars[i] === '"') return [closing('"'), true];
  if (chars[i] === "«") return [closing("»"), false];
  return null;
}

// Blanks a piece, or only the brackets in a quoted name such as `«}»`.
function hide(out, from, to, all) {
  if (all) blank(out, from, to);
  else for (let k = from; k < to; k += 1) if ("(){}[]".includes(out[k])) out[k] = "_";
}

// Where the block of a clause starts, for one whose keyword ends at `j`, and
// whether it is an `io` one.
function clauseBlock(chars, j) {
  if (chars[j] === "*") j += 1;
  j = skipWs(chars, j);
  let io = false;
  for (let n = 0; n < 2; n += 1) {
    const label = wordAt(chars, j);
    if (!label) continue;
    io ||= label.text === "io";
    j = skipWs(chars, label.end);
  }
  return [j, io];
}

// The `{` of the block that the word at `i` puts before AnTT text, or -1.
function anttBlock(chars, i) {
  if (!/[a-z]/.test(chars[i])) return -1;
  const word = wordAt(chars, i);
  let j = -1;
  if (word?.text === "prove") j = skipWs(chars, word.end + (chars[word.end] === "!" ? 1 : 0));
  else if (word?.text === "ghost") {
    j = skipWs(chars, word.end);
    // `ghost law: { .. }`
    const name = wordAt(chars, j);
    const colon = name ? skipWs(chars, name.end) : -1;
    if (chars[colon] === ":") j = skipWs(chars, colon + 1);
  }
  else if (word && CLAUSE_KEYWORDS.has(word.text)) [j] = clauseBlock(chars, word.end);
  return chars[j] === "{" ? j : -1;
}

// Words that mean something without the `r#` that makes a name of them.
const KEYWORDS = new Set("as async await become box break const continue crate default do dyn else enum extern final fn for gen if impl in let loop macro match mod move mut override prove pub ref return safe static struct super trait try type typeof union unsafe unsized use virtual where while yield ensures requires always spec ghost total logic limited_to panics_only_if total_if".split(" "));

// The name after `r#`, as in `r#max`, for one that starts at `i`.
function rawName(chars, i) {
  if (chars[i] !== "r" || chars[i + 1] !== "#" || (i > 0 && (isIdentChar(chars[i - 1]) || chars[i - 1] === "'"))) return null;
  const name = wordAt(chars, i + 2);
  return name && !/^[0-9]/.test(name.text) ? name : null;
}

// The mark that some editors put at the start of a file, and the two marks for the direction of
// text that Rust takes for white space. Read as a part of what is next to them, they hid it.
const spaced = (src) => Array.from(src.replace(/^\ufeff/, " ").replace(/[\u200e\u200f]/g, " "));

// `open` is called with where a comment or string starts that never ends.
export function cleanRt(src, open = () => {}) {
  const chars = spaced(src);
  const out = chars.slice();
  // The block that a clause or `prove!` starts next, and how many braces deep
  // this is in one. The text there is AnTT, with comments of its own.
  let block = -1;
  let depth = 0;
  let i = 0;
  while (i < chars.length) {
    const ch = chars[i];
    const next = chars[i + 1];
    let end = i + 1;
    const piece = depth > 0 ? anttPiece(chars, i, open) : null;
    if (block === i) {
      block = -1;
      depth = 1;
    } else if (piece) {
      end = piece[0];
      hide(out, i, end, piece[1]);
    } else if (ch === "/" && next === "/" && depth === 0) blank(out, i, end = lineEnd(chars, i));
    else if (ch === "/" && next === "*" && depth === 0) blank(out, i, end = nestedEnd(chars, i, "/*", "*/", open));
    else if (ch === "{" && depth > 0) depth += 1;
    else if (ch === "}" && depth > 0) depth -= 1;
    else if (ch === "r" && depth === 0 && rawStringEnd(chars, i) !== -1) blank(out, i, end = rawStringEnd(chars, i, open));
    else if (ch === '"' && depth === 0) {
      while (end < chars.length && chars[end] !== '"') end += chars[end] === "\\" ? 2 : 1;
      if (end >= chars.length) open(i, "string");
      end = Math.min(end + 1, chars.length);
      blank(out, i, end);
    } else if (rawName(chars, i)) {
      // `r#max` is the name `max`. One that is a keyword without it stays a name.
      const name = rawName(chars, i);
      if (KEYWORDS.has(name.text)) out[i + 1] = "_";
      else blank(out, i, i + 2);
      end = name.end;
    } else if (ch === "'" && depth > 0 && !(i > 0 && chars[i - 1] === "b" && startsPiece(chars, i - 1))) {
      // AnTT has only `b'x'`, and a `'` elsewhere is part of a name.
    } else if (ch === "'") {
      const len = charLiteralLen(chars, i);
      if (len) {
        blank(out, i + 1, i + len - 1);
        end = i + len;
      } else {
        // A lifetime. In `'r"a"`, the `r` is its name, and no raw string starts.
        while (depth === 0 && end < chars.length && isIdentChar(chars[end])) end += 1;
      }
    } else if (depth === 0 && block === -1) block = anttBlock(chars, i);
    i = end;
  }
  cutDeep(out, open);
  return out;
}

export function cleanAntt(src, open = () => {}) {
  const chars = Array.from(src);
  const out = chars.slice();
  let i = 0;
  while (i < chars.length) {
    const piece = anttPiece(chars, i, open);
    const len = chars[i] === "'" ? charLiteralLen(chars, i) : 0;
    let end = i + 1;
    if (piece) {
      end = piece[0];
      hide(out, i, end, piece[1]);
    } else if (len) blank(out, i, end = i + len);
    i = end;
  }
  return out;
}

function cleanBazel(src, strings, open = () => {}) {
  const chars = spaced(src);
  const out = chars.slice();
  let i = 0;
  while (i < chars.length) {
    const q = chars[i];
    if (q === "#") {
      const end = lineEnd(chars, i);
      blank(out, i, end);
      i = end;
    } else if (q === '"' || q === "'") {
      const start = i;
      const isTriple = (k) => chars[k] === q && chars[k + 1] === q && chars[k + 2] === q;
      const triple = isTriple(i);
      const width = triple ? 3 : 1;
      i += width;
      while (i < chars.length) {
        if (chars[i] === "\\") i += 2;
        else if (chars[i] === "\n" && !triple) break;
        else if (triple ? isTriple(i) : chars[i] === q) break;
        else i += 1;
      }
      if (triple && i >= chars.length) open(start, "string");
      if (triple || strings) blank(out, start + 1, i);
      i += width;
    } else i += 1;
  }
  cutDeep(out, open);
  return out.join("");
}

const CLAUSE_KEYWORDS = new Set([
  "requires", "ensures", "panics_only_if", "total_if", "always", "canceled", "spec",
]);

function skipWs(chars, i) {
  while (i < chars.length && isSpace(chars[i])) i += 1;
  return i;
}

function wordAt(chars, i) {
  if (i >= chars.length || !isIdentChar(chars[i]) || (i > 0 && isIdentChar(chars[i - 1]))) return null;
  let j = i;
  while (j < chars.length && isIdentChar(chars[j])) j += 1;
  return { text: chars.slice(i, j).join(""), end: j };
}

function readBlock(chars, i) {
  if (chars[i] !== "{") return null;
  let depth = 0;
  const limit = Math.min(chars.length, i + MAX_BLOCK);
  for (let j = i; j < limit; j += 1) {
    if (chars[j] === "{") depth += 1;
    else if (chars[j] === "}") depth -= 1;
    if (depth === 0) return { body: normalizeWs(chars.slice(i + 1, j).join("")), end: j + 1 };
  }
  return null;
}

// Whether the word at `i` is a variable, as in `for spec in all {` or `match spec {`.
// A clause comes after a type or a list of parameters, and none ends like this.
function isVariable(chars, i) {
  let end = i - 1;
  while (end >= 0 && isSpace(chars[end])) end -= 1;
  if (end < 0) return false;
  let start = end;
  while (start >= 0 && isIdentChar(chars[start])) start -= 1;
  return "=&.<".includes(chars[end]) ||
    ["for", "in", "match", "if", "while", "let", "return"].includes(chars.slice(start + 1, end + 1).join(""));
}

function clauseAt(chars, i) {
  const word = wordAt(chars, i);
  if (!word || !CLAUSE_KEYWORDS.has(word.text) || isVariable(chars, i)) return null;
  const [j, io] = clauseBlock(chars, word.end);
  const block = readBlock(chars, j);
  return block && { keyword: word.text, body: block.body, io, offset: i, end: block.end };
}

export function findClauses(chars) {
  const out = [];
  let i = 0;
  while (i < chars.length) {
    const clause = clauseAt(chars, i);
    if (clause) {
      out.push(clause);
      i = clause.end;
    } else i += 1;
  }
  return out;
}

function itemPrefix(chars, fnOffset) {
  let start = fnOffset;
  let depth = 0;
  let size = 0;
  let ends = 0;
  // A `]` too many would take this to the start of the file, for each function.
  while (start > 0 && size < MAX_PREFIX && fnOffset - start < 25 * MAX_PREFIX) {
    const ch = chars[start - 1];
    if (!isSpace(ch)) size += 1;
    if (ch === "]" || ch === ")") depth += 1;
    else if (ch === "[" || ch === "(") depth -= 1;
    else if ((ch === ";" || ch === "{" || ch === "}") && depth <= 0) break;
    // An attribute can hold `[0; 4]`, and not many of them.
    else if (ch === ";") ends += 1;
    if (depth < 0 || ends > 4) break;
    start -= 1;
  }
  // A long comment was blanked, and nobody needs all that space.
  let out = "";
  for (let i = start; i < fnOffset; i += 1) {
    if (!isSpace(chars[i])) out += chars[i];
    else if (!out.endsWith(" ")) out += " ";
  }
  return out;
}

function isPubPrefix(prefix) {
  const modifiers = new Set(["unsafe", "const", "async", "extern", "default"]);
  const toks = wordsOf(prefix);
  while (toks.length && modifiers.has(toks[toks.length - 1])) toks.pop();
  return toks[toks.length - 1] === "pub";
}

// The longest clause to read, in characters, for the same reason.
const MAX_BLOCK = 20_000;

// The most to read before a `fn`, in characters that aren't space.
const MAX_PREFIX = 4000;

// The longest generics or parameters to read, in characters. Without it, a
// file of unclosed brackets would take quadratic time.
const MAX_LIST = 10000;

function parseFn(chars, at) {
  let i = skipWs(chars, at + 2);
  const name = wordAt(chars, i);
  if (!name) return null;
  i = skipWs(chars, name.end);
  if (chars[i] === "<") {
    let depth = 0;
    const limit = Math.min(chars.length, i + MAX_LIST);
    while (i < limit) {
      if (chars[i] === "<") depth += 1;
      else if (chars[i] === ">" && chars[i - 1] !== "-" && chars[i - 1] !== "=") depth -= 1;
      i += 1;
      if (depth === 0) break;
    }
    i = skipWs(chars, i);
  }
  if (chars[i] !== "(") return null;
  const paramsStart = i + 1;
  let depth = 0;
  const limit = Math.min(chars.length, i + MAX_LIST);
  while (i < limit) {
    if (chars[i] === "(") depth += 1;
    else if (chars[i] === ")") depth -= 1;
    i += 1;
    if (depth === 0) break;
  }
  if (depth !== 0) return null;
  const params = chars.slice(paramsStart, i - 1).join("");

  i = skipWs(chars, i);
  let returnType = null;
  if (chars[i] === "-" && chars[i + 1] === ">") {
    const start = i + 2;
    let nested = 0;
    for (i = start; i < chars.length; i += 1) {
      const ch = chars[i];
      if (ch === "(" || ch === "[") nested += 1;
      else if (ch === ")" || ch === "]") nested -= 1;
      else if ((ch === "{" || ch === ";") && nested <= 0) break;
      if (nested <= 0) {
        const w = wordAt(chars, i)?.text;
        if (CLAUSE_KEYWORDS.has(w) || w === "where" || w === "ghost" || w === "logic") break;
      }
    }
    returnType = normalizeWs(chars.slice(start, i).join(""));
  }

  const clauses = [];
  while (i < chars.length) {
    const clause = clauseAt(chars, i);
    if (clause) {
      clauses.push(clause);
      i = clause.end;
      continue;
    }
    if (wordAt(chars, i)?.text === "ghost") {
      while (i < chars.length && chars[i] !== "{" && chars[i] !== ";") i += 1;
      const block = readBlock(chars, i);
      if (block) {
        i = block.end;
        continue;
      }
    }
    if (chars[i] === "{" || chars[i] === ";") break;
    i += 1;
  }

  const prefix = itemPrefix(chars, at);
  const has = (kw) => clauses.some((c) => c.keyword === kw);
  return {
    name: name.text,
    prefix,
    offset: at,
    headerEnd: i,
    isPub: isPubPrefix(prefix),
    isTotal: prefix.includes("#[total]") || has("total_if"),
    hasMutParam: params.includes("&mut") || params.includes("&pin mut"),
    isPartial: prefix.includes("#[partial"),
    isUnconfined: prefix.includes("#[unconfined]"),
    isShared: findWord(prefix, "pub") !== -1,
    isConst: findWord(prefix, "const") !== -1,
    isSafe: findWord(prefix, "safe") !== -1,
    params,
    returnType,
    clauses,
    has,
  };
}

// Names that the file takes from the project's specs are in full, as in `specs.IsSafe`.
export function parseFns(chars) {
  const out = parseFnsAsWritten(chars);
  const known = adopted(chars);
  if (known.size) for (const decl of out) for (const clause of decl.clauses) clause.body = inFull(clause.body, known);
  return out;
}

// The same with each clause as it stands in the file, for showing it to a person.
export function parseFnsAsWritten(chars) {
  const out = [];
  let i = 0;
  while (i < chars.length) {
    if (wordAt(chars, i)?.text !== "fn") {
      i += 1;
      continue;
    }
    const decl = parseFn(chars, i);
    if (decl) {
      i = Math.max(decl.headerEnd, i + 2);
      out.push(decl);
    } else i += 2;
  }
  return out;
}

// The crates of Rattle's own library, whose specs aren't those of the project.
const LIBRARY = ["core", "alloc", "std", "os", "access", "heap", "global"];
const MAX_IMPORTS = 10_000;

// What `ghost { from Rattle.pay.specs use IsSafe }` takes from the project's specs: each
// name here, and the name that a contract has for it without that line.
function adopted(chars) {
  const out = new Map();
  for (let i = 0; i < chars.length; i += 1) {
    if (chars[i] !== "g" || chars.slice(i, i + 5).join("") !== "ghost" || (i > 0 && isIdentChar(chars[i - 1]))) continue;
    let open = i + 5;
    while (open < chars.length && isSpace(chars[open])) open += 1;
    if (chars[open] !== "{") continue;
    const size = chars.slice(open, open + MAX_IMPORTS).indexOf("}");
    if (size === -1) continue;
    const words = wordsOf(chars.slice(open + 1, open + size).join("").replace(/[,;]/g, " "));
    let home = null;
    for (let n = 0; n < words.length; n += 1) {
      if (words[n] === "from") {
        const [root, crate, specs, ...rest] = (words[n + 1] ?? "").split(".");
        const isOurs = root === "Rattle" && crate !== undefined && !LIBRARY.includes(crate) && specs === "specs";
        home = isOurs ? `specs.${rest.length ? `${rest.join(".")}.` : ""}` : null;
        n += 1;
        continue;
      }
      if (home === null || words[n] === "use" || words[n] === "pub") continue;
      const old = words[n];
      let name = old;
      if (words[n + 1] === "as") {
        name = words[n + 2] ?? old;
        n += 2;
      }
      if (Array.from(name + old).every(isIdentChar)) out.set(name, home + old);
    }
  }
  return out;
}

// A clause with those names in full. A name after a `.` or beside a `-` is another.
function inFull(body, known) {
  let out = "";
  let word = "";
  let before = " ";
  for (const c of [...body, null]) {
    if (c !== null && isIdentChar(c)) {
      word += c;
      continue;
    }
    const isWhole = before !== "." && before !== "-" && c !== "-";
    out += (isWhole && known.get(word)) || word;
    word = "";
    if (c !== null) out += c;
    before = c;
  }
  return out;
}

// Maps a character offset to a 1-based line and column.
export function lineIndex(chars) {
  const starts = [0];
  chars.forEach((c, i) => { if (c === "\n") starts.push(i + 1); });
  return (offset) => {
    let lo = 0;
    let hi = starts.length;
    while (lo < hi) {
      const mid = (lo + hi) >> 1;
      if (starts[mid] <= offset) lo = mid + 1;
      else hi = mid;
    }
    return [lo, offset - starts[lo - 1] + 1];
  };
}

// Like Rust's `str::lines`: no empty last line after a final newline.
export function splitLines(s) {
  const lines = s.split(/\r?\n/);
  if (lines[lines.length - 1] === "") lines.pop();
  return lines;
}

export const wordsOf = (s) => normalizeWs(s).split(" ").filter(Boolean);

export function normalizeWs(s) {
  return s.replace(SPACES, " ").replace(/^ | $/g, "");
}

export function unsignedTypeMax(ty) {
  const t = trim(ty);
  if (t === "u8") return { max: 255n };
  if (t === "u16") return { max: 65535n };
  if (t === "u32") return { max: 4294967295n };
  if (t === "u64") return { max: 18446744073709551615n };
  if (t === "u128") return { max: 340282366920938463463374607431768211455n };
  if (t === "usize") return { max: null };
  return null;
}

// Integers are `i128` in the CLI, and past it they are opaque names.
const isI128 = (v) => v >= -(1n << 127n) && v < 1n << 127n;

function tokenizeExpr(text) {
  const input = Array.from(text);
  const toks = [];
  let i = 0;
  while (i < input.length) {
    const ch = input[i];
    if (isSpace(ch)) { i += 1; continue; }
    const two = ch + (input[i + 1] ?? "");
    if (two === "==") { toks.push({ t: "eq" }); i += 2; continue; }
    if (two === "=>" || two === "->") { toks.push({ t: "imp" }); i += 2; continue; }
    if (two === "!=") { toks.push({ t: "ne" }); i += 2; continue; }
    if (two === "<=") { toks.push({ t: "le" }); i += 2; continue; }
    if (two === ">=") { toks.push({ t: "ge" }); i += 2; continue; }
    if (two === "&&") { toks.push({ t: "and" }); i += 2; continue; }
    if (two === "||") { toks.push({ t: "or" }); i += 2; continue; }
    if (ch === "⊤") { toks.push({ t: "bool", v: true }); i += 1; continue; }
    if (ch === "⊥") { toks.push({ t: "bool", v: false }); i += 1; continue; }
    if (ch === "≡" || ch === "=") { toks.push({ t: "eq" }); i += 1; continue; }
    if (ch === "≠" || ch === "≢") { toks.push({ t: "ne" }); i += 1; continue; }
    if (ch === "≤") { toks.push({ t: "le" }); i += 1; continue; }
    if (ch === "≥") { toks.push({ t: "ge" }); i += 1; continue; }
    if (ch === "∧" || ch === "×") { toks.push({ t: "and" }); i += 1; continue; }
    if (ch === "∨" || ch === "⊎") { toks.push({ t: "or" }); i += input[i + 1] === "₁" ? 2 : 1; continue; }
    if (ch === "¬" || ch === "!") { toks.push({ t: "not" }); i += 1; continue; }
    if (ch === "→" || ch === "⇒") { toks.push({ t: "imp" }); i += 1; continue; }
    const single = { "(": "lp", ")": "rp", ",": "comma", "+": "plus", "-": "minus", "*": "star", "/": "slash", "%": "pct", "^": "caret", "↔": "iff", "<": "lt", ">": "gt" };
    if (single[ch]) { toks.push({ t: single[ch] }); i += 1; continue; }
    if (/[0-9]/.test(ch)) {
      let s = "";
      // `0xff` as a whole. What isn't a number of this kind stays a `0` and a name.
      const digits = /^(?:0x[0-9a-fA-F_]*[0-9a-fA-F]|0b[01_]*[01])(?![\p{Alphabetic}\p{N}\p{ID_Continue}_])/u.exec(input.slice(i, i + 140).join(""));
      if (digits && isI128(BigInt(digits[0].replaceAll("_", "")))) { s = digits[0].replaceAll("_", ""); i += digits[0].length; }
      else while (i < input.length && /[0-9_]/.test(input[i])) { if (input[i] !== "_") s += input[i]; i += 1; }
      const v = BigInt(s);
      toks.push(isI128(v) ? { t: "int", v } : { t: "id", v: s });
      continue;
    }
    if (isIdentChar(ch)) {
      let s = "";
      while (
        i < input.length &&
        (isIdentChar(input[i]) || input[i] === "." || input[i] === "'" ||
          (input[i] === "-" && isIdentChar(input[i + 1]) && input[i + 1] !== "_"))
      ) { s += input[i]; i += 1; }
      if (s === "true" || s === "Unit") toks.push({ t: "bool", v: true });
      else if (s === "false") toks.push({ t: "bool", v: false });
      else toks.push({ t: "id", v: s });
      continue;
    }
    toks.push({ t: "other", v: ch });
    i += 1;
  }
  return toks;
}

const tokText = (tk) => (tk.v === undefined ? tk.t : String(tk.v));
// Words that bind or branch. A clause that has one is left undecided.
const BINDERS = new Set(["let", "in", "elim", "record", "do", "if", "then", "else", "λ", "Σ", "Π"]);

// Whether a clause is too long or too nested to judge. A real one never is.
function isTooLarge(toks) {
  let depth = 0;
  let deepest = 0;
  let nested = 0;
  for (const tk of toks) {
    if (tk.t === "lp") depth += 1;
    else if (tk.t === "rp") depth -= 1;
    else if (tk.t === "not" || tk.t === "imp" || tk.t === "caret") nested += 1;
    deepest = Math.max(deepest, depth);
  }
  return toks.length > 4096 || deepest > 64 || nested > 256;
}

function parseExprStr(body) {
  const toks = tokenizeExpr(body);
  if (toks.length === 0 || isTooLarge(toks)) return null;
  let pos = 0;
  const peek = () => toks[pos] || null;
  const next = () => toks[pos++] || null;

  function parseImp() {
    const lhs = parseIff();
    if (!lhs) return null;
    if (peek()?.t === "imp") {
      next();
      const rhs = parseImp();
      if (!rhs) return null;
      return { k: "imp", l: lhs, r: rhs };
    }
    return lhs;
  }
  function parseIff() {
    const lhs = parseOr();
    if (!lhs || peek()?.t !== "iff") return lhs;
    next();
    const rhs = parseOr();
    return rhs ? { k: "iff", l: lhs, r: rhs } : null;
  }
  function parseOr() {
    let lhs = parseAnd();
    if (!lhs) return null;
    while (peek()?.t === "or") {
      next();
      const rhs = parseAnd();
      if (!rhs) return null;
      lhs = { k: "or", l: lhs, r: rhs };
    }
    return lhs;
  }
  function parseAnd() {
    let lhs = parseNot();
    if (!lhs) return null;
    while (peek()?.t === "and") {
      next();
      const rhs = parseNot();
      if (!rhs) return null;
      lhs = { k: "and", l: lhs, r: rhs };
    }
    return lhs;
  }
  function parseNot() {
    if (peek()?.t === "not") {
      next();
      const inner = parseNot();
      return inner ? { k: "not", e: inner } : null;
    }
    return parseCmp();
  }
  function parseCmp() {
    const lhs = parseAdd();
    if (!lhs) return null;
    const p = peek();
    if (p && ["eq", "ne", "lt", "le", "gt", "ge"].includes(p.t)) {
      next();
      const rhs = parseAdd();
      if (!rhs) return null;
      return { k: "cmp", op: p.t, l: lhs, r: rhs };
    }
    return lhs;
  }
  function parseAdd() {
    let lhs = parseMul();
    if (!lhs) return null;
    while (peek() && (peek().t === "plus" || peek().t === "minus")) {
      const op = next().t;
      const rhs = parseMul();
      if (!rhs) return null;
      lhs = { k: "bin", op, l: lhs, r: rhs };
    }
    return lhs;
  }
  function parseMul() {
    let lhs = parsePower();
    if (!lhs) return null;
    while (peek() && ["star", "slash", "pct"].includes(peek().t)) {
      const op = next().t;
      const rhs = parsePower();
      if (!rhs) return null;
      lhs = { k: "bin", op, l: lhs, r: rhs };
    }
    return lhs;
  }
  function parsePower() {
    const base = parseUnary();
    if (!base || peek()?.t !== "caret") return base;
    next();
    const exponent = parsePower();
    return exponent ? { k: "bin", op: "pow", l: base, r: exponent } : null;
  }
  function parseUnary() {
    if (peek()?.t === "minus") { next(); const e = parseUnary(); return e ? { k: "neg", e } : null; }
    if (peek()?.t === "plus") { next(); return parseUnary(); }
    return parsePrimary();
  }
  // One argument of a function: a name, a number, or something in brackets.
  function parseArgument() {
    const t = next();
    if (t?.t === "int") return { k: "int", v: t.v };
    if (t?.t === "id" && !BINDERS.has(t.v)) return { k: "atom", v: t.v };
    if (t?.t !== "lp") return null;
    const inner = parseImp();
    return inner && next()?.t === "rp" ? inner : null;
  }
  function parsePrimary() {
    const t = next();
    if (!t) return null;
    if (t.t === "bool") return { k: "bool", v: t.v };
    if (t.t === "int") return { k: "int", v: t.v };
    if (t.t === "id") {
      if (BINDERS.has(t.v)) return null;
      if (t.v === "min" || t.v === "max") {
        const start = pos;
        const a = parseArgument();
        const b = a && parseArgument();
        if (b && !["id", "int", "bool", "lp"].includes(peek()?.t)) return { k: "bin", op: t.v, l: a, r: b };
        pos = start;
      }
      let atom = t.v;
      for (;;) {
        const p = peek();
        if (p?.t === "id" && BINDERS.has(p.v)) return null;
        if (p && ["id", "int", "bool"].includes(p.t)) atom += ` ${tokText(next())}`;
        else if (p?.t === "lp") {
          atom += " ";
          let depth = 0;
          do {
            const tk = next();
            if (!tk) return null;
            atom += `${tokText(tk)} `;
            if (tk.t === "lp") depth += 1;
            else if (tk.t === "rp") depth -= 1;
          } while (depth > 0);
        } else return { k: "atom", v: atom };
      }
    }
    if (t.t === "lp") {
      if (peek()?.t === "rp") { next(); return { k: "atom", v: "()" }; }
      const inner = parseImp();
      return next()?.t === "rp" ? inner : null;
    }
    return null;
  }

  const expr = parseImp();
  if (!expr || pos !== toks.length) return null;
  return expr;
}

const flipOp = (op) => ({ eq: "eq", ne: "ne", lt: "gt", le: "ge", gt: "lt", ge: "le" }[op]);
const negOp = (op) => ({ eq: "ne", ne: "eq", lt: "ge", le: "gt", gt: "le", ge: "lt" }[op]);

function evalConstBig(e) {
  const checked = (v) => (isI128(v) ? v : null);
  if (e.k === "int") return e.v;
  if (e.k === "neg") {
    const v = evalConstBig(e.e);
    return v === null ? null : checked(-v);
  }
  if (e.k !== "bin") return null;
  const l = evalConstBig(e.l);
  const r = evalConstBig(e.r);
  if (l === null || r === null) return null;
  if (e.op === "plus") return checked(l + r);
  if (e.op === "minus") {
    // Subtraction on ℕ stops at 0.
    const v = checked(l - r);
    return v !== null && v < 0n ? 0n : v;
  }
  if (e.op === "star") return checked(l * r);
  // On ℕ, dividing by 0 gives 0, and the rest is all of it.
  if (e.op === "slash") return r === 0n ? 0n : checked(l / r);
  if (e.op === "pct") return r === 0n ? l : checked(l % r);
  if (e.op === "min") return l < r ? l : r;
  if (e.op === "max") return l > r ? l : r;
  if (e.op === "pow" && r >= 0n && r < 128n) return checked(l ** r);
  return null;
}

function exprEq(a, b) {
  return JSON.stringify(a, (_, v) => typeof v === "bigint" ? `${v}n` : v) ===
    JSON.stringify(b, (_, v) => typeof v === "bigint" ? `${v}n` : v);
}

function simplifyArith(e) {
  const c = evalConstBig(e);
  if (c !== null) return { k: "int", v: c };
  if (e.k === "neg") return { k: "neg", e: simplifyArith(e.e) };
  if (e.k === "bin") {
    const l = simplifyArith(e.l);
    const r = simplifyArith(e.r);
    if (e.op === "plus" && r.k === "int" && r.v === 0n) return l;
    if (e.op === "plus" && l.k === "int" && l.v === 0n) return r;
    if (e.op === "minus" && r.k === "int" && r.v === 0n) return l;
    if (e.op === "minus" && exprEq(l, r)) return { k: "int", v: 0n };
    if (e.op === "star" && ((l.k === "int" && l.v === 0n) || (r.k === "int" && r.v === 0n))) return { k: "int", v: 0n };
    if (e.op === "star" && r.k === "int" && r.v === 1n) return l;
    if (e.op === "star" && l.k === "int" && l.v === 1n) return r;
    if ((e.op === "slash" || e.op === "pow") && r.k === "int" && r.v === 1n) return l;
    if (e.op === "pow" && r.k === "int" && r.v === 0n) return { k: "int", v: 1n };
    const [byZero, ofZero] = [r, l].map((x) => x.k === "int" && x.v === 0n);
    if ((e.op === "slash" && byZero) || ((e.op === "slash" || e.op === "pct") && ofZero)) return { k: "int", v: 0n };
    if (e.op === "pct" && byZero) return l;
    if (e.op === "pct" && ((r.k === "int" && r.v === 1n) || exprEq(l, r))) return { k: "int", v: 0n };
    if ((e.op === "min" || e.op === "max") && exprEq(l, r)) return l;
    return { k: "bin", op: e.op, l, r };
  }
  return e;
}

function isNegationOf(a, b) {
  if (a.k === "not" && exprEq(a.e, b)) return true;
  if (b.k === "not" && exprEq(b.e, a)) return true;
  if (a.k === "cmp" && b.k === "cmp") {
    const l1 = simplifyArith(a.l), r1 = simplifyArith(a.r);
    const l2 = simplifyArith(b.l), r2 = simplifyArith(b.r);
    if (exprEq(l1, l2) && exprEq(r1, r2) && negOp(a.op) === b.op) return true;
    if (exprEq(l1, r2) && exprEq(r1, l2) && negOp(a.op) === flipOp(b.op)) return true;
  }
  return false;
}

function extractVarBound(e) {
  if (e.k !== "cmp") return null;
  const l = simplifyArith(e.l), r = simplifyArith(e.r);
  if (l.k === "atom" && r.k === "int") return { name: l.v, op: e.op, val: r.v };
  if (l.k === "int" && r.k === "atom") return { name: r.v, op: flipOp(e.op), val: l.v };
  return null;
}

function boundsConflict(b1, b2) {
  const minV = (b) => b.op === "eq" || b.op === "ge" ? [b.val, true] : b.op === "gt" ? [b.val, false] : null;
  const maxV = (b) => b.op === "eq" || b.op === "le" ? [b.val, true] : b.op === "lt" ? [b.val, false] : null;
  const lo1 = minV(b1), hi2 = maxV(b2);
  if (lo1 && hi2 && (lo1[0] > hi2[0] || (lo1[0] === hi2[0] && !(lo1[1] && hi2[1])))) return true;
  const lo2 = minV(b2), hi1 = maxV(b1);
  if (lo2 && hi1 && (lo2[0] > hi1[0] || (lo2[0] === hi1[0] && !(lo2[1] && hi1[1])))) return true;
  if (b1.op === "eq" && b2.op === "ne" && b1.val === b2.val) return true;
  if (b2.op === "eq" && b1.op === "ne" && b1.val === b2.val) return true;
  return false;
}

function collectKind(e, kind, out) {
  if (e.k === kind) { collectKind(e.l, kind, out); collectKind(e.r, kind, out); }
  else out.push(e);
}

// The most parts of an "and" or an "or" to compare pair by pair.
const MAX_PAIRED = 64;

const somePair = (parts, test) => parts.some((a, i) => parts.slice(i + 1).some((b) => test(a, b)));
const hasTautology = (parts) => somePair(parts, isNegationOf);
const hasContradiction = (parts) =>
  somePair(parts, (a, b) => {
    if (isNegationOf(a, b)) return true;
    const b1 = extractVarBound(a), b2 = extractVarBound(b);
    return Boolean(b1 && b2 && b1.name === b2.name && boundsConflict(b1, b2));
  });

// The least that a natural number can be, and the most, or `null` for either
// where that isn't known.
function rangeOf(e, unsignedSet) {
  if (e.k === "int") return e.v >= 0n ? [e.v, e.v] : null;
  if (e.k === "atom") return unsignedSet.has(e.v) ? [0n, null] : null;
  if (e.k !== "bin") return null;
  const left = rangeOf(e.l, unsignedSet);
  const right = left && rangeOf(e.r, unsignedSet);
  if (!right) return null;
  const [low, high] = left;
  const [by, byMost] = right;
  const capped = (v) => (isI128(v) ? v : (1n << 127n) - 1n);
  const most = (f) => (high === null || byMost === null || !isI128(f(high, byMost)) ? null : f(high, byMost));
  const least = (a, b) => (a === null ? b : b === null || a < b ? a : b);
  const floor = (v) => (v < 0n ? 0n : v);
  if (e.op === "plus") return [capped(low + by), most((a, b) => a + b)];
  if (e.op === "star") return [capped(low * by), most((a, b) => a * b)];
  if (e.op === "pow") return [low > 0n ? 1n : 0n, null];
  // Subtraction on ℕ stops at 0.
  if (e.op === "minus") return [byMost === null ? 0n : floor(low - byMost), high === null ? null : floor(high - by)];
  // Dividing by 0 gives 0, and the rest is all of it.
  if (e.op === "slash") return [by > 0n && byMost !== null ? low / byMost : 0n, high === null ? null : high / (by > 0n ? by : 1n)];
  if (e.op === "min") return [low < by ? low : by, least(high, byMost)];
  if (e.op === "max") return [low > by ? low : by, most((a, b) => (a > b ? a : b))];
  return [0n, by === 0n ? high : least(high, byMost === null ? null : byMost - 1n)];
}

// How deep to look for a reason that one number is no larger than another.
const MAX_REASONS = 4;

// Whether `l` is never above `r`, by how the two are built. Both are natural.
function neverAbove(l, r, depth) {
  if (exprEq(l, r)) return true;
  if (depth === 0) return false;
  const isBelow = (a, b) => neverAbove(a, b, depth - 1);
  if (l.k === "bin") {
    if (["minus", "slash", "pct"].includes(l.op) && isBelow(l.l, r)) return true;
    if (l.op === "min" && (isBelow(l.l, r) || isBelow(l.r, r))) return true;
    if (l.op === "max" && isBelow(l.l, r) && isBelow(l.r, r)) return true;
  }
  if (r.k !== "bin") return false;
  if (r.op === "max") return isBelow(l, r.l) || isBelow(l, r.r);
  if (r.op === "min") return isBelow(l, r.l) && isBelow(l, r.r);
  if (r.op !== "plus") return false;
  return isBelow(l, r.l) || isBelow(l, r.r) ||
    (l.k === "bin" && l.op === "plus" &&
      ((isBelow(l.l, r.l) && isBelow(l.r, r.r)) || (isBelow(l.l, r.r) && isBelow(l.r, r.l))));
}

// Whether `l` is always below `r`, by how the two are built.
function alwaysBelow(l, r, unsignedSet) {
  const adds = (e) => (rangeOf(e, unsignedSet)?.[0] ?? 0n) > 0n;
  return r.k === "bin" && r.op === "plus" &&
    ((adds(r.r) && neverAbove(l, r.l, MAX_REASONS)) || (adds(r.l) && neverAbove(l, r.r, MAX_REASONS)));
}

// What two natural numbers compare to, by how they are built.
function compareBuilt(op, l, r, unsignedSet) {
  if (op === "gt") return compareBuilt("lt", r, l, unsignedSet);
  if (op === "ge") return compareBuilt("le", r, l, unsignedSet);
  const below = alwaysBelow(l, r, unsignedSet);
  const above = alwaysBelow(r, l, unsignedSet);
  const [yes, no] =
    op === "eq" ? [false, below || above]
    : op === "ne" ? [below || above, false]
    : op === "lt" ? [below, neverAbove(r, l, MAX_REASONS)]
    : [neverAbove(l, r, MAX_REASONS), above];
  return yes ? "true" : no ? "false" : "unknown";
}

// What two numbers compare to, if every one that they can be agrees.
function compareRanges(op, left, right) {
  if (op === "gt") return compareRanges("lt", right, left);
  if (op === "ge") return compareRanges("le", right, left);
  const below = left[1] !== null && left[1] < right[0];
  const above = right[1] !== null && right[1] < left[0];
  const [yes, no] =
    op === "eq" ? [false, below || above]
    : op === "ne" ? [below || above, false]
    : op === "lt" ? [below, right[1] !== null && right[1] <= left[0]]
    : [left[1] !== null && left[1] <= right[0], above];
  return yes ? "true" : no ? "false" : "unknown";
}

function evalTruthNode(e, unsignedSet) {
  if (e.k === "bool") return e.v ? "true" : "false";
  if (e.k === "not") {
    const t = evalTruthNode(e.e, unsignedSet);
    return t === "true" ? "false" : t === "false" ? "true" : "unknown";
  }
  if (e.k === "cmp") {
    const l = simplifyArith(e.l), r = simplifyArith(e.r);
    const lv = evalConstBig(l), rv = evalConstBig(r);
    if (lv !== null && rv !== null) {
      const b = e.op === "eq" ? lv === rv : e.op === "ne" ? lv !== rv : e.op === "lt" ? lv < rv : e.op === "le" ? lv <= rv : e.op === "gt" ? lv > rv : lv >= rv;
      return b ? "true" : "false";
    }
    if (exprEq(l, r)) return e.op === "eq" || e.op === "le" || e.op === "ge" ? "true" : "false";
    const [left, right] = [rangeOf(l, unsignedSet), rangeOf(r, unsignedSet)];
    if (left && right) {
      const truth = compareRanges(e.op, left, right);
      return truth === "unknown" ? compareBuilt(e.op, l, r, unsignedSet) : truth;
    }
    if (e.op === "lt" && l.k === "atom" && r.k === "int" && r.v <= 0n && unsignedSet.has(l.v)) return "false";
    if (e.op === "gt" && l.k === "int" && r.k === "atom" && l.v <= 0n && unsignedSet.has(r.v)) return "false";
    if ((e.op === "le" || e.op === "eq") && l.k === "atom" && r.k === "int" && r.v < 0n && unsignedSet.has(l.v)) return "false";
    return "unknown";
  }
  if (e.k === "and" || e.k === "or") {
    // What decides the whole, and what every part has to be otherwise.
    const [decides, neutral] = e.k === "and" ? ["false", "true"] : ["true", "false"];
    const parts = [];
    collectKind(e, e.k, parts);
    const truths = parts.map((p) => evalTruthNode(p, unsignedSet));
    if (truths.includes(decides)) return decides;
    if (truths.every((t) => t === neutral)) return neutral;
    const clash = parts.length <= MAX_PAIRED && (e.k === "and" ? hasContradiction(parts) : hasTautology(parts));
    return clash ? decides : "unknown";
  }
  if (e.k === "iff") {
    const lt = evalTruthNode(e.l, unsignedSet), rt = evalTruthNode(e.r, unsignedSet);
    if (exprEq(e.l, e.r)) return "true";
    if (isNegationOf(e.l, e.r)) return "false";
    if (lt === "unknown" || rt === "unknown") return "unknown";
    return lt === rt ? "true" : "false";
  }
  if (e.k === "imp") {
    const lt = evalTruthNode(e.l, unsignedSet), rt = evalTruthNode(e.r, unsignedSet);
    if (lt === "false" || rt === "true" || exprEq(e.l, e.r)) return "true";
    if (lt === "true" && rt === "false") return "false";
    // `l → r` is `¬ l ⊎ r`.
    const parts = [{ k: "not", e: e.l }];
    collectKind(e.r, "or", parts);
    return parts.length <= MAX_PAIRED && hasTautology(parts) ? "true" : "unknown";
  }
  return "unknown";
}

// Whether the clause at `offset` belongs to a closure: a `|` comes after the last
// `fn`. What a closure doesn't say, the proof around it can't use.
function isClosureClause(chars, offset) {
  const before = chars.slice(Math.max(0, offset - 2000), offset).join("");
  let from = 0;
  for (let at; (at = findWord(before.slice(from), "fn")) !== -1;) from += at + 2;
  return from > 0 && before.slice(from).includes("|");
}

// Whether there is nothing for a contract to say: it returns nothing, and has
// nothing in hand that it could change. `main` still does IO.
const CHANGES = ["&mut", "&pin", "*mut", "*const", "Cell", "Lock", "Mutex", "Atomic", "dyn", "Fn", "File"];
const hasNoEffect = (decl) =>
  (decl.returnType === null || decl.returnType === "()") && decl.name !== "main" && !decl.prefix.includes("unconfined") &&
  findWord(decl.prefix, "unsafe") === -1 && !decl.clauses.some((c) => c.io) && !CHANGES.some((word) => decl.params.includes(word));

export function evalTruth(body, unsignedSet = new Set()) {
  const norm = normalizeWs(body);
  if (norm === "true" || norm === "⊤" || norm === "() ≡ ()" || norm === "() == ()" || norm === "()") return "true";
  if (norm === "false" || norm === "⊥" || norm === "0 ≡ 1" || norm === "0 == 1") return "false";
  const expr = parseExprStr(body);
  return expr ? evalTruthNode(expr, unsignedSet) : "unknown";
}

// Whether a clause always or never holds. One that only says what the type of
// `result` does is left to RG016.
function clauseTruth(body, owner) {
  const ret = owner?.returnType ? unsignedTypeMax(owner.returnType) : null;
  if (ret && isRedundantUnsignedBound(body, "result", ret.max)) return "unknown";
  return evalTruth(body, owner ? unsignedVars(owner) : new Set());
}

function isRedundantUnsignedBound(body, varName, maxVal) {
  const expr = parseExprStr(body);
  if (!expr) return false;
  const parts = [];
  collectKind(expr, "and", parts);
  if (parts.length === 0) return false;
  return parts.every((p) => {
    const b = extractVarBound(p);
    if (!b || b.name !== varName) return false;
    if (b.op === "ge") return b.val <= 0n;
    if (b.op === "gt") return b.val < 0n;
    if (b.op === "le") return maxVal !== null && b.val >= maxVal;
    if (b.op === "lt") return maxVal !== null && b.val > maxVal;
    return false;
  });
}

export function splitTopLevelCommas(s) {
  const parts = [];
  let start = 0;
  let depth = 0;
  for (let i = 0; i < s.length; i += 1) {
    if ("([{<".includes(s[i])) depth += 1;
    else if (")]}>".includes(s[i])) depth = Math.max(0, depth - 1);
    else if (s[i] === "," && depth === 0) {
      parts.push(s.slice(start, i));
      start = i + 1;
    }
  }
  parts.push(s.slice(start));
  return parts;
}

function unsignedVars(decl) {
  const vars = new Set();
  for (const param of splitTopLevelCommas(decl.params)) {
    const idx = param.indexOf(":");
    if (idx === -1) continue;
    const name = param.slice(0, idx).trim().replace(/^(mut )+/, "").trim();
    const ty = param.slice(idx + 1).trim().replace(/^&+/, "");
    if (name && unsignedTypeMax(ty)) vars.add(name);
  }
  if (decl.returnType && unsignedTypeMax(decl.returnType)) vars.add("result");
  return vars;
}

export function splitConjuncts(body) {
  const parts = [];
  let cur = "";
  let depth = 0;
  const flush = () => {
    const part = normalizeWs(cur);
    if (part) parts.push(part);
    cur = "";
  };
  const chars = Array.from(body);
  for (let i = 0; i < chars.length; i += 1) {
    const ch = chars[i];
    if (ch === "(" || ch === "[" || ch === "{") depth += 1;
    else if (ch === ")" || ch === "]" || ch === "}") depth = Math.max(0, depth - 1);
    else if (depth === 0 && ch === "&" && chars[i + 1] === "&") {
      flush();
      i += 1;
      continue;
    } else if (depth === 0 && (ch === "∧" || ch === "×")) {
      flush();
      continue;
    }
    cur += ch;
  }
  flush();
  return parts;
}

// The parameters that a function may change through `&mut`.
function mutParams(decl) {
  const out = [];
  for (const raw of splitTopLevelCommas(decl.params)) {
    const param = trim(raw);
    const idx = param.indexOf(":");
    const name = idx === -1 ? "self" : param.slice(0, idx).trim().replace(/^(mut )+/, "").trim();
    const ty = (idx === -1 ? param : param.slice(idx + 1)).trim();
    const m = /^&\s*(?:'[\p{Alphabetic}\p{N}\p{ID_Continue}_]*(?![\p{Alphabetic}\p{N}\p{ID_Continue}_])\s*)?mut(?![\p{Alphabetic}\p{N}\p{ID_Continue}_])(.*)$/su.exec(ty);
    // `&mut F` for a type parameter is most often a closure to call.
    if (!m || Array.from(m[1].trim()).length === 1) continue;
    if (name && !name.startsWith("_") && Array.from(name).every(isIdentChar)) out.push(name);
  }
  return out;
}

// Whether a clause says something of a `&mut` after the call: `x.new`, or `x`
// as a whole, which has both of its values.
function mentionsNew(body, param) {
  let from = 0;
  for (;;) {
    const pos = findWord(body.slice(from), param);
    if (pos === -1) return false;
    const at = from + pos;
    from = at + param.length;
    if (body[at - 1] !== "." && !body.startsWith(".old", from)) return true;
  }
}

const OPAQUE_TYPES = [
  "Cell", "RefCell", "OnceCell", "Mutex", "RwLock", "OnceLock", "LazyCell", "LazyLock",
  "TakeOnce", "Weak", "Waker", "AtomicBool", "AtomicU8", "AtomicU16", "AtomicU32", "AtomicU64",
  "AtomicUsize", "AtomicI32", "AtomicI64", "AtomicPtr", "MaybeUninit",
];
export const opaqueType = (ty) => {
  const cell = OPAQUE_TYPES.find((t) => findWord(ty, t) !== -1);
  if (cell) return cell;
  // Any two C function pointers are equal in a clause.
  const at = findWord(ty, "extern");
  return at !== -1 && findWord(ty.slice(at), "fn") !== -1 ? "extern fn" : undefined;
};

function opaqueEquality(decl) {
  const cell = decl.returnType && opaqueType(decl.returnType);
  if (!cell) return null;
  const params = splitTopLevelCommas(decl.params);
  for (const clause of decl.clauses) {
    if (clause.keyword !== "ensures") continue;
    for (const c of splitConjuncts(clause.body)) {
      const other = c.startsWith("result ≡ ") ? c.slice(9) : c.endsWith(" ≡ result") ? c.slice(0, -9) : null;
      if (other === null) continue;
      const isCell = params.some((p) => {
        const idx = p.indexOf(":");
        return idx !== -1 && p.slice(0, idx).trim() === other && opaqueType(p.slice(idx + 1)) === cell;
      });
      if (isCell) return [cell, other];
    }
  }
  return null;
}

// What follows `let` up to `=`, and each case of an `elim` up to its `↦`.
function clausePatterns(body) {
  const out = [];
  let from = 0;
  for (;;) {
    const pos = findWord(body.slice(from), "let");
    if (pos === -1) break;
    const start = from + pos + 3;
    const eq = body.indexOf(" =", start);
    const end = eq === -1 ? body.length : eq;
    out.push([true, body.slice(start, end).trim()]);
    from = end;
  }
  for (let pos = body.indexOf("↦"); pos !== -1; pos = body.indexOf("↦", pos + 1)) {
    const before = body.slice(0, pos);
    // Back to the `[` or `|` before it. A list in the pattern has its own `[`.
    let depth = 0;
    let start = pos;
    for (; start > 0; start -= 1) {
      const ch = before[start - 1];
      if (ch === "]") depth += 1;
      else if (ch === "[" && depth > 0) depth -= 1;
      else if (depth === 0 && (ch === "[" || ch === "|" || ch === "↦")) break;
    }
    out.push([false, before.slice(start).trim(), pos + 1]);
  }
  return out;
}

function disguisedVariable(body) {
  for (const [isLet, pattern] of clausePatterns(body)) {
    for (const word of wordsOf(pattern.replace(/[(),[\]]/g, " "))) {
      const joined = (word.includes("∷") && Array.from(word).length > 1) || /^\p{Alphabetic}[^+]*\+./u.test(word);
      if (joined || (isLet && word.includes("::"))) return word;
    }
  }
  return null;
}

const hasMark = (raw, marks) => splitLines(Array.from(cleanRt(raw)).join("")).some((l) => marks.some((m) => trim(l).startsWith(m)));
export const isTotalFile = (raw) => hasMark(raw, ["#![total]"]);
export const neverPanics = (raw) => hasMark(raw, ["#![total]", "#![never_panics]"]);

// A `spec` of this form takes the place of the crate's `#![total]`.
const specIsPartial = (decl) => decl.clauses.some(({ keyword, body }) =>
  keyword === "spec" && findWord(body, "partial") !== -1 && trim(body).endsWith("requires run ensures"));

// A parameter's name that a clause binds again, so that it no longer means the
// parameter, or a variant that is matched behind a reference.
function reboundName(decl, body) {
  const params = splitTopLevelCommas(decl.params)
    .filter((p) => p.includes(":"))
    .map((p) => trim(trim(p.slice(0, p.indexOf(":"))).replace(/^(mut )+/, "")));
  const byReference = decl.returnType?.includes("&");
  // `elim x [ Some x ↦ .. ]` takes `x` apart, and names its content after it.
  const shown = normalizeWs(body);
  const takesApart = (w) => ["", ".now", ".old"].some((end) => shown.includes(`elim ${w}${end} [`));
  for (const [isLet, pattern, from] of clausePatterns(body)) {
    const words = wordsOf(pattern.replace(/[(),]/g, " "));
    const colon = words.indexOf(":");
    const again = words.slice(0, colon === -1 ? words.length : colon).find((w) => (params.includes(w) && (isLet || !takesApart(w))) || (isLet && w === "result"));
    if (again !== undefined) return [again, !isLet && findWord(armOf(body.slice(from)), again) !== -1];
    const at = words.findIndex((w, i) => byReference && ["Some", "Ok", "Err"].includes(w) && words[i + 1]?.includes("::"));
    if (at !== -1) return [words[at + 1], false];
  }
  return null;
}

// What an arm says, from its `↦` to the next `|` or the end of the `elim`.
function armOf(text) {
  let depth = 0;
  for (let i = 0; i < text.length; i += 1) {
    if (depth === 0 && "|])".includes(text[i])) return text.slice(0, i);
    if ("[(".includes(text[i])) depth += 1;
    else if ("])".includes(text[i])) depth -= 1;
  }
  return text;
}

function hiddenChar(ch) {
  const c = ch.codePointAt(0);
  if ((c >= 0x202a && c <= 0x202e) || (c >= 0x2066 && c <= 0x2069) || c === 0x061c || c === 0x200e || c === 0x200f) {
    return "a text-direction mark";
  }
  if ((c >= 0x200b && c <= 0x200d) || c === 0x2060 || c === 0xfeff || c === 0x00ad) return "an invisible character";
  if (c >= 0xe0000 && c <= 0xe007f) return "an invisible tag";
  return null;
}

const isCyrillic = (ch) => ch >= "\u0400" && ch <= "\u052f";

function checkSpeaks(file, raw, findings) {
  const lines = splitLines(raw);
  for (const [line, message] of speaks(raw)) pushFinding(findings, "RG066", file, line, 1, lines[line - 1] ?? "", message);
}

function checkHiddenText(kind, file, text, findings) {
  const raw = text.startsWith("\ufeff") ? text.slice(1) : text;
  if (!/[\u202a-\u202e\u2066-\u2069\u061c\u200b-\u200f\u2060\ufeff\u00ad\u0400-\u052f]|[\u{e0000}-\u{e007f}]|[\t\u00a0]-- /u.test(raw)) return;
  const clean = kind === "rt" ? cleanRt(raw).join("") : kind === "antt" ? cleanAntt(raw).join("") : cleanBazel(raw, true);
  const lines = splitLines(raw);
  splitLines(clean).forEach((code, i) => {
    const line = lines[i] ?? "";
    const marks = Array.from(line, hiddenChar).filter((w) => w?.endsWith("mark"));
    const hidden = marks[0] ?? Array.from(code, hiddenChar).find(Boolean);
    let message;
    if (hidden) message = `This line has ${hidden}, so it may not say what it shows.`;
    else {
      const words = code.match(/[\p{Alphabetic}\p{N}\p{ID_Continue}_]+/gu) ?? [];
      const word = words.find((w) => Array.from(w).some(isCyrillic) && /[A-Za-z]/.test(w));
      if (word) message = `The name \`${word}\` mixes Latin and Cyrillic letters, so it can pass for another name.`;
      else if (/[\t\u00a0]-- /.test(code)) message = "This `--` comes after a tab or a no-break space, so it starts no comment, and what follows it is code.";
      else return;
    }
    pushFinding(findings, "RG024", file, i + 1, 1, line, message);
  });
}

// A file that wasn't read to its end can hide anything, so it has no score.
function checkUnread(kind, file, raw, findings) {
  if (file.endsWith(".bazelrc")) return;
  let open = null;
  const never = (at, what) => { open = [at, what]; };
  const clean = kind === "rt" ? cleanRt(raw, never) : kind === "antt" ? cleanAntt(raw, never) : Array.from(cleanBazel(raw, true, never));
  const found = whereUnread(clean, open);
  if (!found) return;
  const before = Array.from(raw).slice(0, found[0]).join("").split("\n");
  pushFinding(findings, UNREAD, file, before.length, Array.from(before.at(-1)).length + 1, splitLines(raw)[before.length - 1] ?? "", found[1]);
}

// The patterns of each `elim .. [ A ↦ .. | B ↦ .. ]`, by the `elim` they are in.
function elimPatterns(body) {
  const out = [];
  const open = []; // Whether each bracket holds cases, where one starts, and those read.
  let isElim = false;
  for (let at = 0; at < body.length; at += 1) {
    const c = body[at];
    if (c === "e" && body.startsWith("elim", at) && !isIdentChar(body[at + 4]) && !isIdentChar(charBefore(body, at))) isElim = true;
    if (c === "(" || c === "[") {
      const hasCases = c === "[" && isElim;
      if (c === "[") isElim = false;
      open.push({ hasCases, start: hasCases ? at + 1 : null, cases: [] });
    } else if (c === ")" || c === "]") {
      const last = open.pop();
      if (last?.hasCases) out.push(last.cases);
    } else if (c === "|" && open.at(-1)?.hasCases) open.at(-1).start = at + 1;
    else if (c === "↦" && open.at(-1)?.hasCases && open.at(-1).start !== null) {
      open.at(-1).cases.push(trim(body.slice(open.at(-1).start, at)));
      open.at(-1).start = null;
    }
  }
  return out;
}
const charBefore = (text, at) => (/[\udc00-\udfff]/.test(text[at - 1] ?? "") ? text.slice(at - 2, at) : text[at - 1]);

// A capitalized name in a later case that is no constructor of the type that
// the other cases are of, as in `[ Some n ↦ .. | Nome ↦ .. ]`.
export function wrongConstructor(body) {
  for (const cases of elimPatterns(body)) {
    const heads = cases.map((c) => wordsOf(c)[0]);
    const known = [["Some", "None"], ["Ok", "Err"]].find((names) => heads.some((h) => names.includes(h)));
    const wrong = known && cases.slice(1).find((c) => /^[A-Z][\p{Alphabetic}\p{N}\p{ID_Continue}_]*$/u.test(c) && !known.includes(c));
    // With it come the constructors that have no case yet.
    if (wrong) return { wrong, missing: known.filter((k) => !heads.includes(k)) };
  }
  return null;
}

const paramNames = (decl) => splitTopLevelCommas(decl.params)
  .filter((p) => trim(p))
  .map((p) => (p.includes(":") ? trim(trim(p.slice(0, p.indexOf(":"))).replace(/^(mut )+/, "")) : "self"));

// A parameter's name that "for some" binds again, as in `(x : ℕ) × ..`.
function quantifiedAgain(decl, body) {
  const params = paramNames(decl);
  const open = []; // The binder that each open bracket starts with.
  const binder = /[\p{Alphabetic}\p{N}\p{ID_Continue}_ ]*/uy;
  for (let at = 0; at < body.length; at += 1) {
    if (body[at] === "(") {
      binder.lastIndex = at + 1;
      const [names] = binder.exec(body);
      open.push(body[at + 1 + names.length] === ":" ? wordsOf(names).find((n) => params.includes(n)) : undefined);
    } else if (body[at] === ")") {
      const name = open.pop();
      let next = at + 1;
      while (name !== undefined && isSpace(body[next])) next += 1;
      if (name !== undefined && body[next] === "×") return [name, findWord(body.slice(at + 1), name) !== -1];
    }
  }
  return null;
}

// `x.new` in a `requires`, for an `x` that the function may change.
function asksForLater(decl, body) {
  const words = wordsOf(body.replace(/[()]/g, " "));
  return mutParams(decl).find((p) => words.some((w, i) => {
    const isNew = w.startsWith(`${p}.new`) && !isIdentChar(Array.from(w.slice(p.length + 4))[0]);
    return isNew || (w === p && (words[i + 1] === ".new" || words[i + 1]?.startsWith(".new.")));
  }));
}

// Whether the result is described, and never by any of what the function takes.
function ignoresInput(decl, clauses) {
  const names = paramNames(decl);
  return names.length > 0 && !names.every((n) => n.startsWith("_")) && !decl.hasMutParam && !decl.has("spec") &&
    clauses.every((c) => !c.io && findWord(c.body, "result") !== -1 &&
      !splitConjuncts(c.body).some((x) => findWord(x, "result") !== -1 && (x.includes("≡") || x.includes("=="))) &&
      !names.some((n) => n !== "" && findWord(c.body, n) !== -1));
}

// `Some Color::Red`, of an `Option<&Color>`. A variant's name only tests the enum
// itself, and binds a variable where the value is a reference to one.
function variantOfReference(decl, body) {
  const at = decl.returnType?.includes("<&") ? body.indexOf("result ≡ ") : -1;
  if (at === -1) return null;
  const [ctor, arg] = wordsOf(body.slice(at + "result ≡ ".length));
  if (!["Some", "Ok", "Err"].includes(ctor) || !arg?.includes("::") || !/^[A-Z]/.test(arg)) return null;
  return `${ctor} ${arg.replace(/^[(),]+|[(),]+$/g, "")}`;
}

// Parameters without the types of functions among them. What a callback takes isn't
// what this takes.
function withoutFunctions(params) {
  let out = "";
  let rest = params;
  for (;;) {
    const at = rest.indexOf("fn(");
    if (at === -1) return out + rest;
    out += rest.slice(0, at);
    let depth = 0;
    let end = at + 2;
    for (; end < rest.length; end += 1) {
      if (rest[end] === "(") depth += 1;
      else if (rest[end] === ")") depth -= 1;
      if (depth === 0) break;
    }
    rest = rest.slice(end + 1);
  }
}

const LENGTHS = ["len", "length", "size", "count", "n", "nbytes", "nbyte", "bytes", "num", "cap"];
const NUMBERS = ["usize", "u32", "u64", "i32", "i64", "size_t", "c_int"];

// The length of a raw buffer that no clause mentions, for a foreign function that
// has some. A pointer without a length says nothing of how far the code may go.
function looseLength(decl) {
  const params = splitTopLevelCommas(decl.params).filter((p) => p.includes(":"))
    .map((p) => [trim(p.slice(0, p.indexOf(":"))), trim(p.slice(p.indexOf(":") + 1))]);
  const buffer = params.find(([, type]) => type.startsWith("*mut ") || type.startsWith("*const "))?.[0];
  const length = params.find(([name, type]) => LENGTHS.includes(name.split("_").pop()) && NUMBERS.includes(type))?.[0];
  if (buffer === undefined || length === undefined) return null;
  const isNamed = (name) => decl.clauses.some((c) => findWord(c.body, name) !== -1);
  return isNamed(buffer) && !isNamed(length) ? [buffer, length] : null;
}

// The names of a file's constants.
function constantNames(clean) {
  const out = new Set();
  for (const line of clean.split("\n")) {
    const at = findWord(line, "const");
    const colon = at === -1 ? -1 : line.indexOf(":", at + 5);
    const name = colon === -1 ? "" : trim(line.slice(at + 5, colon));
    if (name && Array.from(name).every(isIdentChar)) out.add(name);
  }
  return out;
}

// The name of a constant of this file in a pattern, where it is only a new
// variable, and whether that case uses it.
function constantInPattern(constants, body) {
  for (const [isLet, pattern, from] of clausePatterns(body)) {
    // After a colon there is a type, as in `let n : ℕ = ..`.
    const words = pattern.split(":")[0].split(/[^\p{Alphabetic}\p{N}\p{ID_Continue}_.-]/u);
    const name = words.find((w) => w !== "_" && constants.has(w));
    if (name !== undefined) return [name, isLet || findWord(armOf(body.slice(from)), name) !== -1];
  }
  return null;
}

function misleadingPattern(body) {
  const words = wordsOf(body.replace(/[(),]/g, " "));
  for (let i = 0; i + 1 < words.length; i += 1) {
    const [ctor, arg] = [words[i], words[i + 1]];
    if (ctor !== "Some" && ctor !== "Ok" && ctor !== "Err") continue;
    if (arg.startsWith("'")) return `${ctor} '…'`;
    if (/^-+[0-9]/.test(arg) || /^-*[0-9].*(u8|u16|u32|u64|u128|usize|i8|i16|i32|i64|i128|isize)$/.test(arg) || /^[A-Z][A-Z0-9_]+$/.test(arg)) {
      return `${ctor} ${arg}`;
    }
  }
  return null;
}

// Lowers the finding that was just added.
function lower(findings) {
  const last = findings.at(-1);
  if (SEV_ORDER[last.severity] > SEV_ORDER.low) last.severity = "low";
}

// Words for a number that is there to stop a recursion.
const BOUNDS = ["depth", "level", "fuel", "limit", "height", "budget", "gas", "left", "tries", "retries"];

// Whether what is given is one smaller, and isn't a limit that counts down.
function isOneLess(given) {
  if (given.endsWith("[1..]")) return true;
  const inner = given.replace(/\)+$/, "");
  if (!inner.endsWith("-1")) return false;
  const name = inner.toLowerCase();
  return !BOUNDS.some((b) => name.includes(b));
}

// Where a function calls itself, only once, for an input that is one smaller, so
// that it needs a frame for each step: `f(n - 1)` or `f(&items[1..])`. One that
// calls itself twice for each step is a tree, and those aren't deep.
function deepRecursion(chars, decl) {
  if (chars[decl.headerEnd] !== "{") return -1;
  let depth = 0;
  let end = decl.headerEnd;
  for (; end < chars.length; end += 1) {
    if (chars[end] === "{") depth += 1;
    else if (chars[end] === "}") depth -= 1;
    if (depth <= 0) break;
  }
  const name = Array.from(decl.name);
  let at = decl.headerEnd + 1;
  let found = -1;
  let calls = 0;
  while (at + name.length < end) {
    const isCall = name.every((c, k) => chars[at + k] === c) && chars[at + name.length] === "("
      && !isIdentChar(chars[at - 1]) && chars[at - 1] !== "." && chars[at - 1] !== ":";
    if (!isCall) {
      at += 1;
      continue;
    }
    const from = at + name.length + 1;
    let open = 1;
    let to = from;
    while (to < end && open > 0) {
      if (chars[to] === "(") open += 1;
      else if (chars[to] === ")") open -= 1;
      to += 1;
    }
    const given = chars.slice(from, Math.max(to, from + 1) - 1).filter((c) => trim(c) !== "").join("");
    calls += 1;
    if (given.split(",").some(isOneLess)) found = at;
    at = from;
  }
  return calls === 1 ? found : -1;
}

const DERIVES = ["Clone", "Copy", "Debug", "PartialEq", "Eq", "PartialOrd", "Ord", "Hash", "Default"];

// Macros that a reader takes for the library's, and that stop a program.
const CHECKS = ["assert", "assert_eq", "assert_ne", "panic", "unreachable", "todo", "unimplemented", "prove"];

// `Clone as Debug`, as [what it is, what it is called].
function renamedDerive(line) {
  if (!trimStart(line).startsWith("use ") && !line.includes("pub use ")) return null;
  const parts = line.split(" as ");
  for (let i = 1; i < parts.length; i += 1) {
    const is = /[\p{L}\p{N}_]*$/u.exec(parts[i - 1])[0];
    const called = /^[\p{L}\p{N}_]*/u.exec(parts[i])[0];
    if (is !== called && DERIVES.includes(is) && DERIVES.includes(called)) return [is, called];
  }
  return null;
}

// Whether the body of a macro stops the program in some way that a reader can see.
function stops(name, lines, from) {
  let depth = 0;
  for (let i = from; i < lines.length; i += 1) {
    const line = i === from ? lines[i].slice(lines[i].indexOf(name) + name.length) : lines[i];
    if (["panic", "assert", "abort", "unreachable", "exit("].some((w) => line.includes(w))) return true;
    for (const c of line) depth += ("{([".includes(c) ? 1 : 0) - ("})]".includes(c) ? 1 : 0);
    if ((i > from || line.includes("}")) && depth <= 0) return false;
  }
  return false;
}

// What of Rattle's own list of front-end bugs a line shows, with its place.
function trap(line, lines, at0) {
  const start = line.length - trimStart(line).length;
  const renamed = renamedDerive(line);
  if (renamed) return [start, `\`${renamed[0]}\` is imported as \`${renamed[1]}\`, so a derive of \`${renamed[1]}\` makes a \`${renamed[0]}\`. Rattle runs that without a word.`];
  if (line.includes(" DerefMove for ") && findWord(line, "impl") !== -1) {
    return [start, "Only Rattle's library should implement `DerefMove`. For a pointer to a trait of your own, the compiler leaves out calls of it."];
  }
  for (const word of ["fn", "static", "const", "mod"]) {
    const at = findWord(line, word);
    if (at !== -1 && /^__test_[0-9]/.test(trimStart(line.slice(at + word.length)))) {
      return [start, "A name such as `__test_0` is what the compiler gives a test, so this one can take the place of a real test."];
    }
  }
  for (const of of ["str", "Path"]) {
    const path = `<&${of}>::`;
    const at = line.indexOf(path);
    // After a name or `::` it's an argument, as in `Vec::<&str>::new()`.
    if (at !== -1 && !/[\p{L}\p{N}_:]\s*$/u.test(line.slice(0, at))) {
      return [at, `\`${path}\` runs the method that \`${of}\` has, in place of the one that a trait gives the reference. Name the trait, as in \`<&${of} as Trait>::name\`.`];
    }
  }
  const marked = /^\s*impl dyn ([^{]*?) \+ (?:Send|Sync|Send \+ Sync)\s*\{/u.exec(line);
  if (marked && !marked[1].includes(" + ") && !marked[1].includes(" for ")) {
    return [start, `Rattle takes \`dyn ${marked[1]}\` with and without \`Send\` or \`Sync\` for one type, so a method here can run on one that has neither.`];
  }
  const at = line.indexOf("macro_rules!");
  if (at === -1) return null;
  const name = /^[\p{L}\p{N}_]*/u.exec(trimStart(line.slice(at + 12)))[0];
  return CHECKS.includes(name) && !stops(name, lines, at0) ? [at, `This is another \`${name}!\` than the library's, for all code that it reaches. One that does less makes a check there say nothing.`] : null;
}

// Whether a comment on this line, right above it or right below it says why something is safe.
function saysWhy(lines, at) {
  const has = (l) => {
    let c = l.indexOf("//");
    if (c === -1) c = l.indexOf("/*");
    if (c === -1 && trimStart(l).startsWith("*")) c = 0;
    return c !== -1 && /safety:|# safety/i.test(l.slice(c));
  };
  const isAbove = (l) => ["//", "/*", "*", "#["].some((s) => trimStart(l).startsWith(s));
  if (has(lines[at] ?? "") || (isAbove(lines[at + 1] ?? "") && has(lines[at + 1]))) return true;
  for (let i = at - 1; i >= 0 && isAbove(lines[i]); i -= 1) if (has(lines[i])) return true;
  return false;
}

const LARGE_ARRAY = 2 ** 20;
const SIZES = [["8", 1], ["16", 2], ["32", 4], ["64", 8], ["128", 16], ["size", 8]];

// The place and the bytes of an array on this line that lives on the stack, if it
// is large.
function largeArray(line) {
  const start = findWord(line, "let");
  if (start === -1) return null;
  let from = start;
  for (;;) {
    const open = line.indexOf("[", from);
    if (open === -1) return null;
    from = open + 1;
    // `vec![..]` is on the heap.
    if (line[open - 1] === "!") continue;
    // A pointer to an array is small.
    if (/(\*const|\*mut|&|&mut)\s*$/.test(line.slice(0, open))) continue;
    const semi = line.indexOf(";", from);
    if (semi === -1) continue;
    const close = line.indexOf("]", semi + 1);
    if (close === -1) continue;
    let count = trim(line.slice(semi + 1, close)).replaceAll("_", "");
    if (count.endsWith("usize")) count = count.slice(0, -5);
    if (!/^[0-9]{1,15}$/.test(count)) continue;
    // `[[1, 2]; 3]` has another array in it.
    if (line.slice(from, semi).includes("]")) continue;
    const what = trim(line.slice(from, semi));
    const size = SIZES.find(([e]) => what.endsWith(e) && /[uif]$/.test(what.slice(0, -e.length)))?.[1] ?? 1;
    const bytes = Number(count) * size;
    if (bytes >= LARGE_ARRAY) return [open, bytes];
  }
}

// Whether a function that gives nothing back panics by a line of its own, or is
// named as an assertion.
function isThereToPanic(chars, decl) {
  if (decl.name.startsWith("assert")) return true;
  let depth = 0;
  let end = decl.headerEnd;
  for (; end < chars.length; end += 1) {
    if (chars[end] === "{") depth += 1;
    else if (chars[end] === "}") depth -= 1;
    if (depth <= 0) break;
  }
  return Array.from(chars.slice(decl.headerEnd, end)).join("").includes("panic!");
}

// Whether a line is the last one of a branch.
function isEndOfBranch(lines, at) {
  const indent = (l) => /^[ \t]*/.exec(l)[0].length;
  const isBlank = (l) => trim(l) === "";
  let next = at + 1;
  while (next < lines.length && isBlank(lines[next])) next += 1;
  if (next >= lines.length || !trim(lines[next]).startsWith("}")) return false;
  for (let i = at - 1; i >= 0; i -= 1) if (!isBlank(lines[i]) && indent(lines[i]) < indent(lines[at])) return isBranch(lines[i]);
  return false;
}

// Whether a line opens an `if`, an `else` or an arm of a `match`.
function isBranch(line) {
  const text = trim(line);
  return text.endsWith("{") && (text.startsWith("if ") || text.endsWith("else {") || text.endsWith("=> {") || findWord(text, "else if") !== -1);
}

// What a line says that puts its code under rules other than plain Rattle's.
function otherRules(line) {
  const text = trim(line);
  if (wordsOf(text).join("").startsWith("#![dialect(Rust)]")) {
    return "This module is in the Rust dialect, so overflow and bad indices may panic, and a function may do IO unless a clause says no.";
  }
  const at = findWord(text, "asm");
  const rest = at === -1 ? "" : text.slice(at + 3).trimStart();
  const name = rest.startsWith("fn ") ? firstName(rest.slice(3)) : "";
  return name ? `\`${name}\` is an \`asm fn\`, so what runs is its machine code, and only the contract ties that to the body.` : null;
}

export function firstName(text) {
  let out = "";
  for (const ch of text.trimStart()) {
    if (!isIdentChar(ch)) break;
    out += ch;
  }
  return out;
}

export function closingBrace(chars, open) {
  for (let i = open, depth = 0; i < chars.length; i += 1) {
    if (chars[i] === "{") depth += 1;
    else if (chars[i] === "}" && (depth -= 1) === 0) return i;
  }
  return -1;
}

// Where the keyword starts a line, after its `pub`, as offsets in characters.
export function lineStarts(chars, word) {
  const out = [];
  let from = 0;
  for (const text of chars.join("").split("\n")) {
    const rest = text.trimStart().replace(/^pub\s*(?:\([^)]*\)\s*)?/, "");
    const after = rest.slice(word.length);
    const size = Array.from(text).length;
    if (rest.startsWith(word) && !isIdentChar(Array.from(after)[0] ?? " ")) out.push(from + size - Array.from(after).length);
    from += size + 1;
  }
  return out;
}

// What each struct of a file holds, and which `impl` a place is in. The same as `src/fields.rs`.
function readFields(chars) {
  const structs = new Map();
  const impls = [];
  const next = (at, stops) => {
    for (let i = at; i < chars.length; i += 1) if (stops.includes(chars[i])) return i;
    return -1;
  };
  for (const at of lineStarts(chars, "struct")) {
    const open = next(at, "{;(");
    const end = open !== -1 && chars[open] === "{" ? closingBrace(chars, open) : -1;
    if (end === -1) continue;
    const fields = [];
    for (const part of splitTopLevelCommas(chars.slice(open + 1, end).join(""))) {
      const field = part.slice(part.lastIndexOf("]") + 1);
      if (!field.includes(":")) continue;
      const words = wordsOf(field.slice(0, field.indexOf(":")));
      const name = words.pop();
      if (name && !words.includes("ghost") && Array.from(name).every(isIdentChar)) fields.push(name);
    }
    structs.set(firstName(chars.slice(at, open).join("")), fields);
  }
  for (const at of lineStarts(chars, "impl")) {
    const open = next(at, "{;");
    const end = open === -1 ? -1 : closingBrace(chars, open);
    if (end === -1) continue;
    let header = chars.slice(at, open).join("").trimStart();
    if (header.startsWith("<")) {
      let depth = 0;
      let stop = -1;
      for (let i = 0; i < header.length && stop === -1; i += 1) {
        if (header[i] === "<") depth += 1;
        else if (header[i] === ">") depth -= 1;
        if (depth === 0) stop = i;
      }
      header = stop === -1 ? "" : header.slice(stop + 1);
    }
    const of = findWord(header, "for");
    impls.push([at, end, firstName(of === -1 ? header : header.slice(of + 3))]);
  }
  return { structs, impls };
}

// The fields of `param.new` that no clause names, if the clauses name others and
// never the whole.
function openFields({ structs, impls }, decl, param) {
  let type;
  if (param === "self") {
    type = impls.filter(([a, b]) => a < decl.offset && decl.offset < b).at(-1)?.[2];
  } else {
    for (const p of splitTopLevelCommas(decl.params)) {
      const colon = p.indexOf(":");
      if (colon === -1 || trim(trim(p.slice(0, colon)).replace(/^(mut )+/, "")) !== param) continue;
      const at = findWord(p.slice(colon + 1), "mut");
      if (at !== -1) type = firstName(p.slice(colon + 1).slice(at + 3));
    }
  }
  const fields = structs.get(type);
  if (!fields) return [];
  const named = [];
  for (const { keyword, body } of decl.clauses) {
    if (keyword !== "ensures") continue;
    let from = 0;
    for (;;) {
      const pos = findWord(body.slice(from), param);
      if (pos === -1) break;
      const start = from + pos;
      from = start + param.length;
      if (body[start - 1] === "." || body.startsWith(".old", from)) continue;
      if (!body.startsWith(".new.", from)) return [];
      named.push(firstName(body.slice(from + 5)));
    }
  }
  return named.some((n) => fields.includes(n)) ? fields.filter((f) => !named.includes(f)) : [];
}

// Where a line asks for more memory than there can be, or -1. Such a call never
// returns.
function endlessMemory(line) {
  const out = findWord(line, "out_of_memory");
  // `Err(out_of_memory())` makes a value, so that is a function of their own.
  if (out !== -1 && line.slice(out + 13).trimStart().startsWith("(") && !/(?:Err|Some|Ok)\($/.test(line.slice(0, out)) && !line.slice(0, out).trimEnd().endsWith("fn")) return out;
  for (const name of ["from_elem", "with_capacity", "vec"]) {
    const at = findWord(line, name);
    if (at === -1) continue;
    const open = /^!?\s*[([]/.exec(line.slice(at + name.length));
    if (!open) continue;
    const start = at + name.length + open[0].length;
    let end = start;
    for (let depth = 0; end < line.length; end += 1) {
      if (line[end] === "(" || line[end] === "[") depth += 1;
      else if (line[end] === ")" || line[end] === "]") depth -= 1;
      if (depth < 0) break;
    }
    const cut = end < line.length ? line.slice(start, end).lastIndexOf(name === "vec" ? ";" : ",") : -1;
    const last = cut === -1 ? "" : trim(line.slice(start + cut + 1, end));
    if (last === "!0" || last === "!0usize" || last === "usize::MAX") return at;
  }
  return -1;
}

// Whether a `cfg` holds for every build, for none, or it depends. It has no spaces left.
function cfgTruth(of, depth) {
  if (depth > 8) return null;
  const args = (name) => (of.startsWith(`${name}(`) && of.endsWith(")") ? of.slice(name.length + 1, -1) : null);
  const each = (list) => splitTopLevelCommas(list).filter((part) => part !== "").map((part) => cfgTruth(part, depth + 1));
  const [all, any, not] = [args("all"), args("any"), args("not")];
  if (all !== null) {
    const parts = splitTopLevelCommas(all);
    // Nothing is both a thing and not that thing. The text after a `=` was blanked.
    if (parts.some((p) => p !== "" && !p.includes("=") && parts.includes(`not(${p})`))) return false;
    const found = each(all);
    return found.includes(false) ? false : found.every((t) => t === true) ? true : null;
  }
  if (any !== null) {
    const found = each(any);
    return found.includes(true) ? true : found.every((t) => t === false) ? false : null;
  }
  if (not !== null) {
    const inner = cfgTruth(not, depth + 1);
    return inner === null ? null : !inner;
  }
  return of === "true" ? true : of === "false" ? false : null;
}

// Whether an attribute turns its item off for good, or takes it from elsewhere.
function uncheckedBy(file, clean, raw) {
  const line = clean.replace(/\s/g, "");
  const end = line.indexOf(")]");
  if (line.startsWith("#[cfg(") && end !== -1 && cfgTruth(line.slice(6, end), 0) === false) return "off";
  if (!line.startsWith("#[path=")) return null;
  const path = /"([^"]*)"/.exec(raw)?.[1] ?? "";
  return leaves(file, path) ? "elsewhere" : null;
}

// The text inside each foreign block, as [start, end] offsets.
export function foreignBlocks(chars, raw) {
  const out = [];
  const text = [...raw];
  for (let i = 0; i < chars.length; i += 1) {
    if (chars[i] !== "e" || wordAt(chars, i)?.text !== "extern") continue;
    let at = skipWs(chars, i + 6);
    if (chars[at] !== "{" || text.slice(i, at).join("").includes('"Rattle"')) continue;
    const start = at;
    let depth = 0;
    for (; at < chars.length; at += 1) {
      if (chars[at] === "{") depth += 1;
      else if (chars[at] === "}") depth -= 1;
      if (depth === 0) break;
    }
    out.push([start, at]);
    i = at;
  }
  return out;
}

// Folders with one of these words in their name hold code that is wrong on
// purpose, as a lesson, a benchmark or a check of the checker.
const WRONG_ON_PURPOSE = [
  "unsound", "weak",
  "bad", "broken", "buggy", "cheat", "cheats", "counterexample", "counterexamples", "exercise", "exercises", "exploit", "misleading", "mutant", "mutants",
  "refused", "rejected", "vacuous", "vuln",
  "vulnerable", "wrong",
];

const isWrongOnPurpose = (seg) => seg.split(/[_-]/).some((w) => WRONG_ON_PURPOSE.includes(w));

// Whether a file is only for tests or wrong on purpose, going by the folders
// that it is in, or for an example by its own name too.
const isTestPath = (file) => file.split("/").some((seg, i, all) =>
  ["tests", "test", "fixtures", "testdata"].includes(seg)
  || (i < all.length - 1 && (["negative", "negatives", "negative-control"].includes(seg) || isWrongOnPurpose(seg)))
  || (i === all.length - 1 && all.slice(0, -1).includes("examples") && isWrongOnPurpose(seg.split(".")[0])));

// Whether a path names a lesson or a task that somebody is meant to finish.
const TASKS = ["hole", "holes", "lesson", "lessons", "quiz", "starter", "stub", "stubs", "task", "tasks", "violation", "violations",
  "e2e", "experiment", "experiments", "goal", "goals", "puzzle", "puzzles", "research", "scratch", "tutorial", "tutorials"];
const isTask = (file) => file.replace(/\.[^.]*$/, "").split(/[/_-]/).some((w) => TASKS.includes(w));

// What only counts outside of tests.
const PROMISES = [
  "fnCount", "pubFnCount", "ensuresCount", "totalCount", "unsafeCount", "externCount", "axiomCount", "holeCount", "unprovedTargets",
  "promised", "decided",
];

// What a test path leaves as serious as elsewhere.
const SAME_IN_TESTS = ["RG015", "RG022", "RG023", "RG024", "RG028", "RG029"];

function findAnttHole(line) {
  const probe = line.indexOf("{!");
  if (probe !== -1) return [probe, "{! … !}"];
  const m = /(^|[\s({[,])\?([\p{Alphabetic}\p{N}\p{ID_Continue}_'-]*)(?=$|[\s)}\],;])/u.exec(line);
  if (m) return [m.index + m[1].length, `?${m[2]}`];
  for (const kw of ["sorry", "admit"]) {
    const pos = findWord(line, kw);
    if (pos === -1) continue;
    const before = line.slice(0, pos).trimEnd();
    const after = line.slice(pos + kw.length).trimStart();
    const by = findWord(before, "by");
    const starts = before === "" || before.endsWith("=") || before.endsWith(";") || (by !== -1 && by + 2 === before.length);
    if (starts && (after === "" || after.startsWith(";") || after.startsWith("}"))) return [pos, kw];
  }
  return null;
}

// The body of each equation at the top level of a spec, with its first line.
function specBlocks(lines) {
  const out = [];
  lines.forEach((line, i) => {
    if (trim(line) === "") return;
    if (!isSpace(line[0])) {
      const eq = line.indexOf(" = ");
      out.push([i + 1, eq === -1 ? "" : line.slice(eq + 3), eq !== -1 || line.endsWith(" =")]);
    } else if (out.length && out.at(-1)[2]) out.at(-1)[1] += ` ${trim(line)}`;
  });
  return out;
}

export function trivialDefinitions(lines) {
  const defs = new Map();
  lines.forEach((line, i) => {
    const eq = line.includes(" = ") ? line.indexOf(" = ") : line.endsWith(" =") ? line.length - 2 : -1;
    if (eq === -1 || isSpace(line[0])) return;
    const lhs = line.slice(0, eq);
    // `a =< b = ..` defines an operator.
    const words = wordsOf(lhs);
    const isSign = words.length === 3 && !Array.from(words[1]).some((c) => isIdentChar(c) || "([{⦃_".includes(c));
    const name = isSign ? `◌${words[1]}◌` : words[0];
    if (!name || lhs.includes(" : ")) return;
    let value = line.slice(eq + 2).trim();
    for (let k = i + 1; k < lines.length && (isSpace(lines[k][0]) || lines[k].trim() === ""); k += 1) {
      value += ` ${lines[k].trim()}`;
    }
    const trivial = ["⊤", "Unit", "Unit {0}"].includes(trim(value));
    const def = defs.get(name);
    if (def) def.trivial &&= trivial;
    else defs.set(name, { line: i + 1, trivial });
  });
  return [...defs].filter(([, d]) => d.trivial).map(([name, d]) => [d.line, name]);
}

function bazelSettings(code, name) {
  const out = [];
  let from = 0;
  for (;;) {
    const pos = findWord(code.slice(from), name);
    if (pos === -1) return out;
    const at = from + pos;
    from = at + name.length;
    let value = code.slice(from).trimStart();
    if (!value.startsWith("=") || value.startsWith("==")) continue;
    value = value.slice(1).trimStart();
    let depth = 0;
    let end = 0;
    for (; end < value.length; end += 1) {
      const c = value[end];
      if ("([{".includes(c)) depth += 1;
      else if (")]}".includes(c)) depth -= 1;
      if (depth < 0 || (depth === 0 && (c === "," || c === "\n"))) break;
    }
    out.push([at, value.slice(0, end).trim()]);
  }
}

// Follows a value that is only a name to that name's assignment in this file.
function bazelNames(code) {
  const known = new Map();
  return (value) => {
    if (!value || ["True", "False", "None"].includes(value) || !Array.from(value).every(isIdentChar)) return value;
    if (!known.has(value)) known.set(value, bazelSettings(code, value)[0]?.[1] ?? value);
    return known.get(value);
  };
}

// Whether a value for `proved` is `False`, or something that comes out as it.
function isOff(value) {
  const plain = value.replace(/^[() ]+|[() ]+$/g, "");
  return findWord(value, "False") !== -1 || (findWord(value, "not") !== -1 && !/^\s*in /.test(value.slice(findWord(value, "not") + 3)))
    || ["0", "None", "[]", "{}", '""', "''", "bool(0", "bool("].includes(plain)
    || ((value.includes("==") || value.includes("!=")) && findWord(value, "True") === -1);
}

// The values of a key in quotes, as in `{"proved": False}`, with their places.
function entriesOf(text, key) {
  const out = [];
  for (const quote of ['"', "'"]) {
    const word = `${quote}${key}${quote}`;
    for (let at = text.indexOf(word); at !== -1; at = text.indexOf(word, at + word.length)) {
      const rest = text.slice(at + word.length).trimStart();
      if (rest.startsWith(":")) out.push([at, trim(/^[^,}\n]*/.exec(rest.slice(1))[0])]);
    }
  }
  return out;
}

// The lines of a file, from 0. In a `.bazelrc`, a line goes on after a backslash.
function joined(text, isOptions) {
  const out = [];
  let goesOn = false;
  splitLines(text).forEach((raw, i) => {
    const next = isOptions && raw.endsWith("\\");
    const line = next ? raw.slice(0, -1) : raw;
    // Only the new part, or a file of such lines would take quadratic time.
    if (goesOn && out.length) out.at(-1)[1] += wordsOf(line).map((w) => ` ${w}`).join("");
    else out.push([i, next ? wordsOf(line).join(" ") : line]);
    goesOn = next;
  });
  return out;
}

const isNonemptyList = (value) => value.includes("[") && /["']/.test(value);

// As much of a line as a finding holds. A file can be one line of many megabytes, with
// thousands of findings.
const MAX_SNIPPET = 2000;
const shorten = (text) => (text.length <= MAX_SNIPPET ? text : Array.from(text.slice(0, 2 * MAX_SNIPPET)).slice(0, MAX_SNIPPET).join(""));

function pushFinding(findings, ruleId, file, line, column, snippet, message) {
  const def = RULE_MAP.get(ruleId);
  findings.push({
    ruleId: def.id,
    severity: def.severity,
    category: def.category,
    title: def.title,
    file,
    line,
    column,
    snippet: shorten(trim(snippet)),
    message,
    remediation: def.remediation,
  });
}

function analyzeRt(file, raw, specs, metrics, findings) {
  metrics.rtFiles += 1;
  const rawLines = splitLines(raw);
  metrics.rtLines += rawLines.length;
  const push = (rule, line, column, message) =>
    pushFinding(findings, rule, file, line, column, rawLines[line - 1] ?? "", message);

  rawLines.forEach((text, i) => {
    const trimmed = trim(text);
    if (/^\/\/\s*(requires|ensures)(?![\p{Alphabetic}\p{N}\p{ID_Continue}_]).*\{/su.test(trimmed)) {
      push("RG012", i + 1, 1, "Commented-out contract clause found; verify whether a formal specification was disabled.");
    }
    if (trimmed.includes("rattle-guard:ignore") || trimmed.includes("allow(unverified)")) {
      push("RG012", i + 1, 1, "Explicit audit suppression directive detected.");
    }
  });

  const chars = cleanRt(withMacros(raw));
  const cleanLines = splitLines(chars.join(""));
  const constants = constantNames(chars.join(""));
  const locate = lineIndex(chars);
  const fileIsTotal = cleanLines.some((l) => trim(l).startsWith("#![total]")) || Boolean(specs?.isTotal);
  const decls = parseFns(chars);
  metrics.fnCount += decls.length;
  const fields = readFields(chars);

  for (const clause of findClauses(chars)) {
    const owner = decls.find((d) => d.offset < clause.offset && clause.offset < d.headerEnd);
    const truth = clauseTruth(clause.body, owner);
    const neverReturns = owner?.returnType === "!";
    const [line, column] = locate(clause.offset);
    const { keyword, body } = clause;
    const from = findings.length;
    if (keyword === "ensures" && truth === "true") {
      push("RG001", line, column, `Vacuous postcondition \`ensures { ${body} }\` guarantees nothing about function behavior.`);
    } else if (keyword === "ensures" && !clause.io && specs && alwaysTrue(specs, body)) {
      push("RG001", line, column, `Postcondition \`ensures { ${body} }\` is always true, since \`${alwaysTrue(specs, body)}\` is \`⊤\` whatever it is given.`);
    } else if (keyword === "requires" && truth === "false" && !neverReturns) {
      push("RG002", line, column, `Contradictory precondition \`requires { ${body} }\` makes the function vacuously proved.`);
    } else if (keyword === "panics_only_if" && truth === "true" && !neverReturns && owner?.isShared) {
      // A closure keeps its crate's `#![never_panics]` unless it says this, and a
      // test has to be able to fail. A private function promises nothing.
      push("RG013", line, column, `Vacuous \`panics_only_if { ${body} }\` effectively waives panic freedom.`);
      // It is there to panic, as `assert_eq` is, and gives nothing back.
      if (owner.returnType === null && isThereToPanic(chars, owner)) lower(findings);
    }
    if (findings[from]?.ruleId === "RG001" && (owner ? hasNoEffect(owner) : isClosureClause(chars, clause.offset))) findings[from].severity = "info";
    const counts = clause.io && ["bytes_in", "bytes_out"].find((w) => findWord(body, w) !== -1);
    if (counts) push("RG034", line, column, `\`${counts}\` misses calls such as \`pwrite64\` and a file that is opened again, so this clause may allow more than it seems to.`);
    const later = keyword === "requires" && owner ? asksForLater(owner, body) : undefined;
    if (later !== undefined) {
      push("RG030", line, column, `\`requires { ${body} }\` is about \`${later}.new\`, the value after the call. No caller can promise that, and the proof may assume it.`);
    }
    const again = keyword === "ensures" && owner ? quantifiedAgain(owner, body) : null;
    if (again) {
      const [name, isUsed] = again;
      push("RG021", line, column, `\`(${name} : ..) ×\` means "for some \`${name}\`", so what follows isn't about the parameter \`${name}\`.`);
      // A clause that uses the new one most often means it.
      if (isUsed) lower(findings);
    }
    const sure = misleadingPattern(body) ?? (owner ? variantOfReference(owner, body) : null) ?? disguisedVariable(body);
    const rebound = !sure && owner ? reboundName(owner, body) : null;
    const pattern = sure ?? rebound?.[0] ?? wrongConstructor(body)?.wrong;
    // An arm that uses the name that its pattern binds most often means that one.
    if (pattern && !rebound?.[1]) {
      push("RG021", line, column, `In a pattern, \`${pattern}\` binds a new variable and matches any value, so this clause may say less than it seems to.`);
    } else {
      const [name, isUsed] = constantInPattern(constants, body) ?? [];
      if (name !== undefined) {
        push("RG021", line, column, `In a pattern, \`${name}\` isn't the constant of that name. It binds a new variable and matches any value, so this clause may say less than it seems to.`);
        if (isUsed) lower(findings);
      }
    }
  }

  cleanLines.forEach((line, i) => {
    const unsafeCol = findWord(line, "unsafe");
    if (unsafeCol !== -1) {
      metrics.unsafeCount += 1;
      const hasReason = saysWhy(rawLines, i);
      push("RG008", i + 1, unsafeCol + 1, hasReason
        ? "Uses `unsafe`, with a reason in a comment. Nothing checks that reason, so read it."
        : "Uses `unsafe`, and no `SAFETY:` comment says why it is fine. Somebody has to check it against the memory model.");
      if (hasReason) lower(findings);
    }
    const extCol = findWord(line, "extern");
    if (extCol !== -1) {
      const after = cleanLines.slice(i, i + 3).join(" ").slice(extCol + "extern".length);
      // Rattle proves the body of an `extern "Rattle"` function elsewhere.
      const isEmpty = /^\s*\{\s*\}/.test(after);
      if (after.trimStart().startsWith("{") && !isEmpty && !(rawLines[i] ?? "").includes('extern "Rattle"')) {
        metrics.externCount += 1;
        push("RG004", i + 1, extCol + 1, "Foreign `extern` boundary detected; its contract becomes an unverified axiom and downgrades verification to MIR.");
      }
    }
    const todo = line.indexOf("todo!");
    const stub = todo !== -1 ? todo : line.indexOf("unimplemented!");
    if (stub !== -1) {
      metrics.holeCount += 1;
      push("RG006", i + 1, stub + 1, "Unfinished implementation macro (`todo!` / `unimplemented!`) leaves a runtime panic or proof hole.");
    }
  });

  const promises = decls.some((d) => d.has("ensures"));
  let before = "";
  cleanLines.forEach((line, i) => {
    const what = otherRules(line);
    // The dialect only matters to a reader where something is promised.
    if (what && (promises || !what.startsWith("This module"))) push("RG042", i + 1, 1, what);
    const inBranch = isBranch(before);
    if (trim(line) !== "") before = line;
    const endless = endlessMemory(line);
    const guard = line.split("out_of_memory", 1)[0];
    if (endless !== -1) push("RG032", i + 1, endless + 1, "If this runs, it asks for more memory than there can be and never returns. The contract then holds, whatever the answer should have been.");
    // A guard on a counter that can't get that far is no trick, and giving up in
    // one branch is often meant.
    // Where nothing is promised, this makes no contract true. A `!` is a promise.
    const here = endless === -1 ? undefined : decls.findLast((d) => locate(d.offset)[0] <= i + 1);
    const isFree = here !== undefined && !here.clauses.length && here.returnType !== "!";
    const isGuard = guard !== line && /checked_(add|mul)\(/.test(guard) && findWord(guard, "else") !== -1 && !/MAX|!0/.test(line);
    const givesUp = endless !== -1 && (inBranch || line.includes("=> ") || isEndOfBranch(cleanLines, i));
    if (endless !== -1 && (isGuard || ((givesUp || isFree) && line.includes("out_of_memory")))) {
      findings.at(-1).severity = "low";
    }
    const known = trap(line, cleanLines, i);
    if (known) push("RG054", i + 1, Array.from(line.slice(0, known[0])).length + 1, known[1]);
    const large = largeArray(line);
    if (large) {
      push("RG053", i + 1, Array.from(line.slice(0, large[0])).length + 1, `This array takes ${Math.floor(large[1] / 2 ** 20)} MiB of the stack, and a proof allows a program to stop when that runs out.`);
      if (large[1] < 8 * 2 ** 20) findings.at(-1).severity = "low";
    }
    const unchecked = uncheckedBy(file, line, rawLines[i] ?? "");
    if (unchecked === "off") push("RG037", i + 1, 1, "This `cfg` is never true, so nothing checks or proves the item under it.");
    if (unchecked === "elsewhere") push("RG037", i + 1, 1, "This module is a file outside of the folder of this scan, which doesn't read it.");
  });

  for (const t of tricks(chars, decls, fileIsTotal)) {
    const [line, column] = locate(t.at);
    if (t.rule === "RG001" && findings.some((f) => f.ruleId === "RG001" && f.file === file && f.line === line)) continue;
    push(t.rule, line, column, t.message);
    if (t.severity) findings.at(-1).severity = t.severity;
  }

  const foreign = foreignBlocks(chars, raw);
  for (const decl of decls) {
    const [line, column] = locate(decl.offset);
    const deep = deepRecursion(chars, decl);
    if (deep !== -1) {
      push("RG053", line, column, `\`${decl.name}\` calls itself once for each step of its input, on line ${locate(deep)[0]}. A large input can use up the stack, and a proof allows a program to stop there.`);
      findings.at(-1).severity = "low";
    }
    if (decl.isConst && decl.isShared && decl.has("requires")) {
      push("RG033", line, column, `\`${decl.name}\` is a \`const fn\`, so its \`requires\` doesn't bind a constant that calls it.`);
    }
    if (!foreign.some(([a, b]) => a < decl.offset && decl.offset < b)) continue;
    const isStarred = decl.clauses.some((c) => chars[c.offset + c.keyword.length] === "*");
    const params = withoutFunctions(decl.params);
    if (params.includes("*mut ") || params.includes("*const ")) {
      if (!isStarred && (decl.isSafe || decl.clauses.length > 0)) push("RG036", line, column, `Foreign function \`${decl.name}\` takes a raw pointer and has no starred clause, so Rattle assumes that it touches nothing there.`);
      else {
        const loose = looseLength(decl);
        if (loose) {
          push("RG036", line, column, `Foreign function \`${decl.name}\` has a contract about \`${loose[0]}\` that never mentions \`${loose[1]}\`, so nothing says how far it may go.`);
          findings.at(-1).severity = "medium";
        }
      }
    } else if (decl.isSafe && decl.clauses.length === 0) {
      push("RG036", line, column, `Foreign function \`${decl.name}\` is \`safe\` with no contract, so Rattle assumes that any call to it is safe.`);
      // With numbers and references alone, that is mostly true.
      findings.at(-1).severity = "low";
    }
  }

  for (const decl of decls) {
    const [line, column] = locate(decl.offset);
    const hasContract = decl.has("ensures") || decl.has("spec");
    if (!decl.isPub) {
      if (decl.name === "main" && !hasContract && !decl.has("always") && !isTestPath(file)) {
        push("RG009", line, column, "`main` has no `ensures`, `always` or `spec`, so a verified build promises nothing about what this program does.");
      }
      continue;
    }

    metrics.pubFnCount += 1;
    if (decl.isTotal || (fileIsTotal && !decl.isPartial && !specIsPartial(decl))) metrics.totalCount += 1;
    else push("RG010", line, column, `Public function \`${decl.name}\` omits \`#[total]\`; termination and panic freedom are not guaranteed.`);

    if (!hasContract) {
      push("RG009", line, column, `Public function \`${decl.name}\` omits an \`ensures { ... }\` postcondition contract.`);
      continue;
    }
    metrics.ensuresCount += 1;
    if (decl.has("spec")) continue;
    // This says that it does none.
    const isSilent = decl.clauses.some((c) => c.io && c.keyword === "ensures" && normalizeWs(c.body) === "io.new ≡ io.old");
    if ((decl.isUnconfined || decl.clauses.some((c) => c.io)) && !isSilent && !decl.has("always") && decl.returnType !== "!") {
      // A claim about `io.new` covers every call that it made, but only once it has returned.
      const isLimitedAfter = decl.clauses.some((c) => c.io && c.keyword === "ensures" && c.body.includes("io.new") && clauseTruth(c.body, decl) !== "true");
      push("RG026", line, column, isLimitedAfter && decl.isUnconfined
        ? `Public function \`${decl.name}\` limits its IO only in \`ensures io\`, which counts once it has returned. It is \`#[unconfined]\`, so until then it may do any IO, and exit.`
        : isLimitedAfter
        ? `Public function \`${decl.name}\` limits its IO only in \`ensures io\`, which counts once it has returned. With no \`always io\`, nothing limits a call that never returns.`
        : `Public function \`${decl.name}\` may do IO and has no \`always io\` or limit, so its contract allows any IO.`);
      if (isLimitedAfter && !decl.isUnconfined) lower(findings);
    }
    if (decl.returnType === "!") continue;
    const ensures = decl.clauses.filter((c) => c.keyword === "ensures");
    const silent = mutParams(decl).filter((p) => !ensures.some((c) => mentionsNew(c.body, p)));
    if (silent.length > 0) {
      push("RG025", line, column, `Public function \`${decl.name}\` can change \`${silent.join("`, `")}\`, but no \`ensures\` says what \`${silent[0]}.new\` is.`);
    }
    for (const param of mutParams(decl)) {
      const open = openFields(fields, decl, param);
      if (open.length === 0) continue;
      const more = open.length > 4 ? ` and ${open.length - 4} more` : "";
      push("RG044", line, column, `The contract of \`${decl.name}\` says what some fields of \`${param}\` are after the call, but not \`${open.slice(0, 4).join("`, `")}\`${more}.`);
    }
    const opaque = opaqueEquality(decl);
    if (opaque) {
      if (opaque[0] === "MaybeUninit") push("RG027", line, column, `\`result ≡ ${opaque[1]}\` compares two \`MaybeUninit\`s. Any two that a clause sees as \`None\` are equal, whatever bytes they hold, so \`${decl.name}\` may return another one.`);
      else push("RG027", line, column, `\`result ≡ ${opaque[1]}\` compares two \`${opaque[0]}\`s, and a clause sees nothing inside one, so \`${decl.name}\` may return any \`${opaque[0]}\`.`);
    }
    if (decl.returnType === null) continue;

    const vars = unsignedVars(decl);
    const solid = decl.clauses.filter((c) => c.keyword === "ensures" && clauseTruth(c.body, decl) !== "true");
    if (solid.length === 0) continue;
    // `ensures*` describes memory, and can say more than its text shows.
    const isPlain = !solid.some((c) => chars[c.offset + "ensures".length] === "*");
    if (decl.returnType !== "()" && isPlain && !decl.hasMutParam && !solid.some((c) => findWord(c.body, "result") !== -1 || trim(c.body).startsWith("|"))) {
      const [l, c] = locate(solid[0].offset);
      const isAllIo = solid.every((clause) => clause.io);
      push("RG014", l, c, isAllIo
        ? `The contract of \`${decl.name}\` is about its IO only, so nothing says what the \`${decl.returnType}\` that it returns means.`
        : `Public function \`${decl.name}\` returns \`${decl.returnType}\`, but its \`ensures\` contract never references \`result\`.`);
      if (isAllIo) lower(findings);
    }
    const ret = unsignedTypeMax(decl.returnType);
    if (decl.returnType !== "()" && decl.returnType !== "bool" && !ret && isPlain && ignoresInput(decl, solid)) {
      const [l, c] = locate(solid[0].offset);
      push("RG031", l, c, `The contract of \`${decl.name}\` describes \`result\` without a word about its input, so an answer that ignores the input can pass.`);
    }
    if (!ret) continue;
    const isRedundant = (clause) => isRedundantUnsignedBound(clause.body, "result", ret.max);
    const hasMore = solid.some((c) => !isRedundant(c) && findWord(c.body, "result") !== -1);
    for (const clause of solid) {
      if (isRedundant(clause)) {
        const [l, c] = locate(clause.offset);
        push("RG016", l, c, `Postcondition \`ensures { ${clause.body} }\` only states bounds already guaranteed by unsigned return type.`);
        // Another clause says what the answer is.
        if (hasMore) lower(findings);
      }
    }
  }
}

function analyzeAntt(file, raw, specs, metrics, findings) {
  const rawLines = splitLines(raw);
  const isSpec = file.split("/").includes("specs");
  metrics[isSpec ? "anttSpecFiles" : "anttProofFiles"] += 1;
  metrics[isSpec ? "anttSpecLines" : "anttProofLines"] += rawLines.length;

  const cleanLines = splitLines(cleanAntt(raw).join(""));
  const limits = (isSpec && file.endsWith("/Allows.antt")) || file === "Allows.antt";
  cleanLines.forEach((line, i) => {
    const entry = limits && trim(line).startsWith("(") ? trim(rawLines[i] ?? "") : "";
    if (entry.startsWith('("main",') && !trim(entry.slice(8)).startsWith("unrestricted")) {
      const indent = Array.from(rawLines[i]).findIndex((c) => !isSpace(c));
      pushFinding(findings, "RG039", file, i + 1, indent + 1, rawLines[i], "This entry doesn't limit `main`, so the program may make other calls too.");
    }
    const first = wordsOf(line).find((w) => w !== "pub");
    if (first === "axiom" || first === "postulate") {
      metrics.axiomCount += 1;
      pushFinding(findings, "RG005", file, i + 1, findWord(line, first) + 1, rawLines[i] ?? "",
        `AnTT file introduces an unproved \`${first}\` declaration into the TCB.`);
    }
    const hole = findAnttHole(line);
    if (hole) {
      metrics.holeCount += 1;
      pushFinding(findings, "RG006", file, i + 1, hole[0] + 1, rawLines[i] ?? "",
        `Incomplete AnTT proof hole (\`${hole[1]}\`) detected.`);
    }
  });

  if (isSpec) {
    for (const [line, body] of specBlocks(cleanLines)) {
      // An uppercase name may be a constructor here, unless `src/` has it as a
      // constant.
      const isWrong = (found) => {
        const name = found.split(" ").at(-1);
        return !/^[A-Z]/.test(name) || Boolean(specs?.constants.has(name));
      };
      const other = disguisedVariable(body);
      const pattern = clausePatterns(body).map(([, p]) => misleadingPattern(p)).find((p) => p && isWrong(p)) ?? (other?.includes("◌") ? null : other);
      if (pattern) {
        pushFinding(findings, "RG021", file, line, 1, rawLines[line - 1] ?? "",
          `In a pattern, \`${pattern}\` binds a new variable and matches any value, so this definition may say less than it seems to.`);
      }
    }
    for (const [line, name] of trivialDefinitions(cleanLines)) {
      // As a default for another definition, it says nothing by itself.
      // One that is named `Any` says so to its reader, and so does a case with no limits.
      if (/^[Aa]ny(thing|where)?(?![a-z])/.test(name) || isOneCase(cleanLines, name) || (specs && isOnlyPassed(specs, name))) continue;
      pushFinding(findings, "RG020", file, line, 1, rawLines[line - 1] ?? "",
        `Spec \`${name}\` is always \`⊤\`, so a contract that cites it says nothing.`);
      // No contract does today.
      if (specs && !isInAClause(specs, name)) lower(findings);
    }
  }
}

// Whether `Fits_reshape` stands beside a `Fits_split` that does say something.
function isOneCase(lines, name) {
  const familyOf = (n) => (n.includes("_") ? n.slice(0, n.lastIndexOf("_")) : null);
  const family = familyOf(name);
  return family !== null && lines.some((l) => {
    const at = l.indexOf(" = ");
    if (at === -1 || l.slice(0, at).includes(" : ")) return false;
    const other = l.slice(0, at).split(/\s+/).filter(Boolean)[0] ?? "";
    return other !== name && familyOf(other) === family && !["⊤", "Unit", "Unit {0}"].includes(trim(l.slice(at + 3)));
  });
}

// Arguments that two builds of one program may differ in.
const FREE = ["name", "proved", "o3", "visibility", "tags", "testonly", "size", "timeout", "whole_program", "unproved_tests"];
const namesATest = (name) => name.split(/[^A-Za-z0-9]/).some((word) => word === "test" || word === "tests");

const FOR_SHOW = [
  "trial", "trials",
  "bench", "benches", "benchmark", "benchmarks", "corpus", "demo", "demos", "example", "examples", "experiment", "experimental",
  "experiments", "fixture", "fixtures", "fuzz", "harness", "interop", "parity", "probe", "probes", "smoke",
];
// Whether the comment right above a target says that it is for tests.
function isSaidForTests(lines, first) {
  for (let i = Math.min(first - 1, lines.length) - 1; i >= 0 && lines[i].startsWith("#"); i -= 1) {
    if (["test", "tests", "benchmark", "benchmarks"].some((w) => findWord(lines[i], w) !== -1)) return true;
  }
  return false;
}
const isShowName = (name) => name.split(/[_-]/).some((w) => FOR_SHOW.includes(w));
const isForShow = (file) => file.split("/").slice(0, -1).some(isShowName);

// Every call with a `name`: which are only for tests, and what each is made of.
// The same as `src/bazel.rs`.
function bazelTargets(raw) {
  const text = Array.from(cleanBazel(raw, false));
  const code = Array.from(cleanBazel(raw, true));
  const open = [];
  const out = [];
  let line = 1;
  code.forEach((c, i) => {
    if (c === "\n") line += 1;
    else if ("([{".includes(c)) open.push([c, i, line]);
    else if (")]}".includes(c) && open.length) {
      const [opener, start, first] = open.pop();
      let from = start;
      while (from > 0 && (isIdentChar(code[from - 1]) || code[from - 1] === ".")) from -= 1;
      if (opener !== "(" || from === start) return;
      const target = bazelTarget(code.slice(from, start).join(""), code, text, start + 1, i);
      if (target) out.push({ ...target, first, last: line });
    }
  });
  out.sort((a, b) => a.first - b.first || a.last - b.last);
  // The innermost one on each line: the shortest is painted last, and of two
  // alike the first.
  const onLine = new Array(line + 2);
  const order = out.map((t, i) => [t.last - t.first, i]).sort((a, b) => b[0] - a[0] || b[1] - a[1]);
  for (const [, i] of order) onLine.fill(out[i], out[i].first, out[i].last + 1);
  const proved = new Map();
  for (const t of out) if (!t.isUnproved && !t.isTest && !proved.has(t.same)) proved.set(t.same, t);
  return { at: (n) => onLine[n], proved, checked: new Set(out.map((t) => t.checks)) };
}

function bazelTarget(rule, code, text, from, to) {
  const same = [];
  let name;
  let checks;
  const isTheorem = rule.split(".").pop() === "theorem_test";
  let isTest = /_tests?$/.test(rule.split(".").pop());
  let isUnproved = false;
  let depth = 0;
  let start = from;
  for (let i = from; i <= to; i += 1) {
    if ("([{".includes(code[i])) depth += 1;
    else if (")]}".includes(code[i]) && i < to) depth -= 1;
    if (i < to && (code[i] !== "," || depth > 0)) continue;
    const plain = text.slice(start, i).join("");
    start = i + 1;
    const eq = plain.indexOf("=");
    if (eq === -1) continue;
    const key = trim(plain.slice(0, eq));
    const value = trim(plain.slice(eq + 1));
    if (key === "name") {
      name = value.replace(/^["']+|["']+$/g, "");
      isTest ||= name !== value && namesATest(name);
    } else if (key === "root") isTest ||= isTestPath(value.replace(/^["']+|["']+$/g, ""));
    else if (key === "crate") {
      const of = value.replace(/^["']+|["']+$/g, "");
      checks = isTheorem && of.startsWith(":") ? of.slice(1) : undefined;
    } else if (key === "testonly") isTest ||= value === "True" || value === "1";
    else if (key === "proved") isUnproved = value === "False";
    if (!FREE.includes(key)) same.push(`${key}=${normalizeWs(value).replaceAll(" ", "")}`);
  }
  return name === undefined ? null : { name, isProgram: rule.endsWith("_binary"), isTest, isUnproved, checks, same: [rule, ...same.sort()].join("\n") };
}

// Gives the line of an offset in this text.
function linesOf(code) {
  const breaks = [];
  for (let at = code.indexOf("\n"); at !== -1; at = code.indexOf("\n", at + 1)) breaks.push(at);
  return (at) => {
    let [low, high] = [0, breaks.length];
    while (low < high) {
      const middle = (low + high) >> 1;
      if (breaks[middle] < at) low = middle + 1;
      else high = middle;
    }
    return low + 1;
  };
}

// What `supply.js` reads these files with.
export const TOOLS = { bazelNames, bazelSettings, cleanBazel, findWord, linesOf, splitLines, trim, wordsOf };

const setupFinding = (findings, file, rawLines) => (rule, line, message, severity) => {
  // The same thing said twice of one line helps nobody.
  const last = findings.at(-1);
  if (last?.ruleId === rule && last.file === file && last.line === line && last.message === message) return;
  pushFinding(findings, rule, file, line, 1, rawLines[line - 1] ?? "", message);
  if (severity) findings.at(-1).severity = severity;
};

function analyzeBazel(file, raw, metrics, findings) {
  metrics.bazelFiles += 1;
  const targets = bazelTargets(raw);
  const begin = findings.length;
  const isForTests = (line) => isTestPath(file) || Boolean(targets.at(line)?.isTest);
  const rawLines = splitLines(raw);
  const code = cleanBazel(raw, true);
  const resolve = bazelNames(code);
  const lineOf = linesOf(code);
  if (file.endsWith(".bazelrc")) checkOptions(file, raw, TOOLS, setupFinding(findings, file, rawLines));
  else for (const [rule, line, level, message] of build(raw, TOOLS)) {
    pushFinding(findings, rule, file, line, 1, rawLines[line - 1] ?? "", message);
    if (level) findings.at(-1).severity = level;
  }
  const push = (rule, line, message) =>
    pushFinding(findings, rule, file, line, 1, rawLines[line - 1] ?? "", message);

  const settings = bazelSettings(code, "proved");
  // The same with what is in quotes, to see what a `select` has by default.
  const quoted = bazelSettings(cleanBazel(raw, false), "proved");
  const byChoice = [];
  const unproved = [];
  settings.forEach(([at, value], i) => {
    if (!isOff(resolve(value))) return;
    const line = lineOf(at);
    if (quoted.length === settings.length && /^\s*select\([^]*?\/\/conditions:default["' :]*True/.test(quoted[i][1])) byChoice.push(line);
    unproved.push(line);
  });
  // `**{"proved": False}`
  const withText = cleanBazel(raw, false);
  for (const [at, value] of entriesOf(withText, "proved")) {
    const line = splitLines(withText.slice(0, at + 1)).length;
    if (isOff(value) && !unproved.includes(line)) unproved.push(line);
  }
  joined(withText, file.endsWith(".bazelrc")).forEach(([i, line]) => {
    const flag = line.includes("--output_groups=code") || line.includes("--output_groups code") || /--unproved(?![-_])/.test(line);
    if (flag && !unproved.includes(i + 1)) unproved.push(i + 1);
  });
  for (const line of unproved) {
    const target = targets.at(line);
    const same = target && targets.proved.get(target.same);
    const twin = same && same.name !== target.name ? same : undefined;
    if (isForTests(line)) {
      push("RG012", line, "Test target disables proof checking (`proved = False`); verify production targets remain proved.");
    } else if (twin) {
      push("RG012", line, `\`${target.name}\` is built without its proofs, and \`${twin.name}\` is the same target with them.`);
    } else if (byChoice.includes(line)) {
      push("RG012", line, `${target ? `\`${target.name}\`` : "This target"} is built without its proofs only under a setting, and with them by default.`);
    } else if (target?.isProgram && (isForShow(file) || isShowName(target.name))) {
      push("RG012", line, `\`${target.name}\` only shows or tries something, going by its name, and is built without its proofs.`);
    } else {
      metrics.unprovedTargets += 1;
      const what = target ? `Bazel target \`${target.name}\`` : "Bazel target or flag";
      push("RG003", line, `${what} disables formal proof checking (\`proved = False\` / \`--unproved\`).`);
      // A comment can say anything, so this stays in the report.
      if (target?.isProgram && isSaidForTests(rawLines, target.first)) findings.at(-1).severity = "low";
    }
  }

  for (const [at, value] of bazelSettings(code, "unproved")) {
    const given = resolve(value);
    // `unproved = LIST`, where another file has the list.
    if (given !== "" && given !== "None" && Array.from(given).every(isIdentChar) && !file.endsWith(".bzl")) {
      push("RG019", lineOf(at), `What isn't proved here is up to \`${given}\`, which another file has.`);
      findings.at(-1).severity = "low";
      continue;
    }
    if (!isNonemptyList(given)) continue;
    if (isForTests(lineOf(at))) {
      push("RG012", lineOf(at), "Test target leaves some modules unproved (`unproved = [...]`).");
    } else {
      metrics.unprovedTargets += 1;
      push("RG019", lineOf(at), "Library lists modules that aren't proved (`unproved = [...]`), so their contracts are only claims.");
    }
  }

  for (const [at, value] of bazelSettings(code, "axioms")) {
    if (isNonemptyList(resolve(value))) {
      metrics.axiomCount += 1;
      push("RG005", lineOf(at), "Bazel target opts into non-empty proof axioms (`axioms = [...]`).");
    }
  }

  for (const [at, value] of bazelSettings(code, "proves_on_build")) {
    if (findWord(resolve(value), "False") !== -1) {
      push("RG035", lineOf(at), "A build of this target doesn't check its proofs (`proves_on_build = False`). Only a `theorem_test` or a verdict does.");
    }
  }
  // In a `.bazelrc`, where it holds for every build.
  splitLines(cleanBazel(raw, false)).forEach((line, i) => {
    if (wordsOf(line).map((w) => w.replace(/^["']+|["']+$/g, "")).some((w) => w.includes("run_validations") && proofsOff(w, ""))) {
      push("RG035", i + 1, "This skips Bazel's validations, and those are what checks the proofs, so a build can pass without them.");
    }
  });
  for (const [at, value] of bazelSettings(code, "unproved_tests")) {
    if (isNonemptyList(resolve(value))) {
      push("RG035", lineOf(at), "This target leaves some tests unproved (`unproved_tests = [...]`).");
    }
  }

  splitLines(code).forEach((line, i) => {
    const isShown = isForShow(file) || isShowName(targets.at(i + 1)?.name ?? "");
    if (!isShown && !isForTests(i + 1) && /^\s*rattle_join\s*\(/.test(line)) {
      push("RG035", i + 1, "`rattle_join` checks no proof, so what it builds has no guarantee.");
    }
    if (line.includes("prechecked_proofs")) {
      push("RG011", i + 1, "Build rule consumes `prechecked_proofs`, trusting external proof generation artifacts.");
    }
  });
  // What a test takes on trust, nothing else does. And a `theorem_test` beside a
  // target checks what its build leaves out.
  for (const f of findings.slice(begin)) {
    if (f.ruleId !== "RG005" && f.ruleId !== "RG035") continue;
    const target = f.message.includes("`proves_on_build") ? targets.at(f.line) : undefined;
    // `unproved_tests` leaves out tests alone, and a test that fails has to panic.
    const isMinor = f.message.includes("`unproved_tests") || (target && targets.checked.has(target.name));
    if (isMinor || isForTests(f.line)) f.severity = "info";
  }
}

function analyzeVerdictAxioms(file, raw, metrics, findings) {
  metrics.verdictAxiomFiles += 1;
  const lines = splitLines(raw);
  // Rattle writes `axiom path::name, of the symbol ..` and the contract below it.
  // A list with a name on each line has no such word.
  const isTold = lines.some((line) => line.startsWith("axiom "));
  for (let i = 0; i < lines.length; i += 1) {
    let trimmed = trim(lines[i]);
    if (!trimmed || trimmed.startsWith("#") || trimmed.startsWith("//")) continue;
    if (lines[i].startsWith("axiom ")) trimmed = trim(lines[i].slice(6).split(",")[0]);
    else if (isTold) continue;
    metrics.axiomCount += 1;
    pushFinding(
      findings,
      "RG007",
      file,
      i + 1,
      1,
      lines[i],
      `Active axiom recorded in verdict artifact: \`${trimmed}\`.`
    );
  }
}

// A project's own C files are read only for how they declare what its Rattle code calls.
export const isC = (path) => path.endsWith(".h") || path.endsWith(".c");

const IGNORED = ".bazelignore";

export function isScannablePath(path) {
  const norm = path.replace(/\\/g, "/");
  const name = norm.split("/").pop() || "";
  if (norm.split("/").some((s) => [".git", "node_modules", ".cargo", "__pycache__"].includes(s))) {
    return false;
  }
  return (
    name.endsWith(".rt") ||
    name.endsWith(".antt") ||
    name === "BUILD.bazel" ||
    name === "BUILD" ||
    name.endsWith(".bzl") ||
    name.endsWith(".bazelrc") ||
    name.endsWith(".verdict.axioms") ||
    isC(name) ||
    norm === IGNORED ||
    setupKind(norm) !== ""
  );
}

// As the command line sorts them, whatever the language of the browser.
const inOrder = (a, b) => (a < b ? -1 : a > b ? 1 : 0);

// The parts of `rattle-guard.toml` that change a scan. Throws where the command
// line would stop.
export function readSettings(text) {
  const settings = { ignore: [], disableRules: [], ownRules: 0 };
  let inRule = false;
  text.split("\n").forEach((raw, i) => {
    let quote = "";
    let line = "";
    for (const c of raw) {
      if (quote ? c === quote : c === '"' || c === "'") quote = quote ? "" : c;
      if (c === "#" && !quote) break;
      line += c;
    }
    line = line.trim();
    // Rules of a project's own don't change its score, and only the command line has them.
    if (line.replaceAll(" ", "") === "[[rule]]") {
      settings.ownRules += 1;
      inRule = true;
      return;
    }
    if (!line) return;
    if (line.startsWith("[") && line.endsWith("]")) {
      inRule = false;
      return;
    }
    const fail = (why) => { throw new Error(`line ${i + 1}: ${why}`); };
    const at = line.indexOf("=");
    if (at < 0) fail("expected `key = value`");
    const key = line.slice(0, at).trim();
    const value = line.slice(at + 1).trim();
    if (inRule) return;
    if (["min_score", "min_covered", "fail_on"].includes(key)) return;
    if (key !== "ignore" && key !== "disable_rules") fail(`unknown config key '${key}'`);
    if (!value.startsWith("[") || !value.endsWith("]")) fail(`expected array [...], got '${value}'`);
    const items = value.slice(1, -1).split(",").map((s) => s.trim()).filter(Boolean).map((s) =>
      /^("[^]*"|'[^]*')$/.test(s) ? s.slice(1, -1) : fail(`expected quoted string, got '${s}'`));
    if (key === "ignore") settings.ignore = items;
    else settings.disableRules = items.map((s) => s.toUpperCase());
  });
  return settings;
}

export const isLeftOut = (settings, path) =>
  settings.ignore.some((prefix) => {
    const at = prefix.replace(/\/+$/, "").replace(/\\/g, "/").replace(/^(\.\/)+/, "");
    return at !== "" && (path === at || path.startsWith(`${at}/`));
  });

// Whether a file that ends in `.rt` is Lean or a web template, going by how it starts. No Rattle
// file can start like this, since it wouldn't compile, so none can hide here.
const isForeign = (raw) =>
  /^[ \t\r\n]*(\/-|--|@\[|<[A-Za-z!?]|(abbrev|axiom|def|import|inductive|instance|lemma|namespace|noncomputable|open|private|section|set_option|structure|theorem|universe|variable)[ \r\n])/.test(raw);

// Whether each `main` of a crate says itself which calls the program may make. Then an entry for
// it in the table is only a second copy.
function limitsMain(files, home) {
  const mains = files
    .filter(([file, text]) => file.endsWith(".rt") && crateOf(file) === home && !isTestPath(file) && text.includes("fn main"))
    .flatMap(([, text]) => parseFns(cleanRt(text)).filter((d) => d.name === "main"));
  return mains.length > 0 && mains.every((main) =>
    main.clauses.some((c) => (c.keyword === "always" ? c.io && c.body.includes("io.log") : c.keyword === "spec" && c.body.includes("limited_to"))));
}

export function auditFiles(filesMap, targetLabel = "sandbox", settings = readSettings("")) {
  const metrics = {
    rtFiles: 0,
    rtLines: 0,
    anttSpecFiles: 0,
    anttSpecLines: 0,
    anttProofFiles: 0,
    anttProofLines: 0,
    bazelFiles: 0,
    verdictAxiomFiles: 0,
    foreignFiles: 0,
    fnCount: 0,
    pubFnCount: 0,
    ensuresCount: 0,
    totalCount: 0,
    unsafeCount: 0,
    externCount: 0,
    axiomCount: 0,
    holeCount: 0,
    unprovedTargets: 0,
    promised: 0,
    decided: 0,
  };
  let findings = [];

  const specs = readSpecs(Object.fromEntries(Object.entries(filesMap).map(([path, text]) => [path.replace(/\\/g, "/"), text])));
  const entries = Object.entries(filesMap).sort(([a], [b]) => inOrder(a, b));
  for (const [rawPath, content] of entries) {
    const file = rawPath.replace(/\\/g, "/");
    // JavaScript and Rust differ on whether these two are white space.
    const text = content.replace(/\u0085/g, "\u2000").replace(/^\ufeff/, " ").replace(/\ufeff/g, "\u200b");
    const name = file.split("/").pop() || "";
    if (name.endsWith(".rt") && isForeign(text)) {
      metrics.foreignFiles += 1;
      continue;
    }
    const begin = findings.length;
    const before = { ...metrics };
    if (name.endsWith(".rt")) {
      analyzeRt(file, text, specs.get(crateOf(file)), metrics, findings);
      const intent = checkIntent(text, specs.get(crateOf(file)), findings.slice(begin));
      metrics.promised += intent.promised;
      metrics.decided += intent.decided;
      const say = setupFinding(findings, file, splitLines(text));
      for (const [rule, line, message, isMinor] of intent.found) say(rule, line, message, isMinor ? "low" : undefined);
      checkHiddenText("rt", file, content, findings);
      checkUnread("rt", file, content, findings);
    } else if (name.endsWith(".antt")) {
      analyzeAntt(file, text, specs.get(crateOf(file)), metrics, findings);
      checkHiddenText("antt", file, content, findings);
      checkUnread("antt", file, content, findings);
    } else if (
      name === "BUILD.bazel" ||
      name === "BUILD" ||
      name.endsWith(".bzl") ||
      name.endsWith(".bazelrc")
    ) {
      analyzeBazel(file, text, metrics, findings);
      checkHiddenText("bazel", file, content, findings);
      checkUnread("bazel", file, content, findings);
    } else if (name.endsWith(".verdict.axioms")) {
      analyzeVerdictAxioms(file, text, metrics, findings);
    } else if (setupKind(file)) {
      checkSetup(file, text, TOOLS, metrics, setupFinding(findings, file, splitLines(text)));
      if (setupKind(file) === "module") {
        checkHiddenText("bazel", file, content, findings);
        checkUnread("bazel", file, content, findings);
      }
    }
    // A script can have such text to test itself with.
    if (!name.endsWith(".verdict.axioms") && (!setupKind(file) || setupKind(file) === "module" || /\.ya?ml$/.test(file))) checkSpeaks(file, content, findings);
    // A task for the reader has its holes on purpose.
    if (isTask(file)) for (const f of findings.slice(begin)) if (f.ruleId === "RG006") f.severity = "info";
    // Nobody relies on what a test promises, and a parser's tests are often
    // broken on purpose. These stay in the report, and count for nothing.
    if (isTestPath(file)) {
      for (const f of findings.slice(begin)) {
        if (SAME_IN_TESTS.includes(f.ruleId) || RULE_MAP.get(f.ruleId).severity === "info") continue;
        f.severity = "info";
        f.testOnly = true;
      }
      for (const key of PROMISES) metrics[key] = before[key];
    }
  }

  const rattle = entries.map(([path, text]) => [path.replace(/\\/g, "/"), text]);
  findings = findings.filter((f) => f.ruleId !== "RG039" || !limitsMain(rattle, crateOf(f.file)));
  for (const m of checkC(rattle.filter(([path]) => path.endsWith(".rt") && !isTestPath(path)), rattle.filter(([path]) => isC(path) && !isTestPath(path) && !path.split("/").includes("target")))) {
    pushFinding(findings, "RG056", m.file, m.line, 1, splitLines(filesMap[m.file] ?? "")[m.line - 1] ?? "", m.message);
  }

  // Folders with Rattle code that every build skips.
  const ignored = filesMap[IGNORED];
  if (ignored !== undefined) {
    const code = rattle.map(([path]) => path).filter((path) => path.endsWith(".rt"));
    splitLines(ignored).forEach((text, i) => {
      const folder = trim(text).replace(/\/+$/, "");
      if (!folder || folder.startsWith("#")) return;
      const count = code.filter((path) => path.startsWith(`${folder.replace(/^(\.\/)+/, "")}/`)).length;
      if (count) {
        pushFinding(findings, "RG035", IGNORED, i + 1, 1, text, `Bazel skips \`${folder}\` without a word, and with it ${count} Rattle file(s). Something else has to check their proofs.`);
        findings.at(-1).severity = "low";
      }
    });
  }

  const isOff = (rule) => settings.disableRules.includes(rule);
  for (const [path, text] of rattle.filter(([path]) => isScannablePath(path))) {
    for (const [line, message] of applyAllows(path, readAllows(path, text), findings, isOff)) pushFinding(findings, "RG012", path, line, 1, "", message);
  }
  findings = findings.filter((f) => !isOff(f.ruleId));

  // What wasn't read comes before anything that was.
  const isUnread = (f) => f.ruleId === UNREAD && f.severity !== "info";
  findings.sort(
    (a, b) =>
      isUnread(b) - isUnread(a) ||
      SEV_ORDER[b.severity] - SEV_ORDER[a.severity] ||
      SURE_ORDER[sureOf(b.ruleId)] - SURE_ORDER[sureOf(a.ruleId)] ||
      inOrder(a.file, b.file) ||
      a.line - b.line ||
      inOrder(a.ruleId, b.ruleId)
  );

  const counts = { critical: 0, high: 0, medium: 0, low: 0, info: 0, total: findings.length };
  let critHighPenalty = 0;
  let medPenalty = 0;
  let lowPenalty = 0;
  // These say that something is there or missing, and not that it is wrong. How
  // much is covered is a number of its own.
  const wrong = { critical: 0, high: 0, medium: 0 };
  for (const f of findings) {
    counts[f.severity] += 1;
    if (ONLY_COVERAGE.includes(f.ruleId)) continue;
    if (f.severity in wrong) wrong[f.severity] += 1;
    if (f.severity === "critical" || f.severity === "high") critHighPenalty += SEV_PENALTY[f.severity];
    else if (f.severity === "medium") medPenalty = Math.min(MAX_MEDIUM_PENALTY, medPenalty + SEV_PENALTY.medium);
    else if (f.severity === "low") lowPenalty = Math.min(MAX_LOW_PENALTY, lowPenalty + SEV_PENALTY.low);
  }

  let trustScore = Math.max(0, 100 - (critHighPenalty + medPenalty + lowPenalty));
  if (wrong.critical > 0 && trustScore > 49) trustScore = 49;

  // With no function to check, or a file that was only read in part, a score would mean nothing.
  const notParsed = findings.filter(isUnread).map((f) => f.file);
  // Code that promises nothing would get full marks for it.
  const isSilent = metrics.fnCount === 0 || (metrics.ensuresCount === 0 && (metrics.pubFnCount > 0 || findings.some((f) => f.ruleId === "RG009")));
  const scored = notParsed.length === 0 && (!isSilent || wrong.critical + wrong.high + wrong.medium > 0);
  if (!scored) trustScore = null;

  const coveredPct = metrics.pubFnCount === 0 ? null : Math.floor((metrics.ensuresCount * 100) / metrics.pubFnCount);
  // A grade is for a whole, so there is none if most of it promises nothing.
  const isGraded = scored && (coveredPct === null || coveredPct >= 50);
  const grade =
    !isGraded ? "N/A" :
    // With contracts that this can't work out, no finding isn't the same as no fault.
    trustScore >= 97 && metrics.decided * 10 >= metrics.promised * 9 ? "A+" :
    trustScore >= 90 ? "A" :
    trustScore >= 80 ? "B" :
    trustScore >= 70 ? "C" :
    trustScore >= 60 ? "D" : "F";

  const tcbStatus =
    notParsed.length ? "NOT_PARSED" :
    !scored ? "NOT_ENOUGH_DATA" :
    wrong.critical > 0 ? "UNVERIFIED_OR_COMPROMISED" :
    wrong.high > 0 || wrong.medium > 0 ? "REVIEW_REQUIRED" :
    findings.length > 0 ? "MINOR_FINDINGS" : "NO_FINDINGS";

  const totalFiles =
    metrics.rtFiles +
    metrics.anttSpecFiles +
    metrics.anttProofFiles +
    metrics.bazelFiles +
    metrics.verdictAxiomFiles;

  return {
    target: targetLabel,
    version: TOOL_VERSION,
    trustScore,
    coveredPct,
    grade,
    tcbStatus,
    notParsed,
    counts,
    metrics: {
      ...metrics,
      totalFiles,
      contractCoveragePct: metrics.pubFnCount === 0 ? 100 : (metrics.ensuresCount / metrics.pubFnCount) * 100,
      totalCoveragePct: metrics.pubFnCount === 0 ? 100 : (metrics.totalCount / metrics.pubFnCount) * 100,
    },
    findings,
  };
}

// It has its date, since nothing keeps it up to date.
export function badgeMarkdown(report, day = new Date().toISOString().slice(0, 10)) {
  const isPart = report.trustScore !== null && report.grade === "N/A";
  const color =
    isPart && ["NO_FINDINGS", "MINOR_FINDINGS"].includes(report.tcbStatus) ? "blue" :
    report.tcbStatus === "NO_FINDINGS" ? "brightgreen" :
    report.tcbStatus === "MINOR_FINDINGS" ? "green" :
    report.tcbStatus === "NOT_ENOUGH_DATA" ? "lightgrey" :
    report.tcbStatus === "REVIEW_REQUIRED" ? "yellow" : "red";
  const score = report.trustScore === null
    ? "not%20scored"
    : `${report.trustScore}%2F100${isPart ? "" : `%20(${report.grade.replace("+", "%2B")})`}`;
  const covered = report.coveredPct === null ? "" : `,%20${report.coveredPct}%25%20covered`;
  const less = report.isLess ? ",%20some%20left%20out" : "";
  const target = report.target || "";
  const link =
    target === "examples/verified_bytes" ? "https://proofgap.github.io/rattle-guard/?demo=clean" :
    target === "examples/ai_cheated_crate" ? "https://proofgap.github.io/rattle-guard/?demo=cheated" :
    /^[A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+$/.test(target)
      ? `https://proofgap.github.io/rattle-guard/?repo=${encodeURIComponent(target).replace(/%2F/g, "/")}`
      : "https://proofgap.github.io/rattle-guard/";
  const img = `https://img.shields.io/badge/rattle--guard-${score}${covered}${less}%20on%20${day.replaceAll("-", "--")}-${color}?style=flat-square`;
  return `[![rattle-guard](${img})](${link})`;
}

export function toSarif(report) {
  const levelFor = (s) => (s === "critical" || s === "high" ? "error" : s === "medium" ? "warning" : "note");
  return JSON.stringify(
    {
      $schema: "https://raw.githubusercontent.com/oasis-tcs/sarif-spec/master/Schemata/sarif-schema-2.1.0.json",
      version: "2.1.0",
      runs: [
        {
          tool: {
            driver: {
              name: "rattle-guard",
              version: TOOL_VERSION,
              informationUri: "https://github.com/ProofGap/rattle-guard",
              rules: RULES.map((r) => ({
                id: r.id,
                name: r.title,
                shortDescription: { text: r.title },
                fullDescription: { text: r.summary },
                defaultConfiguration: { level: levelFor(r.severity) },
                properties: { precision: { sure: "high", likely: "medium", check: "low" }[sureOf(r.id)] },
                help: { text: r.remediation },
              })),
            },
          },
          columnKind: "unicodeCodePoints",
          results: report.findings.map((f) => ({
            ruleId: f.ruleId,
            level: levelFor(f.severity),
            message: { text: f.allowed ? `${f.message} Allowed by a comment in the code: ${f.allowed}` : f.message },
            ...(f.allowed && { suppressions: [{ kind: "inSource", justification: f.allowed }] }),
            locations: [
              {
                physicalLocation: {
                  artifactLocation: { uri: f.file.split("/").map(encodeURIComponent).join("/") },
                  region: { startLine: f.line, startColumn: f.column },
                },
              },
            ],
          })),
        },
      ],
    },
    null,
    2
  );
}
