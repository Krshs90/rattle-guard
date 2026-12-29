// Mutates the example and fixture sources and writes contracts by a grammar, then
// runs both engines on the result. Fails on a crash, a slow file, invalid output or a disagreement.
//
//   cargo build --release
//   node scripts/fuzz.mjs [ROUNDS] [SEED]
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { COMPARED } from "./compare_passes.mjs";
import { auditFiles, isScannablePath } from "../site/engine.js";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const binary = join(root, "target/release", process.platform === "win32" ? "rattle-guard.exe" : "rattle-guard");
if (!existsSync(binary)) {
  console.error("error: build the CLI first with `cargo build --release`");
  process.exit(2);
}
const rounds = Number(process.argv[2] ?? 20);
let state = Number(process.argv[3] ?? 1) >>> 0;
const FILES = 400;

// mulberry32, so that a seed gives the same files again.
function random() {
  state = (state + 0x6d2b79f5) >>> 0;
  let t = state;
  t = Math.imul(t ^ (t >>> 15), t | 1);
  t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
}
const below = (n) => Math.floor(random() * n);
const pick = (list) => list[below(list.length)];

const seeds = [];
const collect = (dir) => {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) collect(path);
    else if (isScannablePath(entry.name)) seeds.push([entry.name, Array.from(readFileSync(path, "utf8"))]);
  }
};
collect(join(root, "examples"));
collect(join(root, "tests/fixtures"));
// More weight for contracts with arithmetic, which few fixtures have.
for (let i = 0; i < 4; i += 1) collect(join(root, "tests/passes"));
for (let i = 0; i < 4; i += 1) collect(join(root, "tests/suggest"));
for (let i = 0; i < 4; i += 1) collect(join(root, "tests/supply"));
for (let i = 0; i < 4; i += 1) collect(join(root, "tests/allow"));
const known = JSON.parse(readFileSync(join(root, "accuracy/attacks.json"), "utf8"));
for (const { files } of [...known.attacks, ...known.builds]) {
  for (const [path, text] of Object.entries(files)) {
    const name = path.split("/").pop();
    if (text !== null && isScannablePath(name)) seeds.push([name, Array.from(text)]);
  }
}
seeds.push(["tools/bazel", Array.from("exec bazel\n")]);

const crate = readdirSync(join(root, "tests/passes"), { recursive: true })
  .filter((name) => isScannablePath(name))
  .map((name) => [name.replaceAll("\\", "/"), Array.from(readFileSync(join(root, "tests/passes", name), "utf8"))]);

const TOKENS = [" constructor ", " __proto__ ", "\u0301", "\u00b7", "\u200e", "macro_rules! m { ", "($x:ident) => { ", "$( ", " )* ", "$x", "m!(a);", 
  "specs.", "types.", "specs.larger x y", "specs.IsOk result", "\nfrom Rattle.passes.specs use ", "\nLIMIT = 3\n", " as min", "= ⊤\n",
  '"', "'", "'\"'", "r#\"", "\"#", "//", "/*", "*/", "--", "{-", "-}", "{", "}", "(", ")", "[", "]", "<", ">", "->",
  "=>", ";", ":", ",", "\n", "\r\n", "\t", " ", "\\", "#", "?", "?x", "{!", "!}", "×", "⊎", "∧", "∨₁", "¬", "≡", "≢", "↔", "^", "≤", "min", "max", "/ 0", "% 1", "/-", "namespace ",
  "≢", "→", "↦", "⊤", "⊥", "∷", "λ", "result", "x.new", "x.old", "fn ", "pub ", "unsafe ", "extern ", "const ",
  "requires { ", "ensures { ", "ensures io { ", "always io { ", "panics_only_if { ", "spec { ", "ghost g: { ", "elim ",
  "let ", " in ", "Some ", "1u8", "-1", "LIMIT", "#[total]\n", "#[partial]\n", "#[unconfined]\n", "&mut ", "&'a mut ",
  "Cell<u8>", "u8", "!", "340282366920938463463374607431768211456", "99999999999999999999999999999999999999999999",
  "axiom ", "sorry", "admit", "proved = ", "False", "unproved = [\"a\"]", "axioms = X", "X = [\"b\"]", '"""', "main",
  "elim result [ Some n ↦ n ≤ x | None ↦ ⊤ ]", "elim x [ zero ↦ ", " | suc n ↦ ", " ]", " ∷ ", " ++ ", "length ", "take 1 ", "[ x , 2 ]", "None", "Option<u8>", "Vec<u8>", "&[u8]", "xs.now", "&'a ",
  "specs.Cases.Sorted result", "specs.Cases.fib x", "\nf zero = ", "\nf (suc n) = f n + ", "\nf (x ∷ xs) = ", "zero", " > ", " ≥ ",
  "{- ", " -}", " -- ", "«", "»", "b'}'", "'r\"", "r#\"", "prove!{ ", "ghost { ", "/*", "*/",
  "// rattle-guard: allow RG057, RG009 -- it is meant\n", "# rattle-guard: allow RG035 until 2999-01-01 -- it is meant\n", "-- rattle-guard: allow RG020 -- it is meant\n",
  "rattle_test(", "testonly = True, ", "root = \"tests/a.rt\", ", "name = \"a_test\", ", "theorem_test(name = \"t\", crate = \":a\")\n", "axioms = [\"x\"], ", "axiom a::b, of", "extern \"C\" {}", "#[cfg(any())]\n", "#[path = \"../x.rt\"]\n", "from_elem(0, !0)", "vec![0; usize::MAX]", "safe fn ", "*mut u8", "bytes_out ", "rattle_join(", "proves_on_build = False",
  "git_override(", "archive_override(", "local_path_override(", "module_name = \"rattle\", ", "remote = \"", "https://github.com/anthropics/rattle.git", "path = \"../../x\", ", "patches = [\"a\"], ", "commit = \"3237\", ", "--remote_cache=", "--override_module=rattle=../r ", "--remote_executor=grpc://x ", "[submodule \"rattle\"]\n", "url = ", "\"axioms\": [\"a\"]", "USE_BAZEL_VERSION=a/b\n", "(x : _) × ", "panics_only_if { ⊤ }", "panic!(", "std::alloc::out_of_memory()", " => ", "Any _ = ⊤\n",
  "if x < y { y } else { x }", ".max(", ".saturating_add(", "let a = x + y; ", " else ", "return ", "&& ", "(n : ℕ) × ", "(n m : ℕ) (k : List ℕ) → ", " ↔ ", " → ",
  "\u202e", "\u200d", "\u00ad", "\ufeff", "о", "é", "𝔸", "\u0085", "\u2028", "\u0000", "\u001b[31m", "0", "1", "+", "-", "*", "/", "%",
];

function mutate(chars) {
  const out = chars.slice();
  for (let n = 1 + below(12); n > 0; n -= 1) {
    const at = below(out.length + 1);
    const kind = below(5);
    if (kind === 0) out.splice(at, below(20));
    else if (kind === 1) out.splice(at, 0, ...out.slice(at, at + below(60)));
    else if (kind === 2) {
      const other = pick(seeds)[1];
      const from = below(other.length + 1);
      out.splice(at, 0, ...other.slice(from, from + below(120)));
    } else out.splice(at, 0, ...Array.from(pick(TOKENS)));
  }
  return out.join("");
}

// Each of these made some scanner slow or overflow its stack.
const N = 60000;
const HOSTILE = {
  "unnamed.rt": "pub fn f(: u8) -> Vec<u8> ensures { specs.Good result } { x }\n",
  "unnamed-pair.rt": "pub fn f(: u8) -> (u8, u8)\n    ensures { result ≡ (to , from) ⊎ result ≡ (from , to) }\n{ x }\n",
  "deep-parens.rt": `pub fn f() ensures { ${"(".repeat(N)}x${")".repeat(N)} } {}`,
  "deep-not.rt": `pub fn f() ensures { ${"¬ ".repeat(N)}x } {}`,
  "deep-implies.rt": `pub fn f() ensures { ${"x → ".repeat(N)}x } {}`,
  "some-implies.rt": `pub fn f() ensures { ${"x → ".repeat(200)}y } {}`,
  "some-parens.rt": `pub fn f() ensures { ${"(".repeat(60)}x ≡ x${")".repeat(60)} } {}`,
  "some-nots.rt": `pub fn f() ensures { ${"¬ ".repeat(200)}⊤ } {}`,
  "some-ands.rt": `pub fn f() ensures { ${"a ≡ b × ".repeat(1000)}⊥ } {}`,
  "some-ors.rt": `pub fn f() ensures { ${"a ≡ b ⊎ ".repeat(1000)}a ≢ b } {}`,
  "some-sums.rt": `pub fn f() ensures { ${"x + ".repeat(2000)}1 ≡ 1 } {}`,
  "deep-power.rt": `pub fn f(x: u8) ensures { ${"x ^ ".repeat(N)}1 ≡ 1 } {}`,
  "some-powers.rt": `pub fn f(x: u8) requires { ${"9 ^ ".repeat(200)}2 < x } ensures { ${"x ^ ".repeat(200)}1 ≤ x ^ 2 } {}`,
  "deep-minus.rt": `pub fn f() ensures { ${"- ".repeat(N)}1 ≡ 1 } {}`,
  "wide-and.rt": `pub fn f() ensures { ${"x ≡ x × ".repeat(N)}⊤ } {}`,
  "wide-plus.rt": `pub fn f(x: u8) ensures { ${"x + ".repeat(N)}1 ≡ 1 } {}`,
  "deep-macro.rt": `macro_rules! m { ($($x:ident)*) => { ${"$(".repeat(N)}fn a() ensures { ⊤ } {} $x${")*".repeat(N)} } }\nm!(a);`,
  "open-macros.rt": `macro_rules! m { ($x:ident) => { fn $x() ensures { ⊤ } {} } }\n${"m!(a ".repeat(N)}`,
  "growing-macro.rt": "macro_rules! m { ($($x:tt)*) => { fn a() ensures { ⊤ } {} m!($($x)* $($x)*); } }\nm!(a b c d e f g h);",
  "many-uses.rt": `macro_rules! m { ($x:ident, $n:literal) => { pub fn $x(a: u8) -> u8 ensures { result ≤ $n } { a } } }\n${"m!(a, 7);\n".repeat(N / 12)}`,
  "open-comments.rt": "/*".repeat(N),
  "open-raw.rt": "r#".repeat(N),
  "open-quotes.rt": "'\\".repeat(N),
  "many-fns.rt": "pub fn f(x: u8) -> u8 ensures { result ≡ x } { x }\n".repeat(N / 6),
  "many-externs.rt": "extern\n".repeat(N),
  "no-breaks.rt": "#[a] ".repeat(N) + "fn f() {}",
  "fn-fn.rt": "fn f(".repeat(N),
  "fn-lt.rt": "fn f<".repeat(N),
  "clauses.rt": "ensures ".repeat(N),
  "open-clauses.rt": "ensures { ".repeat(N / 10),
  "lets.rt": `pub fn f() ensures { ${"let x = y in ".repeat(N / 4)}x } {}`,
  "let-chain.rt": `pub fn f(x: u8) -> u8 { let a = x + x; ${"let a = a + a; ".repeat(100)}a }`,
  "diff-chain.rt": `pub fn f(x: u8) -> u8 { x${".abs_diff(x)".repeat(150)} }`,
  "ifs.rt": `pub fn f(x: u8) -> u8 { ${"if x < 1 { ".repeat(N / 10)}`,
  "for-all.rt": "pub fn f() -> u8 ensures { (i j k m n : ℕ) → i < n → j < 2 → i + j ≤ result } { 0 }",
  "some-numbers.rt": "pub fn f(x: u8) -> u8 ensures { (a b c : ℕ) × (result ≡ a + b) } { x }",
  "deep-numbers.rt": `pub fn f(x: u8) -> u8 ensures { ${"(n : ℕ) → ".repeat(300)}n ≤ result + n } { x }`,
  "for-some.rt": "pub fn f() -> u8 ensures { (i j k m n : ℕ) × (n < i) × (result ≡ 300 + j) } { 0 }",
  "binders.rt": `pub fn f() ensures { ${"(n : ℕ) × ".repeat(390)}⊤ } {}`,
  "parts.rt": `pub fn f() ensures { ${"[x] → (y) × ".repeat(330)}⊤ } {}`,
  "arms.rt": `pub fn f() ensures { elim x [ ${"a ↦ b | ".repeat(N / 4)}] } {}`,
  "consts.antt": "a = b\n".repeat(N / 4),
  "ghosts.rt": "ghost { ".repeat(N / 7),
  "open-antt.rt": `pub fn f() ensures { ${"{- ".repeat(N / 3)}`,
  "open-lines.rt": `pub fn f() ensures { ${"\" « ".repeat(N / 4)}`,
  "open.antt": "{-".repeat(N),
  "questions.antt": "?".repeat(N),
  "calls/MODULE.bazel": "git_override(".repeat(N / 6),
  "many/MODULE.bazel": "git_override(module_name = M, remote = R)\n".repeat(N / 6),
  "deps/MODULE.bazel": "bazel_dep(name = \"a\")\n".repeat(N / 6),
  "options/.bazelrc": "--remote_cache=x ".repeat(N / 6),
  "modules/.gitmodules": "[submodule \"rattle\"]\n".repeat(N / 6),
  "axioms/antt-project.json": "\"axioms\": [".repeat(N / 6),
  "names/BUILD": "X = X\nproved = X\n".repeat(N / 60),
  "targets/BUILD": Array.from({ length: N / 6 }, (_, i) => `lib(name = "t${i}", proved = False, deps = ["${i % 9}"])\n`).join(""),
  "nested/BUILD": `x(name = "a", proved = False, y = ${"f(name = ".repeat(N / 10)}`,
  "crates/specs/Lib.antt": "A = ⊤\nB = f A\n".repeat(N / 20),
  "parens/BUILD": `proved = ${"(".repeat(N)}`,
};

// Contracts written by a grammar: what they say is odd, and all of it can be read. Mutated
// files seldom get as far as the arithmetic, and one line of it once took minutes.
const SPECS = `twice a = a + a
sum [] = 0
sum (x ∷ xs) = x + sum xs
Srt [] = ⊤
Srt (x ∷ []) = ⊤
Srt (x ∷ y ∷ r) = (x ≤ y) × Srt (y ∷ r)
In n [] = ⊥
In n (x ∷ r) = (n ≡ x) ⊎ In n r
Sub [] a = ⊤
Sub (x ∷ r) a = In x a × Sub r a
fib zero = zero
fib (suc zero) = 1
fib (suc (suc n)) = fib (suc n) + fib n
`;
function written(name) {
  const [numbers, lists] = [[], []];
  const params = Array.from({ length: below(5) }, (_, i) => {
    const type = pick(["u8", "u8", "bool", "u64", "u16", "&[u8]", "&mut u8", "Option<u8>", "&mut [u8]"]);
    if (type === "&[u8]") lists.push(`p${i}.now`);
    else if (type === "&mut [u8]") lists.push(`p${i}.old`, `p${i}.new`);
    else if (type === "&mut u8") numbers.push(`p${i}.old`, `p${i}.new`);
    else if (/^u/.test(type)) numbers.push(`p${i}`);
    return `p${i}: ${type}`;
  });
  const result = pick(["u8", "u8", "bool", "u64", "Option<u8>", "Vec<u8>"]);
  if (/^u/.test(result)) numbers.push("result");
  if (result === "Vec<u8>") lists.push("result");
  const number = (known, deep) => {
    const kind = deep > 0 ? below(9) : 8;
    const [a, b] = kind < 5 ? [number(known, deep - 1), number(known, deep - 1)] : [];
    if (kind < 3) return `(${a} ${pick(["+", "-", "*", "/", "%", "^"])} ${b})`;
    if (kind === 3) return `(${pick(["min", "max"])} ${a} ${b})`;
    if (kind === 4) return `(specs.${pick(["fib", "twice"])} ${a})`;
    if (kind < 7 && lists.length) return `(${pick(["length", "specs.sum"])} ${pick(lists)})`;
    return pick([...known, "0", "1", "7", "255", "300"]);
  };
  const claim = (known, deep, n = 0) => {
    const kind = deep > 0 ? below(8) : 7;
    if (kind < 3) return `(${claim(known, deep - 1, n)} ${["×", "⊎", "→"][kind]} ${claim(known, deep - 1, n)})`;
    if (kind < 5) {
      const names = Array.from({ length: 1 + below(4) }, (_, i) => `q${n + i}`);
      return `((${names.join(" ")} : ℕ) ${pick(["→", "×"])} ${claim([...known, ...names], deep - 1, n + names.length)})`;
    }
    if (kind === 5 && lists.length) return `(All (λ z${n}. ${claim([...known, `z${n}`], deep - 1, n + 1)}) ${pick(lists)})`;
    if (kind === 6 && lists.length) return `(specs.${pick([`Srt ${pick(lists)}`, `Sub ${pick(lists)} ${pick(lists)}`])})`;
    return `(${number(known, 2)} ${pick(["≤", "<", "≡", "≢"])} ${number(known, 1)})`;
  };
  const says = claim(numbers, 1 + below(4));
  const requires = below(3) === 0 ? `    requires { ${claim(numbers.slice(0, 1), 1)} }\n` : "";
  return `pub fn ${name}(${params.join(", ")}) -> ${result}\n${requires}    ensures { ${result === "bool" ? `result ≡ true ${pick(["→", "↔"])} ` : ""}${says} }\n{ todo() }\n`;
}

const dir = mkdtempSync(join(tmpdir(), "rattle-guard-fuzz-"));
let failed = false;
// The browser has these two as others, so that its white space is Rust's.
const same = (text) => text.replace(/\u0085/g, "\u2000").replace(/\ufeff/g, "\u200b");
function check(label, files) {
  rmSync(dir, { recursive: true, force: true });
  for (const [name, text] of Object.entries(files)) {
    mkdirSync(dirname(join(dir, name)), { recursive: true });
    writeFileSync(join(dir, name), text);
  }
  const fail = (why, detail = "") => {
    failed = true;
    const keep = mkdtempSync(join(tmpdir(), "rattle-guard-failure-"));
    for (const [name, text] of Object.entries(files)) {
      mkdirSync(dirname(join(keep, name)), { recursive: true });
      writeFileSync(join(keep, name), text);
    }
    console.error(`FAIL ${label}: ${why} ${detail}\n     files kept in ${keep}`);
  };
  const started = performance.now();
  let cli;
  for (const format of ["pretty", "markdown", "github", "sarif", "json"]) {
    const run = spawnSync(binary, ["scan", dir, "--format", format, "--all"], { encoding: "utf8", maxBuffer: 1 << 30, timeout: 60000 });
    if (run.status !== 0) return fail(`the CLI ended with ${run.status ?? run.signal} for ${format}`, run.stderr.slice(0, 300));
    if (format === "json" || format === "sarif") {
      try {
        cli = JSON.parse(run.stdout);
      } catch (e) {
        return fail(`invalid ${format}`, e.message);
      }
    } else if (/[\u0000-\u0008\u000b-\u001f\u007f-\u009f\u202a-\u202e]/.test(run.stdout)) {
      return fail(`${format} let a control character through`);
    }
  }
  const cliMs = performance.now() - started;
  let web;
  const webStarted = performance.now();
  try {
    web = auditFiles(files);
  } catch (e) {
    return fail("the browser engine threw", e.message);
  }
  const webMs = performance.now() - webStarted;
  const a = cli.findings.map((f) => `${f.rule_id} ${f.file}:${f.line} ${f.severity.toLowerCase()} ${same(f.message)} ${f.allowed ?? ""}`).sort();
  const b = web.findings.map((f) => `${f.ruleId} ${f.file}:${f.line} ${f.severity.toLowerCase()} ${same(f.message)} ${f.allowed ?? ""}`).sort();
  if (a.join("\n") !== b.join("\n")) {
    const onlyCli = a.filter((x) => !b.includes(x)).slice(0, 5);
    const onlyWeb = b.filter((x) => !a.includes(x)).slice(0, 5);
    return fail("the engines disagree", `only CLI: ${onlyCli.join(", ")}; only web: ${onlyWeb.join(", ")}`);
  }
  for (const [command, compare] of Object.entries(COMPARED)) {
    const before = performance.now();
    const run = spawnSync(binary, [command, dir, "--format", "json"], { encoding: "utf8", maxBuffer: 1 << 30, timeout: 60000 });
    if (run.status !== 0) return fail(`\`${command}\` ended with ${run.status ?? run.signal}`, run.stderr.slice(0, 300));
    const differs = compare(run.stdout, files);
    if (differs) return fail(`the engines disagree on \`${command}\``, differs);
    const took = performance.now() - before;
    if (took > 15000) return fail(`\`${command}\` took ${took.toFixed()} ms in both engines`);
  }
  if (cliMs > 10000 || webMs > 10000) {
    // A busy machine is slow once. What is slow by itself is slow again.
    const again = performance.now();
    if (cliMs > 10000) for (let i = 0; i < 5; i += 1) spawnSync(binary, ["scan", dir, "--all"], { maxBuffer: 1 << 30, timeout: 60000 });
    else auditFiles(files);
    const took = performance.now() - again;
    if (took > 10000) return fail(`too slow, twice: CLI ${cliMs.toFixed()} ms, web ${webMs.toFixed()} ms, and then ${took.toFixed()} ms`);
  }
  return a.length;
}

for (const [name, text] of Object.entries(HOSTILE)) check(name, { [name]: text });
let findings = 0;
for (let round = 0; round < rounds && !failed; round += 1) {
  const files = {};
  for (let i = 0; i < FILES; i += 1) {
    const [name, chars] = pick(seeds);
    files[`${i}/${below(4) === 0 ? "specs/" : ""}${name}`] = mutate(chars);
  }
  // Whole crates, since a contract's meaning can be in another file.
  for (let i = 0; i < 20; i += 1) {
    for (const [name, chars] of crate) files[`crate${i}/${name}`] = below(3) === 0 ? mutate(chars) : chars.join("");
  }
  findings += check(`round ${round}`, files) ?? 0;
}
const WRITTEN = 25;
for (let round = 0; round < rounds && !failed; round += 1) {
  const files = { "specs/Lib.antt": SPECS };
  for (let i = 0; i < WRITTEN; i += 1) files[`src/f${i}.rt`] = Array.from({ length: 8 }, (_, n) => written(`f${n}`)).join("\n");
  findings += check(`written ${round}`, files) ?? 0;
}
rmSync(dir, { recursive: true, force: true });
if (failed) process.exit(1);
console.log(`ok   ${Object.keys(HOSTILE).length} hostile files, ${rounds * FILES} mutated ones and ${rounds * WRITTEN * 8} written contracts, ${findings} findings, no difference`);
