// What a setting of CI or of Bazel comes down to, however it is written. The same as
// `src/settings.rs`, without `--diff`.

// The parts of an expression between a sign, outside of brackets and quotes.
function splitAtTop(text, sign) {
  const out = [];
  let [from, depth, isText] = [0, 0, false];
  for (let i = 0; i < text.length; i += 1) {
    const c = text[i];
    if (c === "'") isText = !isText;
    else if (!isText) depth += "([".includes(c) - ")]".includes(c);
    if (!isText && depth === 0 && i >= from && text.startsWith(sign, i)) {
      out.push(text.slice(from, i));
      from = i + sign.length;
    }
  }
  out.push(text.slice(from));
  return out;
}

// A number, a text in quotes or `true`, `false` and `null`, in one spelling.
function literal(raw) {
  const value = raw.trim();
  const lower = lowercase(value);
  if (["true", "false", "null"].includes(lower) || /^[0-9]{1,15}$/.test(value)) return lower.replace(/^0+/, "") || "0";
  return /^'[^']*'$/.test(value) ? `'${lower.slice(1, -1)}` : null;
}
const lowercase = (text) => text.replace(/[A-Z]/g, (c) => c.toLowerCase());

// Whether an expression of a workflow is always true or always false, if it is.
function constant(raw, depth = 0) {
  let value = raw.trim();
  if (depth > 8 || value === "") return null;
  // In YAML, quotes change nothing here. Inside an expression, they make a text.
  if (depth === 0) {
    for (const quote of ['"', "'"]) {
      if (value.length < 2 || !value.startsWith(quote) || !value.endsWith(quote)) continue;
      if (!value.slice(1, -1).includes(quote)) value = value.slice(1, -1).trim();
    }
    if (value.length > 4 && value.startsWith("${{") && value.endsWith("}}") && !value.slice(3, -2).includes("}}")) value = value.slice(3, -2).trim();
  }
  for (const [sign, isAny] of [["||", true], ["&&", false]]) {
    const parts = splitAtTop(value, sign);
    if (parts.length < 2) continue;
    const all = parts.map((p) => constant(p, depth + 1));
    return all.includes(isAny) ? isAny : all.every((t) => t !== null) ? !isAny : null;
  }
  for (const [sign, isSame] of [["==", true], ["!=", false]]) {
    const parts = splitAtTop(value, sign);
    if (parts.length !== 2) continue;
    const [a, b] = parts.map(literal);
    return a === null || b === null ? null : (a === b) === isSame;
  }
  if (value.startsWith("!")) {
    const rest = constant(value.slice(1), depth + 1);
    return rest === null ? null : !rest;
  }
  if (value.length > 1 && value.startsWith("(") && value.endsWith(")")) return constant(value.slice(1, -1), depth + 1);
  const known = literal(value);
  return known === null ? null : !["false", "0", "null", "'"].includes(known);
}

const SWITCHES = ["if", "continue-on-error", "allow_failure", "condition", "enabled"];
const switchOf = (line) => {
  const [, name, value] = /^["']*(if|continue-on-error|allow_failure|condition|enabled)["']*\s*:([^]*)$/.exec(line) ?? [];
  return name ? [name, value] : null;
};

// What a line lets happen: `if: false` or `continue-on-error: true`, alone or in `{ .. }`.
function lets(raw, tools) {
  let line = tools.trim(raw);
  if (line.startsWith("#") || line.startsWith("//")) return [];
  if (line.includes(" #")) line = line.slice(0, line.indexOf(" #"));
  line = tools.wordsOf(line).join(" ").replace(/^(- )+/, "");
  const whole = switchOf(line);
  if (whole) return [[whole[0], constant(whole[1])]];
  if (!line.startsWith("{") || line.includes("run: |")) return [];
  const out = [];
  for (const name of SWITCHES) {
    const at = line.indexOf(`${name}:`);
    if (at === -1 || !/[{,]$/.test(line.slice(0, at).trimEnd())) continue;
    let value = splitAtTop(line.slice(at + name.length + 1), ",")[0];
    const count = (c) => value.split(c).length - 1;
    if (count("}") > count("{") && value.trimEnd().endsWith("}")) value = value.trimEnd().slice(0, -1);
    out.push([name, constant(value)]);
  }
  return out;
}

// The lines, from 0, of the step or job that a command is in and that hold for it.
function switches(lines, at) {
  const indent = (line) => line.length - line.trimStart().length;
  const isTold = (l) => l.trim() !== "" && !l.trimStart().startsWith("#");
  const isSwitch = (raw) => {
    const line = raw.trimStart().replace(/^(- )+/, "").replace(/^["'{ ]+/, "");
    return switchOf(line) !== null || (raw.includes("continue-on-error:") && lines[at].includes("{"));
  };
  let first = at;
  while (first >= 0 && !(lines[first].trimStart().startsWith("- ") && indent(lines[first]) <= indent(lines[at]))) first -= 1;
  if (first < 0) return [];
  const out = [];
  const inside = (start, from) => {
    let end = start + 1;
    while (end < lines.length && (!isTold(lines[end]) || indent(lines[end]) > from)) end += 1;
    return end;
  };
  const from = indent(lines[first]);
  for (let i = first; i < inside(first, from); i += 1) {
    if ((i === first || indent(lines[i]) === from + 2) && isSwitch(lines[i])) out.push(i);
  }
  // `steps:` is beside the settings of its job.
  let steps = first - 1;
  while (steps >= 0 && lines[steps].trim() !== "steps:") steps -= 1;
  if (steps < 0) return out;
  const level = indent(lines[steps]);
  let job = steps - 1;
  while (job >= 0 && !(isTold(lines[job]) && indent(lines[job]) < level)) job -= 1;
  if (job < 0) return out;
  const end = inside(job, indent(lines[job]));
  for (let i = job + 1; i < end; i += 1) if (indent(lines[i]) === level && isSwitch(lines[i])) out.push(i);
  return out;
}

// What lets the step of a workflow or its job fail, or keeps it from running.
export function stepSetting(lines, at, tools) {
  for (const i of switches(lines, at)) {
    const found = lets(lines[i], tools);
    if (found.some(([name, is]) => name === "continue-on-error" && is === true)) return "continue-on-error: true";
    if (found.some(([name, is]) => name === "if" && is === false)) return "if: false";
  }
  return null;
}

// Whether a word of a command, with the one after it, builds without checking a proof.
// Bazel takes `no`, `F` and `0` for false too, in any case.
export function proofsOff(word, next) {
  const cut = word.indexOf("=");
  const isPair = cut === -1 && ["--output_groups", "--define"].includes(word);
  const flag = cut === -1 ? word : word.slice(0, cut);
  const value = (cut === -1 ? (isPair ? next : "") : word.slice(cut + 1)).replace(/^["']+|["']+$/g, "");
  if (["--norun_validations", "--nobuild", "--unproved"].includes(flag)) return true;
  if (flag === "--run_validations" || flag === "--build") return /^(false|no|0|f|n)$/i.test(value);
  if (flag === "--define") return value === "proofs=off";
  if (flag !== "--output_groups") return false;
  const groups = value.split(",").map((g) => g.trim());
  return groups.includes("-_validation") || (value !== "" && groups.every((g) => g === "code" || g === "none"));
}

// The first flag of a command with which it proves nothing, as it is written, or undefined.
export function offFlag(raw) {
  const words = raw.map((w) => w.replace(/^["';()`]+|["';()`]+$/g, ""));
  for (const [i, word] of words.entries()) {
    const next = words[i + 1] ?? "";
    if (proofsOff(word, next)) return !word.includes("=") && next && !proofsOff(word, "") ? `${word} ${next}` : word;
  }
  return undefined;
}
