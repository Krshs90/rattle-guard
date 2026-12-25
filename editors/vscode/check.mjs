// What to show for one file. This knows nothing of the editor.
import { auditFiles, cleanRt, isScannablePath, lineIndex, parseFns } from "./engine/engine.js";
import { passes } from "./engine/passes.js";
import { crateOf } from "./engine/specs.js";

export { crateOf, isScannablePath };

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
  if (settings.ignore.some((p) => isUnder(path, p))) return { findings: [], lenses: [] };
  const files = { ...context, [path]: text };
  const wanted = SEVERITIES.indexOf(least);
  const findings = auditFiles(files).findings.filter(
    (f) => f.file === path && SEVERITIES.indexOf(f.severity) >= wanted && !settings.disabled.has(f.ruleId),
  );
  const lenses = !path.endsWith(".rt") ? [] : passes(files).functions
    .filter((f) => f.file === path)
    .map((f) => ({ line: f.line, isWhole: !/\b(specs|types)\./.test(contractAt(text, f.line) ?? "specs."), ...answers(f) }))
    .filter((l) => l.text);
  return { findings, lenses };
}

// The contract of the function that starts on this line, for the lab's link.
export function contractAt(text, line) {
  const chars = Array.from(cleanRt(text));
  const locate = lineIndex(chars);
  const found = parseFns(chars).find((f) => locate(f.offset)[0] === line);
  if (!found) return null;
  return `pub ${Array.from(text).slice(found.offset, found.headerEnd).join("").trim()}`.slice(0, 4000);
}

export function labLink(contract) {
  const code = Buffer.from(contract, "utf8").toString("base64url");
  return `https://krshs90.github.io/rattle-guard/#lab=${code}`;
}
