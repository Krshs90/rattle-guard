// What a crate's `specs/` define, so that a contract that cites a definition can
// be read as if it were written out. The same code as `src/specs.rs`.
import { cleanAntt, cleanRt, findClauses, findWord, isSpace, isTotalFile, neverPanics, normalizeWs, splitLines, trim, trivialDefinitions } from "./engine.js";
import { isFunction, isPlainName, namesIn, num, parsePatterns, parseWords, patternBinds, sizeOf, words } from "./eval.js";

const MAX_SIZE = 400;
const MAX_DEPTH = 24;

// What can stand before the name of a definition.
const MODIFIERS = ["pub", "abbrev", "unfoldable", "opaque"];
// About how much of a definition's text to keep, in characters.
const MAX_TEXT = 400;

// Modules whose operators and functions mean what `eval.js` takes them to mean.
const USUAL = new Set([
  "Prim.Native.Nat", "RattleGenerated.Prelude", "RattleSpecs.ThisTarget", "native.Bool", "native.List", "native.Nat",
  "std.Bool", "std.List", "std.Logic", "std.Nat", "std.Option", "std.Path",
]);

// The folder of the crate that a file belongs to, and the path in its folder.
function splitAt(path, folder) {
  const inner = path.lastIndexOf(`/${folder}`);
  const at = inner !== -1 ? inner + 1 : path.startsWith(folder) ? 0 : -1;
  return at === -1 ? null : [path.slice(0, at), path.slice(at + folder.length)];
}

export const crateOf = (path) => splitAt(path, path.endsWith(".rt") ? "src/" : "specs/")?.[0] ?? "";

// The definitions of each crate in these files, by the crate's folder.
export function readSpecs(filesMap) {
  const out = new Map();
  const roots = new Map();
  const of = (home) => {
    if (!out.has(home)) out.set(home, { modules: new Map(), constants: new Map() });
    return out.get(home);
  };
  for (const [path, raw] of Object.entries(filesMap)) {
    if (path.endsWith(".antt")) {
      const at = splitAt(path.slice(0, -5), "specs/");
      if (!at) continue;
      const module = at[1].replaceAll("/", ".");
      const name = module === "Lib" ? "" : module;
      of(at[0]).modules.set(name, readModule(raw, name));
    } else {
      const at = splitAt(path, "src/");
      if (at?.[1] !== "lib.rt" && at?.[1] !== "main.rt") continue;
      roots.set(at[0], (roots.get(at[0]) ?? 0) + 1);
      const specs = of(at[0]);
      specs.constants = readConstants(raw);
      // With two roots, a file could be part of either.
      const isFirst = roots.get(at[0]) === 1;
      specs.isTotal = isTotalFile(raw) && (isFirst || specs.isTotal);
      specs.neverPanics = neverPanics(raw) && (isFirst || specs.neverPanics);
    }
  }
  // With both a `lib.rt` and a `main.rt`, `types` could be either's.
  for (const [home, count] of roots) if (count > 1) of(home).constants.clear();
  const [passed, inClauses] = trivialUses(filesMap);
  for (const specs of out.values()) Object.assign(specs, { passed, inClauses });
  return out;
}

// The definitions that are always true, that no clause cites, and that specs only
// hand to another definition, as `default` in `Reads run default`. In a clause,
// even one that is handed on can empty it, as in `Own anything io.log`. The second
// has those that a clause names.
function trivialUses(filesMap) {
  const isSpec = (path) => path.endsWith(".antt") && splitAt(path, "specs/") !== null;
  const names = new Set();
  for (const [path, raw] of Object.entries(filesMap)) {
    if (!isSpec(path) || !(raw.includes("⊤") || raw.includes("Unit"))) continue;
    for (const [, name] of trivialDefinitions(splitLines(cleanAntt(raw).join("")))) names.add(name);
  }
  const claimed = new Set();
  const passed = new Set();
  const inClauses = new Set();
  if (!names.size) return [passed, inClauses];
  for (const [path, raw] of Object.entries(filesMap)) {
    const isCode = path.endsWith(".rt");
    if (!(isCode || isSpec(path)) || ![...names].some((n) => raw.includes(n))) continue;
    for (const text of claimTexts(raw, isCode)) {
      const all = normalizeWs(text.replace(/[(){}[\],;]/g, " $& ")).split(" ");
      all.forEach((word, i) => {
        const last = word.split(/[.-]/).at(-1);
        const name = names.has(word) ? word : names.has(last) ? last : null;
        if (name === null) return;
        let k = i - 1;
        while (k >= 0 && all[k] === "(") k -= 1;
        const isClaim = k < 0 || all[k].endsWith(".") || all[k] === "in" || /^[×⊎→↔↦∧∨¬=:,;{[|]+$/.test(all[k]);
        (isCode || isClaim ? claimed : passed).add(name);
        if (isCode) inClauses.add(name);
      });
    }
  }
  for (const name of claimed) passed.delete(name);
  return [passed, inClauses];
}

// The clauses of a Rattle file, or the types and bodies of a spec's definitions.
function claimTexts(raw, isCode) {
  if (isCode) return findClauses(cleanRt(raw)).map((c) => c.body);
  const blocks = [];
  for (const line of splitLines(cleanAntt(raw).join(""))) {
    if (blocks.length && isSpace(line[0])) blocks[blocks.length - 1] += ` ${line}`;
    else blocks.push(line);
  }
  return blocks.map((block) => {
    const starts = [block.indexOf(" : "), block.indexOf(" = ")].filter((at) => at !== -1);
    return starts.length ? block.slice(Math.min(...starts) + 3) : "";
  });
}

export const isInAClause = (specs, name) => Boolean(specs.inClauses?.has(name));
export const isOnlyPassed = (specs, name) => Boolean(specs.passed?.has(name));

// The whole numbers that a crate's root names, as in `const LIMIT: u8 = 10;`.
function readConstants(raw) {
  const out = new Map();
  let depth = 0;
  for (const part of cleanRt(raw).join("").match(/[^;{}]*[;{}]|[^;{}]+$/g) ?? []) {
    const at = findWord(part, "const");
    const text = at === -1 ? "" : normalizeWs(part.slice(at + 5));
    const colon = text.indexOf(":");
    if (colon !== -1) {
      const name = trim(text.slice(0, colon));
      const rest = text.slice(colon + 1);
      const eq = rest.indexOf("=");
      const isNumber = eq !== -1 && /^(u8|u16|u32|u64|u128|usize)$/.test(trim(rest.slice(0, eq)));
      const value = trim(rest.slice(eq + 1));
      const digits = value.endsWith(";") ? trim(value.slice(0, -1)).replaceAll("_", "") : "";
      const found = depth === 0 && isNumber && /^[0-9]+$/.test(digits) ? num(BigInt(digits)) : null;
      // A second one of that name, wherever it is, leaves it unclear.
      out.set(name, out.has(name) ? null : found);
    }
    const last = part.at(-1);
    depth += last === "{" ? 1 : last === "}" ? -1 : 0;
  }
  return new Map([...out].filter(([, value]) => value));
}

// Names that a file may well use for something of its own. Then only what cites
// them there is left alone.
const COMMON = ["Some", "length", "take", "drop", "none", "some"];
const isUsual = (name) => (isFunction(name) && !COMMON.includes(name)) || name.includes("◌");
const EMPTY = () => ({ definitions: new Map(), imports: new Map() });

// Reads one file, or gives an empty module if it might change what a usual name
// or operator means.
function readModule(raw, module) {
  const blocks = [];
  const lines = [];
  splitLines(cleanAntt(raw).join("")).forEach((line, i) => {
    if (!trim(line)) return;
    if (!isSpace(line[0]) || !blocks.length) {
      blocks.push([]);
      lines.push({ line: i + 1, text: "" });
    }
    blocks.at(-1).push(...words(line));
    const last = lines.at(-1);
    for (const word of normalizeWs(line).split(" ")) {
      if (last.text.endsWith("…") || (!last.text && MODIFIERS.includes(word))) continue;
      last.text += (last.text ? " " : "") ;
      last.text += [...last.text].length < MAX_TEXT ? word : "…";
    }
  });
  return { ...readBlocks(blocks, module), texts: readTexts(lines) };
}

// Each definition as it is written: its equations, or without one, its type.
function readTexts(lines) {
  const texts = new Map();
  for (const { line, text } of lines) {
    const parts = text.split(" ").filter((w) => w !== "data" && w !== "record");
    const name = parts[0] ?? "";
    const isLong = text.includes("= ");
    let isEquation = false;
    for (const word of parts.slice(1)) {
      if (word === ":" && !isLong) break;
      if (word === "=") isEquation = true;
    }
    const known = texts.get(name);
    if (!known || !known.text || (isEquation && !known.isEquations)) texts.set(name, { line, text, isEquations: isEquation });
    else if (isEquation && [...known.text].length < MAX_TEXT) known.text += `; ${text}`;
    else if (isEquation && !known.text.endsWith("…")) known.text += "; …";
  }
  return texts;
}

function readBlocks(blocks, module) {
  const out = EMPTY();
  for (let block of blocks) {
    const start = block.findIndex((w) => !MODIFIERS.includes(w));
    if (start === -1) continue;
    block = block.slice(start);
    const [first] = block;
    if (first === "from") {
      if (!readImport(block, module, out)) return EMPTY();
      continue;
    }
    if (["infix", "infixl", "infixr", "open", "module", "instance"].includes(first)) return EMPTY();
    if (["mod", "use", "data", "record", "axiom", "deriving"].includes(first)) continue;
    // The rest of a file that starts a line like that can't be trusted.
    if (first === ":" || first === "=" || isUsual(first)) return EMPTY();
    let depth = 0;
    const sign = block.findIndex((w) => {
      depth += w === "(" ? 1 : w === ")" ? -1 : 0;
      return depth === 0 && (w === ":" || w === "=");
    });
    if (!out.definitions.has(first)) out.definitions.set(first, { equations: [], isSimple: false });
    const definition = out.definitions.get(first);
    if (sign === -1) definition.equations.push(null);
    else if (block[sign] === ":") definition.isSimple = isSimpleType([...block.slice(1, sign), ...block.slice(sign + 1)]);
    else {
      const patterns = parsePatterns(block.slice(1, sign));
      const body = patterns && parseWords(block.slice(sign + 1));
      definition.equations.push(body && { patterns, body });
    }
  }
  return out;
}

// `from M use a, b`. False if it brings in another meaning for a usual name.
function readImport(block, here, out) {
  const from = block[1];
  if (from === undefined || block[2] !== "use") return false;
  const names = block.slice(3).join(" ").split(",").map(trim).filter(Boolean);
  const renamed = (name) => {
    const at = name.indexOf(" as ");
    return at === -1 ? null : [trim(name.slice(0, at)), trim(name.slice(at + 4))];
  };
  if (USUAL.has(from)) return !names.some((n) => renamed(n) && isUsual(renamed(n)[1]));
  if (names.some((n) => n === "*" || n.split(" ").some(isUsual))) return false;
  // `Rattle.json.specs.Text` is `Text` of these specs, if it is there. A short
  // name is a child of this file, and `find` sees if there is one.
  const cut = from.indexOf(".specs");
  const home = from.slice(0, cut);
  const rest = from.slice(cut + 6);
  let module = here ? `${here}.${from}` : from;
  if (cut !== -1 && home.startsWith("Rattle.") && home.split(".").length === 2) {
    if (rest !== "" && !rest.startsWith(".")) return true;
    module = rest.slice(1);
  }
  for (const name of names) {
    const [old, next] = renamed(name) ?? [name, name];
    out.imports.set(next, [module, old]);
  }
  return true;
}

// Whether a signature has only ℕ, Bool and claims, as `(x y : ℕ) → Bool → Type 0`.
function isSimpleType(list) {
  let inNames = false;
  for (const word of list) {
    if (word === "(") inNames = true;
    else if (word === ":") inNames = false;
    else if ([")", "→", "ℕ", "Bool", "Option", "List", "Type", "0"].includes(word)) {
      // `(ℕ → ℕ) → ..`: a function as an argument.
      if (inNames) return false;
    } else if (!inNames || !(isPlainName(word) || word === "_")) return false;
  }
  return true;
}

// Finds a name that is written in `module`, or in a contract if that is null.
function find(specs, name, module) {
  let home = module;
  if (module === null) {
    if (!name.startsWith("specs.")) return null;
    const path = name.slice(6);
    const dot = path.lastIndexOf(".");
    home = dot === -1 ? "" : path.slice(0, dot);
    name = path.slice(dot + 1);
  }
  for (let i = 0; i < MAX_DEPTH; i += 1) {
    const here = specs.modules.get(home);
    if (!here) return null;
    if (here.definitions.has(name)) return [home, here.definitions.get(name)];
    if (!here.imports.has(name)) return null;
    [home, name] = here.imports.get(name);
  }
  return null;
}

const fileOf = (module) => (module ? `specs/${module.replaceAll(".", "/")}.antt` : "specs/Lib.antt");

// The text of a definition that a contract cites, such as `specs.larger`, with
// its file in the crate and its line, or null.
export function textOf(specs, name) {
  if (!name.startsWith("specs.")) return null;
  const path = name.slice(6);
  const dot = path.lastIndexOf(".");
  let home = dot === -1 ? "" : path.slice(0, dot);
  let own = path.slice(dot + 1);
  for (let i = 0; i < MAX_DEPTH; i += 1) {
    const here = specs.modules.get(home);
    if (!here) return null;
    if (here.texts.has(own)) return { file: fileOf(home), ...here.texts.get(own) };
    if (!here.imports.has(own)) return null;
    [home, own] = here.imports.get(own);
  }
  return null;
}

// Whether a file of the specs gives a usual name a meaning of its own.
function hasOwn(specs, module, name) {
  const here = specs.modules.get(module);
  return Boolean(here && (here.definitions.has(name) || here.imports.has(name)));
}

// Whether a claim uses a name that a pattern gives.
function mentions(e, pattern) {
  if (e.name !== undefined) return patternBinds(pattern, e.name);
  if (e.elim) return mentions(e.elim, pattern) || e.cases.some(([, body]) => mentions(body, pattern));
  if (e.args) return e.args.some((a) => mentions(a, pattern));
  return Boolean(e.op) && (mentions(e.left, pattern) || mentions(e.right, pattern));
}

// The most definitions that one claim can need.
const MAX_RULES = 32;

// Collects a definition with cases, and those that it needs, so that they can
// call each other. Gives its place in `rules`, or null.
function addRule(specs, rules, places, home, cited, { equations, isSimple }, arity) {
  if (!isSimple || !equations.length || !equations.every((q) => q && q.patterns.length === arity)) return null;
  const name = cited.slice(cited.lastIndexOf(".") + 1);
  const key = `${home} ${name}`;
  if (places.has(key)) return places.get(key);
  const at = rules.length;
  if (at === MAX_RULES) return null;
  places.set(key, at);
  rules.push(null);
  const bodyOf = (e, names) => {
    const all = (list) => {
      const out = [];
      for (const item of list) {
        const value = bodyOf(item, names);
        if (!value) return null;
        out.push(value);
      }
      return out;
    };
    if (e.is) return e;
    if (e.elim) {
      const of = bodyOf(e.elim, names);
      const cases = [];
      for (const [pattern, body] of of ? e.cases : []) {
        const says = bodyOf(body, [...names, ...namesIn(pattern)]);
        if (!says) return null;
        cases.push([pattern, says]);
      }
      return of && { elim: of, cases };
    }
    if (e.call && hasOwn(specs, home, e.call)) return null;
    if (e.call || e.op) {
      const args = all(e.op ? [e.left, e.right] : e.args);
      if (!args) return null;
      return e.op ? { op: e.op, left: args[0], right: args[1] } : { call: e.call, args };
    }
    if (e.name !== undefined && names.includes(e.name)) return e;
    if (e.name === "zero") return { is: num(0n) };
    const args = all(e.args ?? []);
    const own = e.name ?? e.own;
    if (!args || names.includes(own)) return null;
    const found = find(specs, own, home);
    const place = found && addRule(specs, rules, places, found[0], own, found[1], args.length);
    return place === null ? null : { at: place, args };
  };
  const out = [];
  for (const { patterns, body } of equations) {
    const says = bodyOf(body, patterns.flatMap(namesIn));
    if (!says) return null;
    out.push({ patterns, body: says });
  }
  rules[at] = out;
  return at;
}

// Writes out the definitions and constants that a claim cites, or gives null.
export function expand(specs, expr) {
  let left = MAX_SIZE;
  const spend = (n) => {
    if (left < n) return false;
    left -= n;
    return true;
  };
  const writeOut = (e, module, known, depth) => {
    if (!spend(1)) return null;
    const all = (list) => {
      const out = [];
      for (const item of list) {
        const value = writeOut(item, module, known, depth);
        if (!value) return null;
        out.push(value);
      }
      return out;
    };
    if (e.is) return e;
    if (e.elim) {
      const of = writeOut(e.elim, module, known, depth);
      if (!of) return null;
      const cases = [];
      for (const [pattern, body] of e.cases) {
        // What the case names hides what had that name. A value that is written
        // out could then mean another thing.
        const inner = new Map([...known].filter(([name]) => !patternBinds(pattern, name)));
        if (module !== null && [...inner.values()].some((value) => mentions(value, pattern))) return null;
        for (const name of namesIn(pattern)) inner.set(name, { name });
        const says = writeOut(body, module, inner, depth);
        if (!says) return null;
        cases.push([pattern, says]);
      }
      return { elim: of, cases };
    }
    if (e.call && module !== null && hasOwn(specs, module, e.call)) return null;
    if (e.call) {
      const args = all(e.args);
      return args && { call: e.call, args };
    }
    if (e.op) {
      const both = all([e.left, e.right]);
      return both && { op: e.op, left: both[0], right: both[1] };
    }
    const name = e.name ?? e.own;
    if (known.has(name)) {
      if (e.own !== undefined) return null;
      const value = known.get(name);
      return spend(sizeOf(value)) ? value : null;
    }
    // A contract's plain names are its parameters.
    if (e.name !== undefined && module === null) return e;
    if (depth === MAX_DEPTH) return null;
    const given = e.args ?? [];
    if (module === null && name.startsWith("types.")) {
      const value = specs.constants.get(name.slice(6));
      return value && !given.length ? { is: value } : null;
    }
    if (module !== null && name === "zero" && !given.length) return { is: num(0n) };
    const args = all(given);
    const found = args && find(specs, name, module);
    if (!found) return null;
    const [home, definition] = found;
    if (!definition.isSimple) return null;
    const [first] = definition.equations;
    if (definition.equations.length !== 1 || !first || first.patterns.length !== args.length
      || !first.patterns.every((p) => p.any || p.name !== undefined)) {
      const rules = [];
      const at = addRule(specs, rules, new Map(), home, name, definition, args.length);
      return at === null || rules.includes(null) ? null : { cites: name, rules, at, args };
    }
    const inner = new Map(first.patterns.map((p, i) => [p.name ?? "_", args[i]]));
    return writeOut(first.body, home, inner, depth + 1);
  };
  return writeOut(expr, null, new Map(), 0);
}

// The definition that makes a clause always true, such as `specs.IsSafe` where
// `IsSafe _ = ⊤`, or null.
export function alwaysTrue(specs, clause) {
  const expr = parseWords(words(clause));
  if (!expr) return null;
  let because = null;
  const isTrue = (e, module, depth) => {
    if (e.is) return e.is.t === "prop" && e.is.v;
    if (e.op === "×") return isTrue(e.left, module, depth) && isTrue(e.right, module, depth);
    if (e.op === "⊎" || e.op === "∨₁") return isTrue(e.left, module, depth) || isTrue(e.right, module, depth);
    if (e.op === "→") return isTrue(e.right, module, depth);
    if (e.op || e.call || e.elim) return false;
    const name = e.name ?? e.own;
    if (module !== null && e.name === "Unit") return true;
    if (depth === MAX_DEPTH) return false;
    const found = find(specs, name, module);
    if (!found) return false;
    const [home, { equations }] = found;
    const holds = equations.length > 0 && equations.every((q) =>
      // A parameter hides a definition of its name.
      q && !(q.body.name !== undefined && q.patterns.some((p) => patternBinds(p, q.body.name))) && isTrue(q.body, home, depth + 1));
    if (holds && module === null) because ??= name;
    return holds;
  };
  return isTrue(expr, null, 0) ? because : null;
}

// Whether a claim cites one of the crate's own definitions or constants.
export function citesOwn(expr) {
  if (expr.own !== undefined) return true;
  if (expr.elim) return citesOwn(expr.elim) || expr.cases.some(([, e]) => citesOwn(e));
  if (expr.args) return expr.args.some(citesOwn);
  return Boolean(expr.op) && (citesOwn(expr.left) || citesOwn(expr.right));
}
