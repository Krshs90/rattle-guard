// Reads and evaluates claims about whole numbers and booleans, by the rules of
// AnTT's operators and arithmetic. The same code as `src/eval.rs`.
import { normalizeWs } from "./engine.js";

export const U128 = 1n << 128n;
// `12`, `0xff` or `0b11`.
export const isNumber = (word) => /^(?:[0-9]+|0x[0-9a-fA-F_]*[0-9a-fA-F]|0b[01_]*[01])$/.test(word);
export const num = (v) => (v < U128 ? { t: "num", v } : null);
export const bool = (v) => ({ t: "bool", v });
export const prop = (v) => ({ t: "prop", v });
// `v` is how the value reads, so that equal values have an equal `v`.
export const some = (held) => ({ t: "option", v: `Some(${held.v})`, held });
export const NOTHING = { t: "option", v: "None", held: null };
// A short list of numbers. A longer one leaves a claim undecided.
const MAX_LIST = 4;
export const list = (items) => (items.length <= MAX_LIST && items.every((n) => n < 1n << 64n)
  ? { t: "list", v: `[${items.join(", ")}]`, items } : null);
const EMPTY = list([]);

// How many equations to use for one claim, and how deep. A definition can go on
// for as long as its argument is large.
const MAX_STEPS = 4000;
// How many numbers to try for all the `(x : ℕ)` of one claim. One in another multiplies them.
const MAX_NUMBERS = 3500;
const MOST_SIZE = 1_000_000;
const MAX_CALLS = 300;

// How tightly each operator binds, and to which side it groups, as AnTT declares.
const FIXITY = {
  "→": [0, "right"], "↔": [1, "none"], "⊎": [2, "right"], "∨₁": [2, "right"], "×": [3, "right"],
  "≡": [4, "none"], "≢": [4, "none"], "||": [30, "left"], "&&": [35, "left"],
  "≤": [50, "none"], "<": [50, "none"], "+": [65, "left"], "-": [65, "left"],
  "*": [70, "left"], "/": [70, "left"], "%": [70, "left"], "^": [75, "right"],
  "++": [65, "left"], "∷": [67, "right"],
};
// `a > b` is `b < a`, by the prelude's own definition.
const TURNED = { ">": "<", "≥": "≤" };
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
  Some: [1],
  length: [1, "list", (a, whole) => num(BigInt(whole[0].items.length))],
  take: [2, "num list", (n, _, whole) => list(whole[1].items.filter((x, i) => BigInt(i) < n))],
  drop: [2, "num list", (n, _, whole) => list(whole[1].items.filter((x, i) => BigInt(i) >= n))],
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

// What binds a name is kept as an `elim` with one case, so that whatever writes
// out definitions treats the name right. These stand for what it takes apart:
// `(x : ℕ) → ..`, `(x : ℕ) × ..`, `map (λ x. ..) xs` and `All (λ x. ..) xs`.
const FOR_ALL = "∀ℕ";
const FOR_SOME = "∃ℕ";
const isBinder = (of) => [FOR_ALL, FOR_SOME, "map", "All"].includes(of.call);
// How many numbers to try for `(x : ℕ)`. Below a limit that the claim names, that is all of them.
const MOST_EACH = 48n;

// Splits a clause as AnTT does: only spaces and brackets end a name, so
// `x+1` is one name and not a sum.
export const words = (text) => normalizeWs(text).match(/[()]|[^ ()]+/g) ?? [];

export const isPlainName = (word) => /^[A-Za-z_][A-Za-z0-9_]*$/.test(word) && word !== "_" && word !== "let" && word !== "in" && !isFunction(word);

// A name with dots, dashes or primes, such as `specs.larger` or `x.now`.
export const isOwnName = (word) => /^[A-Za-z_][A-Za-z0-9_.'-]*$/.test(word) && word !== "_" && !isFunction(word);

class Parser {
  constructor(list) {
    this.words = list;
    this.at = 0;
  }

  // `(x y : ℕ) → ..` or `(x : ℕ) × ..`, if that is next, and undefined if it isn't.
  quantifier(least) {
    if (this.words[this.at] !== "(") return undefined;
    const names = [];
    while (this.at + 1 + names.length < this.words.length && isPlainName(this.words[this.at + 1 + names.length])) names.push(this.words[this.at + 1 + names.length]);
    const after = this.words.slice(this.at + 1 + names.length, this.at + 5 + names.length).join(" ");
    const kind = after === ": ℕ ) →" ? FOR_ALL : after === ": ℕ ) ×" ? FOR_SOME : null;
    if (!kind) return undefined;
    const [level] = FIXITY[kind === FOR_ALL ? "→" : "×"];
    if (!names.length || level < least) return null;
    this.at += names.length + 5;
    const body = this.binary(level);
    return body && names.reduceRight((inner, name) => ({ elim: { call: kind, args: [] }, cases: [[{ name }, inner]] }), body);
  }

  // Each step returns null if it can't read what is there.
  binary(least) {
    const bound = this.quantifier(least);
    let left = bound === undefined ? this.application() : bound;
    let closed = null;
    while (left) {
      const word = this.words[this.at];
      const isTurned = word !== undefined && Object.hasOwn(TURNED, word);
      const op = isTurned ? TURNED[word] : word;
      if (!isOp(op)) break;
      const [level, side] = FIXITY[op];
      if (level < least) break;
      if (closed === level) return null;
      this.at += 1;
      const right = this.binary(side === "right" ? level : level + 1);
      if (!right) return null;
      closed = side === "none" ? level : null;
      left = isTurned ? { op, left: right, right: left } : { op, left, right };
    }
    return left;
  }

  startsAtom() {
    const word = this.words[this.at];
    return word !== undefined && ![")", "[", "]", "|", ",", "↦", ">", "≥", "in"].includes(word) && !isOp(word);
  }

  takes(word) {
    const isNext = this.words[this.at] === word;
    if (isNext) this.at += 1;
    return isNext;
  }

  // The cases of an `elim`, after what it takes apart.
  cases() {
    if (!this.takes("[")) return null;
    const out = [];
    for (;;) {
      const pattern = this.pattern(true);
      if (!pattern || !this.takes("↦")) return null;
      const body = this.binary(0);
      if (!body) return null;
      out.push([pattern, body]);
      if (this.takes("]")) return out;
      if (!this.takes("|")) return null;
    }
  }

  // One pattern. Only an outer one can have an argument without brackets.
  pattern(isOuter) {
    const first = this.simplePattern(isOuter);
    if (!first || !isOuter || !this.takes("∷")) return first;
    const rest = this.pattern(true);
    return rest && { cons: [first, rest] };
  }

  simplePattern(isOuter) {
    const word = this.words[this.at];
    if (word === undefined) return null;
    this.at += 1;
    if (word === "(") {
      const inner = this.pattern(true);
      return inner && this.takes(")") ? inner : null;
    }
    if (isOuter && (word === "suc" || word === "Some" || word === "some")) {
      const inner = this.pattern(false);
      return inner && (word === "suc" ? { suc: inner } : { some: inner });
    }
    if (word === "_") return { any: true };
    if (word === "zero") return { is: num(0n) };
    if (word === "None" || word === "none") return { is: NOTHING };
    if (word === "[]") return { is: EMPTY };
    if (word === "true" || word === "false") return { is: bool(word === "true") };
    if (isNumber(word)) {
      const value = num(BigInt(word.replaceAll("_", "")));
      return value && { is: value };
    }
    // Uppercase, it may be the constructor of another type.
    return isPlainName(word) && !/^[A-Z]/.test(word) ? { name: word } : null;
  }

  application() {
    if (this.takes("elim")) {
      const of = this.atom();
      const cases = of && this.cases();
      return cases && !this.startsAtom() ? { elim: of, cases } : null;
    }
    if (this.words[this.at] === "let") {
      // `let x = a in b`, which reaches as far as it can.
      const given = this.words[this.at + 1];
      if (given === undefined || !isPlainName(given) || this.words[this.at + 2] !== "=") return null;
      this.at += 3;
      const value = this.binary(0);
      if (!value || !this.takes("in")) return null;
      const body = this.binary(0);
      return body && { elim: value, cases: [[{ name: given }, body]] };
    }
    const name = this.words[this.at];
    if ((name === "map" || name === "All") && this.words[this.at + 1] === "(" && this.words[this.at + 2] === "λ") {
      const given = this.words[this.at + 3];
      if (given === undefined || !given.endsWith(".")) return null;
      const bound = given.slice(0, -1);
      if (bound !== "_" && !isPlainName(bound)) return null;
      this.at += 4;
      const body = this.binary(0);
      const of = body && this.takes(")") ? this.atom() : null;
      return of && !this.startsAtom() ? { elim: { call: name, args: [of] }, cases: [[bound === "_" ? { any: true } : { name: bound }, body]] } : null;
    }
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
    if (word === "None") return { is: NOTHING };
    if (word === "elim") return null;
    if (word === "[]") return { is: EMPTY };
    if (word === "[") {
      // `[ a , b ]` is `a ∷ b ∷ []`.
      const items = [];
      do {
        const item = this.binary(0);
        if (!item) return null;
        items.push(item);
      } while (this.takes(","));
      return this.takes("]") ? items.reduceRight((right, left) => ({ op: "∷", left, right }), { is: EMPTY }) : null;
    }
    if (word === "⊤" || word === "⊥") return { is: prop(word === "⊤") };
    if (isNumber(word)) {
      const value = num(BigInt(word.replaceAll("_", "")));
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

// The patterns at the left of an equation, as in `P zero (suc n) = ..`, or null.
export function parsePatterns(list) {
  const parser = new Parser(list);
  const out = [];
  while (parser.at < list.length) {
    const pattern = parser.pattern(false);
    if (!pattern) return null;
    out.push(pattern);
  }
  return out;
}

export const patternBinds = (p, name) => p.name === name || Boolean(p.suc && patternBinds(p.suc, name))
  || Boolean(p.some && patternBinds(p.some, name)) || Boolean(p.cons?.some((q) => patternBinds(q, name)));

export function namesIn(p) {
  if (p.name !== undefined) return [p.name];
  if (p.cons) return p.cons.flatMap(namesIn);
  return p.suc || p.some ? namesIn(p.suc ?? p.some) : [];
}

// Whether a value fits, or null if the two are of different types. The names
// that the pattern gives go into `scope`.
function fits(p, value, scope) {
  if (p.any) return true;
  if (p.name !== undefined) {
    scope.set(p.name, value);
    return true;
  }
  if (p.is) return p.is.t === value.t ? p.is.v === value.v : null;
  if (p.suc) return value.t !== "num" ? null : value.v > 0n && fits(p.suc, num(value.v - 1n), scope);
  if (p.some) return value.t !== "option" ? null : value.held !== null && fits(p.some, value.held, scope);
  if (value.t !== "list") return null;
  if (!value.items.length) return false;
  const first = fits(p.cons[0], num(value.items[0]), scope);
  return first && fits(p.cons[1], list(value.items.slice(1)), scope);
}

// Whether a claim uses a name. One that is hidden by another of its name counts too.
function uses(e, name) {
  if (e.name !== undefined) return e.name === name;
  if (e.elim) return uses(e.elim, name) || e.cases.some(([, body]) => uses(body, name));
  if (e.args) return e.args.some((a) => uses(a, name));
  return Boolean(e.op) && (uses(e.left, name) || uses(e.right, name));
}

// The least number that the claim says nothing about from there on, going by a guard such
// as `x < n → ..` or `(x < n) × ..`. The other is the only number that counts, as in `x ≡ n`.
// Where those can stand only depends on the text, and this is asked for each number of the one around it.
const known = new WeakMap();
function limits(isAll, name, body, evaluate) {
  let found = known.get(body);
  if (!found) known.set(body, (found = guardsOf(isAll, name, body)));
  const value = (e) => {
    const got = evaluate(e);
    return got?.t === "num" ? got.v : null;
  };
  let most = null;
  let only = null;
  for (const { op, by } of found) {
    const n = value(by);
    if (op === "≡") only = n ?? only;
    else if (n !== null) {
      const end = op === "≤" && n + 1n < U128 ? n + 1n : n;
      most = most === null || end < most ? end : most;
    }
  }
  return [most, only];
}

// The guards on a name, each with what it's compared with.
function guardsOf(isAll, name, body) {
  const parts = [body];
  const guards = [];
  const hidden = [name];
  while (parts.length) {
    const part = parts.pop();
    if (part.op === "×" && !isAll) parts.push(part.left, part.right);
    else if (part.op === "→" && isAll) {
      parts.push(part.right);
      const all = [part.left];
      while (all.length) {
        const one = all.pop();
        if (one.op === "×") all.push(one.left, one.right);
        else guards.push(one);
      }
    } else if (part.elim && part.elim.call === (isAll ? FOR_ALL : FOR_SOME)) {
      // `(x y : ℕ) → x < n → ..` has its guards further in.
      const [[pattern, inner]] = part.cases;
      if (pattern.name !== undefined && pattern.name !== name) {
        hidden.push(pattern.name);
        parts.push(inner);
      }
    } else if (!isAll) guards.push(part);
  }
  const isOther = (e) => !hidden.some((n) => uses(e, n));
  const out = [];
  for (const { op, left, right } of guards) {
    if ((op === "<" || op === "≤") && left.name === name && isOther(right)) out.push({ op, by: right });
    else if (op === "≡" && left.name === name && isOther(right)) out.push({ op, by: right });
    else if (op === "≡" && right.name === name && isOther(left)) out.push({ op, by: left });
  }
  return out;
}

const FIRST = Array.from({ length: Number(MOST_EACH) }, (_, n) => BigInt(n));
let steps = 0;
let numbers = 0;

export function evaluate(expr, scope) {
  steps = MAX_STEPS;
  numbers = MAX_NUMBERS;
  return evaluateIn(expr, scope, null, 0);
}

// The rules at hand, if any, and how deep it is.
function evaluateIn(expr, scope, rules, depth) {
  const evaluate = (e, inner = scope) => evaluateIn(e, inner, rules, depth);
  if (expr.is) return expr.is;
  if (expr.elim && isBinder(expr.elim)) {
    const { call: kind, args } = expr.elim;
    const [[pattern, body]] = expr.cases;
    const at = (n) => {
      const inner = new Map(scope);
      return n < U128 && fits(pattern, num(n), inner) ? evaluate(body, inner) : null;
    };
    if (args.length) {
      const items = evaluate(args[0]);
      if (items?.t !== "list") return null;
      const out = [];
      for (const n of items.items) {
        const value = at(n);
        if (value?.t !== (kind === "map" ? "num" : "prop")) return null;
        out.push(value.v);
      }
      return kind === "map" ? list(out) : prop(out.every(Boolean));
    }
    if (pattern.name === undefined) return null;
    const isAll = kind === FOR_ALL;
    const [most, only] = limits(isAll, pattern.name, body, evaluate);
    if (only !== null && only + 1n >= U128) return null;
    let isSure = only !== null || (most !== null && most <= MOST_EACH);
    const end = only !== null ? only + 1n : most !== null && most < MOST_EACH ? most : MOST_EACH;
    const all = only === null ? FIRST.slice(0, Number(end)) : [only];
    // One scope for all of them, since nothing keeps it.
    const inner = new Map(scope);
    // With no end to them, the numbers at hand are the likely ones.
    if (!isSure) {
      for (const value of scope.values()) {
        const n = [value, value.held].find((x) => x?.t === "num")?.v;
        if (n !== undefined) all.push(n, n + 1n < U128 ? n + 1n : n);
      }
    }
    for (const n of all) {
      if (numbers === 0) return null;
      numbers -= 1;
      const value = n < U128 ? evaluate(body, inner.set(pattern.name, num(n))) : null;
      // One that breaks it settles `for all`, and one that fits `for some`.
      if (value?.t === "prop" && value.v !== isAll) return value;
      if (value && value.t !== "prop") return null;
      if (!value) isSure = false;
    }
    return isSure ? prop(isAll) : null;
  }
  if (expr.elim) {
    const value = evaluate(expr.elim);
    if (!value) return null;
    for (const [pattern, body] of expr.cases) {
      const inner = new Map(scope);
      const fit = fits(pattern, value, inner);
      if (fit === null) return null;
      if (fit) return evaluate(body, inner);
    }
    return null;
  }
  if (expr.at !== undefined) {
    const args = expr.args.map((a) => evaluate(a));
    const known = expr.rules ?? rules;
    if (args.includes(null) || steps === 0 || depth === MAX_CALLS) return null;
    steps -= 1;
    for (const { patterns, body } of known[expr.at]) {
      const inner = new Map();
      let fit = patterns.length === args.length;
      for (let i = 0; i < patterns.length && fit; i += 1) fit = fits(patterns[i], args[i], inner);
      if (fit === null) return null;
      if (fit) return evaluateIn(body, inner, known, depth + 1);
    }
    return null;
  }
  if (expr.own !== undefined) return null;
  if (expr.name !== undefined) return scope.get(expr.name) ?? null;
  if (expr.call) {
    const args = expr.args.map((a) => evaluate(a));
    if (args.includes(null)) return null;
    if (expr.call === "Some") return args[0].t === "num" || args[0].t === "bool" ? some(args[0]) : null;
    if (expr.call === "cond") {
      const [c, a, b] = args;
      return c.t === "bool" && a.t === b.t ? (c.v ? a : b) : null;
    }
    if (!isFunction(expr.call)) return null;
    const [, types, run] = FUNCTIONS[expr.call];
    return args.map((a) => a.t).join(" ") === types ? run(...args.map((a) => a.v), args) : null;
  }
  const a = evaluate(expr.left);
  const b = evaluate(expr.right);
  if (!a || !b) return null;
  if (expr.op === "∷") return a.t === "num" && b.t === "list" ? list([a.v, ...b.items]) : null;
  if (a.t !== b.t) return null;
  if (expr.op === "++") return a.t === "list" ? list([...a.items, ...b.items]) : null;
  if (expr.op === "≡" || expr.op === "≢") return a.t === "prop" ? null : prop((a.v === b.v) === (expr.op === "≡"));
  const [type, run] = OPERATORS[expr.op];
  return a.t === type ? run(a.v, b.v) : null;
}


// Writes a claim as AnTT reads it, with only the brackets that it needs.
export function showExpr(expr) {
  const atom = (e) => (e.is || e.name !== undefined || (e.own !== undefined && !e.args.length) ? showExpr(e) : `(${showExpr(e)})`);
  if (expr.is) return expr.is.t === "prop" ? (expr.is.v ? "⊤" : "⊥") : String(expr.is.v);
  if (expr.name !== undefined) return expr.name;
  if (expr.elim && isBinder(expr.elim)) {
    const { call: kind, args } = expr.elim;
    const [[pattern, body]] = expr.cases;
    if (kind === FOR_ALL) return `(${showPattern(pattern)} : ℕ) → ${showExpr(body)}`;
    if (kind === FOR_SOME) return `(${showPattern(pattern)} : ℕ) × ${showExpr(body)}`;
    return `${kind} (λ ${showPattern(pattern)}. ${showExpr(body)}) ${atom(args[0])}`;
  }
  if (expr.elim) return `elim ${atom(expr.elim)} [ ${expr.cases.map(([p, e]) => `${showPattern(p)} ↦ ${showExpr(e)}`).join(" | ")} ]`;
  if (expr.args) return [expr.own ?? expr.call ?? expr.cites ?? "…", ...expr.args.map(atom)].join(" ");
  const [level, side] = FIXITY[expr.op];
  const part = (e, here) => {
    // These reach as far to the right as they can.
    if (e.elim && isBinder(e.elim)) return atom(e);
    const inner = e.op ? FIXITY[e.op][0] : Infinity;
    return inner < level || (inner === level && side !== here) ? atom(e) : showExpr(e);
  };
  return `${part(expr.left, "left")} ${expr.op} ${part(expr.right, "right")}`;
}

function showPattern(p) {
  const inner = (q) => (q.suc || q.some || q.cons ? `(${showPattern(q)})` : showPattern(q));
  if (p.any) return "_";
  if (p.name !== undefined) return p.name;
  if (p.is) return showExpr(p);
  if (p.cons) return `${inner(p.cons[0])} ∷ ${showPattern(p.cons[1])}`;
  return p.suc ? `suc ${inner(p.suc)}` : `Some ${inner(p.some)}`;
}

// Whether a claim takes a value apart, here or in a definition.
export function hasCases(expr) {
  if (expr.elim || expr.at !== undefined) return true;
  if (expr.args) return expr.args.some(hasCases);
  return Boolean(expr.op) && (hasCases(expr.left) || hasCases(expr.right));
}

// How many operations, names and values a claim has.
export const sizeOf = (expr) => Math.min(MOST_SIZE, sizeIn(expr));
function sizeIn(expr) {
  // Each number that it tries is work.
  if (expr.elim && isBinder(expr.elim)) return 1 + 12 * sizeOf(expr.cases[0][1]);
  if (expr.elim) return 1 + sizeOf(expr.elim) + expr.cases.reduce((n, [, e]) => n + sizeOf(e), 0);
  // Each use of a rule is work too.
  if (expr.at !== undefined) return 21 + expr.args.reduce((n, a) => n + sizeOf(a), 0);
  if (expr.args) return 1 + expr.args.reduce((n, a) => n + sizeOf(a), 0);
  return expr.op ? 1 + sizeOf(expr.left) + sizeOf(expr.right) : 1;
}
