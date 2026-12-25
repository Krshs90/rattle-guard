// Answers that a contract lets a function return. The same code as
// `src/passes.rs`; `scripts/check_parity.mjs` compares the two.
import {
  cleanRt, findWord, lineIndex, normalizeWs, opaqueType, parseFns, splitConjuncts, splitTopLevelCommas, trim,
} from "./engine.js";
import { U128, bool, evaluate, isPlainName, minus1, num, parse, plus1, sizeOf } from "./eval.js";
import { citesOwn, crateOf, expand, readSpecs } from "./specs.js";

const U32 = (1n << 32n) - 1n;
// A `usize` has at least 32 bits, and no value here needs more.
const LARGEST = { u8: 255n, u16: 65535n, u32: U32, usize: U32, u64: (1n << 64n) - 1n, u128: U128 - 1n };

// `true` for a boolean, or the largest number.
export function readType(text) {
  const ty = trim(text);
  if (ty === "bool") return true;
  return Object.hasOwn(LARGEST, ty) ? LARGEST[ty] : null;
}
const least = (ty) => (ty === true ? bool(false) : num(0n));

const ensuresText = (decl) => decl.clauses.filter((c) => c.keyword === "ensures" && !c.io).map((c) => normalizeWs(c.body));
const requiresText = (decl) => decl.clauses.filter((c) => c.keyword === "requires").map((c) => c.body);

// The parameters, if each has a plain name and a type that this can try, or null.
export function readParams(decl) {
  const params = [];
  for (const param of splitTopLevelCommas(decl.params)) {
    if (!trim(param)) continue;
    const idx = param.indexOf(":");
    if (idx === -1) return null;
    const name = trim(trim(param.slice(0, idx)).replace(/^mut /, ""));
    const typeName = trim(param.slice(idx + 1));
    const type = readType(typeName);
    if (!isPlainName(name) || name === "result" || params.length === 4 || type === null) return null;
    // Two of one name don't compile, and a clause couldn't say which it means.
    if (params.some((p) => p.name === name)) return null;
    params.push({ name, type, typeName });
  }
  return params;
}

// A contract of these parameters that says nothing.
export const blankContract = (name, line, params, result) => ({
  name, line, params, result, requires: [], ensures: [{ is: { t: "prop", v: true } }], text: [], requiresText: [], paramsText: "",
});

// Reads a contract, or returns null if any part of it isn't understood.
function readContract(decl, line, specs) {
  const result = decl.returnType === null ? null : readType(decl.returnType);
  if (result === null) return null;
  const params = readParams(decl);
  if (!params) return null;
  const requires = [];
  const ensures = [];
  for (const { keyword, io, body } of decl.clauses) {
    if (!io && (keyword === "ensures" || keyword === "requires")) {
      let expr = parse(body);
      if (expr && citesOwn(expr)) expr = specs ? expand(specs, expr) : null;
      if (!expr) return null;
      (keyword === "ensures" ? ensures : requires).push(expr);
    } else if (keyword !== "panics_only_if" && keyword !== "total_if") return null;
  }
  if (!ensures.length) return null;
  const contract = {
    name: decl.name, line, params, result, requires, ensures,
    text: ensuresText(decl), requiresText: requiresText(decl), paramsText: decl.params,
  };
  // An unknown name or a type error shows on any input.
  const scope = scopeOf(contract, params.map((p) => least(p.type)));
  scope.set("result", least(result));
  const isClaim = (e) => evaluate(e, scope)?.t === "prop";
  return requires.every(isClaim) && ensures.every(isClaim) ? contract : null;
}

export function scopeOf(contract, inputs) {
  const scope = new Map();
  contract.params.forEach((p, i) => scope.set(p.name, inputs[i]));
  return scope;
}

export function constantsOf(contract) {
  const out = new Set();
  const walk = (e) => {
    if (e.is?.t === "num") [minus1(e.is.v), e.is.v, plus1(e.is.v)].forEach((v) => out.add(v));
    else if (e.args) e.args.forEach(walk);
    else if (e.op) [e.left, e.right].forEach(walk);
  };
  [...contract.requires, ...contract.ensures].forEach(walk);
  return out;
}
const sorted = (set) => [...set].sort((a, b) => (a < b ? -1 : a > b ? 1 : 0));

export const accepts = (contract, inputs) => {
  const scope = scopeOf(contract, inputs);
  return contract.requires.every((e) => evaluate(e, scope)?.v === true);
};

// The most operations to spend on one contract, or nearly.
const MAX_WORK = 3_000_000;
const TRIES = [0, 14, 14, 9, 6];

// Inputs that meet its `requires`. The first ones make the best examples.
export function inputsOf(contract, constants) {
  const tries = TRIES[contract.params.length];
  const lists = contract.params.map(({ type }, i) => {
    if (type === true) return [bool(true), bool(false)];
    const small = [0, 1, 2, 3].map((k) => BigInt((i + 1 + k) % 5));
    const list = new Set();
    for (const n of [...small, 0n, type, ...sorted(constants), 10n]) if (n <= type && list.size < tries) list.add(n);
    return [...list].map(num);
  });
  let all = [[]];
  for (const list of lists) all = all.flatMap((head) => list.map((value) => [...head, value]));
  all = all.filter((inputs) => accepts(contract, inputs));
  // A long claim gets fewer inputs, so that none takes long.
  const size = contract.ensures.reduce((n, e) => n + sizeOf(e), 0);
  return all.slice(0, Math.max(8, Math.floor(MAX_WORK / (size * 256))));
}

const BOTH = [bool(false), bool(true)];
const BYTES = Array.from({ length: 256 }, (_, i) => num(BigInt(i)));
const triesAll = (contract) => contract.result === true || contract.result === 255n;

export const mostTried = (contract) => contract.result;
export const allowsFor = (contract, inputs, result) => allows(contract, scopeOf(contract, inputs), result);
export const answersTried = (...args) => resultsOf(...args);

function resultsOf(contract, inputs, constants) {
  if (contract.result === true) return BOTH;
  if (contract.result === 255n) return BYTES;
  const scope = scopeOf(contract, inputs);
  const near = new Set([0n, 1n, 2n, contract.result, ...constants]);
  const walk = (e) => {
    const value = evaluate(e, scope);
    if (value?.t === "num") [minus1(value.v), value.v, plus1(value.v)].forEach((v) => near.add(v));
    if (e.args) e.args.forEach(walk);
    else if (e.op) [e.left, e.right].forEach(walk);
  };
  contract.ensures.forEach(walk);
  for (const value of scope.values()) if (value.t === "num") near.add(value.v);
  return sorted(near).filter((n) => n <= contract.result).map(num);
}

// Whether it lets the function return this, or null if a number got too big.
function allows(contract, scope, result) {
  scope.set("result", result);
  let all = true;
  for (const expr of contract.ensures) {
    const value = evaluate(expr, scope);
    if (!value) return null;
    all = all && value.t === "prop" && value.v;
  }
  return all;
}

export const show = (value) => String(value.v);
export const callOf = (contract, inputs) => `${contract.name}(${inputs.map(show).join(", ")})`;

// Up to four values, with the last one of a longer list.
function listOf(values) {
  const names = values.map(show);
  const last = names.at(-1);
  if (names.length < 2) return names[0] ?? "";
  if (names.length <= 4) return `${names.slice(0, -1).join(", ")} or ${last}`;
  return `${names.slice(0, 3).join(", ")} … ${last}`;
}

export function judge(contract) {
  const constants = constantsOf(contract);
  const inputs = inputsOf(contract, constants);
  let several = null;
  let nothing = null;
  let unsure = !inputs.length;
  for (const input of inputs) {
    const fit = [];
    const scope = scopeOf(contract, input);
    for (const result of resultsOf(contract, input, constants)) {
      const allowed = allows(contract, scope, result);
      if (allowed === null) return { verdict: "unknown" };
      if (allowed) fit.push(result);
    }
    if (!fit.length) {
      // Of a large type, only some results were tried.
      if (!triesAll(contract)) unsure = true;
      else nothing ??= { verdict: "nothing", call: callOf(contract, input) };
    }
    if (fit.length > 1) several ??= { verdict: "several", tried_all: triesAll(contract), call: callOf(contract, input), answers: listOf(fit) };
  }
  if (several || nothing) return several ?? nothing;
  return unsure ? { verdict: "unknown" } : { verdict: "one", inputs_tried: inputs.length };
}

// The `t` of a claim `result ≡ t`, if one of the clauses makes it outright.
// Whatever `t` is, only one answer equals it, so this needs no value for `t`.
function pinnedTo(decl) {
  const ty = decl.returnType;
  if (ty === null || opaqueType(ty) || ["fn", "dyn", "impl"].some((w) => findWord(ty, w) !== -1)) return null;
  for (const { keyword, io, body } of decl.clauses) {
    // With a colon there may be a quantifier, as in `(n : ℕ) × result ≡ n`.
    if (keyword !== "ensures" || io || body.includes(":") || body.includes("--")) continue;
    for (const conjunct of splitConjuncts(body)) {
      let part = trim(conjunct);
      while (part.startsWith("(") && part.endsWith(")") && part.length > 1 && !/[()×]/.test(part.slice(1, -1))) {
        part = trim(part.slice(1, -1));
      }
      if (!part.startsWith("result ≡ ")) continue;
      const term = normalizeWs(part.slice(9));
      const isTerm = term && !/[→↔⊎∨≡≢⇒]/.test(term) && !term.split(" ").some((w) => w === "let" || w === "in" || w === "λ")
        && findWord(term, "result") === -1;
      if (isTerm) return term;
    }
  }
  return null;
}

// An empty answer, `None` or an `Err`, that the only clause always accepts, as
// in `elim result [ Some n ↦ P n | None ↦ ⊤ ]`.
function alwaysFits(decl) {
  const promises = decl.clauses.filter((c) => c.keyword === "ensures" || c.keyword === "spec");
  if (promises.length !== 1 || promises[0].io || promises[0].keyword === "spec") return null;
  const body = normalizeWs(promises[0].body);
  if (!body.startsWith("elim result [ ") || !body.endsWith(" ]") || body.length < 16) return null;
  const cases = [""];
  let depth = 0;
  for (const ch of body.slice(14, -2)) {
    if (ch === "(" || ch === "[") depth += 1;
    else if (ch === ")" || ch === "]") depth -= 1;
    if (ch === "|" && depth === 0) cases.push("");
    else cases[cases.length - 1] += ch;
  }
  for (const text of cases) {
    const at = text.indexOf("↦");
    if (at === -1) return null;
    const pattern = trim(text.slice(0, at));
    const isError = pattern.startsWith("Err ") && (isPlainName(pattern.slice(4)) || pattern === "Err _");
    if ((pattern === "None" || isError) && trim(text.slice(at + 1)) === "⊤") return isError ? "Err" : "None";
  }
  return null;
}

export function functionsOf(raw, specs) {
  const chars = Array.from(cleanRt(raw));
  const clean = chars.join("");
  const locate = lineIndex(chars);
  // A ghost member can give the prelude's name another meaning.
  const odd = /ghost m(in|ax)[ :]/.test(clean);
  return parseFns(chars)
    .filter((d) => (d.isPub || d.name === "main") && d.returnType !== "!")
    .map((decl) => {
      const line = locate(decl.offset)[0];
      return { decl, line, contract: odd ? null : readContract(decl, line, specs), pinned: pinnedTo(decl) };
    });
}

// The public functions with an `ensures`.
const promisesOf = (raw, specs) => functionsOf(raw, specs).filter((f) => f.decl.has("ensures"));

// What each public contract in these files lets through.
export function passes(filesMap) {
  const functions = [];
  const specs = readSpecs(filesMap);
  for (const file of Object.keys(filesMap).filter((f) => f.endsWith(".rt")).sort()) {
    for (const f of promisesOf(filesMap[file], specs.get(crateOf(file)))) {
      let verdict = f.contract ? judge(f.contract) : { verdict: "unknown" };
      if (verdict.verdict === "unknown" && f.pinned !== null) verdict = { verdict: "pinned", to: f.pinned };
      const empty = verdict.verdict === "unknown" ? alwaysFits(f.decl) : null;
      if (empty) verdict = { verdict: "always", answer: empty };
      functions.push({ name: f.decl.name, file, line: f.line, ensures: ensuresText(f.decl), ...verdict });
    }
  }
  return { functions };
}

// For the contract lab: the first function of a file that this can evaluate.
// `answersFor` gives which bytes or booleans fit an input, or null if the
// input doesn't meet `requires`.
export function explore(raw) {
  const all = promisesOf(raw);
  const found = all.find((f) => f.contract);
  if (!found) return { pinned: all.find((f) => f.pinned !== null)?.pinned ?? null, any: all.length > 0 };
  const { contract } = found;
  return {
    name: contract.name,
    params: contract.params.map((p) => ({ name: p.name, isBool: p.type === true, most: p.type === true ? 1n : p.type })),
    result: contract.result === true ? "bool" : contract.result === 255n ? "u8" : "wide",
    verdict: judge(contract),
    answersFor(values) {
      const inputs = values.map((v, i) => (contract.params[i].type === true ? bool(Boolean(v)) : num(BigInt(v))));
      if (!accepts(contract, inputs)) return null;
      const scope = scopeOf(contract, inputs);
      return resultsOf(contract, inputs, constantsOf(contract)).map((r) => ({ value: show(r), fits: allows(contract, scope, r) === true }));
    },
  };
}
