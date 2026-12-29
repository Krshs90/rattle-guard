// Answers that a contract lets a function return. The same code as
// `src/passes.rs`; `scripts/check_parity.mjs` compares the two.
import {
  cleanRt, findWord, lineIndex, normalizeWs, opaqueType, parseFns, splitConjuncts, splitTopLevelCommas, trim,
} from "./engine.js";
import { NOTHING, U128, bool, evaluate, isPlainName, list, minus1, num, parse, plus1, sizeOf, some } from "./eval.js";
import { openOuts, outsOf, pinnedOuts, readChanged, verdictOfChanged } from "./changed.js";
import { withMacros } from "./macros.js";
import { citesOwn, crateOf, expand, readSpecs } from "./specs.js";

const U32 = (1n << 32n) - 1n;
// A `usize` has at least 32 bits, and no value here needs more.
const LARGEST = { u8: 255n, u16: 65535n, u32: U32, usize: U32, u64: (1n << 64n) - 1n, u128: (1n << 128n) - 1n };

// `true` for a boolean, or the largest number. `{ maybe }` and `{ list }` have
// the type that they hold.
export function readType(text) {
  const ty = trim(text);
  if (ty.startsWith("Option<") && ty.endsWith(">")) {
    const maybe = readType(ty.slice(7, -1));
    return isPlainType(maybe) ? { maybe } : null;
  }
  const items = ty.startsWith("Vec<") && ty.endsWith(">") ? ty.slice(4, -1)
    : ty.startsWith("[") && ty.endsWith("]") && ty.length > 1 ? ty.slice(1, -1) : null;
  if (items !== null) {
    const held = readType(items);
    return typeof held === "bigint" ? { list: held } : null;
  }
  if (ty === "bool") return true;
  return Object.hasOwn(LARGEST, ty) ? LARGEST[ty] : null;
}
export const isPlainType = (ty) => ty === true || typeof ty === "bigint";
export function least(ty) {
  if (ty === true) return bool(false);
  if (typeof ty === "bigint") return num(0n);
  return ty.list ? list([]) : NOTHING;
}
// The least that isn't empty.
export function full(ty) {
  if (isPlainType(ty)) return least(ty);
  return ty.list ? list([0n]) : some(least(ty.maybe));
}

export const ensuresText = (decl) => decl.clauses.filter((c) => c.keyword === "ensures" && !c.io).map((c) => normalizeWs(c.body));
const requiresText = (decl) => decl.clauses.filter((c) => c.keyword === "requires").map((c) => c.body);

// Every parameter, or null if a clause speaks of one whose type this can't try. One
// without a type is one that no clause speaks of, so the contract says the same
// whatever it holds.
function everyParam(decl) {
  const params = [];
  for (const param of splitTopLevelCommas(decl.params)) {
    if (!trim(param)) continue;
    const idx = param.indexOf(":");
    const name = idx === -1 ? "self" : trim(trim(param.slice(0, idx)).replace(/^mut /, ""));
    // Behind a `&`, a clause sees the value as `x.now`.
    const whole = idx === -1 ? "" : trim(param.slice(idx + 1));
    const isRef = whole.startsWith("&");
    const typeName = isRef ? trim(whole.slice(1)).replace(/^'[\p{Alphabetic}\p{N}\p{ID_Continue}_]*/u, "") : whole;
    const type = readType(typeName);
    if (!isPlainName(name) || name === "result" || params.filter((p) => p.type !== null).length === 4) return null;
    // Two of one name don't compile, and a clause couldn't say which it means.
    if (params.some((p) => p.name.replace(/\.now$/, "") === name)) return null;
    // One with a `&mut` inside can change what the contract leaves out.
    if (type === null && (typeName.includes("&mut") || (decl.clauses ?? []).some((c) => findWord(c.body, name) !== -1))) return null;
    params.push({ name: isRef ? `${name}.now` : name, type, typeName });
  }
  return params;
}
export const readParams = (decl) => everyParam(decl)?.filter((p) => p.type !== null) ?? null;
// Where a call has an argument that the contract doesn't speak of, without `self`.
export const hiddenOf = (decl) => (everyParam(decl) ?? [])
  .filter((p) => p.name !== "self" && p.name !== "self.now")
  .flatMap((p, i) => (p.type === null ? [i] : []));

// A contract of these parameters that says nothing.
export const blankContract = (name, line, params, result) => ({
  name, line, params, result, requires: [], ensures: [{ is: { t: "prop", v: true } }], text: [], requiresText: [], paramsText: "", hidden: [],
});

// `x.now` as the name that it is, for a parameter `x: &T`.
export function withParams(e, params) {
  const read = (x) => withParams(x, params);
  if (e.own !== undefined) return !e.args.length && params.some((p) => p.name === e.own) ? { name: e.own } : { own: e.own, args: e.args.map(read) };
  if (e.args) return { ...e, args: e.args.map(read) };
  if (e.elim) return { elim: read(e.elim), cases: e.cases.map(([p, body]) => [p, read(body)]) };
  return e.op ? { op: e.op, left: read(e.left), right: read(e.right) } : e;
}

// Reads a contract, or returns null if any part of it isn't understood.
export function readContract(decl, line, specs) {
  const result = decl.returnType === null ? null : readType(decl.returnType);
  if (result === null) return null;
  const params = readParams(decl);
  if (!params) return null;
  const requires = [];
  const ensures = [];
  for (const { keyword, io, body } of decl.clauses) {
    if (!io && (keyword === "ensures" || keyword === "requires")) {
      let expr = parse(body);
      expr &&= withParams(expr, params);
      // Alone, `true` is a claim.
      if (expr?.is?.t === "bool") expr = { is: { t: "prop", v: expr.is.v } };
      if (expr && citesOwn(expr)) expr = specs ? expand(specs, expr) : null;
      if (!expr) return null;
      (keyword === "ensures" ? ensures : requires).push(expr);
    } else if (keyword !== "panics_only_if" && keyword !== "total_if") return null;
  }
  if (!ensures.length) return null;
  const contract = {
    name: decl.name, line, params, result, requires, ensures,
    text: ensuresText(decl), requiresText: requiresText(decl), paramsText: decl.params, hidden: hiddenOf(decl),
  };
  // An unknown name or a type error shows on any input, but for an `Option` or a
  // list, only on one that holds a value.
  const areClaims = (of) => {
    const scope = scopeOf(contract, params.map((p) => of(p.type)));
    scope.set("result", of(result));
    return [...requires, ...ensures].every((e) => evaluate(e, scope)?.t === "prop");
  };
  return areClaims(least) && areClaims(full) ? contract : null;
}

export function scopeOf(contract, inputs) {
  const scope = new Map();
  contract.params.forEach((p, i) => scope.set(p.name, inputs[i]));
  return scope;
}

export function constantsOf(contract) {
  const out = new Set();
  // The number that a claim divides by, as in `result % 997 ≡ 0`.
  const divisor = (e) => (e.op === "%" && e.right.is?.t === "num" ? e.right.is.v : null);
  const top = (n) => (n < U128 ? n : U128 - 1n);
  const walk = (e) => {
    // Every so many numbers there is another that such a claim takes.
    if (e.op === "≡") {
      for (const [of, rest] of [[e.left, e.right], [e.right, e.left]]) {
        const n = divisor(of);
        if (n !== null && rest.is?.t === "num") for (const k of [1n, 2n, 3n]) out.add(top(top(n * k) + rest.is.v));
      }
    }
    if (e.is?.t === "num") [minus1(e.is.v), e.is.v, plus1(e.is.v)].forEach((v) => out.add(v));
    else if (e.elim) [e.elim, ...e.cases.map(([, body]) => body)].forEach(walk);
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
    if (type.maybe === true) return [some(bool(true)), NOTHING, some(bool(false))];
    if (type.list) {
      const n = BigInt(i + 1);
      return [[n + 1n, n], [n], [], [n, n + 1n], [n, n], [0n], [3n, 1n, 2n], [n + 1n, n, n]].slice(0, tries).map(list);
    }
    const most = type.maybe ?? type;
    const small = [0, 1, 2, 3].map((k) => BigInt((i + 1 + k) % 5));
    const found = new Set();
    for (const n of [...small, 0n, most, ...sorted(constants), 10n]) if (n <= most && found.size < tries) found.add(n);
    const values = [...found].map(num);
    if (type.maybe === undefined) return values;
    const held = values.map(some).slice(0, tries - 1);
    return [...held.slice(0, 1), NOTHING, ...held.slice(1)];
  });
  let all = [[]];
  for (const values of lists) all = all.flatMap((head) => values.map((value) => [...head, value]));
  all = all.filter((inputs) => accepts(contract, inputs));
  // A long claim gets fewer inputs, so that none takes long.
  const size = contract.ensures.reduce((n, e) => n + sizeOf(e), 0);
  return all.slice(0, Math.max(8, Math.floor(MAX_WORK / (size * 256))));
}

// Made when first asked for: this file can load before the ones that it uses, since
// `engine.js` needs it and it needs `engine.js`.
let bytes = null;
const bytesOf = () => (bytes ??= Array.from({ length: 256 }, (_, i) => num(BigInt(i))));
const triesAll = ({ result }) => [true, 255n].includes(result.maybe ?? result);

export const mostTried = (contract) => contract.result;
export const allowsFor = (contract, inputs, result) => allows(contract, scopeOf(contract, inputs), result);
export const answersTried = (...args) => resultsOf(...args);

// Visits a claim and each part of it.
function eachPart(e, visit) {
  visit(e);
  if (e.elim) [e.elim, ...e.cases.map(([, body]) => body)].forEach((x) => eachPart(x, visit));
  else if (e.args) e.args.forEach((x) => eachPart(x, visit));
  else if (e.op) [e.left, e.right].forEach((x) => eachPart(x, visit));
}

// By their items, and a list before the longer ones that start with it.
function compareItems(a, b) {
  for (let i = 0; i < Math.min(a.length, b.length); i += 1) if (a[i] !== b[i]) return a[i] < b[i] ? -1 : 1;
  return a.length - b.length;
}

// Some short lists, and those that a clause makes with what is near them.
function listsOf(contract, inputs) {
  const scope = scopeOf(contract, inputs);
  const near = new Map([[], [0n], [1n], [1n, 2n], [2n, 1n]].map((items) => [items.join(), items]));
  const add = (value) => {
    if (value?.t !== "list") return;
    const { items } = value;
    for (const more of [[...items].reverse(), items.slice(1), [...items, 0n], items]) near.set(more.join(), more);
  };
  for (const expr of contract.ensures) eachPart(expr, (e) => add(evaluate(e, scope)));
  for (const value of scope.values()) add(value);
  // Each list of three that has only items of the input.
  for (const { items } of inputs.filter((v) => v.t === "list" && v.items.length === 3)) {
    for (const a of items) for (const b of items) for (const c of items) near.set([a, b, c].join(), [a, b, c]);
  }
  return [...near.values()].sort(compareItems).map(list).filter(Boolean);
}

// Without `isWhole`, only the likely ones, also of a small type.
export function resultsOf(contract, inputs, constants, isWhole = true) {
  const { result } = contract;
  if (result.list) return listsOf(contract, inputs);
  if (result.maybe) return [NOTHING, ...numbersOf(contract, result.maybe, inputs, constants, isWhole).map(some)];
  return numbersOf(contract, result, inputs, constants, isWhole);
}

function numbersOf(contract, most, inputs, constants, isWhole) {
  if (most === true) return [bool(false), bool(true)];
  if (most === 255n && isWhole) return bytesOf();
  const scope = scopeOf(contract, inputs);
  const near = new Set([0n, 1n, 2n, most, ...constants]);
  // The number that a value is or holds.
  const numberIn = (value) => [value, value?.held].find((x) => x?.t === "num")?.v;
  for (const expr of contract.ensures) {
    eachPart(expr, (e) => {
      const n = numberIn(evaluate(e, scope));
      if (n !== undefined) [minus1(n), n, plus1(n)].forEach((v) => near.add(v));
    });
  }
  const given = [...scope.values()].map(numberIn).filter((n) => n !== undefined);
  given.forEach((n) => near.add(n));
  // What is left of one after another, as `left + amount ≡ balance` asks for.
  for (const a of given) for (const b of given) near.add(a > b ? a - b : 0n);
  return sorted(near).filter((n) => n <= most).map(num);
}

// Whether it lets the function return this, or null if a number got too big.
function allows(contract, scope, result) {
  scope.set("result", result);
  return areAll(contract.ensures, scope);
}

// Whether all of these claims hold, or null if one can't be decided.
export function areAll(claims, scope) {
  let all = true;
  for (const expr of claims) {
    const value = evaluate(expr, scope);
    if (!value) return null;
    all = all && value.t === "prop" && value.v;
  }
  return all;
}

export const show = (value) => String(value.v);
export function callOf(contract, inputs) {
  const args = inputs.map(show);
  for (const at of contract.hidden) args.splice(at, 0, "_");
  return `${contract.name}(${args.join(", ")})`;
}

// The order of `Value` in Rust: `None`, numbers, booleans, `Some` and lists.
export function compareValues(a, b) {
  const kind = (v) => (v.t === "option" ? (v.held ? 3 : 0) : { num: 1, bool: 2, list: 4 }[v.t]);
  if (kind(a) !== kind(b)) return kind(a) - kind(b);
  if (a.t === "list") return compareLists(a.items, b.items);
  const [x, y] = [a.held ?? a, b.held ?? b].map((v) => v.v);
  return x === y ? 0 : x < y ? -1 : 1;
}
// As Rust orders an array of four with its length after it.
function compareLists(a, b) {
  for (let i = 0; i < 4; i += 1) {
    const [x, y] = [a[i] ?? 0n, b[i] ?? 0n];
    if (x !== y) return x < y ? -1 : 1;
  }
  return a.length - b.length;
}

// Up to four values, with the last one of a longer list.
export function listOf(values) {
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
  let unsure = false;
  let decided = 0;
  // The wrong answers tried, with one right answer to each call, and how many
  // of them the contract refuses.
  let wrong = 0;
  let refused = 0;
  each: for (const input of inputs) {
    const fit = [];
    const scope = scopeOf(contract, input);
    const tried = resultsOf(contract, input, constants);
    for (const result of tried) {
      const allowed = allows(contract, scope, result);
      // A number got too big, or a definition went on for too long.
      if (allowed === null) continue each;
      if (allowed) fit.push(result);
    }
    decided += 1;
    if (!fit.length) {
      // Of a large type, only some results were tried.
      if (!triesAll(contract)) unsure = true;
      else nothing ??= { verdict: "nothing", call: callOf(contract, input) };
    }
    if (fit.length) {
      wrong += tried.length - 1;
      refused += tried.length - fit.length;
    }
    if (fit.length > 1) several ??= { verdict: "several", tried_all: triesAll(contract), call: callOf(contract, input), answers: listOf(fit) };
  }
  if (several) return { ...several, strength: Math.floor((refused * 100) / Math.max(wrong, 1)) };
  if (nothing) return nothing;
  return unsure || !decided ? { verdict: "unknown" } : { verdict: "one", inputs_tried: decided };
}

// The `t` of a claim `result ≡ t`, if one of the clauses makes it outright.
// Whatever `t` is, only one answer equals it, so this needs no value for `t`.
export function pinnedTo(decl, name = "result", ty = decl.returnType) {
  if (ty === null || opaqueType(ty) || ["fn", "dyn", "impl"].some((w) => findWord(ty, w) !== -1)) return null;
  for (const { keyword, io, body } of decl.clauses) {
    // With a colon there may be a quantifier, as in `(n : ℕ) × result ≡ n`.
    if (keyword !== "ensures" || io || body.includes(":") || body.includes("--")) continue;
    for (const conjunct of splitConjuncts(body)) {
      let part = trim(conjunct);
      while (part.startsWith("(") && part.endsWith(")") && part.length > 1 && !/[()×]/.test(part.slice(1, -1))) {
        part = trim(part.slice(1, -1));
      }
      if (!part.startsWith(`${name} ≡ `)) continue;
      const term = normalizeWs(part.slice(name.length + 3));
      const isTerm = term && !/[→↔⊎∨≡≢⇒]/.test(term) && !term.split(" ").some((w) => w === "let" || w === "in" || w === "λ")
        && findWord(term, "result") === -1 && !term.split(" ").includes(name);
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

export const functionsOf = (raw, specs) => functionsIn(withMacros(raw), specs);
// The ones that the text has, without what a macro writes.
export function functionsIn(raw, specs) {
  const chars = Array.from(cleanRt(raw));
  const clean = chars.join("");
  const locate = lineIndex(chars);
  // A ghost member can give the prelude's name another meaning.
  const odd = /ghost m(in|ax)[ :]/.test(clean);
  return parseFns(chars)
    .filter((d) => (d.isPub || d.name === "main") && d.returnType !== "!")
    .map((decl) => {
      const line = locate(decl.offset)[0];
      const outs = outsOf(decl);
      return { decl, line, outs, changed: odd || !outs ? null : readChanged(decl, line, specs, outs), contract: odd ? null : readContract(decl, line, specs), pinned: pinnedTo(decl) };
    });
}

// The public functions with an `ensures`.
const promisesOf = (raw, specs) => functionsOf(raw, specs).filter((f) => f.decl.has("ensures"));

export function verdictOf(f) {
  const empty = alwaysFits(f.decl);
  if (empty) return { verdict: "always", answer: empty };
  if (f.outs) return verdictOfChanged(f.decl, f.outs, f.changed);
  const known = f.contract ? judge(f.contract) : { verdict: "unknown" };
  return known.verdict === "unknown" && f.pinned !== null ? { verdict: "pinned", to: f.pinned } : known;
}
// Whether this could work out what the contract says.
export const isKnown = (f) => (f.outs
  ? f.changed !== null || pinnedOuts(f.decl, f.outs) !== null || openOuts(f.decl, f.outs).length > 0
  : f.contract !== null || f.pinned !== null);

// What each public contract in these files lets through.
export function passes(filesMap) {
  const functions = [];
  const specs = readSpecs(filesMap);
  for (const file of Object.keys(filesMap).filter((f) => f.endsWith(".rt")).sort()) {
    for (const f of promisesOf(filesMap[file], specs.get(crateOf(file)))) {
      functions.push({ name: f.decl.name, file, line: f.line, ensures: ensuresText(f.decl), ...verdictOf(f) });
    }
  }
  return { functions };
}

// For the contract lab: the first function of a file that this can evaluate.
// `answersFor` gives which bytes or booleans fit an input, or null if the
// input doesn't meet `requires`.
export function explore(raw) {
  const all = promisesOf(raw);
  const isPlain = (c) => isPlainType(c.result) && c.params.every((p) => isPlainType(p.type) && !p.name.includes("."));
  const found = all.find((f) => f.contract && isPlain(f.contract));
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
