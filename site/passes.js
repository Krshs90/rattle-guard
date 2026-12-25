// Answers that a contract lets a function return. The same code as
// `src/passes.rs`; `scripts/check_parity.mjs` compares the two.
import {
  cleanRt, findWord, lineIndex, normalizeWs, opaqueType, parseFns, splitConjuncts, splitTopLevelCommas, trim,
} from "./engine.js";

const U128 = 1n << 128n;
const num = (v) => (v < U128 ? { t: "num", v } : null);
const bool = (v) => ({ t: "bool", v });
const prop = (v) => ({ t: "prop", v });

// How tightly each operator binds, and to which side it groups, as AnTT declares.
const FIXITY = {
  "→": [0, "right"], "↔": [1, "none"], "⊎": [2, "right"], "∨₁": [2, "right"], "×": [3, "right"],
  "≡": [4, "none"], "≢": [4, "none"], "||": [30, "left"], "&&": [35, "left"],
  "≤": [50, "none"], "<": [50, "none"], "+": [65, "left"], "-": [65, "left"],
  "*": [70, "left"], "/": [70, "left"], "%": [70, "left"], "^": [75, "right"],
};
const isOp = (word) => word !== undefined && Object.hasOwn(FIXITY, word);

const minus1 = (v) => (v > 0n ? v - 1n : 0n);
const plus1 = (v) => (v + 1n < U128 ? v + 1n : v);

// The prelude's functions that this knows, by the types of their arguments.
const FUNCTIONS = {
  min: [2, "num num", (a, b) => num(a < b ? a : b)],
  max: [2, "num num", (a, b) => num(a > b ? a : b)],
  ltb: [2, "num num", (a, b) => bool(a < b)],
  leb: [2, "num num", (a, b) => bool(a <= b)],
  eqb: [2, "num num", (a, b) => bool(a === b)],
  not: [1, "bool", (a) => bool(!a)],
  "¬": [1, "prop", (a) => prop(!a)],
  cond: [3],
};
const isFunction = (word) => word !== undefined && Object.hasOwn(FUNCTIONS, word);

function power(a, b) {
  if (b >= 1n << 32n) return null;
  if (b === 0n || a === 1n) return num(1n);
  if (a === 0n) return num(0n);
  if (b > 128n) return null;
  return num(a ** b);
}

const OPERATORS = {
  "→": ["prop", (a, b) => prop(!a || b)],
  "↔": ["prop", (a, b) => prop(a === b)],
  "⊎": ["prop", (a, b) => prop(a || b)],
  "∨₁": ["prop", (a, b) => prop(a || b)],
  "×": ["prop", (a, b) => prop(a && b)],
  "||": ["bool", (a, b) => bool(a || b)],
  "&&": ["bool", (a, b) => bool(a && b)],
  "≤": ["num", (a, b) => prop(a <= b)],
  "<": ["num", (a, b) => prop(a < b)],
  "+": ["num", (a, b) => num(a + b)],
  // On ℕ, `-` stops at 0, `a / 0` is 0 and `a % 0` is `a`.
  "-": ["num", (a, b) => num(a > b ? a - b : 0n)],
  "*": ["num", (a, b) => num(a * b)],
  "/": ["num", (a, b) => num(b === 0n ? 0n : a / b)],
  "%": ["num", (a, b) => num(b === 0n ? a : a % b)],
  "^": ["num", power],
};

const MAX_WORDS = 400;

// Splits a clause as AnTT does: only spaces and brackets end a name, so
// `x+1` is one name and not a sum.
const words = (text) => normalizeWs(text).match(/[()]|[^ ()]+/g) ?? [];

const isPlainName = (word) => /^[A-Za-z_][A-Za-z0-9_]*$/.test(word) && word !== "_" && !isFunction(word);

class Parser {
  constructor(list) {
    this.words = list;
    this.at = 0;
  }

  // Each step returns null if it can't read what is there.
  binary(least) {
    let left = this.application();
    let closed = null;
    while (left && isOp(this.words[this.at])) {
      const op = this.words[this.at];
      const [level, side] = FIXITY[op];
      if (level < least) break;
      if (closed === level) return null;
      this.at += 1;
      const right = this.binary(side === "right" ? level : level + 1);
      if (!right) return null;
      closed = side === "none" ? level : null;
      left = { op, left, right };
    }
    return left;
  }

  startsAtom() {
    const word = this.words[this.at];
    return word !== undefined && word !== ")" && !isOp(word);
  }

  application() {
    const name = this.words[this.at];
    let expr;
    if (isFunction(name)) {
      this.at += 1;
      const args = [];
      for (let i = 0; i < FUNCTIONS[name][0]; i += 1) {
        const arg = this.atom();
        if (!arg) return null;
        args.push(arg);
      }
      expr = { call: name, args };
    } else expr = this.atom();
    // Any other application, such as `specs.larger x y`, isn't known here.
    return this.startsAtom() ? null : expr;
  }

  atom() {
    const word = this.words[this.at];
    if (word === undefined) return null;
    this.at += 1;
    if (word === "(") {
      const inner = this.binary(0);
      if (!inner || this.words[this.at] !== ")") return null;
      this.at += 1;
      return inner;
    }
    if (word === "true" || word === "false") return { is: bool(word === "true") };
    if (word === "⊤" || word === "⊥") return { is: prop(word === "⊤") };
    if (/^[0-9]+$/.test(word)) {
      const value = num(BigInt(word));
      return value && { is: value };
    }
    return isPlainName(word) ? { name: word } : null;
  }
}

function parse(text) {
  const list = words(text);
  if (!list.length || list.length > MAX_WORDS) return null;
  const parser = new Parser(list);
  const expr = parser.binary(0);
  return expr && parser.at === list.length ? expr : null;
}

function evaluate(expr, scope) {
  if (expr.is) return expr.is;
  if (expr.name !== undefined) return scope.get(expr.name) ?? null;
  if (expr.call) {
    const args = expr.args.map((a) => evaluate(a, scope));
    if (args.includes(null)) return null;
    if (expr.call === "cond") {
      const [c, a, b] = args;
      return c.t === "bool" && a.t === b.t ? (c.v ? a : b) : null;
    }
    const [, types, run] = FUNCTIONS[expr.call];
    return args.map((a) => a.t).join(" ") === types ? run(...args.map((a) => a.v)) : null;
  }
  const a = evaluate(expr.left, scope);
  const b = evaluate(expr.right, scope);
  if (!a || !b || a.t !== b.t) return null;
  if (expr.op === "≡" || expr.op === "≢") return a.t === "prop" ? null : prop((a.v === b.v) === (expr.op === "≡"));
  const [type, run] = OPERATORS[expr.op];
  return a.t === type ? run(a.v, b.v) : null;
}

const U32 = (1n << 32n) - 1n;
// A `usize` has at least 32 bits, and no value here needs more.
const LARGEST = { u8: 255n, u16: 65535n, u32: U32, usize: U32, u64: (1n << 64n) - 1n, u128: U128 - 1n };

// `true` for a boolean, or the largest number.
function readType(text) {
  const ty = trim(text);
  if (ty === "bool") return true;
  return Object.hasOwn(LARGEST, ty) ? LARGEST[ty] : null;
}
const least = (ty) => (ty === true ? bool(false) : num(0n));

const ensuresText = (decl) => decl.clauses.filter((c) => c.keyword === "ensures" && !c.io).map((c) => normalizeWs(c.body));
const requiresText = (decl) => decl.clauses.filter((c) => c.keyword === "requires").map((c) => c.body);

// Reads a contract, or returns null if any part of it isn't understood.
function readContract(decl, line) {
  const result = decl.returnType === null ? null : readType(decl.returnType);
  if (result === null) return null;
  const params = [];
  for (const param of splitTopLevelCommas(decl.params)) {
    if (!trim(param)) continue;
    const idx = param.indexOf(":");
    if (idx === -1) return null;
    const name = trim(trim(param.slice(0, idx)).replace(/^mut /, ""));
    const type = readType(param.slice(idx + 1));
    if (!isPlainName(name) || name === "result" || params.length === 4 || type === null) return null;
    params.push({ name, type });
  }
  const requires = [];
  const ensures = [];
  for (const { keyword, io, body } of decl.clauses) {
    if (!io && (keyword === "ensures" || keyword === "requires")) {
      const expr = parse(body);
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

// A repeated name means its first parameter, as in the Rust code.
function scopeOf(contract, inputs) {
  const scope = new Map();
  contract.params.forEach((p, i) => { if (!scope.has(p.name)) scope.set(p.name, inputs[i]); });
  return scope;
}

function constantsOf(contract) {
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

const accepts = (contract, inputs) => {
  const scope = scopeOf(contract, inputs);
  return contract.requires.every((e) => evaluate(e, scope)?.v === true);
};

const TRIES = [0, 14, 14, 9, 6];

// Inputs that meet its `requires`. The first ones make the best examples.
function inputsOf(contract, constants) {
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
  return all.filter((inputs) => accepts(contract, inputs));
}

const BOTH = [bool(false), bool(true)];
const BYTES = Array.from({ length: 256 }, (_, i) => num(BigInt(i)));
const triesAll = (contract) => contract.result === true || contract.result === 255n;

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

const show = (value) => String(value.v);
const callOf = (contract, inputs) => `${contract.name}(${inputs.map(show).join(", ")})`;

// Up to four values, with the last one of a longer list.
function listOf(values) {
  const names = values.map(show);
  const last = names.at(-1);
  if (names.length < 2) return names[0] ?? "";
  if (names.length <= 4) return `${names.slice(0, -1).join(", ")} or ${last}`;
  return `${names.slice(0, 3).join(", ")} … ${last}`;
}

function judge(contract) {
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

function functionsOf(raw) {
  const chars = Array.from(cleanRt(raw));
  const clean = chars.join("");
  const locate = lineIndex(chars);
  // A ghost member can give the prelude's name another meaning.
  const odd = /ghost m(in|ax)[ :]/.test(clean);
  return parseFns(chars)
    .filter((d) => (d.isPub || d.name === "main") && d.has("ensures") && d.returnType !== "!")
    .map((decl) => {
      const line = locate(decl.offset)[0];
      return { decl, line, contract: odd ? null : readContract(decl, line), pinned: pinnedTo(decl) };
    });
}

// What each public contract in these files lets through.
export function passes(filesMap) {
  const functions = [];
  for (const file of Object.keys(filesMap).filter((f) => f.endsWith(".rt")).sort()) {
    for (const f of functionsOf(filesMap[file])) {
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
  const all = functionsOf(raw);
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
