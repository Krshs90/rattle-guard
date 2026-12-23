export const TOOL_VERSION = "0.3.0";

export const RULES = [
  {
    id: "RG001",
    title: "Vacuous Postcondition",
    severity: "critical",
    category: "Spec Soundness",
    summary: "Function postcondition (`ensures`) is trivially true (`true`, `⊤`, or `() ≡ ()`).",
    remediation: "Replace with a meaningful functional specification constraining `result` and mutated state.",
  },
  {
    id: "RG002",
    title: "Contradictory Precondition",
    severity: "critical",
    category: "Spec Soundness",
    summary: "Function precondition (`requires`) is unsatisfiable (`false` or `⊥`).",
    remediation: "Replace with the real domain constraint required by callers.",
  },
  {
    id: "RG003",
    title: "Unproved Build Target",
    severity: "critical",
    category: "Build Verification",
    summary: "Production Bazel target disables proof checking (`proved = False`, `--unproved`, or `--output_groups=code`).",
    remediation: "Remove `proved = False`, `--unproved`, and `--output_groups=code` so Bazel verifies proofs.",
  },
  {
    id: "RG004",
    title: "Foreign FFI Axiom Boundary",
    severity: "critical",
    category: "Axiom Boundary",
    summary: "Declares an `extern` foreign boundary; its contract becomes an unverified axiom and drops verification to MIR.",
    remediation: "Replace foreign code with verified Rattle, or audit `NAME.verdict.axioms` and isolate the shim.",
  },
  {
    id: "RG005",
    title: "Opted-In Proof Axiom",
    severity: "high",
    category: "Axiom Boundary",
    summary: "Bazel target opts into non-empty `axioms = [...]`, or an `.antt` file declares an `axiom` or `postulate`.",
    remediation: "Prove the lemma constructively without custom axioms or document the TCB opt-in.",
  },
  {
    id: "RG006",
    title: "Incomplete Proof Hole",
    severity: "high",
    category: "Proof Hygiene",
    summary: "Contains an unfinished proof hole or stub (`sorry`, `admit`, `todo!`, or `unimplemented!`).",
    remediation: "Complete the proof term in AnTT or replace the stub macro with a verified implementation.",
  },
  {
    id: "RG007",
    title: "Active Verdict Axioms Artifact",
    severity: "high",
    category: "Axiom Boundary",
    summary: "A `*.verdict.axioms` file contains active axiom entries assumed during verification.",
    remediation: "Inspect every listed axiom carefully and eliminate unnecessary foreign contracts.",
  },
  {
    id: "RG008",
    title: "Unsafe Block or Impl Surface",
    severity: "medium",
    category: "Unsafe Surface",
    summary: "Uses `unsafe` block, `unsafe fn`, or `unsafe impl` in Rattle source.",
    remediation: "Prefer safe verified abstractions; keep any `unsafe` block minimal and justified.",
  },
  {
    id: "RG009",
    title: "Public Function Missing Contract",
    severity: "medium",
    category: "Spec Soundness",
    summary: "A truly public `pub fn` omits an `ensures { ... }` postcondition contract.",
    remediation: "Add an `ensures { ... }` clause stating the exact guarantee for callers.",
  },
  {
    id: "RG010",
    title: "Public Function Missing `#[total]`",
    severity: "low",
    category: "Termination",
    summary: "A public function omits `#[total]` (and no module-level `#![total]` is present).",
    remediation: "Annotate pure/terminating public functions with `#[total]`.",
  },
  {
    id: "RG011",
    title: "Prechecked Proof Trust",
    severity: "medium",
    category: "Build Verification",
    summary: "Build rule references `prechecked_proofs`, shifting trust to an external artifact producer.",
    remediation: "Verify proofs from source in CI/CD instead of consuming prechecked proof artifacts.",
  },
  {
    id: "RG012",
    title: "Commented-Out Contract or Suppression",
    severity: "info",
    category: "Proof Hygiene",
    summary: "Detected a commented-out contract, suppression directive, or test-only `proved = False`.",
    remediation: "Remove stale commented-out contracts or confirm test-only exemptions are intentional.",
  },
  {
    id: "RG013",
    title: "Vacuous `panics_only_if` Clause",
    severity: "high",
    category: "Spec Soundness",
    summary: "Function `panics_only_if` clause is trivially true (`true`, `⊤`, `x == x`, or `P || !P`).",
    remediation: "Tighten `panics_only_if` to the exact condition permitting panic, or remove it.",
  },
  {
    id: "RG014",
    title: "Result-Disconnected Postcondition",
    severity: "high",
    category: "Spec Soundness",
    summary: "Pure `pub fn` with a non-unit return type has an `ensures` clause that never references `result`.",
    remediation: "Constrain `result` in `ensures { ... }` so callers know what the function returns.",
  },
  {
    id: "RG015",
    title: "Weakened Contract in Diff",
    severity: "high",
    category: "Spec Soundness",
    summary: "In `--diff` mode, an existing `pub fn` removed `#[total]`, removed `ensures`, dropped conjuncts, or added `requires`.",
    remediation: "Preserve or strengthen existing public contracts, or document the breaking spec change.",
  },
  {
    id: "RG016",
    title: "Redundant Unsigned Type Bound",
    severity: "medium",
    category: "Spec Soundness",
    summary: "Postcondition on an unsigned integer return type only asserts bounds guaranteed by the type (`result >= 0`, `result <= 255` on `u8`).",
    remediation: "Replace the type-redundant bound with a relational postcondition linking `result` to inputs.",
  },
];

const RULE_MAP = new Map(RULES.map((r) => [r.id, r]));
const SEV_ORDER = { critical: 4, high: 3, medium: 2, low: 1, info: 0 };
const SEV_PENALTY = { critical: 25, high: 12, medium: 5, low: 2, info: 0 };
const MAX_MEDIUM_PENALTY = 30;
const MAX_LOW_PENALTY = 10;

function isIdentChar(ch) {
  return /[A-Za-z0-9_]/.test(ch);
}

function findWord(haystack, word) {
  let offset = 0;
  while (offset < haystack.length) {
    const pos = haystack.indexOf(word, offset);
    if (pos === -1) return -1;
    const beforeOk = pos === 0 || !isIdentChar(haystack[pos - 1]);
    const afterIdx = pos + word.length;
    const afterOk = afterIdx >= haystack.length || !isIdentChar(haystack[afterIdx]);
    if (beforeOk && afterOk) return pos;
    offset = pos + word.length;
  }
  return -1;
}

function stripCStyleCommentsAndStrings(src) {
  let out = "";
  let i = 0;
  let inLine = false;
  let inBlock = false;
  let inString = false;

  while (i < src.length) {
    const ch = src[i];
    const next = src[i + 1] ?? "";

    if (inLine) {
      if (ch === "\n") {
        inLine = false;
        out += "\n";
      } else {
        out += " ";
      }
      i += 1;
      continue;
    }

    if (inBlock) {
      if (ch === "*" && next === "/") {
        out += "  ";
        inBlock = false;
        i += 2;
      } else {
        out += ch === "\n" ? "\n" : " ";
        i += 1;
      }
      continue;
    }

    if (inString) {
      if (ch === "\\" && i + 1 < src.length) {
        out += next === "\n" ? " \n" : "  ";
        i += 2;
      } else if (ch === '"') {
        out += " ";
        inString = false;
        i += 1;
      } else {
        out += ch === "\n" ? "\n" : " ";
        i += 1;
      }
      continue;
    }

    if (ch === "/" && next === "/") {
      out += "  ";
      inLine = true;
      i += 2;
    } else if (ch === "/" && next === "*") {
      out += "  ";
      inBlock = true;
      i += 2;
    } else if (ch === '"') {
      out += " ";
      inString = true;
      i += 1;
    } else {
      out += ch;
      i += 1;
    }
  }
  return out;
}

function stripAnttComments(src) {
  let out = "";
  let i = 0;
  let inLine = false;
  let blockDepth = 0;

  while (i < src.length) {
    const ch = src[i];
    const next = src[i + 1] ?? "";

    if (inLine) {
      if (ch === "\n") {
        inLine = false;
        out += "\n";
      } else {
        out += " ";
      }
      i += 1;
      continue;
    }

    if (blockDepth > 0) {
      if (ch === "{" && next === "-") {
        blockDepth += 1;
        out += "  ";
        i += 2;
      } else if (ch === "-" && next === "}") {
        blockDepth -= 1;
        out += "  ";
        i += 2;
      } else {
        out += ch === "\n" ? "\n" : " ";
        i += 1;
      }
      continue;
    }

    if (ch === "-" && next === "-") {
      out += "  ";
      inLine = true;
      i += 2;
    } else if (ch === "{" && next === "-") {
      blockDepth = 1;
      out += "  ";
      i += 2;
    } else {
      out += ch;
      i += 1;
    }
  }
  return out;
}

function stripPythonComment(line) {
  let inSingle = false;
  let inDouble = false;
  let out = "";
  for (const ch of line) {
    if (ch === "'" && !inDouble) {
      inSingle = !inSingle;
      out += ch;
    } else if (ch === '"' && !inSingle) {
      inDouble = !inDouble;
      out += ch;
    } else if (ch === "#" && !inSingle && !inDouble) {
      break;
    } else {
      out += ch;
    }
  }
  return out;
}

function extractClauseBody(lines, startLine, keyword) {
  const line = lines[startLine];
  const kwPos = findWord(line, keyword);
  if (kwPos === -1) return null;

  let started = false;
  let skippedName = false;
  let depth = 0;
  let buf = "";

  for (let idx = 0; idx < 9 && startLine + idx < lines.length; idx += 1) {
    const chunk = idx === 0 ? line.slice(kwPos + keyword.length) : lines[startLine + idx];
    for (let j = 0; j < chunk.length; j += 1) {
      const ch = chunk[j];
      if (!started) {
        if (/\s/.test(ch)) continue;
        if (ch === "{") {
          started = true;
          depth = 1;
        } else if (!skippedName && isIdentChar(ch)) {
          while (j + 1 < chunk.length && isIdentChar(chunk[j + 1])) j += 1;
          skippedName = true;
        } else {
          return null;
        }
      } else if (ch === "{") {
        depth += 1;
        buf += ch;
      } else if (ch === "}") {
        depth -= 1;
        if (depth === 0) return buf.trim();
        buf += ch;
      } else {
        buf += ch;
      }
    }
    if (started) buf += " ";
  }
  return null;
}

function normalizeWs(s) {
  return s.trim().replace(/\s+/g, " ");
}

function unsignedTypeMax(ty) {
  const t = ty.trim();
  if (t === "u8") return { max: 255n };
  if (t === "u16") return { max: 65535n };
  if (t === "u32") return { max: 4294967295n };
  if (t === "u64") return { max: 18446744073709551615n };
  if (t === "u128") return { max: 340282366920938463463374607431768211455n };
  if (t === "usize") return { max: null };
  return null;
}

function tokenizeExpr(input) {
  const toks = [];
  let i = 0;
  while (i < input.length) {
    const ch = input[i];
    if (/\s/.test(ch)) { i += 1; continue; }
    const two = input.slice(i, i + 2);
    if (two === "==") { toks.push({ t: "eq" }); i += 2; continue; }
    if (two === "=>" || two === "->") { toks.push({ t: "imp" }); i += 2; continue; }
    if (two === "!=") { toks.push({ t: "ne" }); i += 2; continue; }
    if (two === "<=") { toks.push({ t: "le" }); i += 2; continue; }
    if (two === ">=") { toks.push({ t: "ge" }); i += 2; continue; }
    if (two === "&&") { toks.push({ t: "and" }); i += 2; continue; }
    if (two === "||") { toks.push({ t: "or" }); i += 2; continue; }
    if (ch === "⊤") { toks.push({ t: "bool", v: true }); i += 1; continue; }
    if (ch === "⊥") { toks.push({ t: "bool", v: false }); i += 1; continue; }
    if (ch === "≡" || ch === "=") { toks.push({ t: "eq" }); i += 1; continue; }
    if (ch === "≠") { toks.push({ t: "ne" }); i += 1; continue; }
    if (ch === "≤") { toks.push({ t: "le" }); i += 1; continue; }
    if (ch === "≥") { toks.push({ t: "ge" }); i += 1; continue; }
    if (ch === "∧") { toks.push({ t: "and" }); i += 1; continue; }
    if (ch === "∨") { toks.push({ t: "or" }); i += 1; continue; }
    if (ch === "¬" || ch === "!") { toks.push({ t: "not" }); i += 1; continue; }
    if (ch === "→" || ch === "⇒") { toks.push({ t: "imp" }); i += 1; continue; }
    const single = { "(": "lp", ")": "rp", ",": "comma", "+": "plus", "-": "minus", "*": "star", "/": "slash", "%": "pct", "<": "lt", ">": "gt" };
    if (single[ch]) { toks.push({ t: single[ch] }); i += 1; continue; }
    if (/[0-9]/.test(ch)) {
      let s = "";
      while (i < input.length && /[0-9_]/.test(input[i])) { if (input[i] !== "_") s += input[i]; i += 1; }
      try { toks.push({ t: "int", v: BigInt(s) }); } catch (_) { toks.push({ t: "id", v: s }); }
      continue;
    }
    if (/[A-Za-z_]/.test(ch)) {
      let s = "";
      while (i < input.length && /[A-Za-z0-9_.]/.test(input[i])) { s += input[i]; i += 1; }
      if (s === "true") toks.push({ t: "bool", v: true });
      else if (s === "false") toks.push({ t: "bool", v: false });
      else toks.push({ t: "id", v: s });
      continue;
    }
    i += 1;
  }
  return toks;
}

function parseExprStr(body) {
  const toks = tokenizeExpr(body);
  if (toks.length === 0) return null;
  let pos = 0;
  const peek = () => toks[pos] || null;
  const next = () => toks[pos++] || null;

  function parseImp() {
    const lhs = parseOr();
    if (!lhs) return null;
    if (peek()?.t === "imp") {
      next();
      const rhs = parseImp();
      if (!rhs) return null;
      return { k: "imp", l: lhs, r: rhs };
    }
    return lhs;
  }
  function parseOr() {
    let lhs = parseAnd();
    if (!lhs) return null;
    while (peek()?.t === "or") {
      next();
      const rhs = parseAnd();
      if (!rhs) return null;
      lhs = { k: "or", l: lhs, r: rhs };
    }
    return lhs;
  }
  function parseAnd() {
    let lhs = parseNot();
    if (!lhs) return null;
    while (peek()?.t === "and") {
      next();
      const rhs = parseNot();
      if (!rhs) return null;
      lhs = { k: "and", l: lhs, r: rhs };
    }
    return lhs;
  }
  function parseNot() {
    if (peek()?.t === "not") {
      next();
      const inner = parseNot();
      return inner ? { k: "not", e: inner } : null;
    }
    return parseCmp();
  }
  function parseCmp() {
    const lhs = parseAdd();
    if (!lhs) return null;
    const p = peek();
    if (p && ["eq", "ne", "lt", "le", "gt", "ge"].includes(p.t)) {
      next();
      const rhs = parseAdd();
      if (!rhs) return null;
      return { k: "cmp", op: p.t, l: lhs, r: rhs };
    }
    return lhs;
  }
  function parseAdd() {
    let lhs = parseMul();
    if (!lhs) return null;
    while (peek() && (peek().t === "plus" || peek().t === "minus")) {
      const op = next().t;
      const rhs = parseMul();
      if (!rhs) return null;
      lhs = { k: "bin", op, l: lhs, r: rhs };
    }
    return lhs;
  }
  function parseMul() {
    let lhs = parseUnary();
    if (!lhs) return null;
    while (peek() && ["star", "slash", "pct"].includes(peek().t)) {
      const op = next().t;
      const rhs = parseUnary();
      if (!rhs) return null;
      lhs = { k: "bin", op, l: lhs, r: rhs };
    }
    return lhs;
  }
  function parseUnary() {
    if (peek()?.t === "minus") { next(); const e = parseUnary(); return e ? { k: "neg", e } : null; }
    if (peek()?.t === "plus") { next(); return parseUnary(); }
    return parsePrimary();
  }
  function parsePrimary() {
    const t = next();
    if (!t) return null;
    if (t.t === "bool") return { k: "bool", v: t.v };
    if (t.t === "int") return { k: "int", v: t.v };
    if (t.t === "id") {
      if (peek()?.t === "lp") {
        let atom = t.v;
        let depth = 0;
        while (peek()) {
          const tk = next();
          if (tk.t === "lp") { depth += 1; atom += "("; }
          else if (tk.t === "rp") { depth = Math.max(0, depth - 1); atom += ")"; if (depth === 0) break; }
          else if (tk.t === "id") atom += tk.v;
          else if (tk.t === "int") atom += tk.v.toString();
          else if (tk.t === "bool") atom += tk.v ? "true" : "false";
          else atom += tk.t;
        }
        return { k: "atom", v: atom };
      }
      return { k: "atom", v: t.v };
    }
    if (t.t === "lp") {
      if (peek()?.t === "rp") { next(); return { k: "atom", v: "()" }; }
      const inner = parseImp();
      if (peek()?.t === "rp") next();
      return inner;
    }
    return null;
  }

  const expr = parseImp();
  if (!expr || pos !== toks.length) return null;
  return expr;
}

const flipOp = (op) => ({ eq: "eq", ne: "ne", lt: "gt", le: "ge", gt: "lt", ge: "le" }[op]);
const negOp = (op) => ({ eq: "ne", ne: "eq", lt: "ge", le: "gt", gt: "le", ge: "lt" }[op]);

function evalConstBig(e) {
  if (e.k === "int") return e.v;
  if (e.k === "neg") { const v = evalConstBig(e.e); return v === null ? null : -v; }
  if (e.k === "bin") {
    const l = evalConstBig(e.l);
    const r = evalConstBig(e.r);
    if (l === null || r === null) return null;
    if (e.op === "plus") return l + r;
    if (e.op === "minus") return l - r;
    if (e.op === "star") return l * r;
    if (e.op === "slash" && r !== 0n) return l / r;
    if (e.op === "pct" && r !== 0n) return l % r;
  }
  return null;
}

function exprEq(a, b) {
  return JSON.stringify(a, (_, v) => typeof v === "bigint" ? `${v}n` : v) ===
    JSON.stringify(b, (_, v) => typeof v === "bigint" ? `${v}n` : v);
}

function simplifyArith(e) {
  const c = evalConstBig(e);
  if (c !== null) return { k: "int", v: c };
  if (e.k === "neg") return { k: "neg", e: simplifyArith(e.e) };
  if (e.k === "bin") {
    const l = simplifyArith(e.l);
    const r = simplifyArith(e.r);
    if (e.op === "plus" && r.k === "int" && r.v === 0n) return l;
    if (e.op === "plus" && l.k === "int" && l.v === 0n) return r;
    if (e.op === "minus" && r.k === "int" && r.v === 0n) return l;
    if (e.op === "minus" && exprEq(l, r)) return { k: "int", v: 0n };
    if (e.op === "star" && ((l.k === "int" && l.v === 0n) || (r.k === "int" && r.v === 0n))) return { k: "int", v: 0n };
    if (e.op === "star" && r.k === "int" && r.v === 1n) return l;
    if (e.op === "star" && l.k === "int" && l.v === 1n) return r;
    if (e.op === "slash" && r.k === "int" && r.v === 1n) return l;
    return { k: "bin", op: e.op, l, r };
  }
  return e;
}

function isNegationOf(a, b) {
  if (a.k === "not" && exprEq(a.e, b)) return true;
  if (b.k === "not" && exprEq(b.e, a)) return true;
  if (a.k === "cmp" && b.k === "cmp") {
    const l1 = simplifyArith(a.l), r1 = simplifyArith(a.r);
    const l2 = simplifyArith(b.l), r2 = simplifyArith(b.r);
    if (exprEq(l1, l2) && exprEq(r1, r2) && negOp(a.op) === b.op) return true;
    if (exprEq(l1, r2) && exprEq(r1, l2) && negOp(a.op) === flipOp(b.op)) return true;
  }
  return false;
}

function extractVarBound(e) {
  if (e.k !== "cmp") return null;
  const l = simplifyArith(e.l), r = simplifyArith(e.r);
  if (l.k === "atom" && r.k === "int") return { name: l.v, op: e.op, val: r.v };
  if (l.k === "int" && r.k === "atom") return { name: r.v, op: flipOp(e.op), val: l.v };
  return null;
}

function boundsConflict(b1, b2) {
  const minV = (b) => b.op === "eq" || b.op === "ge" ? [b.val, true] : b.op === "gt" ? [b.val, false] : null;
  const maxV = (b) => b.op === "eq" || b.op === "le" ? [b.val, true] : b.op === "lt" ? [b.val, false] : null;
  const lo1 = minV(b1), hi2 = maxV(b2);
  if (lo1 && hi2 && (lo1[0] > hi2[0] || (lo1[0] === hi2[0] && !(lo1[1] && hi2[1])))) return true;
  const lo2 = minV(b2), hi1 = maxV(b1);
  if (lo2 && hi1 && (lo2[0] > hi1[0] || (lo2[0] === hi1[0] && !(lo2[1] && hi1[1])))) return true;
  if (b1.op === "eq" && b2.op === "ne" && b1.val === b2.val) return true;
  if (b2.op === "eq" && b1.op === "ne" && b1.val === b2.val) return true;
  return false;
}

function collectKind(e, kind, out) {
  if (e.k === kind) { collectKind(e.l, kind, out); collectKind(e.r, kind, out); }
  else out.push(e);
}

function evalTruthNode(e, unsignedSet) {
  if (e.k === "bool") return e.v ? "true" : "false";
  if (e.k === "not") {
    const t = evalTruthNode(e.e, unsignedSet);
    return t === "true" ? "false" : t === "false" ? "true" : "unknown";
  }
  if (e.k === "cmp") {
    const l = simplifyArith(e.l), r = simplifyArith(e.r);
    const lv = evalConstBig(l), rv = evalConstBig(r);
    if (lv !== null && rv !== null) {
      const b = e.op === "eq" ? lv === rv : e.op === "ne" ? lv !== rv : e.op === "lt" ? lv < rv : e.op === "le" ? lv <= rv : e.op === "gt" ? lv > rv : lv >= rv;
      return b ? "true" : "false";
    }
    if (exprEq(l, r)) return e.op === "eq" || e.op === "le" || e.op === "ge" ? "true" : "false";
    if (e.op === "lt" && l.k === "atom" && r.k === "int" && r.v <= 0n && unsignedSet.has(l.v)) return "false";
    if (e.op === "gt" && l.k === "int" && r.k === "atom" && l.v <= 0n && unsignedSet.has(r.v)) return "false";
    if ((e.op === "le" || e.op === "eq") && l.k === "atom" && r.k === "int" && r.v < 0n && unsignedSet.has(l.v)) return "false";
    return "unknown";
  }
  if (e.k === "and") {
    const lt = evalTruthNode(e.l, unsignedSet), rt = evalTruthNode(e.r, unsignedSet);
    if (lt === "false" || rt === "false") return "false";
    if (lt === "true" && rt === "true") return "true";
    const parts = [];
    collectKind(e, "and", parts);
    for (let i = 0; i < parts.length; i += 1) {
      for (let j = i + 1; j < parts.length; j += 1) {
        if (isNegationOf(parts[i], parts[j])) return "false";
        const b1 = extractVarBound(parts[i]), b2 = extractVarBound(parts[j]);
        if (b1 && b2 && b1.name === b2.name && boundsConflict(b1, b2)) return "false";
      }
    }
    return "unknown";
  }
  if (e.k === "or") {
    const lt = evalTruthNode(e.l, unsignedSet), rt = evalTruthNode(e.r, unsignedSet);
    if (lt === "true" || rt === "true") return "true";
    if (lt === "false" && rt === "false") return "false";
    const parts = [];
    collectKind(e, "or", parts);
    for (let i = 0; i < parts.length; i += 1) {
      for (let j = i + 1; j < parts.length; j += 1) {
        if (isNegationOf(parts[i], parts[j])) return "true";
      }
    }
    return "unknown";
  }
  if (e.k === "imp") {
    const lt = evalTruthNode(e.l, unsignedSet), rt = evalTruthNode(e.r, unsignedSet);
    if (lt === "false" || rt === "true") return "true";
    if (lt === "true" && rt === "false") return "false";
    if (exprEq(e.l, e.r)) return "true";
    return evalTruthNode({ k: "or", l: { k: "not", e: e.l }, r: e.r }, unsignedSet);
  }
  return "unknown";
}

function evalTruth(body, unsignedSet = new Set()) {
  const norm = normalizeWs(body);
  if (norm === "true" || norm === "⊤" || norm === "() ≡ ()" || norm === "() == ()" || norm === "()") return "true";
  if (norm === "false" || norm === "⊥" || norm === "0 ≡ 1" || norm === "0 == 1") return "false";
  const expr = parseExprStr(body);
  return expr ? evalTruthNode(expr, unsignedSet) : "unknown";
}

function isRedundantUnsignedBound(body, varName, maxVal) {
  const expr = parseExprStr(body);
  if (!expr) return false;
  const parts = [];
  collectKind(expr, "and", parts);
  if (parts.length === 0) return false;
  return parts.every((p) => {
    const b = extractVarBound(p);
    if (!b || b.name !== varName) return false;
    if (b.op === "ge") return b.val <= 0n;
    if (b.op === "gt") return b.val < 0n;
    if (b.op === "le") return maxVal !== null && b.val >= maxVal;
    if (b.op === "lt") return maxVal !== null && b.val > maxVal;
    return false;
  });
}

function parseFnHeaderSig(lines, fnLine) {
  let sawOpen = false, capturing = false, done = false, depth = 0;
  let paramsStr = "", afterParams = "";
  const ensuresBodies = [];
  for (let off = 0; off < 24 && fnLine + off < lines.length; off += 1) {
    const abs = fnLine + off;
    const line = lines[abs];
    if (off > 0 && (isPubFnLine(line) || findWord(line, "fn") !== -1)) break;
    const eb = extractClauseBody(lines, abs, "ensures");
    if (eb !== null) ensuresBodies.push({ line: abs, body: eb });
    let hitBody = false;
    for (const ch of line) {
      if (!done) {
        if (ch === "(") {
          if (!sawOpen) { sawOpen = true; capturing = true; }
          else paramsStr += ch;
          depth += 1;
        } else if (ch === ")" && sawOpen) {
          depth = Math.max(0, depth - 1);
          if (depth === 0) { capturing = false; done = true; }
          else paramsStr += ch;
        } else if (capturing) paramsStr += ch;
      } else if (ch === "{") {
        const before = line.split("{")[0];
        if (findWord(before, "requires") === -1 && findWord(before, "ensures") === -1 && findWord(before, "panics_only_if") === -1) {
          hitBody = true; break;
        }
      } else if (ch === ";" && off > 0) { hitBody = true; break; }
      else afterParams += ch;
    }
    if (hitBody) break;
  }
  let hasMutParam = false;
  const unsignedVars = new Set();
  for (const part of paramsStr.split(",")) {
    const p = part.trim();
    if (!p) continue;
    if (p.includes("&mut")) hasMutParam = true;
    const idx = p.indexOf(":");
    if (idx !== -1) {
      const pname = p.slice(0, idx).trim().replace(/^mut\s+/, "");
      const pty = p.slice(idx + 1).trim().replace(/^&\s*/, "");
      if (unsignedTypeMax(pty)) unsignedVars.add(pname);
    }
  }
  let returnType = null;
  const arrow = afterParams.indexOf("->");
  if (arrow !== -1) {
    let r = afterParams.slice(arrow + 2).trim().split(/[{;\n]/)[0].trim();
    for (const kw of ["where", "requires", "ensures", "panics_only_if"]) {
      const ki = findWord(r, kw);
      if (ki !== -1) r = r.slice(0, ki).trim();
    }
    returnType = r;
  }
  return { hasMutParam, unsignedVars, returnType, ensuresBodies };
}

function isVacuous(body, unsignedSet) {
  return evalTruth(body, unsignedSet) === "true";
}

function isContradictory(body, unsignedSet) {
  return evalTruth(body, unsignedSet) === "false";
}

function isPubFnLine(line) {
  const trimmed = line.trimStart();
  if (!trimmed.startsWith("pub")) return false;
  const rest = trimmed.slice(3);
  if (rest.startsWith("(") || !/^\s/.test(rest)) return false;
  const tokens = rest.trim().split(/\s+/);
  for (const tok of tokens) {
    if (tok === "unsafe" || tok === "const" || tok === "async") continue;
    return tok === "fn";
  }
  return false;
}

function extractFnName(line) {
  const fnPos = findWord(line, "fn");
  if (fnPos === -1) return "<unnamed>";
  const after = line.slice(fnPos + 2).trimStart();
  const m = after.match(/^[A-Za-z0-9_]+/);
  return m ? m[0] : "<unnamed>";
}

function headerHasEnsures(lines, fnLine) {
  let parenDepth = 0;
  for (let offset = 0; offset < 16 && fnLine + offset < lines.length; offset += 1) {
    const line = lines[fnLine + offset];
    if (findWord(line, "ensures") !== -1) return true;
    for (const ch of line) {
      if (ch === "(") parenDepth += 1;
      else if (ch === ")") parenDepth = Math.max(0, parenDepth - 1);
      else if (ch === "{" && parenDepth === 0) {
        const before = line.split("{")[0] ?? "";
        if (findWord(before, "requires") === -1 && findWord(before, "ensures") === -1) {
          return false;
        }
      } else if (ch === ";" && parenDepth === 0 && offset > 0) {
        return false;
      }
    }
  }
  return false;
}

function findAnttHole(line) {
  const trimmed = line.trim();
  if (trimmed === "sorry") return [line.indexOf("sorry"), "sorry"];
  if (trimmed === "admit") return [line.indexOf("admit"), "admit"];
  for (const kw of ["sorry", "admit"]) {
    const pos = findWord(line, kw);
    if (pos === -1) continue;
    const before = line.slice(0, pos).trimEnd();
    const after = line.slice(pos + kw.length).trimStart();
    const sep = before.endsWith(":=") || before.endsWith("by") || before.endsWith("=") || before.endsWith(";");
    const end = after === "" || after.startsWith(";") || after.startsWith("}");
    if (sep && end) return [pos, kw];
  }
  return null;
}

function pushFinding(findings, ruleId, file, line, column, snippet, message) {
  const def = RULE_MAP.get(ruleId);
  findings.push({
    ruleId: def.id,
    severity: def.severity,
    category: def.category,
    title: def.title,
    file,
    line,
    column,
    snippet: snippet.trim(),
    message,
    remediation: def.remediation,
  });
}

function analyzeRt(file, raw, metrics, findings) {
  metrics.rtFiles += 1;
  const rawLines = raw.split(/\r?\n/);
  metrics.rtLines += rawLines.length;
  const cleanLines = stripCStyleCommentsAndStrings(raw).split(/\r?\n/);
  const fileIsTotal = cleanLines.some((l) => l.trim().startsWith("#![total]"));

  for (let i = 0; i < rawLines.length; i += 1) {
    const trimmed = rawLines[i].trim();
    if (trimmed.startsWith("//")) {
      const c = trimmed.slice(2).trimStart();
      if (c.startsWith("requires") || c.startsWith("ensures")) {
        pushFinding(
          findings,
          "RG012",
          file,
          i + 1,
          1,
          rawLines[i],
          "Commented-out contract clause found; verify whether a specification was disabled."
        );
      }
    }
    if (trimmed.includes("rattle-guard:ignore") || trimmed.includes("allow(unverified)")) {
      pushFinding(findings, "RG012", file, i + 1, 1, rawLines[i], "Explicit audit suppression directive detected.");
    }
  }

  let currentUnsigned = new Set();
  let fnSigEnd = 0;

  for (let i = 0; i < cleanLines.length; i += 1) {
    const line = cleanLines[i];
    const rawLine = rawLines[i] ?? "";
    const lineNo = i + 1;

    if (i > fnSigEnd) currentUnsigned = new Set();
    if (isPubFnLine(line) || findWord(line, "fn") !== -1) {
      const sig = parseFnHeaderSig(cleanLines, i);
      currentUnsigned = new Set(sig.unsignedVars);
      if (sig.returnType && unsignedTypeMax(sig.returnType)) currentUnsigned.add("result");
      fnSigEnd = i + 16;
    }

    const pBody = extractClauseBody(cleanLines, i, "panics_only_if");
    if (pBody !== null && isVacuous(pBody, currentUnsigned)) {
      pushFinding(
        findings,
        "RG013",
        file,
        lineNo,
        Math.max(1, findWord(line, "panics_only_if") + 1),
        rawLine,
        `Vacuous \`panics_only_if { ${pBody} }\` effectively waives panic freedom.`
      );
    }

    const eBody = extractClauseBody(cleanLines, i, "ensures");
    if (eBody !== null && isVacuous(eBody, currentUnsigned)) {
      pushFinding(
        findings,
        "RG001",
        file,
        lineNo,
        Math.max(1, findWord(line, "ensures") + 1),
        rawLine,
        `Vacuous postcondition \`ensures { ${eBody} }\` guarantees nothing about behavior.`
      );
    }

    const rBody = extractClauseBody(cleanLines, i, "requires");
    if (rBody !== null && isContradictory(rBody, currentUnsigned)) {
      pushFinding(
        findings,
        "RG002",
        file,
        lineNo,
        Math.max(1, findWord(line, "requires") + 1),
        rawLine,
        `Contradictory precondition \`requires { ${rBody} }\` makes the function vacuously proved.`
      );
    }

    const extCol = findWord(line, "extern");
    if (extCol !== -1) {
      metrics.externCount += 1;
      pushFinding(
        findings,
        "RG004",
        file,
        lineNo,
        extCol + 1,
        rawLine,
        "Foreign `extern` boundary detected; its contract becomes an unverified axiom and downgrades verification to MIR."
      );
    }

    const todoIdx = line.indexOf("todo!");
    const unimplIdx = line.indexOf("unimplemented!");
    const stubIdx = todoIdx !== -1 ? todoIdx : unimplIdx;
    if (stubIdx !== -1) {
      metrics.holeCount += 1;
      pushFinding(
        findings,
        "RG006",
        file,
        lineNo,
        stubIdx + 1,
        rawLine,
        "Unfinished implementation macro (`todo!` / `unimplemented!`) leaves a runtime panic or proof hole."
      );
    }

    const unsafeCol = findWord(line, "unsafe");
    if (unsafeCol !== -1) {
      metrics.unsafeCount += 1;
      pushFinding(
        findings,
        "RG008",
        file,
        lineNo,
        unsafeCol + 1,
        rawLine,
        "Uses `unsafe` surface in Rattle source; requires manual justification against memory invariants."
      );
    }

    if (isPubFnLine(line)) {
      metrics.pubFnCount += 1;
      const fnName = extractFnName(line);
      let hasTotal = fileIsTotal;
      if (!hasTotal) {
        for (let k = Math.max(0, i - 4); k <= i; k += 1) {
          if (cleanLines[k].includes("#[total]")) {
            hasTotal = true;
            break;
          }
        }
      }
      if (hasTotal) {
        metrics.totalCount += 1;
      } else {
        pushFinding(
          findings,
          "RG010",
          file,
          lineNo,
          Math.max(1, findWord(line, "fn") + 1),
          rawLine,
          `Public function \`${fnName}\` omits \`#[total]\`; termination and panic freedom are not guaranteed.`
        );
      }

      if (headerHasEnsures(cleanLines, i)) {
        metrics.ensuresCount += 1;
        const sig = parseFnHeaderSig(cleanLines, i);
        const fnUnsigned = new Set(sig.unsignedVars);
        const retMeta = sig.returnType ? unsignedTypeMax(sig.returnType) : null;
        if (retMeta) fnUnsigned.add("result");
        const nonVacuous = sig.ensuresBodies.filter((eb) => !isVacuous(eb.body, fnUnsigned));
        if (nonVacuous.length > 0) {
          if (sig.returnType && sig.returnType !== "()" && !sig.hasMutParam) {
            const mentionsResult = nonVacuous.some((eb) => findWord(eb.body, "result") !== -1);
            if (!mentionsResult) {
              const first = nonVacuous[0];
              pushFinding(
                findings,
                "RG014",
                file,
                first.line + 1,
                1,
                rawLines[first.line] ?? rawLine,
                `Pure public function \`${fnName}\` returns \`${sig.returnType}\`, but its \`ensures\` never references \`result\`.`
              );
            }
          }
          if (retMeta) {
            for (const eb of nonVacuous) {
              if (isRedundantUnsignedBound(eb.body, "result", retMeta.max)) {
                pushFinding(
                  findings,
                  "RG016",
                  file,
                  eb.line + 1,
                  1,
                  rawLines[eb.line] ?? rawLine,
                  `Postcondition \`ensures { ${eb.body} }\` only states bounds already guaranteed by unsigned return type.`
                );
              }
            }
          }
        }
      } else {
        pushFinding(
          findings,
          "RG009",
          file,
          lineNo,
          Math.max(1, findWord(line, "fn") + 1),
          rawLine,
          `Public function \`${fnName}\` omits an \`ensures { ... }\` postcondition contract.`
        );
      }
    }
  }
}

function analyzeAntt(file, raw, metrics, findings) {
  const rawLines = raw.split(/\r?\n/);
  if (file.includes("spec")) {
    metrics.anttSpecFiles += 1;
    metrics.anttSpecLines += rawLines.length;
  } else {
    metrics.anttProofFiles += 1;
    metrics.anttProofLines += rawLines.length;
  }

  const cleanLines = stripAnttComments(raw).split(/\r?\n/);
  for (let i = 0; i < cleanLines.length; i += 1) {
    const line = cleanLines[i];
    const rawLine = rawLines[i] ?? "";
    const axCol = findWord(line, "axiom");
    const poCol = findWord(line, "postulate");
    const col = axCol !== -1 ? axCol : poCol;
    if (col !== -1) {
      metrics.axiomCount += 1;
      pushFinding(
        findings,
        "RG005",
        file,
        i + 1,
        col + 1,
        rawLine,
        "AnTT file introduces an unproved `axiom` or `postulate` declaration into the TCB."
      );
    }

    const hole = findAnttHole(line);
    if (hole) {
      metrics.holeCount += 1;
      pushFinding(
        findings,
        "RG006",
        file,
        i + 1,
        hole[0] + 1,
        rawLine,
        `Incomplete AnTT proof hole (\`${hole[1]}\`) detected.`
      );
    }
  }
}

function analyzeBazel(file, raw, metrics, findings) {
  metrics.bazelFiles += 1;
  const isTest = file.split("/").some((seg) => seg === "tests" || seg === "test");
  const lines = raw.split(/\r?\n/);

  for (let i = 0; i < lines.length; i += 1) {
    const line = lines[i];
    if (line.trim().startsWith("#")) continue;
    const code = stripPythonComment(line);
    const norm = code.replace(/\s+/g, "");

    if (
      norm.includes("proved=False") ||
      code.includes("--unproved") ||
      code.includes("--output_groups=code")
    ) {
      if (isTest) {
        pushFinding(
          findings,
          "RG012",
          file,
          i + 1,
          1,
          line,
          "Test target disables proof checking (`proved = False`); verify production targets remain proved."
        );
      } else {
        metrics.unprovedTargets += 1;
        pushFinding(
          findings,
          "RG003",
          file,
          i + 1,
          1,
          line,
          "Bazel target or flag disables formal proof checking (`proved = False` / `--unproved`)."
        );
      }
    }

    const axPos = code.indexOf("axioms");
    if (axPos !== -1) {
      const after = code.slice(axPos + 6).trimStart();
      if (after.startsWith("=")) {
        const rhs = after.slice(1).trimStart();
        if (rhs.startsWith("[") && !rhs.replace(/\s+/g, "").startsWith("[]")) {
          metrics.axiomCount += 1;
          pushFinding(
            findings,
            "RG005",
            file,
            i + 1,
            axPos + 1,
            line,
            "Bazel target opts into non-empty proof axioms (`axioms = [...]`)."
          );
        }
      }
    }

    const prePos = code.indexOf("prechecked_proofs");
    if (prePos !== -1) {
      pushFinding(
        findings,
        "RG011",
        file,
        i + 1,
        prePos + 1,
        line,
        "Build rule consumes `prechecked_proofs`, trusting external proof generation artifacts."
      );
    }
  }
}

function analyzeVerdictAxioms(file, raw, metrics, findings) {
  metrics.verdictAxiomFiles += 1;
  const lines = raw.split(/\r?\n/);
  for (let i = 0; i < lines.length; i += 1) {
    const trimmed = lines[i].trim();
    if (!trimmed || trimmed.startsWith("#") || trimmed.startsWith("//")) continue;
    metrics.axiomCount += 1;
    pushFinding(
      findings,
      "RG007",
      file,
      i + 1,
      1,
      lines[i],
      `Active axiom recorded in verdict artifact: \`${trimmed}\`.`
    );
  }
}

export function isScannablePath(path) {
  const norm = path.replace(/\\/g, "/");
  const name = norm.split("/").pop() || "";
  if (norm.split("/").some((s) => s === ".git" || s === "target" || s.startsWith("bazel-"))) {
    return false;
  }
  return (
    name.endsWith(".rt") ||
    name.endsWith(".antt") ||
    name === "BUILD.bazel" ||
    name === "BUILD" ||
    name.endsWith(".bzl") ||
    name.endsWith(".bazelrc") ||
    name.endsWith(".verdict.axioms")
  );
}

export function auditFiles(filesMap, targetLabel = "sandbox") {
  const metrics = {
    rtFiles: 0,
    rtLines: 0,
    anttSpecFiles: 0,
    anttSpecLines: 0,
    anttProofFiles: 0,
    anttProofLines: 0,
    bazelFiles: 0,
    verdictAxiomFiles: 0,
    pubFnCount: 0,
    ensuresCount: 0,
    totalCount: 0,
    unsafeCount: 0,
    externCount: 0,
    axiomCount: 0,
    holeCount: 0,
    unprovedTargets: 0,
  };
  const findings = [];

  const entries = Object.entries(filesMap).sort(([a], [b]) => a.localeCompare(b));
  for (const [rawPath, content] of entries) {
    const file = rawPath.replace(/\\/g, "/");
    const name = file.split("/").pop() || "";
    if (name.endsWith(".rt")) analyzeRt(file, content, metrics, findings);
    else if (name.endsWith(".antt")) analyzeAntt(file, content, metrics, findings);
    else if (
      name === "BUILD.bazel" ||
      name === "BUILD" ||
      name.endsWith(".bzl") ||
      name.endsWith(".bazelrc")
    ) {
      analyzeBazel(file, content, metrics, findings);
    } else if (name.endsWith(".verdict.axioms")) {
      analyzeVerdictAxioms(file, content, metrics, findings);
    }
  }

  findings.sort(
    (a, b) =>
      SEV_ORDER[b.severity] - SEV_ORDER[a.severity] ||
      a.file.localeCompare(b.file) ||
      a.line - b.line ||
      a.ruleId.localeCompare(b.ruleId)
  );

  const counts = { critical: 0, high: 0, medium: 0, low: 0, info: 0, total: findings.length };
  let critHighPenalty = 0;
  let medPenalty = 0;
  let lowPenalty = 0;
  for (const f of findings) {
    counts[f.severity] += 1;
    if (f.severity === "critical" || f.severity === "high") critHighPenalty += SEV_PENALTY[f.severity];
    else if (f.severity === "medium") medPenalty = Math.min(MAX_MEDIUM_PENALTY, medPenalty + SEV_PENALTY.medium);
    else if (f.severity === "low") lowPenalty = Math.min(MAX_LOW_PENALTY, lowPenalty + SEV_PENALTY.low);
  }

  let trustScore = Math.max(0, 100 - (critHighPenalty + medPenalty + lowPenalty));
  if (counts.critical > 0 && trustScore > 49) trustScore = 49;

  const grade =
    trustScore >= 97 ? "A+" :
    trustScore >= 90 ? "A" :
    trustScore >= 80 ? "B" :
    trustScore >= 70 ? "C" :
    trustScore >= 60 ? "D" : "F";

  const tcbStatus =
    counts.critical > 0 ? "UNVERIFIED_OR_COMPROMISED" :
    counts.high > 0 || counts.medium > 0 ? "REVIEW_REQUIRED" : "VERIFIED_CLEAN";

  const totalFiles =
    metrics.rtFiles +
    metrics.anttSpecFiles +
    metrics.anttProofFiles +
    metrics.bazelFiles +
    metrics.verdictAxiomFiles;

  return {
    target: targetLabel,
    version: TOOL_VERSION,
    trustScore,
    grade,
    tcbStatus,
    counts,
    metrics: {
      ...metrics,
      totalFiles,
      contractCoveragePct: metrics.pubFnCount === 0 ? 100 : (metrics.ensuresCount / metrics.pubFnCount) * 100,
      totalCoveragePct: metrics.pubFnCount === 0 ? 100 : (metrics.totalCount / metrics.pubFnCount) * 100,
    },
    findings,
  };
}

export function badgeMarkdown(report) {
  const color =
    report.tcbStatus === "VERIFIED_CLEAN" ? "brightgreen" :
    report.tcbStatus === "REVIEW_REQUIRED" ? "yellow" : "red";
  const grade = report.grade.replace("+", "%2B");
  const target = report.target || "";
  const link =
    target === "examples/verified_vec" ? "https://krshs90.github.io/rattle-guard/?demo=clean" :
    target === "examples/ai_cheated_crate" ? "https://krshs90.github.io/rattle-guard/?demo=cheated" :
    /^[A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+$/.test(target)
      ? `https://krshs90.github.io/rattle-guard/?repo=${encodeURIComponent(target).replace(/%2F/g, "/")}`
      : "https://krshs90.github.io/rattle-guard/";
  const img = `https://img.shields.io/badge/rattle--guard-${report.trustScore}%2F100%20(${grade})-${color}?style=flat-square`;
  return `[![rattle-guard](${img})](${link})`;
}

export function toSarif(report) {
  const levelFor = (s) => (s === "critical" || s === "high" ? "error" : s === "medium" ? "warning" : "note");
  return JSON.stringify(
    {
      $schema: "https://raw.githubusercontent.com/oasis-tcs/sarif-spec/master/Schemata/sarif-schema-2.1.0.json",
      version: "2.1.0",
      runs: [
        {
          tool: {
            driver: {
              name: "rattle-guard",
              version: TOOL_VERSION,
              informationUri: "https://github.com/Krshs90/rattle-guard",
              rules: RULES.map((r) => ({
                id: r.id,
                name: r.title,
                shortDescription: { text: r.title },
                fullDescription: { text: r.summary },
                defaultConfiguration: { level: levelFor(r.severity) },
                help: { text: r.remediation },
              })),
            },
          },
          results: report.findings.map((f) => ({
            ruleId: f.ruleId,
            level: levelFor(f.severity),
            message: { text: f.message },
            locations: [
              {
                physicalLocation: {
                  artifactLocation: { uri: f.file },
                  region: { startLine: f.line, startColumn: f.column },
                },
              },
            ],
          })),
        },
      ],
    },
    null,
    2
  );
}
