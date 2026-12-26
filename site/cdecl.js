// Compares what an `extern "C"` block says of a function with what the project's
// own C files declare. The same code as `src/cdecl.rs`.
import { cleanRt, foreignBlocks, isIdentChar, isSpace, lineIndex, parseFns, splitLines, splitTopLevelCommas, trim } from "./engine.js";

// How a value is passed on x86-64 Linux: "nothing", "pointer", "number 4", "float 8",
// or "other" for a type that this doesn't know.
function textOf(kind) {
  if (kind === "nothing") return kind;
  if (kind === "pointer") return "a pointer";
  const [what, size] = kind.split(" ");
  return `a ${what} of ${size} byte${size === "1" ? "" : "s"}`;
}

const RATTLE = {
  "()": "nothing", "": "nothing",
  ...Object.fromEntries(["u8", "i8", "bool", "c_char", "c_schar", "c_uchar"].map((t) => [t, "number 1"])),
  ...Object.fromEntries(["u16", "i16", "c_short", "c_ushort"].map((t) => [t, "number 2"])),
  ...Object.fromEntries(["u32", "i32", "c_int", "c_uint"].map((t) => [t, "number 4"])),
  ...Object.fromEntries(["u64", "i64", "usize", "isize", "c_long", "c_ulong", "c_longlong", "c_ulonglong"].map((t) => [t, "number 8"])),
  f32: "float 4", c_float: "float 4", f64: "float 8", c_double: "float 8",
};

// `[T]`, and not `[T; 4]`.
function isSlice(type) {
  let depth = 0;
  for (const c of type) {
    if (c === "[") depth += 1;
    else if (c === "]") depth -= 1;
    else if (c === ";" && depth === 1) return false;
  }
  return type.startsWith("[");
}

// Rattle's type. A slice is a pointer and a length.
function kindsOf(text) {
  const type = trim(text);
  if (type.startsWith("&")) {
    let rest = trim(type.slice(1));
    if (rest.startsWith("'")) {
      let at = 1;
      while (at < rest.length && isIdentChar(rest[at])) at += 1;
      rest = trim(rest.slice(at));
    }
    rest = trim(rest.replace(/^mut /, ""));
    if (rest === "str" || isSlice(rest)) return ["pointer", "number 8"];
    return [rest.startsWith("dyn ") ? "other" : "pointer"];
  }
  if (type.startsWith("*const ") || type.startsWith("*mut ")) {
    return [type.includes("dyn ") || type.includes("[") || type.endsWith(" str") ? "other" : "pointer"];
  }
  const name = type.split("::").at(-1);
  return [Object.hasOwn(RATTLE, name) ? RATTLE[name] : "other"];
}

// Words that say nothing of how a value is passed.
const PLAIN = ["const", "volatile", "restrict", "__restrict", "extern", "inline", "register", "signed", "unsigned"];
const C = {
  void: "nothing", char: "number 1", int8_t: "number 1", uint8_t: "number 1", bool: "number 1", _Bool: "number 1",
  short: "number 2", int16_t: "number 2", uint16_t: "number 2", int: "number 4", int32_t: "number 4", uint32_t: "number 4",
  int64_t: "number 8", uint64_t: "number 8", size_t: "number 8", ssize_t: "number 8", ptrdiff_t: "number 8", intptr_t: "number 8",
  uintptr_t: "number 8", float: "float 4", double: "float 8",
};
const wordsOf = (text) => {
  const out = [];
  let word = "";
  for (const c of `${text} `) {
    if (!isSpace(c)) word += c;
    else if (word) {
      out.push(word);
      word = "";
    }
  }
  return out;
};

// C's type, from a declaration with or without a name, as in `const char *path`.
function cKind(text, isResult) {
  if (text.includes("*") || text.includes("[")) return "pointer";
  const all = wordsOf(text);
  const words = all.filter((w) => !PLAIN.includes(w));
  // A result has no name, so a second word may be a macro that changes it.
  const rest = words.slice(1).filter((w) => !["int", "long", "short", "char"].includes(w)).length;
  if (rest > (isResult ? 0 : 1)) return "other";
  if (Object.hasOwn(C, words[0] ?? "")) return C[words[0]];
  if (words[0] === "long" && !words.includes("double")) return "number 8";
  return all.some((w) => w === "signed" || w === "unsigned") ? "number 4" : "other";
}

// C without comments, strings and lines for the preprocessor.
function cleanC(raw) {
  const chars = Array.from(raw);
  let out = "";
  let isStart = true;
  for (let i = 0; i < chars.length;) {
    const c = chars[i];
    const next = chars[i + 1];
    let to = i;
    if (c === "/" && next === "/") {
      while (to < chars.length && chars[to] !== "\n") to += 1;
    } else if (c === "/" && next === "*") {
      to += 2;
      while (to < chars.length && !(chars[to] === "*" && chars[to + 1] === "/")) to += 1;
      to = Math.min(to + 2, chars.length);
    } else if (c === '"' || c === "'") {
      to += 1;
      while (to < chars.length && chars[to] !== c && chars[to] !== "\n") to += chars[to] === "\\" ? 2 : 1;
      to = Math.min(to + 1, chars.length);
    } else if (c === "#" && isStart) {
      while (to < chars.length && (chars[to] !== "\n" || chars[to - 1] === "\\")) to += 1;
    }
    if (to > i) {
      // The lines stay where they are.
      for (; i < to; i += 1) out += chars[i] === "\n" ? "\n" : " ";
      continue;
    }
    if (c === "\n") isStart = true;
    else if (!isSpace(c)) isStart = false;
    out += c;
    i += 1;
  }
  return out;
}

// Where each of these functions is declared in a C file, as [name, line, shape].
function declared(raw, names) {
  const chars = Array.from(cleanC(raw));
  const locate = lineIndex(chars);
  const text = (a, b) => chars.slice(a, b).join("");
  const out = [];
  let depth = 0;
  let from = 0;
  for (let i = 0; i < chars.length; i += 1) {
    const c = chars[i];
    if (c === "{") {
      // `extern "C" {`, whose string is blank by now.
      if (depth > 0 || trim(text(from, i)) !== "extern") depth += 1;
      from = i + 1;
    } else if (c === "}") {
      depth = Math.max(0, depth - 1);
      from = i + 1;
    } else if (c === ";") from = i + 1;
    else if (c === "(" && depth === 0) {
      let end = i;
      while (end > from && isSpace(chars[end - 1])) end -= 1;
      let start = end;
      while (start > from && isIdentChar(chars[start - 1])) start -= 1;
      const name = text(start, end);
      let open = 0;
      let to = i;
      for (; to < chars.length; to += 1) {
        if (chars[to] === "(") open += 1;
        else if (chars[to] === ")") open -= 1;
        if (open === 0) break;
      }
      if (names.has(name) && to < chars.length) {
        const given = text(i + 1, to);
        const before = text(from, start);
        const isOwn = wordsOf(before).some((w) => w === "static" || w === "typedef") || !trim(before) || /[=,]/.test(before);
        // `int f()` says nothing of what it takes, and `...` takes anything.
        if (!isOwn && !/[(.]/.test(given) && trim(given)) {
          const takes = given.split(",").map((p) => cKind(p, false));
          out.push([name, locate(start)[0], { takes: takes.length === 1 && takes[0] === "nothing" ? [] : takes, gives: cKind(before, true) }]);
        }
      }
      i = to;
    }
  }
  return out;
}

// How the two differ, if they surely do.
function differ(rt, c) {
  if (rt.takes.length !== c.takes.length) {
    // A type that isn't known could be passed as two.
    return rt.takes.includes("other") || c.takes.includes("other") ? null
      : `takes ${c.takes.length} value(s) there, and ${rt.takes.length} here`;
  }
  const apart = (a, b) => a !== b && a !== "other" && b !== "other";
  const at = rt.takes.findIndex((kind, i) => apart(kind, c.takes[i]));
  if (at !== -1) return `takes ${textOf(c.takes[at])} there as value ${at + 1}, and ${textOf(rt.takes[at])} here`;
  return apart(rt.gives, c.gives) ? `gives ${textOf(c.gives)} there, and ${textOf(rt.gives)} here` : null;
}

// The functions that the `extern "C"` blocks of a file declare.
function imports(file, raw) {
  const chars = Array.from(cleanRt(raw));
  if (!chars.join("").includes("extern")) return [];
  const rawChars = Array.from(raw);
  // The others don't lead to C.
  const blocks = foreignBlocks(chars, raw).filter(([start]) => /("C"|extern)\s*$/.test(rawChars.slice(Math.max(0, start - 30), start).join("")));
  const locate = lineIndex(chars);
  const lines = splitLines(raw);
  return parseFns(chars).filter((d) => blocks.some(([a, b]) => a < d.offset && d.offset < b)).map((decl) => {
    const line = locate(decl.offset)[0];
    let linked;
    // `#[link_name = "real"]` stands on a line above it.
    for (let i = line - 2; i >= 0 && linked === undefined; i -= 1) {
      const text = trim(lines[i]);
      if (!text.startsWith("#[") && !text.startsWith("//")) break;
      if (text.startsWith("#[link_name")) linked = text.split('"')[1];
    }
    const takes = splitTopLevelCommas(decl.params).filter((p) => p.includes(":")).flatMap((p) => kindsOf(p.slice(p.indexOf(":") + 1)));
    const gives = kindsOf(decl.returnType ?? "()");
    return { file, line, name: decl.name, linked: linked ?? decl.name, shape: { takes, gives: gives.length === 1 ? gives[0] : "other" } };
  });
}

const MAX_FILES = 2000;
const MAX_BYTES = 2 ** 20;

// Compares every import with the C files. One of several declarations is enough.
export function checkC(rattle, cFiles) {
  if (!cFiles.length) return [];
  const all = rattle.flatMap(([file, raw]) => imports(file, raw));
  const names = new Set(all.map((i) => i.linked));
  if (!names.size) return [];
  const known = new Map();
  for (const [file, raw] of cFiles.slice(0, MAX_FILES)) {
    if (new TextEncoder().encode(raw).length > MAX_BYTES) continue;
    for (const [name, line, shape] of declared(raw, names)) known.set(name, [...(known.get(name) ?? []), [file, line, shape]]);
  }
  const out = [];
  for (const { file, line, name, linked, shape } of all) {
    const found = known.get(linked) ?? [];
    const apart = found.map(([at, n, s]) => [at, n, differ(shape, s)]).filter(([, , why]) => why);
    if (!apart.length || apart.length !== found.length) continue;
    const [at, n, why] = apart[0];
    out.push({ file, line, message: `Foreign function \`${name}\` ${why}, going by its declaration at ${at}:${n}. It links all the same, and the proof assumes what this block says.` });
  }
  return out;
}
