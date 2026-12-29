// Code that a macro of the same file writes, in place of each use and on the same
// lines, so that everything else reads it as if someone had typed it. A macro that
// this can't follow is left as it is. The same code as `src/macros.rs`.

const MOST = 200_000;
const DEEPEST = 8;
const NESTED = 32;
const WORK = 5_000_000;
const CLAUSES = ["ensures", "requires", "spec", "always", "limited_to", "total"];
const isNameChar = (c) => c !== undefined && /[\p{Alphabetic}\p{N}\p{ID_Continue}_]/u.test(c);
const isDigit = (c) => c >= "0" && c <= "9";
const isBlank = (c) => /[\p{White_Space}]/u.test(c);
const CLOSE = { __proto__: null, "(": ")", "[": "]", "{": "}" };
const CLOSERS = [")", "]", "}"];

const startsName = (t) => isNameChar([...t.text][0]) && !isDigit(t.text[0]);
const isLiteral = ({ text }) => isDigit(text[0]) || text[0] === '"' || text === "true" || text === "false"
  || (text[0] === "'" && text.length > 1 && text.endsWith("'"))
  || ("rbc".includes(text[0]) && /["#']$/.test(text));

// The end of a string or character that starts here, or null.
function endOfText(chars, at) {
  let i = at;
  while (["b", "r", "c"].includes(chars[i]) && i < at + 2) i += 1;
  const isRaw = chars.slice(at, i).includes("r");
  let hashes = 0;
  while (isRaw && chars[i + hashes] === "#") hashes += 1;
  if (chars[i + hashes] === '"') {
    i += hashes + 1;
    while (i < chars.length) {
      if (!isRaw && chars[i] === "\\") {
        i += 2;
        continue;
      }
      if (chars[i] === '"' && chars.slice(i + 1, i + 1 + hashes).filter((c) => c === "#").length === hashes) return i + 1 + hashes;
      i += 1;
    }
    return null;
  }
  if (chars[i] === "'" && !isRaw) {
    if (chars[i + 1] === "\\") {
      const to = chars.slice(i + 3, i + 15).indexOf("'");
      return to === -1 ? null : i + 4 + to;
    }
    return chars[i + 2] === "'" ? i + 3 : null;
  }
  return null;
}

function tokensOf(chars) {
  const out = [];
  let i = 0;
  let line = 1;
  let gap = false;
  const push = (start, end, text = chars.slice(start, end).join("")) => out.push({ text, gap, line, start, end });
  while (i < chars.length) {
    const c = chars[i];
    const start = i;
    if (isBlank(c)) {
      if (c === "\n") line += 1;
      i += 1;
      gap = true;
      continue;
    }
    // `--` starts a comment in a clause, and is nothing in code.
    const isNote = c === "-" && chars[i + 1] === "-" && (chars[i + 2] === undefined || isBlank(chars[i + 2]));
    if (isNote || (c === "/" && chars[i + 1] === "/")) {
      i = chars.indexOf("\n", i);
      if (i === -1) i = chars.length;
      if (!isNote && chars[start + 2] === "/" && chars[start + 3] !== "/") {
        // What a macro sees of it.
        for (const text of ["#", "[", "doc", "=", '""', "]"]) push(start, i, text);
      }
      gap = true;
      continue;
    }
    if (c === "/" && chars[i + 1] === "*") {
      let depth = 0;
      while (i < chars.length) {
        if (chars[i] === "/" && chars[i + 1] === "*") {
          depth += 1;
          i += 2;
        } else if (chars[i] === "*" && chars[i + 1] === "/") {
          depth -= 1;
          i += 2;
          if (depth === 0) break;
        } else {
          if (chars[i] === "\n") line += 1;
          i += 1;
        }
      }
      gap = true;
      continue;
    }
    let end = endOfText(chars, i);
    if (end === null) {
      end = i + 1;
      if (isNameChar(c) || (c === "'" && isNameChar(chars[i + 1]))) while (isNameChar(chars[end])) end += 1;
    }
    push(start, end);
    for (let k = start; k < end; k += 1) if (chars[k] === "\n") line += 1;
    i = end;
    gap = false;
  }
  return out;
}

// Whether each bracket has its pair. Without that, nobody knows where a macro ends.
function isBalanced(all) {
  const open = [];
  for (const { text } of all) {
    if (CLOSE[text]) open.push(CLOSE[text]);
    else if (CLOSERS.includes(text) && open.pop() !== text) return false;
  }
  return !open.length;
}

// The place behind the group that starts here, or behind the one token.
function past(all, at) {
  const open = [];
  for (let i = at; i < all.length; i += 1) {
    const { text } = all[i];
    if (CLOSE[text]) open.push(CLOSE[text]);
    else if (CLOSERS.includes(text) && open.pop() !== text) return null;
    if (!open.length) return i + 1;
  }
  return null;
}

// The pieces of a macro's pattern, or of what it writes: `{ token }`,
// `{ name, kind, at }` for `$name:kind`, and `{ many, sep, count }` for `$( .. ),*`.
function piecesOf(all, isPattern, depth = 0) {
  if (depth > NESTED) return null;
  const out = [];
  let i = 0;
  while (i < all.length) {
    const t = all[i];
    const next = all[i + 1];
    if (t.text !== "$" || !next) {
      out.push({ token: t });
      i += 1;
    } else if (next.text === "(") {
      const end = past(all, i + 1);
      const inner = end === null ? null : piecesOf(all.slice(i + 2, end - 1), isPattern, depth + 1);
      const isCount = (x) => ["*", "+", "?"].includes(x?.text);
      if (!inner || !all[end]) return null;
      const sep = isCount(all[end]) ? null : all[end];
      const count = sep ? all[end + 1] : all[end];
      if (!isCount(count)) return null;
      out.push({ many: inner, sep, count: count.text });
      i = end + 1 + (sep ? 1 : 0);
    } else if (next.text === "crate" || !startsName(next)) {
      out.push({ token: { ...next, gap: t.gap } });
      i += 2;
    } else {
      let kind = "";
      i += 2;
      if (isPattern) {
        if (all[i]?.text !== ":" || !all[i + 1]) return null;
        kind = all[i + 1].text;
        i += 2;
      }
      out.push({ name: next.text, kind, at: t });
    }
  }
  return out;
}

// Where a type or an expression at this place ends.
function endOf(all, at, kind) {
  let i = at;
  let angles = 0;
  while (all[i]) {
    const { text } = all[i];
    const before = i > at ? all[i - 1].text : undefined;
    const isNext = (x) => all[i + 1]?.text === x && !all[i + 1].gap;
    let ends = false;
    if (CLOSERS.includes(text)) ends = true;
    else if (text === "," || text === ";") ends = angles <= 0;
    else if (text === "=" && isNext(">")) ends = true;
    else if (kind === "expr") ends = false;
    else if (["=", "|", "{"].includes(text)) ends = angles <= 0;
    else if (["as", "where", "if", "in"].includes(text)) ends = true;
    else if (text === "[") ends = angles <= 0 && ![undefined, "&", "*", "mut", "dyn", "impl", ">"].includes(before) && kind !== "pat";
    else if (text === ":") ends = !isNext(":") && before !== ":";
    else if (text === "<") angles += 1;
    else if (text === ">" && before !== "-") {
      angles -= 1;
      ends = angles < 0;
    }
    if (ends) break;
    i = past(all, i);
    if (i === null) return null;
  }
  return i > at ? i : null;
}

// The place behind what fits `$x:kind` here, or null.
function fragment(all, at, kind) {
  const t = all[at];
  if (kind === "vis") {
    if (t?.text !== "pub") return at;
    return all[at + 1]?.text === "(" ? past(all, at + 1) : at + 1;
  }
  if (!t) return null;
  if (kind === "ident") return startsName(t) && t.text !== "_" && !isLiteral(t) ? at + 1 : null;
  if (kind === "lifetime") return t.text.startsWith("'") && !isLiteral(t) ? at + 1 : null;
  if (kind === "literal") {
    const from = at + (t.text === "-" ? 1 : 0);
    return all[from] && isLiteral(all[from]) ? from + 1 : null;
  }
  if (kind === "tt") return past(all, at);
  if (kind === "block") return t.text === "{" ? past(all, at) : null;
  if (kind === "meta") {
    let i = at;
    while (all[i] && all[i].text !== "," && !CLOSERS.includes(all[i].text)) {
      i = past(all, i);
      if (i === null) return null;
    }
    return i > at ? i : null;
  }
  if (["ty", "path", "expr", "pat", "pat_param"].includes(kind)) return endOf(all, at, kind === "pat_param" ? "pat" : kind);
  return null;
}

const namesIn = (pieces) => pieces.flatMap((p) => (p.name !== undefined ? [p.name] : p.many ? namesIn(p.many) : []));

// Fits the pieces from `at` on, and gives the place behind them, or null.
function fits(pieces, all, from, found, room) {
  const spend = (n) => {
    if (room.work < n) return false;
    room.work -= n;
    return true;
  };
  let at = from;
  for (const [n, piece] of pieces.entries()) {
    if (!spend(1)) return null;
    if (piece.token) {
      if (all[at]?.text !== piece.token.text) return null;
      at += 1;
    } else if (piece.name !== undefined) {
      const end = fragment(all, at, piece.kind);
      if (end === null || !spend(end - at)) return null;
      found.set(piece.name, { one: all.slice(at, end) });
      at = end;
    } else {
      const rounds = [];
      // What comes next can look like one more round.
      const after = pieces[n + 1]?.token;
      const isNext = (i) => Boolean(after) && all[i]?.text === after.text;
      for (;;) {
        if (!spend(1)) return null;
        let start = at;
        if (piece.sep && rounds.length) {
          if (all[start]?.text !== piece.sep.text) break;
          start += 1;
        }
        const round = new Map();
        const isOver = start >= all.length || (!rounds.length && isNext(start) && !piece.many[0]?.token);
        const end = isOver ? null : fits(piece.many, all, start, round, room);
        if (end === null || end <= at) break;
        at = end;
        rounds.push(round);
        if (piece.count === "?") break;
      }
      if (piece.count === "+" && !rounds.length) return null;
      for (const name of namesIn(piece.many)) {
        if (rounds.some((r) => !r.has(name))) return null;
        found.set(name, { many: rounds.map((r) => r.get(name)) });
      }
    }
  }
  return at;
}

function firstLine(bound) {
  if (bound.one) return bound.one[0]?.line ?? null;
  const all = bound.many.map(firstLine).filter((n) => n !== null);
  return all.length ? Math.min(...all) : null;
}

// Writes the pieces out. `line` is where the use of the macro is, or this round of it.
function write(pieces, bounds, line, out) {
  for (const piece of pieces) {
    if (out.length > MOST) return false;
    if (piece.token) out.push({ ...piece.token, line });
    else if (piece.name !== undefined) {
      const all = bounds.get(piece.name)?.one;
      if (!all) return false;
      all.forEach((t, i) => out.push({ ...t, gap: i ? t.gap : piece.at.gap, line }));
    } else {
      const used = namesIn(piece.many).filter((name) => bounds.get(name)?.many);
      const counts = new Set(used.map((name) => bounds.get(name).many.length));
      if (counts.size !== 1) return false;
      const others = [...bounds].filter(([, b]) => b.one);
      for (let i = 0; i < [...counts][0]; i += 1) {
        const own = new Map(others);
        for (const name of used) own.set(name, bounds.get(name).many[i]);
        const lines = used.map((name) => firstLine(own.get(name))).filter((n) => n !== null);
        if (piece.sep && i > 0) out.push({ ...piece.sep, line });
        if (!write(piece.many, own, Math.max(line, lines.length ? Math.min(...lines) : line), out)) return false;
      }
    }
  }
  return true;
}

// The rules of a macro, from the tokens between its outer braces, or null.
function readMacro(all) {
  const rules = [];
  let i = 0;
  while (i < all.length) {
    const end = past(all, i);
    if (end === null || end <= i + 1 || all[end]?.text !== "=" || all[end + 1]?.text !== ">" || !all[end + 2]) return null;
    const last = past(all, end + 2);
    if (last === null || last <= end + 3) return null;
    const pattern = piecesOf(all.slice(i + 1, end - 1), true);
    const body = piecesOf(all.slice(end + 3, last - 1), false);
    if (!pattern || !body) return null;
    rules.push([pattern, body]);
    i = last + (all[last]?.text === ";" ? 1 : 0);
  }
  const has = (word) => all.some((t) => t.text === word);
  return { rules, isWanted: has("fn") && CLAUSES.some(has) };
}

// Whether a use of a macro starts here: its name, and the place behind it.
function usedAt(all, at, macros) {
  if (all[at + 1]?.text !== "!" || !CLOSE[all[at + 2]?.text] || (at > 0 && ["$", ":"].includes(all[at - 1].text))) return null;
  if (!macros.get(all[at].text)?.isWanted) return null;
  const end = past(all, at + 2);
  return end === null ? null : { name: all[at].text, end };
}

// What one use writes, with what the macros in there write.
function expandUse(all, at, end, macros, depth, room) {
  const given = all.slice(at + 3, end - 1);
  const out = [];
  let isDone = false;
  for (const [pattern, body] of macros.get(all[at].text).rules) {
    const found = new Map();
    if (fits(pattern, given, 0, found, room) !== given.length) continue;
    isDone = write(body, found, all[at].line, out);
    break;
  }
  room.left -= out.length;
  if (!isDone || room.left < 0) return null;
  const done = [];
  let i = 0;
  while (i < out.length) {
    const inner = usedAt(out, i, macros);
    if (!inner) {
      done.push(out[i]);
      i += 1;
      continue;
    }
    const written = depth === DEEPEST ? null : expandUse(out, i, inner.end, macros, depth + 1, room);
    if (!written) return null;
    for (const t of written) done.push(t);
    i = inner.end + (out[inner.end]?.text === ";" ? 1 : 0);
  }
  return done;
}

const newlines = (chars, from, to) => {
  let n = 0;
  for (let i = from; i < to; i += 1) if (chars[i] === "\n") n += 1;
  return n;
};

function expanded(raw) {
  if (!raw.includes("macro_rules!") || !CLAUSES.some((c) => raw.includes(c))) return null;
  const chars = Array.from(raw);
  const all = tokensOf(chars);
  if (!isBalanced(all)) return null;
  const macros = new Map();
  // Each definition that writes contracts, and whether each use worked.
  const homes = new Map();
  const edits = [];
  const room = { left: MOST, work: WORK };
  let i = 0;
  while (i < all.length) {
    if (all[i].text === "macro_rules" && all[i + 1]?.text === "!" && CLOSE[all[i + 3]?.text]) {
      const end = past(all, i + 3);
      if (end === null) return null;
      const name = all[i + 2].text;
      const read = readMacro(all.slice(i + 4, end - 1));
      if (read) {
        // Or it uses one that does.
        for (let k = i + 4; k < end - 2 && !read.isWanted; k += 1) read.isWanted = all[k + 1].text === "!" && Boolean(macros.get(all[k].text)?.isWanted);
        if (read.isWanted) homes.set(name, { from: i + 4, to: end - 1, isUsed: false, isWhole: true });
        macros.set(name, read);
      } else macros.delete(name);
      i = end;
      continue;
    }
    const use = usedAt(all, i, macros);
    if (!use) {
      i += 1;
      continue;
    }
    const { end } = use;
    const written = expandUse(all, i, end, macros, 0, room);
    const home = homes.get(use.name);
    if (home) {
      home.isUsed = true;
      home.isWhole &&= written !== null;
    }
    if (written) {
      const close = all[end - 1];
      const last = close.line + newlines(chars, close.start, close.end);
      let line = all[i].line;
      const text = [];
      for (const t of written) {
        for (; line < Math.min(t.line, last); line += 1) text.push("\n");
        if (t.gap) text.push(" ");
        text.push(t.text.replaceAll("\n", " "));
      }
      const stop = all[end]?.text === ";" ? all[end].end : close.end;
      text.push(" ", "\n".repeat(last - line), "\n".repeat(newlines(chars, close.end, stop)));
      edits.push([all[i].start, stop, text.join("")]);
    }
    i = end;
  }
  if (!edits.length) return null;
  // Its own text would count a second time.
  for (const { from, to, isUsed, isWhole } of homes.values()) {
    if (!isUsed || !isWhole || from >= to) continue;
    const [start, end] = [all[from].start, all[to].start];
    edits.push([start, end, chars.slice(start, end).map((c) => (c === "\n" ? c : " ")).join("")]);
  }
  edits.sort((a, b) => a[0] - b[0]);
  const out = [];
  let from = 0;
  for (const [start, end, text] of edits) {
    out.push(chars.slice(from, start).join(""), text);
    from = end;
  }
  out.push(chars.slice(from).join(""));
  return out.join("");
}

// The code of a file, with what its macros write.
let last = ["", ""];
export function withMacros(raw) {
  if (!raw.includes("macro_rules!")) return raw;
  // Each check of a file asks for it.
  if (last[0] !== raw) last = [raw, expanded(raw) ?? raw];
  return last[1];
}
