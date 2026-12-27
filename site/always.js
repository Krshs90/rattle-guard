// RG057: a contract that one fixed answer always meets, such as `false` for
// `result ≡ true → P`. It goes by how the claim is built, whatever its parts mean, so it
// holds for every input. The same code as `src/always.rs`; `scripts/check_parity.mjs`
// compares the two.
import { findWord, trim } from "./engine.js";

const MOST_LENGTH = 6000;
const MOST_DEPTH = 40;
const bytes = new TextEncoder();
const OPENS_ALL = ["λ", "let", "elim", "if", "case", "¬", "Σ"];

// The answer that always fits, as code, or null.
export function alwaysFits(decl) {
  if (decl.returnType === null || decl.returnType === undefined) return null;
  const of = trim(decl.returnType);
  const tried = of === "bool" ? ["false", "true"] : ["u8", "u16", "u32", "u64", "u128", "usize"].includes(of) ? ["0"] : of.startsWith("Option<") ? ["None"] : of.startsWith("Result<") ? ["Err"] : [];
  // What it leaves in a `&mut`, does to the world or says in a `spec` counts too.
  const isPlain = decl.clauses.every((c) => !c.io && ["ensures", "requires", "total_if", "panics_only_if"].includes(c.keyword));
  if (!tried.length || decl.hasMutParam || !isPlain || !decl.params.split(",").some((p) => trim(p))) return null;
  const claims = decl.clauses.filter((c) => c.keyword === "ensures").map((c) => c.body);
  if (!claims.some((c) => findWord(c, "result") !== -1) || claims.some((c) => bytes.encode(c).length > MOST_LENGTH)) return null;
  const found = tried.find((v) => claims.every((c) => fits(c, v, 0)));
  // It asks for exactly that answer, as a check that never fails does.
  const isAsked = (one) => {
    const [sign, other] = compared(unwrapped(one)) ?? [];
    return sign === "≡" && other === found;
  };
  return found === undefined || claims.some((c) => splitAll(unwrapped(c), "×").some(isAsked)) ? null : found;
}

// The same contract with the other half too: `result ≡ true ↔ P` for `result ≡ true → P`.
export function bothWays(decl) {
  if (!["true", "false"].includes(alwaysFits(decl))) return null;
  const claims = decl.clauses.filter((c) => c.keyword === "ensures");
  const parts = claims.length === 1 ? splitFirst(unwrapped(claims[0].body), "→") : null;
  if (!parts) return null;
  const [left, right] = parts.map(unwrapped);
  const [sign, other] = compared(left) ?? [];
  if (sign !== "≡" || !["true", "false"].includes(other) || findWord(right, "result") !== -1) return null;
  return /[→↔⊎×¬λ[|\n]/u.test(right) ? `${left} ↔ (${right})` : `${left} ↔ ${right}`;
}

// Whether a claim holds with this as the result, whatever else is in it.
function fits(text, value, depth) {
  const claim = unwrapped(text);
  if (depth > MOST_DEPTH) return false;
  const branch = branchOf(claim, value);
  if (branch !== null) return fits(branch, value, depth + 1);
  // These reach to the end, so nothing after one stands alone.
  if (hasTop(claim, "↔") || startsAWord(claim, OPENS_ALL)) return false;
  const arrow = splitFirst(claim, "→");
  if (arrow) {
    const left = unwrapped(arrow[0]);
    return isBinder(left) ? fits(arrow[1], value, depth + 1) : refuses(left, value, depth + 1) || fits(arrow[1], value, depth + 1);
  }
  const any = splitAll(claim, "⊎");
  if (any.length > 1) return any.some((c) => fits(c, value, depth + 1));
  const all = splitAll(claim, "×");
  if (all.length > 1) return all.every((c) => isNumberBinder(unwrapped(c)) || fits(c, value, depth + 1));
  if (claim === "⊤") return true;
  const [sign, other] = compared(claim) ?? [];
  if (sign === "≡") return other === value;
  if (sign === "≢") return isAnother(other, value);
  // Nothing is below 0.
  return sign === "≤" && value === "0";
}

// Whether a claim fails with this as the result, whatever else is in it.
function refuses(text, value, depth) {
  const claim = unwrapped(text);
  if (depth > MOST_DEPTH || hasTop(claim, "→") || hasTop(claim, "↔") || startsAWord(claim, OPENS_ALL)) return false;
  const any = splitAll(claim, "⊎");
  if (any.length > 1) return any.every((c) => refuses(c, value, depth + 1));
  const all = splitAll(claim, "×");
  if (all.length > 1) return all.some((c) => refuses(c, value, depth + 1));
  const [sign, other] = compared(claim) ?? [];
  if (sign === "≡") return isAnother(other, value);
  if (sign === "≢") return other === value;
  return sign === ">" && other === "0" && value === "0";
}

// What a claim says of the result, with the result on the left. `>` is only for `0 < result`.
function compared(claim) {
  for (const sign of ["≡", "≢", "≤", "<"]) {
    const parts = splitAll(claim, sign);
    if (parts.length !== 2) continue;
    const [a, b] = parts.map(unwrapped);
    if (a === "result" && b !== "result") return [sign, b];
    if (a !== "result" && b === "result") return sign === "<" ? [">", a] : sign === "≤" ? null : [sign, a];
    return null;
  }
  return null;
}

// Whether a value is surely not this one, by how it's written.
function isAnother(other, value) {
  if (value === "false") return other === "true";
  if (value === "true") return other === "false";
  if (value === "None") return /^Some[ (]/.test(other);
  if (value === "Err") return /^Ok[ (]/.test(other);
  return /^\d+$/.test(other) && /[1-9]/.test(other);
}

// The part of `elim result [ Some i ↦ P | None ↦ Q ]` for this value.
function branchOf(claim, value) {
  if (!claim.startsWith("elim")) return null;
  let rest = trim(claim.slice(4));
  if (!rest.startsWith("result")) return null;
  rest = trim(rest.slice(6));
  if (!rest.startsWith("[") || !rest.endsWith("]") || rest.length < 2) return null;
  for (const one of splitAll(rest.slice(1, -1), "|")) {
    const found = splitFirst(one, "↦");
    const pattern = found ? trim(found[0]) : "";
    // Whatever the error is.
    if (found && (pattern === value || (value === "Err" && pattern.startsWith("Err ")))) return found[1];
  }
  return null;
}

// `(n : ℕ)` or `(value : T)`, which only names something.
const isBinder = (text) => hasTop(text, ":") && !hasTop(text, "≡");
const isNumberBinder = (text) => trim(splitFirst(text, ":")?.[1] ?? "") === "ℕ";

const startsAWord = (text, words) => words.some((w) => text.startsWith(w) && (!/^[a-z]+$/.test(w) || !/^[\p{Alphabetic}\p{N}_]/u.test(text.slice(w.length))));

// The text without the brackets around all of it.
function unwrapped(given) {
  let text = trim(given);
  while (text.length > 1 && text.startsWith("(") && text.endsWith(")")) {
    const inner = text.slice(1, -1);
    let depth = 0;
    for (const c of inner) {
      depth += "([{".includes(c) - ")]}".includes(c);
      if (depth < 0) return text;
    }
    text = trim(inner);
  }
  return text;
}

// Where a sign stands outside of brackets.
function tops(text, sign) {
  const out = [];
  let depth = 0;
  for (let at = 0; at < text.length; at += 1) {
    if (depth === 0 && text.startsWith(sign, at)) out.push(at);
    depth += "([{".includes(text[at]) - ")]}".includes(text[at]);
  }
  return out;
}
const hasTop = (text, sign) => tops(text, sign).length > 0;
function splitFirst(text, sign) {
  const [at] = tops(text, sign);
  return at === undefined ? null : [text.slice(0, at), text.slice(at + sign.length)];
}
function splitAll(text, sign) {
  const out = [];
  let from = 0;
  for (const at of tops(text, sign)) {
    out.push(text.slice(from, at));
    from = at + sign.length;
  }
  return [...out, text.slice(from)];
}
