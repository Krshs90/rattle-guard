// What to show for one file. This knows nothing of the editor.
import { auditFiles, cleanRt, isC, isScannablePath as isRead, lineIndex, parseFns } from "./engine/engine.js";
import { cheats } from "./engine/cheat.js";
import { passes } from "./engine/passes.js";
import { linesOf, says } from "./engine/says.js";
import { crateOf, readSpecs } from "./engine/specs.js";
import { fixesFor } from "./engine/suggest.js";
export { allowComment } from "./engine/allow.js";

export { crateOf };
export const isScannablePath = (path) => isRead(path) && !isC(path);

export const SEVERITIES = ["info", "low", "medium", "high", "critical"];

// The two lists in `rattle-guard.toml` that turn something off.
export function readSettings(text = "") {
  const plain = text.replace(/("[^"\n]*"|'[^'\n]*')|#.*/g, (_, string) => string ?? "");
  const list = (name) => {
    const found = new RegExp(`^\\s*${name}\\s*=\\s*\\[([^\\]]*)\\]`, "m").exec(plain);
    return [...(found?.[1] ?? "").matchAll(/"([^"]*)"|'([^']*)'/g)].map((m) => m[1] ?? m[2]);
  };
  return { ignore: list("ignore"), disabled: new Set(list("disable_rules")) };
}

// `gen` leaves out `gen` and what is in it, and not `generated`.
function isUnder(path, prefix) {
  const plain = prefix.replace(/\/+$/, "").replace(/^(\.\/)+/, "");
  return plain !== "" && (path === plain || path.startsWith(`${plain}/`));
}

function answers(f) {
  const tried = f.tried_all ? "" : ", of the answers tried";
  switch (f.verdict) {
    case "several": return { loose: true, text: `${f.call} may return ${f.answers}${tried}` };
    case "always": return { loose: true, text: `${f.name} may return ${f.answer} for any input` };
    case "nothing": return { loose: true, text: `${f.call} can't return: no answer fits` };
    case "one": return { loose: false, text: `One answer fits each of the ${f.inputs_tried} inputs tried` };
    case "pinned": return { loose: false, text: `result has to equal ${f.to}` };
    default: return null;
  }
}

// `context` has the other files of the crate that give a contract its meaning.
export function check(path, text, context, settings, least) {
  if (settings.ignore.some((p) => isUnder(path, p))) return { findings: [], lenses: [], fixes: [], hovers: [] };
  const files = { ...context, [path]: text };
  const wanted = SEVERITIES.indexOf(least);
  const findings = auditFiles(files).findings.filter(
    (f) => f.file === path && SEVERITIES.indexOf(f.severity) >= wanted && !settings.disabled.has(f.ruleId),
  );
  if (!path.endsWith(".rt")) return { findings, lenses: [], fixes: [], hovers: [] };
  const lenses = passes(files).functions
    .filter((f) => f.file === path)
    .map((f) => ({ line: f.line, isWhole: !/\b(specs|types)\./.test(contractAt(text, f.line) ?? "specs."), ...answers(f) }))
    .filter((l) => l.text);
  // Offsets that count as the editor does, in UTF-16 units.
  const starts = [0];
  for (const ch of text) starts.push(starts.at(-1) + ch.length);
  const fixes = fixesFor(path, text, readSpecs(files).get(crateOf(path)))
    .map(({ edit, ...fix }) => ({ ...fix, text: edit.text, start: starts[edit.start], end: starts[edit.end] }));
  const wrong = new Map(cheats(files).filter((c) => c.file === path).map((c) => [c.line, c]));
  const cheatOf = (line) => {
    const c = wrong.get(line);
    return c ? [`Wrong code that it accepts: ${c.code}`, `${c.call} gives ${c.returns}.`] : [];
  };
  const hovers = says(files).contracts.filter((c) => c.file === path)
    .map((c) => ({ line: c.line, last: c.last, lines: [...linesOf(c), ...cheatOf(c.line)] }));
  return { findings, lenses, fixes, hovers };
}

// The contract of the function that starts on this line, for the lab's link.
export function contractAt(text, line) {
  const chars = Array.from(cleanRt(text));
  const locate = lineIndex(chars);
  const found = parseFns(chars).find((f) => locate(f.offset)[0] === line);
  if (!found) return null;
  return `pub ${Array.from(text).slice(found.offset, found.headerEnd).join("").trim()}`.slice(0, 4000);
}

// A command as a person types it, in words. Quotes keep spaces, and nothing else
// is special, since no shell reads it.
export const wordsOf = (command) => [...command.matchAll(/(?:"[^"]*"|'[^']*'|[^\s"'])+/g)].map(([w]) => w.replace(/"([^"]*)"|'([^']*)'/g, "$1$2"));

export function labLink(contract) {
  const code = Buffer.from(contract, "utf8").toString("base64url");
  return `https://proofgap.github.io/rattle-guard/#lab=${code}`;
}

const counted = (n, one) => `${n} ${one}${n === 1 ? "" : "s"}`;
const LEVELS = { critical: "Critical", high: "High", medium: "Medium", low: "Low" };

// A whole folder for the side panel: its score, its findings and its contracts,
// weakest first. `files` has each file's text by its path.
export function overview(files, toml = "") {
  const { ignore, disabled } = readSettings(toml);
  const kept = Object.fromEntries(Object.entries(files).filter(([path]) => !ignore.some((p) => isUnder(path, p))));
  const report = auditFiles(kept, "", { ignore: [], disableRules: [...disabled] });
  const score = report.trustScore === null ? "No score" : `${report.trustScore}/100${report.grade === "N/A" ? "" : ` (${report.grade})`}`;
  const covered = report.coveredPct === null ? "" : `${report.coveredPct}% covered`;
  const findings = Object.entries(LEVELS).map(([severity, name]) => {
    const all = report.findings.filter((f) => f.severity === severity);
    return {
      name, severity, note: counted(all.length, "finding"),
      items: all.map((f) => ({ name: f.title, note: `${f.file}:${f.line}`, about: `${f.message}\n\n${f.remediation}`, rule: f.ruleId, file: f.file, line: f.line })),
    };
  }).filter((g) => g.items.length);
  const isTest = (path) => /(^|\/)(tests?|fixtures|testdata)\//.test(path);
  const contracts = passes(kept).functions.filter((f) => !isTest(f.file)).map((f) => {
    const said = answers(f);
    // A way out counts as weak, and what can't be tried goes last.
    const refuses = f.verdict === "several" ? f.strength : f.verdict === "always" ? 0 : said && !said.loose ? 100 : null;
    return { name: f.name, file: f.file, line: f.line, refuses, note: refuses === null ? "not decided" : `refuses ${refuses}%`, about: said?.text ?? "This contract is too complex to try values in." };
  }).sort((a, b) => (a.refuses ?? 101) - (b.refuses ?? 101) || (a.file < b.file ? -1 : a.file > b.file ? 1 : a.line - b.line));
  const group = (name, severity, wanted) => {
    const items = contracts.filter(wanted);
    return { name, severity, note: counted(items.length, "contract"), items };
  };
  return {
    score: [score, covered].filter(Boolean).join(", "),
    findings,
    contracts: [
      group("Let wrong answers through", "medium", (c) => c.refuses !== null && c.refuses < 100),
      group("One answer fits", "good", (c) => c.refuses === 100),
      group("Not decided", "info", (c) => c.refuses === null),
    ].filter((g) => g.items.length),
  };
}
