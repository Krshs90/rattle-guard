// `// rattle-guard: allow RG026 -- why`: a finding that a person has looked at and accepts.
// It stays in the report with its reason, and no longer fails a build. The same code as
// `src/allow.rs`; `scripts/check_parity.mjs` compares the two.
import { RULES, cleanRt, lineIndex, parseFns, splitLines, trim } from "./engine.js";
import { withMacros } from "./macros.js";

const MARK = "rattle-guard: allow ";
const MOST_REASON = 300;
const NEVER = ["RG012", "RG015", "RG022", "RG024", "RG028", "RG029", "RG038", "RG041", "RG043", "RG047", "RG048", "RG049"];

// The comment for an editor to put above a line, up to where the reason goes, or null if
// a comment can't allow this rule. Without a reason it allows nothing.
export function allowComment(file, rule) {
  const def = RULES.find((r) => r.id === rule);
  if (!def || def.severity === "critical" || NEVER.includes(rule)) return null;
  return `${file.endsWith(".rt") ? "//" : file.endsWith(".antt") ? "--" : "#"} ${MARK}${rule} -- `;
}

// Every such comment in a file.
export function readAllows(file, raw) {
  if (!raw.includes(MARK)) return [];
  const lines = splitLines(raw);
  const isRt = file.endsWith(".rt");
  const sign = isRt ? "//" : file.endsWith(".antt") ? "--" : "#";
  // Each function's first line, and the line where its contract ends.
  const headers = new Map();
  if (isRt) {
    const chars = cleanRt(withMacros(raw));
    const at = lineIndex(chars);
    for (const d of parseFns(chars)) if (!headers.has(at(d.offset)[0])) headers.set(at(d.offset)[0], at(d.headerEnd)[0]);
  }
  const mark = `${sign} ${MARK}`;
  const isBlank = (l) => !trim(lines[l - 1] ?? "");
  const isNote = (l) => trim(lines[l - 1]).startsWith(sign) || (isRt && trim(lines[l - 1]).startsWith("#"));
  const out = [];
  lines.forEach((text, i) => {
    const at = text.indexOf(mark);
    if (at === -1) return;
    const line = i + 1;
    let last = line;
    if (!trim(text.slice(0, at))) {
      last += 1;
      while (!isBlank(last) && isNote(last)) last += 1;
      // A build target or a definition, down to the next empty line.
      if (!isRt) while (!isBlank(last + 1)) last += 1;
      last = headers.get(last) ?? last;
    }
    out.push(parse(text.slice(at + mark.length), line, last));
  });
  return out;
}

function parse(text, line, last) {
  const cut = text.indexOf("--");
  const head = cut === -1 ? text : text.slice(0, cut);
  const day = head.indexOf(" until ");
  const allow = {
    line,
    lines: [line, last],
    rules: (day === -1 ? head : head.slice(0, day)).split(/[, ]/).filter(Boolean).map((r) => r.replace(/[a-z]/g, (c) => c.toUpperCase())),
    until: day === -1 ? null : trim(head.slice(day + 7)),
    reason: cut === -1 ? "" : Array.from(trim(text.slice(cut + 2))).slice(0, MOST_REASON).join(""),
  };
  const never = allow.rules.find((r) => NEVER.includes(r));
  allow.fault =
    !allow.rules.length || allow.rules.some((r) => !RULES.some((k) => k.id === r)) ? "it doesn't name a rule, as in `allow RG026 -- why`" :
    never ? `a comment can't answer ${never}, so a person has to judge that one in the change itself` :
    allow.reason.split(/\s+/).filter(Boolean).length < 2 ? "it gives no reason, as in `allow RG026 -- it only reads its own folder`" :
    allow.until !== null && !/^\d{4}-(0[1-9]|1[0-2])-(0[1-9]|[12]\d|3[01])$/.test(allow.until) ? "its last day has to be written as in `until 2027-03-01`" :
    allow.until !== null && allow.until < new Date().toISOString().slice(0, 10) ? `it ended on ${allow.until}` : null;
  return allow;
}

// Marks what the comments of one file accept, and says which of them do nothing.
export function applyAllows(file, allows, findings, isOff) {
  const out = [];
  for (const { line, lines, rules, until, reason, fault } of allows) {
    if (fault) {
      out.push([line, `This comment allows nothing: ${fault}.`]);
      continue;
    }
    for (const rule of rules) {
      const all = findings.filter((f) => f.file === file && f.ruleId === rule && f.line >= lines[0] && f.line <= lines[1]);
      for (const f of all) if (f.severity !== "critical") f.allowed = until ? `${reason} (until ${until})` : reason;
      if (all.some((f) => f.severity === "critical")) out.push([line, `This comment can't allow ${rule} here, since that finding is Critical.`]);
      else if (!all.length && !isOff(rule)) out.push([line, `This comment allows ${rule}, and there is no such finding here any more. Take it out, so that it can't hide a new one.`]);
    }
  }
  return out;
}
