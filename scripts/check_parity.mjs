// Fails if the browser engine and the Rust engine disagree, or if the web
// app's bundled examples differ from `examples/`.
//
//   cargo build --release
//   node scripts/check_parity.mjs [EXTRA_DIR...]        compare
//   node scripts/check_parity.mjs --write-examples      refresh site/examples.js
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { COMPARED } from "./compare_passes.mjs";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const { readFirst, shorten } = await import("../site/digest.js");
const { compilerIn, labelSvg } = await import("../site/label.js");
const { RULES, TOOLS, auditFiles, isLeftOut, isScannablePath, readSettings } = await import("../site/engine.js");
const exe = process.platform === "win32" ? ".exe" : "";
const binary = ["release", "debug"]
  .map((p) => join(root, "target", p, `rattle-guard${exe}`))
  .find(existsSync);
const run = (...args) => execFileSync(binary, args, { encoding: "utf8", maxBuffer: 1 << 30 });

function readTree(dir) {
  const files = {};
  const walk = (at) => {
    for (const entry of readdirSync(at, { withFileTypes: true })) {
      const path = join(at, entry.name);
      if (entry.isDirectory()) walk(path);
      else if (entry.isFile() && statSync(path).size <= 16 * 1024 * 1024) {
        const rel = relative(dir, path).replaceAll("\\", "/");
        if (isScannablePath(rel)) files[rel] = readFileSync(path, "utf8").replaceAll("\r\n", "\n");
      }
    }
  };
  walk(dir);
  return files;
}

const examples = {
  VERIFIED: readTree(join(root, "examples/verified_bytes")),
  AI_CHEATED: readTree(join(root, "examples/ai_cheated_crate")),
};
const examplesText =
  "// Generated from `examples/` by `node scripts/check_parity.mjs --write-examples`.\n" +
  Object.entries(examples)
    .map(([name, files]) => `export const ${name} = ${JSON.stringify(files, null, 2)};\n`)
    .join("");
const examplesPath = join(root, "site/examples.js");
if (process.argv[2] === "--write-examples") {
  writeFileSync(examplesPath, examplesText);
  process.exit(0);
}

if (!binary) {
  console.error("error: build the CLI first with `cargo build --release`");
  process.exit(2);
}
let failed = false;
const fail = (message) => {
  failed = true;
  console.error(`FAIL ${message}`);
};

if (readFileSync(examplesPath, "utf8").replaceAll("\r\n", "\n") !== examplesText) {
  fail("site/examples.js is stale: run with --write-examples");
}

const cliRules = [...run("rules").matchAll(/^(RG\d+) {2}\[(\w+)\s*\].{20}(.*)\n {6}(.*)$/gm)].map(
  (m) => `${m[1]} ${m[2].toLowerCase()} ${m[3].trim()}: ${m[4]}`,
);
const webRules = RULES.map((r) => `${r.id} ${r.severity} ${r.title}: ${r.summary}`);
if (cliRules.join("\n") !== webRules.join("\n")) {
  fail(`rule lists differ:\n${cliRules.join("\n")}\n---\n${webRules.join("\n")}`);
}

// Each way to fool a proof that we tried on Rattle, as a project of its own.
const attacks = mkdtempSync(join(tmpdir(), "attacks-"));
process.on("exit", () => rmSync(attacks, { recursive: true, force: true }));
const known = JSON.parse(readFileSync(join(root, "accuracy/attacks.json"), "utf8"));
const tricks = [...known.attacks, ...known.false, ...known.builds].map((c) => {
  const ci = c.command ? { ".github/workflows/ci.yml": `jobs:\n  prove:\n    steps:\n      - run: ${c.command}\n` } : {};
  for (const [name, text] of Object.entries({ ...c.files, ...ci })) {
    const path = join(attacks, c.id, name);
    mkdirSync(dirname(path), { recursive: true });
    if (text !== null) writeFileSync(path, text);
  }
  return join(attacks, c.id);
});

const dirs = ["examples/verified_bytes", "examples/ai_cheated_crate", "tests/fixtures", "tests/passes", "tests/suggest", "tests/supply", "tests/allow", ...tricks, ...process.argv.slice(2)];
for (const dir of dirs) {
  const path = resolve(root, dir);
  const cli = JSON.parse(run("scan", path, "--format", "json", "--all"));
  // A browser has no links to skip, so only the CLI reports that.
  const isSkip = (f) => f.rule_id === "RG023" && !f.message.includes("takes more options");
  const isPartial = cli.findings.some(isSkip);
  cli.findings = cli.findings.filter((f) => !isSkip(f));
  const own = join(path, "rattle-guard.toml");
  const settings = readSettings(existsSync(own) ? readFileSync(own, "utf8") : "");
  const files = Object.entries(readTree(path)).filter(([name]) => !isLeftOut(settings, name));
  const web = auditFiles(Object.fromEntries(files), path, settings);
  const a = new Set(cli.findings.map((f) => `${f.rule_id} ${f.file}:${f.line} ${f.severity.toLowerCase()} ${f.message} ${f.allowed ?? ""}`));
  const b = new Set(web.findings.map((f) => `${f.ruleId} ${f.file}:${f.line} ${f.severity.toLowerCase()} ${f.message} ${f.allowed ?? ""}`));
  const onlyCli = [...a].filter((x) => !b.has(x));
  const onlyWeb = [...b].filter((x) => !a.has(x));
  if (onlyCli.length || onlyWeb.length) {
    fail(`${dir}: only CLI (${onlyCli.length}) ${onlyCli.slice(0, 8).join(", ")}; only web (${onlyWeb.length}) ${onlyWeb.slice(0, 8).join(", ")}`);
  } else if (!isPartial && (cli.trust_score !== web.trustScore || cli.covered_pct !== web.coveredPct || cli.tcb_status !== web.tcbStatus || cli.findings.length !== web.findings.length)) {
    fail(`${dir}: CLI ${cli.trust_score} ${cli.tcb_status} ${cli.findings.length}, web ${web.trustScore} ${web.tcbStatus} ${web.findings.length}`);
  } else {
    const tree = Object.fromEntries(files);
    const differs = Object.entries(COMPARED)
      .map(([command, compare]) => compare(run(command, path, "--format", "json"), tree))
      .find(Boolean);
    if (differs) {
      fail(`${dir}: ${differs}`);
      continue;
    }
    // The short report, with its counts and what to read first.
    const short = JSON.parse(run("scan", path, "--format", "json"));
    const said = (list, rule) => list.map((f) => `${f[rule]} ${f.file}:${f.line} ${f.count}`).sort().join("\n");
    const page = shorten(web);
    const top = readFirst(page.findings).map(({ finding: f, why }) => `${f.ruleId} ${f.file}:${f.line} ${why}`).join("\n");
    const cliTop = short.read_first.map((f) => `${f.rule} ${f.file}:${f.line} ${f.why}`).join("\n");
    if (!isPartial && (said(short.findings, "rule_id") !== said(page.findings, "ruleId") || top !== cliTop)) {
      fail(`${dir}: the short reports differ:\n${cliTop}\n---\n${top}`);
      continue;
    }
    const label = labelSvg(web, "x", compilerIn(tree, TOOLS));
    if (!isPartial && run("label", path, "--svg", "--name", "x") !== label) {
      fail(`${dir}: the labels differ:\n${label}`);
      continue;
    }
    console.log(`ok   ${dir}: ${cli.findings.length} findings, ${cli.grade}`);
  }
}

// Names that every JavaScript object has, which a table can find by mistake, and names with
// an accent of their own or a hidden mark, where the two languages differ on what a letter is.
const passes = readFileSync(join(root, "tests/passes/src/changes.rt"), "utf8");
const named = {};
for (const word of ["constructor", "toString", "valueOf", "hasOwnProperty", "__proto__", "a\u0301", "x\u00b7y", "nu\u200dmex", "\u200elevel"]) {
  named[`${word}/used.rt`] = `fn ${word}() {}\n${passes}`;
  named[`${word}/Proof.antt`] = `f : ℕ → ℕ\nf x = ?${word}\n`;
  named[`${word}/BUILD.bazel`] = `rattle_library(name = "${word}", ${word}\u200e proved = False)\n`;
  for (const old of ["Meter", "limits", "many", "both", "value", "level", "count"]) named[`${word}/${old}.rt`] = passes.replace(new RegExp(`\\b${old}\\b`, "g"), word);
}
const folder = mkdtempSync(join(tmpdir(), "rattle-guard-names-"));
for (const [path, text] of Object.entries(named)) {
  mkdirSync(dirname(join(folder, path)), { recursive: true });
  writeFileSync(join(folder, path), text);
}
const line = (rule, f) => `${rule} ${f.file}:${f.line} ${f.severity} ${f.message}`;
const byCli = JSON.parse(run("scan", folder, "--all", "--format", "json")).findings.map((f) => line(f.rule_id, f)).sort();
const byWeb = auditFiles(named).findings.map((f) => line(f.ruleId, f)).sort();
rmSync(folder, { recursive: true, force: true });
const other = [...byCli.filter((f) => !byWeb.includes(f)), ...byWeb.filter((f) => !byCli.includes(f))];
if (other.length || byCli.length !== byWeb.length) fail(`unusual names: ${other.slice(0, 5).join("; ")}`);
else console.log(`ok   unusual names: ${byCli.length} findings`);

// Work that grows with the square of a file's length shows only in a long one.
const long = Array.from({ length: 30_000 }, (_, i) => `pub fn f${i}(x: u8) -> u8 {\n\n    x\n}\n`).join("");
const start = performance.now();
auditFiles({ "src/lib.rt": long }, "long", readSettings(""));
const seconds = (performance.now() - start) / 1000;
if (seconds > 6) fail(`a file of 150,000 lines takes the browser engine ${seconds.toFixed(1)} s`);
else console.log(`ok   a file of 150,000 lines: ${seconds.toFixed(1)} s`);
process.exit(failed ? 1 : 0);
