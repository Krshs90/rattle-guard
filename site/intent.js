// Compares a contract with what a reader takes a function to do: by its name, and
// by the examples and promises in its comment. The same code as `src/intent.rs`;
// `scripts/check_parity.mjs` compares the two.
import { alwaysFits } from "./always.js";
import { withMacros } from "./macros.js";
import { cleanRt, findWord, isIdentChar, lineIndex, neverPanics, splitLines, splitTopLevelCommas, trim } from "./engine.js";
import { NOTHING, U128, bool, list, minus1, num, plus1, sizeOf, some } from "./eval.js";
import { accepts, allowsFor, answersTried, callOf, constantsOf, functionsOf, inputsOf, isKnown, isPlainType, readContract, show } from "./passes.js";

// The endings of a name that only say for which type it is.
const TYPES = ["_u8", "_u16", "_u32", "_u64", "_u128", "_usize", "_nat", "_bytes"];
const SORTS = ["sort", "sorted", "insertion_sort", "merge_sort", "quick_sort", "quicksort", "bubble_sort", "selection_sort"];
const inOrder = (items) => [...items].sort((a, b) => (a < b ? -1 : a > b ? 1 : 0));
const held = (n) => (n === undefined ? NOTHING : some(num(n)));
const gcd = (a, b) => (b === 0n ? a : gcd(b, a % b));

const OF_NUMBERS = {
  max: (a, b) => num(a > b ? a : b), min: (a, b) => num(a < b ? a : b), abs_diff: (a, b) => num(a > b ? a - b : b - a),
  add: (a, b) => num(a + b), mul: (a, b) => num(a * b), gcd: (a, b) => num(gcd(a, b)),
};
Object.assign(OF_NUMBERS, {
  larger: OF_NUMBERS.max, smaller: OF_NUMBERS.min, multiply: OF_NUMBERS.mul,
});
const OF_NUMBER = {
  double: (a) => num(a * 2n), square: (a) => num(a * a),
  is_even: (a) => bool(a % 2n === 0n), is_odd: (a) => bool(a % 2n === 1n), is_zero: (a) => bool(a === 0n),
};
const OF_THREE = {
  max3: (...all) => num(inOrder(all)[2]), min3: (...all) => num(inOrder(all)[0]),
  clamp: (x, low, high) => (low <= high ? num(inOrder([x, low, high])[1]) : null),
};
const OF_LIST = {
  reverse: (xs) => list([...xs].reverse()), sum: (xs) => num(xs.reduce((a, b) => a + b, 0n)), len: (xs) => num(BigInt(xs.length)),
  is_empty: (xs) => bool(xs.length === 0), is_sorted: (xs) => bool(xs.every((x, i) => i === 0 || xs[i - 1] <= x)),
  first: (xs) => held(xs[0]), last: (xs) => held(xs.at(-1)), max: (xs) => held(inOrder(xs).at(-1)), min: (xs) => held(inOrder(xs)[0]),
};
Object.assign(OF_LIST, {
  reversed: OF_LIST.reverse, length: OF_LIST.len, head: OF_LIST.first, maximum: OF_LIST.max, largest: OF_LIST.max,
  minimum: OF_LIST.min, smallest: OF_LIST.min, ...Object.fromEntries(SORTS.map((s) => [s, (xs) => list(inOrder(xs))])),
});

// What a function of this name gives back for these inputs. `null` if the name
// doesn't settle it.
function meant(whole, inputs) {
  const end = TYPES.find((t) => whole.endsWith(t));
  const name = end ? whole.slice(0, -end.length) : whole;
  const kinds = inputs.map((v) => v.t).join(" ");
  const run = (table, ...args) => (Object.hasOwn(table, name) ? table[name](...args) : null);
  const values = inputs.map((v) => v.v);
  if (kinds === "num") return run(OF_NUMBER, ...values);
  if (kinds === "num num") return run(OF_NUMBERS, ...values);
  if (kinds === "num num num") return run(OF_THREE, ...values);
  if (kinds === "bool bool") return name === "xor" ? bool(values[0] !== values[1]) : null;
  if (kinds === "list") return run(OF_LIST, inputs[0].items);
  if (kinds === "list num") return name === "contains" ? bool(inputs[0].items.includes(values[1])) : null;
  return null;
}

// Whether a value has this type. An `Option` can hold less than the name's answer.
function fits(value, ty) {
  if (!value) return false;
  if (value.t === "bool") return ty === true;
  if (value.t === "num") return typeof ty === "bigint" && value.v <= ty;
  if (value.t === "list") return ty.list !== undefined;
  return value.t === "option" && ty.maybe !== undefined && (value.held === null || fits(value.held, ty.maybe));
}
const isSame = (a, b) => a.t === b.t && a.v === b.v;

// Where a contract parts from its function's name.
function againstName(contract) {
  const constants = constantsOf(contract);
  let loose = null;
  // Arithmetic is often modulo something, which a large input shows.
  let isArithmetic = false;
  for (const input of inputsOf(contract, constants)) {
    const right = meant(contract.name, input);
    if (!fits(right, contract.result)) continue;
    const call = callOf(contract, input);
    const allowed = allowsFor(contract, input, right);
    if (allowed === false && isArithmetic) return loose;
    if (allowed === false) return `By its name, \`${call}\` is ${show(right)}, and this contract refuses that answer. The name or the contract is wrong.`;
    if (allowed !== true) continue;
    isArithmetic = ["add", "mul", "double", "square", "sum"].some((n) => contract.name.startsWith(n));
    if (loose) continue;
    const other = answersTried(contract, input, constants).find((r) => !isSame(r, right) && allowsFor(contract, input, r) === true);
    if (other) loose = `By its name, \`${call}\` is ${show(right)}, and this contract also lets it return ${show(other)}. Code that is wrong can have this proof.`;
  }
  return loose;
}

// A value as a comment writes it.
function readValue(said) {
  let text = trim(said);
  if (text.startsWith("&")) text = text.slice(1);
  if (text.startsWith("vec!")) text = text.slice(4);
  if (text === "true" || text === "false") return bool(text === "true");
  if (text === "None") return NOTHING;
  if (text.startsWith("Some(") && text.endsWith(")")) {
    const inner = readValue(text.slice(5, -1));
    return inner && (inner.t === "num" || inner.t === "bool") ? some(inner) : null;
  }
  if (text.startsWith("[") && text.endsWith("]") && text.length > 1) {
    const items = text.slice(1, -1).split(",").filter((i) => trim(i)).map(readValue);
    return items.every((i) => i?.t === "num") ? list(items.map((i) => i.v)) : null;
  }
  const digits = text.replaceAll("_", "").replace(/(u8|u16|u32|u64|u128|usize)$/, "");
  return /^[0-9]{1,29}$/.test(digits) && BigInt(digits) < U128 ? num(BigInt(digits)) : null;
}

// The end of the value that `text` starts with.
function valueEnd(text) {
  let depth = 0;
  for (let at = 0; at < text.length; at += 1) {
    const c = text[at];
    if (c === "(" || c === "[") depth += 1;
    else if (c === ")" || c === "]") {
      if (depth === 0) return at;
      depth -= 1;
    } else if (!(depth > 0 || isIdentChar(c) || c === "&" || c === "!")) return at;
  }
  return text.length;
}

const SIGNS = ["==", "=>", "->", "→", "≡", "=", ",", "returns ", "gives ", "is "];

// The calls of a function that its comment gives an answer for, such as
// `max(1, 2) == 2`, as [what it says, the inputs, the answer].
function examples(name, doc) {
  const out = [];
  let from = 0;
  for (;;) {
    const start = doc.indexOf(name, from);
    if (start === -1) return out;
    from = start + name.length;
    const before = doc[start - 1];
    if (doc[from] !== "(" || (before !== undefined && (isIdentChar(before) || before === "."))) continue;
    let depth = 0;
    let close = from;
    for (; close < doc.length; close += 1) {
      if (doc[close] === "(" || doc[close] === "[") depth += 1;
      else if (doc[close] === ")" || doc[close] === "]") depth -= 1;
      if (depth === 0) break;
    }
    if (close === doc.length) continue;
    const after = doc.slice(close + 1).replace(/^[` ]+/, "");
    const sign = SIGNS.find((s) => after.startsWith(s));
    if (!sign) continue;
    const is = after.slice(sign.length).replace(/^[` ]+/, "");
    const answer = is.slice(0, valueEnd(is));
    // `1.5`, `2 * n` and `3 or 4` say something else.
    const next = is.slice(answer.length).replace(/^[`)]+/, "");
    const isAll = /^\s*(?:$|[;,\n]|\.(?![0-9])|and |\/\/)/.test(next);
    const inputs = splitTopLevelCommas(doc.slice(from + 1, close)).filter((a) => trim(a)).map(readValue);
    const value = readValue(answer);
    if (isAll && value && inputs.every(Boolean)) out.push([`${name}(${inputs.map(show).join(", ")})`, inputs, value]);
  }
}

// An example in the comment that the contract refuses.
function againstExample(contract, doc) {
  for (const [call, inputs, answer] of examples(contract.name, doc)) {
    const areInputs = inputs.length === contract.params.length && inputs.every((v, i) => fits(v, contract.params[i].type));
    if (!areInputs || !fits(answer, contract.result) || !accepts(contract, inputs)) continue;
    if (allowsFor(contract, inputs, answer) === false) {
      return `The comment says that \`${call}\` is ${show(answer)}, and this contract refuses that answer. One of the two is wrong.`;
    }
  }
  return null;
}

const NEVER = ["never panics", "cannot panic", "can't panic", "can not panic", "does not panic", "doesn't panic"];
const UNLESS = ["if", "when", "unless", "as long", "on ", "for ", "because", "with"];

// A promise of the comment that no clause makes.
function againstPromise(decl, text, isTotal) {
  const doc = text.toLowerCase();
  const says = NEVER.find((w) => {
    const at = doc.indexOf(w);
    if (at === -1) return false;
    // "never panics if n is small" is another promise.
    const rest = doc.slice(at + w.length).replace(/^[ \n]+/, "");
    return !UNLESS.some((c) => rest.startsWith(c));
  });
  const isKept = isTotal || decl.prefix.includes("never_panics") || decl.has("panics_only_if") || decl.has("total_if") || !decl.clauses.length;
  return says && !isKept ? `The comment says "${says}", and nothing in this contract does: it has no \`#[total]\`, \`#[never_panics]\` or \`panics_only_if\`.` : null;
}

// Words for a definition that says a list is in order.
const ORDER = ["sorted", "ordered", "ascending", "nondecreasing"];
const PLAIN = ["result", "specs", "now", "new", "old", "self", "length", "len", "path", "list", "vec", "items", "views"];

// A sort that promises order and not that each item is still there, when the
// clauses can't be worked out.
function againstSort(decl) {
  const { name } = decl;
  const isSort = name === "sort" || name === "sorted" || name.endsWith("_sort") || name.startsWith("sort_");
  // `sorted(..) -> bool` asks whether it is.
  if (!isSort || decl.returnType === "bool" || decl.clauses.some((c) => c.keyword === "spec")) return null;
  const text = decl.clauses.filter((c) => c.keyword === "ensures").map((c) => `${c.body.toLowerCase()} `).join("");
  const words = [];
  let word = "";
  for (const c of `${text} `) {
    if (isIdentChar(c)) word += c;
    else {
      if (word) words.push(word);
      word = "";
    }
  }
  const saysOrder = (w) => ORDER.some((o) => w.includes(o));
  // Any other word may be the one that says it.
  const params = decl.params.toLowerCase();
  const isKnown = (w) => saysOrder(w) || PLAIN.includes(w) || findWord(params, w) !== -1 || /^[0-9]+$/.test(w);
  return words.some(saysOrder) && words.every(isKnown)
    ? `\`${name}\` promises that its answer is in order, and not that it has the items that it was given. Zeros are in order too.` : null;
}

const SIMPLE = ["≤", "<", "≡", "≢", "×", "⊎", "→", "+"];

// Whether a claim has only comparisons, sums and logic, so that it changes only at
// or beside a number that it names or that a caller gives.
const isSimple = (e) => e.is !== undefined || e.name !== undefined
  || (e.call !== undefined && ["min", "max"].includes(e.call) && e.args.every(isSimple))
  || (e.op !== undefined && SIMPLE.includes(e.op) && isSimple(e.left) && isSimple(e.right));

const isSmall = (type) => type === true || type === 255n;

// Inputs that settle what these claims say: each one of a small type, or for simple
// claims, those around each number that they name. The second is whether it is all.
function settling(contract, claims, most) {
  const types = contract.params.map((p) => p.type);
  const flags = [bool(false), bool(true)];
  const count = (lists) => lists.reduce((n, l) => n * l.length, 1);
  const every = types.filter(isSmall).map((t) => (t === true ? flags : Array.from({ length: 256 }, (_, i) => num(BigInt(i)))));
  const isAll = every.length === types.length && count(every) <= most;
  let lists = every;
  if (!isAll) {
    if (!types.every(isPlainType) || !claims.every(isSimple)) return null;
    const near = [0n, 1n, 2n, 3n, 4n, ...constantsOf(contract)];
    lists = types.map((t) => (t === true ? flags : inOrder(new Set([...near, t - 1n, t])).filter((n) => n <= t).map(num)));
  }
  if (count(lists) > most) return null;
  let all = [[]];
  for (const values of lists) all = all.flatMap((head) => values.map((v) => [...head, v]));
  return [all, isAll];
}

// The most work for one contract, going by the size of its claims.
const MOST_WORK = 100_000_000;

// Why no caller can meet what a contract asks for, if so.
function unmeetable(contract) {
  if (!contract.requires.length || inputsOf(contract, constantsOf(contract)).length) return null;
  const [all, isAll] = settling(contract, contract.requires, 70_000) ?? [];
  // A claim about many numbers takes seconds for each input of two bytes.
  if (!all || all.length * contract.requires.reduce((n, e) => n + sizeOf(e), 0) > MOST_WORK / 10) return null;
  if (all.some((row) => accepts(contract, row))) return null;
  return isAll ? "No argument meets every `requires` of" : "No value that we tried meets every `requires` of";
}

// An example of two answers, if a contract lets every answer through.
function empties(contract) {
  const result = contract.result.maybe ?? contract.result;
  const isSettled = isPlainType(result) && contract.ensures.every(isSimple);
  // Any other claim is looked at for each input and each answer, if those are few.
  if (!isSettled && !(isSmall(result) && contract.params.length === 1)) return null;
  const [inputs, isAll] = settling(contract, [...contract.requires, ...contract.ensures], 2_000) ?? [];
  if (!inputs || (!isSettled && !isAll)) return null;
  // A claim about many numbers takes too long for that.
  if (!isSettled && inputs.length * 256 * contract.ensures.reduce((n, e) => n + sizeOf(e), 0) > MOST_WORK) return null;
  const constants = constantsOf(contract);
  let shown = null;
  for (const input of inputs.filter((i) => accepts(contract, i))) {
    const tried = answersTried(contract, input, constants);
    if (!tried.every((r) => allowsFor(contract, input, r) === true)) return null;
    if (!shown && tried.length > 1) {
      shown = `This contract lets every answer through that we tried. \`${callOf(contract, input)}\` may return ${show(tried[0])} or ${show(tried.at(-1))}.`;
    }
  }
  return shown;
}

// `ensures { (n : ℕ) × P }` says only that some number meets `P`. An example, if one
// does for each input and each answer, as in `(n : ℕ) × result ≤ n`.
function emptyForSome(decl, line, specs) {
  const ensures = decl.clauses.filter((c) => c.keyword === "ensures");
  if (ensures.length !== 1 || ensures[0].io) return null;
  const [, given, body] = /^\(([^:]*):\s*ℕ\s*\)\s*×([^]*)$/.exec(trim(ensures[0].body)) ?? [];
  if (body === undefined) return null;
  const name = trim(given);
  const params = trim(decl.params).replace(/,+$/, "");
  const opened = {
    ...decl,
    params: params ? `${params}, ${name}: u64` : `${name}: u64`,
    clauses: decl.clauses.map((c) => (c === ensures[0] ? { ...c, body } : c)),
  };
  const contract = readContract(opened, line, specs);
  if (!contract || contract.requires.length || !contract.ensures.every(isSimple)) return null;
  const constants = constantsOf(contract);
  let shown = null;
  for (const input of inputsOf(contract, constants)) {
    const own = input.slice(0, -1);
    const tried = answersTried(contract, input, constants);
    for (const result of tried) {
      const near = [0n, 1n, 2n, 3n];
      for (const value of [...own, result]) if (value.t === "num") near.push(minus1(value.v), value.v, plus1(value.v));
      if (!near.some((n) => allowsFor(contract, [...own, num(n)], result) === true)) return null;
    }
    if (!shown && tried.length > 1) {
      shown = `This contract only asks that some \`${name}\` exists, and one does for every answer that we tried. \`${decl.name}(${own.map(show).join(", ")})\` may return ${show(tried[0])} or ${show(tried.at(-1))}.`;
    }
  }
  return shown;
}

// The rules that say of a contract that it is empty, or can't be met.
const SAID = ["RG001", "RG002", "RG014", "RG016", "RG020", "RG021"];

// The comment above a function, as one text with its lines.
function docOf(lines, line) {
  const out = [];
  for (let i = line - 2; i >= 0; i -= 1) {
    const text = trim(lines[i]);
    if (text.startsWith("///")) out.unshift(trim(text.slice(3)));
    else if (!(text.startsWith("#[") || (text.startsWith("//") && out.length))) break;
  }
  return out.join("\n");
}

// What a file's public contracts say against their names and comments, as
// [rule, line, message, is it minor], with how many contracts there are and how many of
// them this can work out.
export function checkIntent(raw, specs, findings) {
  const lines = splitLines(raw);
  const found = [];
  const locate = lineIndex(Array.from(cleanRt(withMacros(raw))));
  let promised = 0;
  let decided = 0;
  const isTotal = neverPanics(raw) || Boolean(specs?.neverPanics);
  for (const f of functionsOf(raw, specs)) {
    const { decl, line, contract } = f;
    if (!decl.has("ensures") && !decl.has("spec")) continue;
    promised += 1;
    if (isKnown(f)) decided += 1;
    const doc = docOf(lines, line);
    const last = Math.max(line, ...decl.clauses.map((c) => locate(c.offset)[0]));
    const isSaid = findings.some((f) => SAID.includes(f.ruleId) && line <= f.line && f.line <= last);
    const forSome = contract || isSaid ? null : emptyForSome(decl, line, specs);
    if (forSome) {
      found.push(["RG001", line, forSome, false]);
      continue;
    }
    if (contract && !isSaid) {
      const why = unmeetable(contract);
      if (why) {
        found.push(["RG002", line, `${why} \`${decl.name}\`, so nothing can call it, and its proof says nothing.`, false]);
        continue;
      }
      const empty = empties(contract);
      if (empty) {
        found.push(["RG001", line, empty, false]);
        continue;
      }
    }
    const strong = contract ? againstName(contract) ?? againstExample(contract, doc) : againstSort(decl);
    const minor = strong ? null : againstPromise(decl, doc, isTotal || decl.isTotal);
    if (strong ?? minor) found.push(["RG055", line, strong ?? minor, !strong]);
    else {
      const answer = isSaid ? null : alwaysFits(decl);
      if (answer) found.push(["RG057", line, `Function \`${decl.name}\` can always answer ${answer === "Err" ? "with an " : ""}\`${answer}\`, whatever it is given, and meet this contract.`, false]);
    }
  }
  return { found, promised, decided };
}
