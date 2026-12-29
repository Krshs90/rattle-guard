// What each contract promises, in plain words, with every name that it cites
// looked up. The same code as `src/says.rs`; `scripts/check_parity.mjs` compares
// the two.
import { withMacros } from "./macros.js";
import { cleanRt, findWord, lineIndex, normalizeWs, parseFnsAsWritten, splitTopLevelCommas, trim } from "./engine.js";
import { hasCases, isPlainName, parse, showExpr } from "./eval.js";
import { citesOwn, crateOf, expand, readSpecs, textOf } from "./specs.js";

const MAX_DEPTH = 24;
// A clause with more characters than this is shown as it is written.
const MAX_CLAUSE = 4000;

const same = (a, b) => showExpr(a) === showExpr(b);

// `cond (ltb x y) y x` as `max x y`, and the like.
export function tidy(expr) {
  if (expr.op) return { op: expr.op, left: tidy(expr.left), right: tidy(expr.right) };
  if (!expr.args) return expr;
  const args = expr.args.map(tidy);
  if (expr.own !== undefined) return { own: expr.own, args };
  if (expr.call === "cond" && (args[0].call === "ltb" || args[0].call === "leb")) {
    const [[a, b], yes, no] = [args[0].args, args[1], args[2]];
    if (same(yes, b) && same(no, a)) return { call: "max", args: [a, b] };
    if (same(yes, a) && same(no, b)) return { call: "min", args: [a, b] };
  }
  return { call: expr.call, args };
}

function isBool(e) {
  if (e.is) return e.is.t === "bool";
  if (e.call) return ["ltb", "leb", "eqb", "not"].includes(e.call) || (e.call === "cond" && isBool(e.args[1]));
  return e.op === "||" || e.op === "&&";
}

// Whether it needs no words, as in `(x + 1) * 2`.
const isArithmetic = (e) => Boolean(e.is) || e.name !== undefined
  || (Boolean(e.op) && e.op !== "++" && e.op !== "∷" && !isBool(e) && isArithmetic(e.left) && isArithmetic(e.right));

// A value in words, such as "the larger of x and y".
function term(e) {
  const inner = (x) => (x.op || x.call ? `(${term(x)})` : term(x));
  if (e.is || e.name !== undefined) return showExpr(e);
  if (e.own !== undefined) return e.args.length ? `\`${showExpr(e)}\`` : showExpr(e);
  if (e.op && isBool(e)) return `whether ${truth(e, true)}`;
  if (isArithmetic(e)) return showExpr(e);
  if (e.op === "++" || e.op === "∷") return `\`${showExpr(e)}\``;
  if (e.op) return `${inner(e.left)} ${e.op} ${inner(e.right)}`;
  if (hasCases(e)) return `\`${showExpr(e)}\``;
  const [a, b, c] = e.args;
  switch (e.call) {
    case "min": return `the smaller of ${inner(a)} and ${inner(b)}`;
    case "max": return `the larger of ${inner(a)} and ${inner(b)}`;
    case "suc": return `${inner(a)} + 1`;
    case "bit_and": return `the bits in both ${inner(a)} and ${inner(b)}`;
    case "bit_or": return `the bits in either of ${inner(a)} and ${inner(b)}`;
    case "bit_xor": return `the bits that differ in ${inner(a)} and ${inner(b)}`;
    case "cond": return `${inner(b)} if ${truth(a, true)}, and otherwise ${inner(c)}`;
    default: return isBool(e) ? `whether ${truth(e, true)}` : `\`${showExpr(e)}\``;
  }
}

const TRUTHS = {
  ltb: ["is less than", "is at least"],
  leb: ["is at most", "is more than"],
  eqb: ["equals", "differs from"],
};

// That a boolean is `is`, in words.
function truth(e, is) {
  if (e.call && Object.hasOwn(TRUTHS, e.call)) return `${term(e.args[0])} ${TRUTHS[e.call][is ? 0 : 1]} ${term(e.args[1])}`;
  if (e.call === "not") return truth(e.args[0], !is);
  if (e.op && isBool(e)) {
    if (!is) return `it's false that ${truth(e, true)}`;
    return `${grouped(e.left)} ${e.op === "||" ? "or" : "and"} ${grouped(e.right)}`;
  }
  return `${term(e)} is ${is}`;
}

// The same, in brackets if it has an "and" or an "or" of its own.
const grouped = (e) => (e.op ? `(${truth(e, true)})` : truth(e, true));

const literal = (e) => (e.is?.t === "bool" ? e.is.v : null);

function equality(a, b) {
  if (literal(b) !== null) return truth(a, literal(b));
  if (literal(a) !== null) return truth(b, literal(a));
  if (isBool(b)) return `${term(a)} is true exactly when ${truth(b, true)}`;
  if (isBool(a)) return `${term(b)} is true exactly when ${truth(a, true)}`;
  return `${term(a)} equals ${term(b)}`;
}

function claim(e) {
  // A claim that joins others goes in brackets inside another.
  const inner = (x) => (["→", "↔", "⊎", "∨₁", "×"].includes(x.op) ? `(${claim(x)})` : claim(x));
  if (e.is?.t === "prop") return e.is.v ? "`⊤` holds, which it always does" : "`⊥` holds, which it never does";
  if (e.call === "¬") return `it's false that ${inner(e.args[0])}`;
  const { left: a, right: b } = e;
  switch (e.op) {
    case "→": {
      // `a → b → c` asks for both.
      let asks = inner(a);
      let then = b;
      for (; then.op === "→"; then = then.right) asks += ` and ${inner(then.left)}`;
      return `if ${asks}, then ${inner(then)}`;
    }
    case "↔": return `${inner(a)} exactly when ${inner(b)}`;
    case "⊎": case "∨₁": return `${inner(a)} or ${inner(b)}`;
    case "×": return `${inner(a)} and ${inner(b)}`;
    case "≡": return equality(a, b);
    case "≢":
      if (literal(b) !== null) return truth(a, !literal(b));
      if (literal(a) !== null) return truth(b, !literal(a));
      return `${term(a)} differs from ${term(b)}`;
    case "≤": return `${term(a)} is at most ${term(b)}`;
    case "<": return `${term(a)} is less than ${term(b)}`;
    default:
  }
  const text = `\`${showExpr(e)}\``;
  return e.name !== undefined || e.own !== undefined ? `${text} holds` : text;
}

const deeper = (c) => ("([{".includes(c) ? 1 : ")]}".includes(c) ? -1 : 0);

// The offset of the bracket that closes the one at the start, or -1.
function closing(text) {
  let depth = 0;
  for (let at = 0; at < text.length; at += 1) {
    depth += deeper(text[at]);
    if (depth === 0) return at;
  }
  return -1;
}

const isWhole = (text) => text.startsWith("(") && closing(text) === text.length - 1;

// `(x y : T) (z : U) ×` or `→` at the start: each group's names and type, whether
// it means "for some", and what follows.
function binder(text) {
  const groups = [];
  let rest = text;
  while (rest.startsWith("(")) {
    const end = closing(rest);
    const colon = rest.slice(1, Math.max(end, 1)).indexOf(" : ");
    if (end === -1 || colon === -1) return null;
    const names = trim(rest.slice(1, colon + 1));
    if (!names || !names.split(" ").every((n) => isPlainName(n) || n === "_")) return null;
    groups.push([names, trim(rest.slice(colon + 4, end))]);
    rest = trim(rest.slice(end + 1));
  }
  const isSome = rest.startsWith("× ");
  if (!groups.length || !(isSome || rest.startsWith("→ "))) return null;
  return { groups, isSome, rest: trim(rest.slice(2)) };
}

// Splits at an operator outside brackets, before any binder, whose scope runs to
// the end. `×` and `→` group to the right, so this takes the first one.
function split(text, sign) {
  let depth = 0;
  for (let at = 0; at < text.length; at += 1) {
    if (depth === 0 && (at === 0 || text[at - 1] === " ")) {
      const rest = text.slice(at);
      if (text[at] === "λ" || rest.startsWith("let ") || (text[at] === "(" && binder(rest))) return null;
      if (rest.startsWith(`${sign} `)) return at > 0 ? [trim(text.slice(0, at)), trim(rest.slice(sign.length + 1))] : null;
    }
    depth += deeper(text[at]);
  }
  return null;
}

// The cases of `elim t [ p ↦ c | .. ]`.
function casesOf(text) {
  if (!text.startsWith("elim ")) return null;
  const rest = text.slice(5);
  const open = rest.indexOf(" [ ");
  if (open === -1 || /[[↦]/.test(rest.slice(0, open)) || !rest.endsWith(" ]")) return null;
  const at = closing(rest.slice(open + 1));
  if (at === -1 || at + open + 2 !== rest.length || rest.length < open + 5) return null;
  const parts = [""];
  let depth = 0;
  for (const c of rest.slice(open + 3, -2)) {
    depth += deeper(c);
    if (c === "|" && depth === 0) parts.push("");
    else parts[parts.length - 1] += c;
  }
  const cases = parts.map((p) => {
    const arrow = p.indexOf("↦");
    return arrow === -1 ? null : [trim(p.slice(0, arrow)), trim(p.slice(arrow + 1))];
  });
  return cases.includes(null) ? null : { on: trim(rest.slice(0, open)), cases };
}

const RELATIONS = [["≡", "equals"], ["≢", "differs from"], ["≤", "is at most"], ["<", "is less than"]];

// A claim in words. A part that this can't read stays as it is written.
function wordsOf(text, specs, depth) {
  if (depth > MAX_DEPTH) return `\`${text}\``;
  if (isWhole(text)) return wordsOf(trim(text.slice(1, -1)), specs, depth + 1);
  const read = parse(text);
  // Cases read better from the text, one at a time.
  if (read && !hasCases(read)) {
    const whole = citesOwn(read) && specs ? expand(specs, read) : null;
    return claim(tidy(whole && !hasCases(whole) ? whole : read));
  }
  const bound = binder(text);
  if (bound) {
    const groups = bound.groups.map(([names, ty]) => `${names.split(" ").join(", ")} in \`${ty}\``);
    return `for ${bound.isSome ? "some" : "every"} ${groups.join(" and ")}, ${wordsOf(bound.rest, specs, depth + 1)}`;
  }
  const cases = casesOf(text);
  if (cases) return cases.cases.map(([p, says]) => `if ${cases.on} is \`${p}\`, ${wordsOf(says, specs, depth + 1)}`).join("; ");
  const part = (t) => {
    const says = wordsOf(t, specs, depth + 1);
    return ["→", "↔", "⊎", "×"].some((s) => split(t, s)) ? `(${says})` : says;
  };
  const arrow = split(text, "→");
  if (arrow) {
    let asks = part(arrow[0]);
    let then = arrow[1];
    for (let more = split(then, "→"); more; more = split(then, "→")) {
      asks += ` and ${part(more[0])}`;
      [, then] = more;
    }
    return `if ${asks}, then ${part(then)}`;
  }
  for (const [sign, joined] of [["↔", "exactly when"], ["⊎", "or"], ["×", "and"]]) {
    const both = split(text, sign);
    if (both) return `${part(both[0])} ${joined} ${part(both[1])}`;
  }
  for (const [sign, joined] of RELATIONS) {
    const both = split(text, sign);
    // `a ≡ b ≡ c` isn't a claim.
    if (both && both.every((t) => RELATIONS.every(([s]) => !split(t, s)))) {
      const side = (t) => {
        const value = parse(t);
        return value ? term(tidy(value)) : `\`${t}\``;
      };
      return `${side(both[0])} ${joined} ${side(both[1])}`;
    }
  }
  return `\`${text}\``;
}

// The parts of a clause that `×` joins, each on its own.
function partsOf(text) {
  const out = [];
  const queue = [trim(text)];
  while (queue.length) {
    const part = queue.pop();
    if (isWhole(part)) {
      queue.push(trim(part.slice(1, -1)));
      continue;
    }
    const both = ["→", "↔", "⊎"].every((s) => !split(part, s)) ? split(part, "×") : null;
    if (both) queue.push(both[1], both[0]);
    else out.push(part);
  }
  return out;
}

const namesIn = (text) => (text.match(/[\p{Alphabetic}\p{N}\p{ID_Continue}_.'-]+/gu) ?? [])
  .map((w) => w.replace(/^[.-]+|[.-]+$/g, ""))
  .filter((w) => /^[\p{Alphabetic}_]/u.test(w));

// On `i32` and the like, a contract is about whole numbers below 0 too.
const hasType = (decl, types) => types.some((t) => findWord(` ${decl.params} ${decl.returnType ?? ""} `, t) !== -1);
const isSigned = (decl) => hasType(decl, ["i8", "i16", "i32", "i64", "i128", "isize"]);
const isNatural = (decl) => hasType(decl, ["u8", "u16", "u32", "u64", "u128", "usize"]);
const SIGNED = "On numbers that can't be negative, `-` stops at 0: `3 - 5` is 0.";
const SUB = "`-` stops at 0: `3 - 5` is 0.";
const DIV = "`a / 0` is 0, and `a % 0` is `a`.";

// The names that `ghost { from Rattle.my_crate.specs.Text use good as fine }`
// brings into a file, as `fine -> specs.Text.good`.
function importsOf(clean, home) {
  const folder = home.replace(/\/+$/, "").split("/").pop().replaceAll("-", "_");
  const out = new Map();
  for (const block of clean.split("ghost {").slice(1)) {
    const list = normalizeWs(block.split("}")[0]);
    for (const part of ` ${list}`.split(" from ").slice(1)) {
      const use = part.indexOf(" use ");
      const from = part.slice(0, use);
      const cut = from.indexOf(".specs", 7);
      if (use === -1 || !from.startsWith("Rattle.") || cut === -1) continue;
      // Another crate's specs can have a module of the same name.
      if (!from.slice(7, cut).includes(folder)) continue;
      for (const item of part.slice(use + 5).split(",").map(trim).filter(Boolean)) {
        const as = item.indexOf(" as ");
        const [old, name] = as === -1 ? [item, item] : [trim(item.slice(0, as)), trim(item.slice(as + 4))];
        out.set(name, `specs${from.slice(cut + 6)}.${old}`);
      }
    }
  }
  return out;
}

function citedBy(decl, home, imports, specs) {
  const params = splitTopLevelCommas(decl.params).filter((p) => p.includes(":"))
    .map((p) => trim(trim(p.slice(0, p.indexOf(":"))).replace(/^(mut )+/, "")));
  const out = [];
  for (const name of decl.clauses.flatMap((c) => namesIn(c.body))) {
    if (out.length === 12) break;
    if (out.some((c) => c.name === name)) continue;
    const found = specs && !params.includes(name) ? textOf(specs, imports.get(name) ?? name) : null;
    const dot = name.lastIndexOf(".");
    const of = name.slice(0, dot);
    const when = { new: "after", old: "before" }[name.slice(dot + 1)];
    if (found) out.push({ name, means: found.text, place: `${home}${found.file}:${found.line}` });
    else if (name.startsWith("specs.")) out.push({ name, means: "not found in this crate's specs", place: null });
    else if (name.startsWith("types.")) {
      const value = specs?.constants.get(name.slice(6));
      if (value) out.push({ name, means: String(value.v), place: null });
    } else if (dot !== -1 && when && (of === "self" || params.includes(of))) {
      out.push({ name, means: `${of} ${when} the call`, place: null });
    }
  }
  return out;
}

// What each public contract in these files says.
export function says(filesMap) {
  const contracts = [];
  const all = readSpecs(filesMap);
  for (const file of Object.keys(filesMap).filter((f) => f.endsWith(".rt")).sort()) {
    const chars = Array.from(cleanRt(withMacros(filesMap[file])));
    const clean = chars.join("");
    const odd = /ghost m(in|ax)[ :]/.test(clean);
    const locate = lineIndex(chars);
    const home = crateOf(file);
    const specs = all.get(home);
    const imports = importsOf(clean, home);
    for (const decl of parseFnsAsWritten(chars)) {
      if (!(decl.isPub || decl.name === "main") || !decl.clauses.length) continue;
      const has = (signs) => decl.clauses.some((c) => c.body.split(" ").some((w) => signs.includes(w)));
      contracts.push({
        name: decl.name,
        file,
        line: locate(decl.offset)[0],
        last: locate(decl.headerEnd)[0],
        clauses: decl.clauses.map(({ keyword, body }) => ({
          keyword,
          text: body,
          words: odd || Array.from(body).length > MAX_CLAUSE ? [`\`${body}\``] : partsOf(body).map((p) => wordsOf(p, specs, 0)),
        })),
        cited: citedBy(decl, home, imports, specs),
        notes: [...(has(["-"]) && (isNatural(decl) || !isSigned(decl)) ? [isSigned(decl) ? SIGNED : SUB] : []), ...(has(["/", "%"]) ? [DIV] : [])],
      });
    }
  }
  return { contracts };
}

const ROLES = {
  requires: "Asks that", ensures: "Promises that", panics_only_if: "May panic only if", total_if: "Is sure to return if",
};

// Everything but the function's name and place, a line for each thing.
export function linesOf(contract) {
  return [
    ...contract.clauses.flatMap((c) => c.words.map((w) => `${ROLES[c.keyword] ?? "Says that"} ${w}.`)),
    ...contract.cited.map((c) => `\`${c.name}\`: ${c.means}${c.place ? ` (${c.place})` : ""}`),
    ...contract.notes,
  ];
}
