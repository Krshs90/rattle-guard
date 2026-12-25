// Reads and evaluates claims about whole numbers and booleans, by the rules of
// AnTT's operators and arithmetic. The same code as `src/eval.rs`.
import { normalizeWs } from "./engine.js";

export const U128 = 1n << 128n;
export const num = (v) => (v < U128 ? { t: "num", v } : null);
export const bool = (v) => ({ t: "bool", v });
export const prop = (v) => ({ t: "prop", v });

// How tightly each operator binds, and to which side it groups, as AnTT declares.
const FIXITY = {
  "→": [0, "right"], "↔": [1, "none"], "⊎": [2, "right"], "∨₁": [2, "right"], "×": [3, "right"],
  "≡": [4, "none"], "≢": [4, "none"], "||": [30, "left"], "&&": [35, "left"],
  "≤": [50, "none"], "<": [50, "none"], "+": [65, "left"], "-": [65, "left"],
  "*": [70, "left"], "/": [70, "left"], "%": [70, "left"], "^": [75, "right"],
};
const isOp = (word) => word !== undefined && Object.hasOwn(FIXITY, word);

export const minus1 = (v) => (v > 0n ? v - 1n : 0n);
export const plus1 = (v) => (v + 1n < U128 ? v + 1n : v);

// The prelude's functions that this knows, by the types of their arguments.
const FUNCTIONS = {
  min: [2, "num num", (a, b) => num(a < b ? a : b)],
  max: [2, "num num", (a, b) => num(a > b ? a : b)],
  ltb: [2, "num num", (a, b) => bool(a < b)],
  leb: [2, "num num", (a, b) => bool(a <= b)],
  eqb: [2, "num num", (a, b) => bool(a === b)],
  not: [1, "bool", (a) => bool(!a)],
  "¬": [1, "prop", (a) => prop(!a)],
  suc: [1, "num", (a) => num(a + 1n)],
  bit_and: [2, "num num", (a, b) => num(a & b)],
  bit_or: [2, "num num", (a, b) => num(a | b)],
  bit_xor: [2, "num num", (a, b) => num(a ^ b)],
  cond: [3],
};
export const isFunction = (word) => word !== undefined && Object.hasOwn(FUNCTIONS, word);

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
export const words = (text) => normalizeWs(text).match(/[()]|[^ ()]+/g) ?? [];

export const isPlainName = (word) => /^[A-Za-z_][A-Za-z0-9_]*$/.test(word) && word !== "_" && !isFunction(word);

// A name with dots, dashes or primes, such as `specs.larger` or `x.now`.
export const isOwnName = (word) => /^[A-Za-z_][A-Za-z0-9_.'-]*$/.test(word) && word !== "_" && !isFunction(word);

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
    if (isFunction(name)) {
      this.at += 1;
      const args = [];
      for (let i = 0; i < FUNCTIONS[name][0]; i += 1) {
        const arg = this.atom();
        if (!arg) return null;
        args.push(arg);
      }
      return this.startsAtom() ? null : { call: name, args };
    }
    const atom = this.atom();
    if (!atom || !this.startsAtom()) return atom;
    const own = atom.name ?? (atom.own !== undefined && !atom.args.length ? atom.own : undefined);
    if (own === undefined) return null;
    const args = [];
    while (this.startsAtom()) {
      const arg = this.atom();
      if (!arg) return null;
      args.push(arg);
    }
    return { own, args };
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
    if (isPlainName(word)) return { name: word };
    return isOwnName(word) ? { own: word, args: [] } : null;
  }
}

export const parse = (text) => parseWords(words(text));

export function parseWords(list) {
  if (!list.length || list.length > MAX_WORDS) return null;
  const parser = new Parser(list);
  const expr = parser.binary(0);
  return expr && parser.at === list.length ? expr : null;
}

export function evaluate(expr, scope) {
  if (expr.is) return expr.is;
  if (expr.own !== undefined) return null;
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


// Writes a claim as AnTT reads it, with only the brackets that it needs.
export function showExpr(expr) {
  const atom = (e) => (e.is || e.name !== undefined || (e.own !== undefined && !e.args.length) ? showExpr(e) : `(${showExpr(e)})`);
  if (expr.is) return expr.is.t === "prop" ? (expr.is.v ? "⊤" : "⊥") : String(expr.is.v);
  if (expr.name !== undefined) return expr.name;
  if (expr.args) return [expr.own ?? expr.call, ...expr.args.map(atom)].join(" ");
  const [level, side] = FIXITY[expr.op];
  const part = (e, here) => {
    const inner = e.op ? FIXITY[e.op][0] : Infinity;
    return inner < level || (inner === level && side !== here) ? atom(e) : showExpr(e);
  };
  return `${part(expr.left, "left")} ${expr.op} ${part(expr.right, "right")}`;
}

// How many operations, names and values a claim has.
export function sizeOf(expr) {
  if (expr.args) return 1 + expr.args.reduce((n, a) => n + sizeOf(a), 0);
  return expr.op ? 1 + sizeOf(expr.left) + sizeOf(expr.right) : 1;
}
