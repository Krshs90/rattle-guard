// A contract that says all of what a function returns, where the one it has
// leaves several answers, and the changes that an editor can make. The same code
// as `src/suggest.rs`; `scripts/check_parity.mjs` compares the two.
import { bothWays } from "./always.js";
import { cleanRt, findClauses, isSpace, lineIndex, normalizeWs, parseFns, splitTopLevelCommas, trim, wrongConstructor } from "./engine.js";
import { evaluate, num, bool, parse, showExpr, sizeOf, U128 } from "./eval.js";
import {
  accepts, allowsFor, answersTried, blankContract, callOf, constantsOf, functionsIn, inputsOf, isPlainType, judge, mostTried, readParams, readType, scopeOf, show,
} from "./passes.js";
import { tidy } from "./says.js";
import { crateOf, readSpecs } from "./specs.js";

const MAX_BODY = 2000;
const MAX_DEPTH = 40;
// The largest value to keep while reading a body, in operations and names.
const MAX_SIZE = 300;

const isIdent = (c) => c !== undefined && /[\p{Alphabetic}\p{N}\p{ID_Continue}_]/u.test(c);
const isBlank = isSpace;

// The tokens of a function's body, or null if one isn't understood here.
function tokensOf(body) {
  const out = [];
  for (let i = 0; i < body.length;) {
    const c = body[i];
    const two = c + (body[i + 1] ?? "");
    if (isBlank(c)) i += 1;
    else if (isIdent(c)) {
      let end = i;
      while (end < body.length && isIdent(body[end])) end += 1;
      out.push(body.slice(i, end).join(""));
      i = end;
    } else if (["<=", ">=", "==", "!=", "&&", "||"].includes(two)) {
      out.push(two);
      i += 2;
    } else if (["<<", ">>", "->", "=>", "::", ".."].includes(two) || !"(){}+-*/%<>=!&|^.,;".includes(c) || body[i + 1] === "=") {
      return null;
    } else {
      out.push(c);
      i += 1;
    }
  }
  return out;
}

const call = (name, ...args) => ({ call: name, args });
const bin = (op, left, right) => ({ op, left, right });

const LEVELS = {
  "||": 0, "&&": 1, "==": 2, "!=": 2, "<": 2, ">": 2, "<=": 2, ">=": 2, "|": 3, "^": 4, "&": 5, "+": 6, "-": 6, "*": 7, "/": 7, "%": 7,
};
const OPS = {
  "==": (a, b) => call("eqb", a, b),
  "!=": (a, b) => call("not", call("eqb", a, b)),
  "<": (a, b) => call("ltb", a, b),
  ">": (a, b) => call("ltb", b, a),
  "<=": (a, b) => call("leb", a, b),
  ">=": (a, b) => call("leb", b, a),
  "|": (a, b) => call("bit_or", a, b),
  "^": (a, b) => call("bit_xor", a, b),
  "&": (a, b) => call("bit_and", a, b),
};

// Thrown where a body has something that this doesn't read.
const NO = Symbol("not read");

// Reads a body such as `if x < y { y } else { x }` as the value it returns, in
// AnTT's terms. Where the code would panic, no answer has to fit.
class Body {
  constructor(tokens, params, most) {
    Object.assign(this, { tokens, params, most, at: 0, depth: 0, names: new Map() });
  }

  peek() { return this.tokens[this.at] ?? ""; }

  eat(token) {
    const isIt = this.peek() === token;
    if (isIt) this.at += 1;
    return isIt;
  }

  need(token) { if (!this.eat(token)) throw NO; }

  deeper() {
    this.depth += 1;
    if (this.depth > MAX_DEPTH) throw NO;
  }

  // `{ let a = ..; b }`, after its first brace.
  block() {
    this.deeper();
    const outer = this.names;
    this.names = new Map(outer);
    while (this.eat("let")) {
      const name = this.peek();
      this.at += 1;
      if (!/^[a-z]/.test(name)) throw NO;
      this.need("=");
      const value = this.expression();
      this.need(";");
      // Each use copies it, so a chain of these could grow without end.
      if (sizeOf(value) > MAX_SIZE) throw NO;
      this.names.set(name, value);
    }
    const returns = this.eat("return");
    const value = this.expression();
    if (returns) this.eat(";");
    this.names = outer;
    this.depth -= 1;
    this.need("}");
    return value;
  }

  expression() {
    if (this.peek() !== "if") return this.binary(0);
    this.at += 1;
    this.deeper();
    const asks = this.binary(0);
    this.need("{");
    const yes = this.block();
    this.need("else");
    let no;
    if (this.peek() === "if") no = this.expression();
    else {
      this.need("{");
      no = this.block();
    }
    this.depth -= 1;
    return call("cond", asks, yes, no);
  }

  binary(least) {
    let left = this.unary();
    for (;;) {
      const op = this.peek();
      const level = Object.hasOwn(LEVELS, op) ? LEVELS[op] : -1;
      if (level < least) return left;
      this.at += 1;
      const right = this.binary(level + 1);
      left = Object.hasOwn(OPS, op) ? OPS[op](left, right) : bin(op, left, right);
      // `a < b < c` isn't Rust.
      if (level === 2 && LEVELS[this.peek()] === 2) throw NO;
    }
  }

  unary() {
    this.deeper();
    let value;
    if (this.eat("!")) value = call("not", this.unary());
    else {
      value = this.primary();
      while (this.eat(".")) {
        const name = this.peek();
        this.at += 1;
        this.need("(");
        const other = this.expression();
        this.need(")");
        if (name === "min" || name === "max") value = call(name, value, other);
        else if (name === "saturating_sub") value = bin("-", value, other);
        else if (name === "saturating_add" && this.most !== null) value = call("min", bin("+", value, other), { is: num(this.most) });
        else if (name === "abs_diff") value = call("cond", call("ltb", value, other), bin("-", other, value), bin("-", value, other));
        else throw NO;
        if (sizeOf(value) > MAX_SIZE) throw NO;
      }
    }
    this.depth -= 1;
    return value;
  }

  primary() {
    const word = this.peek();
    this.at += 1;
    if (word === "(") {
      const value = this.expression();
      this.need(")");
      return value;
    }
    if (word === "true" || word === "false") return { is: bool(word === "true") };
    if (/^[0-9]/.test(word)) {
      const digits = /^([0-9]*?)(usize|u128|u64|u32|u16|u8)?$/.exec(word.replaceAll("_", ""))?.[1];
      if (!digits || BigInt(digits) >= U128) throw NO;
      return { is: num(BigInt(digits)) };
    }
    if (this.names.has(word)) return this.names.get(word);
    if (this.params.some((p) => p.name === word)) return { name: word };
    throw NO;
  }
}

// What a function's body returns, if the body is one plain expression.
export function returned(chars, decl, params, type) {
  if (chars[decl.headerEnd] !== "{") return null;
  const start = decl.headerEnd + 1;
  let depth = 1;
  let end = start;
  for (; end < chars.length && end < start + MAX_BODY; end += 1) {
    depth += chars[end] === "{" ? 1 : chars[end] === "}" ? -1 : 0;
    if (depth === 0) break;
  }
  if (depth !== 0) return null;
  // With one type of number, a method's limit is that type's.
  const numbers = [...params.map((p) => p.typeName), type].filter((t) => t !== "bool");
  const most = numbers.length && numbers.every((t) => t === numbers[0]) ? MOST[numbers[0]] : null;
  const tokens = tokensOf(chars.slice(start, end + 1));
  if (!tokens) return null;
  const body = new Body(tokens, params, most);
  try {
    const value = body.block();
    return body.at === tokens.length && sizeOf(value) <= 60 ? tidy(value) : null;
  } catch (e) {
    if (e === NO) return null;
    throw e;
  }
}
const MOST = {
  u8: 255n, u16: 65535n, u32: (1n << 32n) - 1n, usize: (1n << 64n) - 1n, u64: (1n << 64n) - 1n, u128: U128 - 1n,
};

// An example that the user gave, as `larger(1, 2) = 2`, or null.
export function readExample(text) {
  const value = (t) => {
    const is = parse(t)?.is;
    return is && is.t !== "prop" ? is : null;
  };
  const found = /^\s*(.*?)\((.*)\)\s*=+(.*)$/s.exec(text);
  if (!found) return null;
  const inputs = found[2].trim() ? found[2].split(",").filter((t) => trim(t) !== "_").map(value) : [];
  const result = value(found[3]);
  return result && !inputs.includes(null) ? { name: found[1].trim(), inputs, result } : null;
}

// Claims about `result` that a person might have meant, simplest first.
function candidates(params, constants, wide) {
  const leaves = params.filter((p) => p.type !== true).map((p) => [0, { name: p.name }]);
  if (wide) {
    const few = new Set([...constants.slice(0, 6), 1n, 2n]);
    leaves.push(...[...few].sort((a, b) => (a < b ? -1 : 1)).map((n) => [1, { is: num(n) }]));
  }
  const join = (a, b, out) => {
    for (const name of ["min", "max"]) out.push([a[0] + b[0] + 1, call(name, a[1], b[1])]);
    if (wide) for (const [cost, op] of [[2, "+"], [2, "-"], [3, "*"], [4, "/"], [4, "%"]]) out.push([a[0] + b[0] + cost, bin(op, a[1], b[1])]);
  };
  const pairs = [];
  for (const a of leaves) for (const b of leaves) join(a, b, pairs);
  const out = [...leaves];
  for (const pair of pairs) for (const leaf of leaves) join(leaf, pair, out);
  out.push(...pairs);
  return out.map(([cost, e]) => [cost, sizeOf(e), e]).sort((a, b) => a[0] - b[0] || a[1] - b[1]).map(([cost, , e]) => [cost, e]);
}

const uses = (e, name) => e.name === name || Boolean(e.args?.some((a) => uses(a, name)))
  || Boolean(e.op && (uses(e.left, name) || uses(e.right, name)));

const keyOf = (values) => values.map(show).join(" ");

// Whether each number matters: for each, two inputs that differ only there have
// different answers. `max high (min value low)` is only ever `high`.
const dependsOnAll = (params, inputs, answers) => params.every((p, k) => {
  if (p.type === true) return true;
  const first = new Map();
  return inputs.some((input, i) => {
    const key = keyOf(input.filter((_, j) => j !== k));
    if (!first.has(key)) first.set(key, answers[i]);
    return first.get(key) !== answers[i];
  });
});

const MAX_SHOWN = 3;

// The simplest claims that fit the contract, and each example, on every input.
function guess(contract, examples) {
  const constants = constantsOf(contract);
  let inputs = inputsOf(contract, constants).slice(0, 150);
  for (const e of examples) {
    if (e.inputs.length !== contract.params.length || !accepts(contract, e.inputs)) return null;
    inputs = [e.inputs, ...inputs.filter((i) => keyOf(i) !== keyOf(e.inputs))];
  }
  if (contract.result === true || !inputs.length) return null;
  if (!examples.length) {
    // The contract has to say something of the answer, or any guess fits.
    const refuses = (i) => answersTried(contract, i, constants).some((r) => allowsFor(contract, i, r) === false);
    if (contract.params.filter((p) => p.type !== true).length < 2 || !inputs.some(refuses)) return null;
  }
  const most = mostTried(contract);
  let best = null;
  const seen = [];
  const small = [...constants].sort((a, b) => (a < b ? -1 : 1));
  for (const [cost, term] of candidates(contract.params, small, examples.length > 0)) {
    if ((best !== null && cost > best) || seen.length > MAX_SHOWN) break;
    if (!contract.params.every((p) => p.type === true || uses(term, p.name))) continue;
    const answers = [];
    for (const i of inputs) {
      const value = evaluate(term, scopeOf(contract, i));
      if (value?.t !== "num" || value.v > most || allowsFor(contract, i, value) !== true) break;
      answers.push(value.v);
    }
    if (answers.length !== inputs.length) continue;
    const fits = examples.every((e, k) => e.result.t === "num" && answers[examples.length - 1 - k] === e.result.v);
    if (fits && dependsOnAll(contract.params, inputs, answers) && !seen.some((s) => s.answers.every((a, i) => a === answers[i]))) {
      best = cost;
      seen.push({ answers, term });
    }
  }
  if (!seen.length || seen.length > MAX_SHOWN) return null;
  const at = seen.length > 1 ? seen[0].answers.findIndex((a, i) => a !== seen[1].answers[i]) : -1;
  return { terms: seen.map((s) => s.term), apart: at === -1 ? null : callOf(contract, inputs[at]) };
}

// Where the clause goes: over the first `ensures`, or before the body.
function place(chars, decl, clause) {
  const first = decl.clauses.find((c) => c.keyword === "ensures" && !c.io);
  if (first) {
    const start = chars.indexOf("{", first.offset);
    let depth = 0;
    let end = start;
    for (; end < chars.length; end += 1) {
      depth += chars[end] === "{" ? 1 : chars[end] === "}" ? -1 : 0;
      if (depth === 0) break;
    }
    return { start, end: end + 1, text: `{ ${clause} }` };
  }
  const line = chars.lastIndexOf("\n", decl.offset) + 1;
  const indent = /^[ \t]*/.exec(chars.slice(line, decl.offset).join(""))[0];
  let start = decl.headerEnd;
  while (start > 0 && isBlank(chars[start - 1])) start -= 1;
  return { start, end: decl.headerEnd, text: `\n${indent}    ensures { ${clause} }\n${indent}` };
}

const hasSub = (e) => e.op === "-" || Boolean(e.args?.some(hasSub)) || Boolean(e.op && (hasSub(e.left) || hasSub(e.right)));

function suggestFor(chars, f, examples) {
  const params = readParams(f.decl);
  const result = f.decl.returnType === null ? null : readType(f.decl.returnType);
  if (!params || result === null) return null;
  // What it does may hang on something that this can't try.
  if (splitTopLevelCommas(f.decl.params).filter((p) => trim(p)).length !== params.length) return null;
  // It suggests numbers and booleans only.
  if (!isPlainType(result) || !params.every((p) => isPlainType(p.type) && !p.name.includes("."))) return null;
  const has = (keyword) => f.decl.clauses.some((c) => c.keyword === keyword);
  const hasPromise = has("ensures") || has("spec");
  // Clauses that this can't read may say something else.
  if (!f.contract && (hasPromise || has("requires"))) return null;
  const contract = f.contract ?? blankContract(f.decl.name, f.line, params, result);
  let now = null;
  if (hasPromise) {
    const verdict = judge(contract);
    if (verdict.verdict !== "several") return null;
    now = `${verdict.call} may return ${verdict.answers}${verdict.tried_all ? "" : ", of the answers tried"}`;
  }
  const clauseOf = (term) => {
    const text = `result ≡ ${showExpr(term)}`;
    // What is suggested has to read back as the same claim.
    const back = parse(text);
    return back && back.op === "≡" && back.left.name === "result" && showExpr(back) === text && sizeOf(back.right) === sizeOf(term)
      ? { clause: text, edit: place(chars, f.decl, text) } : null;
  };
  const term = returned(chars, f.decl, params, trim(f.decl.returnType));
  if (term) {
    let count = 0;
    let tooBig = null;
    for (const i of inputsOf(contract, constantsOf(contract))) {
      const answer = evaluate(term, scopeOf(contract, i));
      if (answer?.t !== (result === true ? "bool" : "num")) return null;
      if (result !== true && answer.v > MOST[trim(f.decl.returnType)]) {
        tooBig ??= callOf(contract, i);
        continue;
      }
      const allowed = allowsFor(contract, i, answer);
      // A number got too big on the way, so this input says nothing.
      if (allowed === null) continue;
      if (allowed !== true) {
        // `x - y` stops at 0 here, and in the code it panics.
        return hasSub(term) ? null : { now, source: "body", clauses: [], disagrees: { call: callOf(contract, i), answer: show(answer) } };
      }
      count += 1;
    }
    const clause = clauseOf(term);
    return count && clause ? { now, source: "body", clauses: [clause], apart: null, too_big: tooBig } : null;
  }
  const own = examples.filter((e) => e.name === f.decl.name);
  const found = guess(contract, own);
  const clauses = found?.terms.map(clauseOf);
  if (!clauses || clauses.includes(null)) return null;
  return { now, source: own.length ? "examples" : "contract", clauses, apart: found.apart, too_big: null };
}

// Stronger contracts for the public functions of one file.
export function suggestIn(file, raw, specs, examples = []) {
  const chars = Array.from(cleanRt(raw));
  if (/ghost m(in|ax)[ :]/.test(chars.join(""))) return [];
  // An edit needs a place in the text.
  return functionsIn(raw, specs).flatMap((f) => {
    const found = suggestFor(chars, f, examples);
    return found ? [{ name: f.decl.name, file, line: f.line, ...found }] : [];
  });
}

export function suggestions(filesMap, examples = []) {
  const all = readSpecs(filesMap);
  return Object.keys(filesMap).filter((f) => f.endsWith(".rt")).sort()
    .flatMap((file) => suggestIn(file, filesMap[file], all.get(crateOf(file)), examples));
}

// Whether two names differ by a slip of a letter or two.
function isSlip(a, b) {
  const [x, y] = [Array.from(a), Array.from(b)];
  let same = 0;
  while (same < x.length && same < y.length && x[same] === y[same]) same += 1;
  let end = 0;
  while (end < x.length - same && end < y.length - same && x.at(-1 - end) === y.at(-1 - end)) end += 1;
  return Math.max(x.length, y.length) - same - end <= 2 && Math.abs(x.length - y.length) <= 1;
}

const ANSWERED = ["RG001", "RG009", "RG014", "RG016"];

// The changes to offer in a file, each with the lines that it is offered on, and
// with offsets in characters.
export function fixesFor(file, raw, specs) {
  const chars = Array.from(cleanRt(raw));
  const locate = lineIndex(chars);
  const decls = parseFns(chars);
  const out = [];
  for (const s of suggestIn(file, raw, specs)) {
    const decl = decls.find((d) => locate(d.offset)[0] === s.line);
    const last = decl ? locate(decl.headerEnd)[0] : s.line;
    for (const { clause, edit } of s.clauses) {
      const why = s.source === "body" ? "as the body does" : "if that is what you meant";
      out.push({ rules: ANSWERED, lines: [s.line, last], title: `Say \`ensures { ${clause} }\`, ${why}`, edit });
    }
  }
  const rawChars = Array.from(raw);
  for (const decl of decls.filter((d) => d.isPub)) {
    const clause = bothWays(decl);
    if (clause === null) continue;
    const edit = place(chars, decl, clause);
    // A comment in there would be gone.
    if (rawChars.slice(edit.start, edit.end).join("") !== chars.slice(edit.start, edit.end).join("")) continue;
    out.push({ rules: ["RG057"], lines: [locate(decl.offset)[0], locate(decl.headerEnd)[0]], title: `Say it both ways: \`${normalizeWs(clause)}\``, edit });
  }
  for (const clause of findClauses(chars)) {
    const { wrong, missing } = wrongConstructor(clause.body) ?? {};
    const right = missing?.find((k) => isSlip(wrong, k));
    if (!right) continue;
    const word = Array.from(wrong);
    let at = clause.offset;
    const isHere = () => word.every((c, k) => chars[at + k] === c) && !isIdent(chars[at - 1]) && !isIdent(chars[at + word.length]);
    while (at < chars.length - word.length && !isHere()) at += 1;
    if (at >= chars.length - word.length) continue;
    out.push({
      rules: ["RG021"],
      lines: [locate(clause.offset)[0], locate(at)[0]],
      title: `Change \`${wrong}\` to \`${right}\``,
      edit: { start: at, end: at + word.length, text: right },
    });
  }
  return out;
}
