// Ways to get a proof of nothing that Rattle takes without a word. We tried each on its
// compiler, with code that is wrong, and it proved them: `docs/attacks.md` has the list. The
// same code as `src/tricks.rs`; `scripts/check_parity.mjs` compares the two.
import { closingBrace, evalTruth, findWord, firstName, isIdentChar, isSpace, lineStarts, normalizeWs, splitConjuncts, splitTopLevelCommas, trim, unsignedTypeMax, wordsOf } from "./engine.js";
import { isNumber } from "./eval.js";

const has = (text, word) => findWord(text, word) !== -1;
const text = (chars, from, to) => chars.slice(from, to).join("");
const areNames = (t) => Array.from(t).every(isIdentChar);

// `struct Name { .. }` and the like: what stands before the brace, and where the body is.
function blocks(chars, word) {
  const out = [];
  for (const at of lineStarts(chars, word)) {
    let open = at;
    // `impl Fn(u8) for S {` has a bracket of its own.
    const stops = word === "impl" ? "{;" : "{;(";
    while (open < chars.length && !stops.includes(chars[open])) open += 1;
    if (chars[open] !== "{") continue;
    const end = closingBrace(chars, open);
    if (end !== -1) out.push({ head: text(chars, at, open), open, end });
  }
  return out;
}

// The parts between commas, or between the `;` of a trait, outside of brackets.
function members(chars, block, sign) {
  const out = [];
  let [depth, angle, from] = [0, 0, block.open + 1];
  for (let i = block.open + 1; i <= block.end; i += 1) {
    const c = chars[i];
    const isLast = i === block.end;
    if (!isLast) {
      if ("([{".includes(c)) depth += 1;
      else if (")]}".includes(c)) depth -= 1;
      else if (c === "<" && depth === 0) angle += 1;
      else if (c === ">" && depth === 0 && !"-=".includes(chars[i - 1])) angle -= 1;
    }
    if (!isLast && !(c === sign && depth === 0 && angle <= 0)) continue;
    const found = member(chars.slice(from, i), from);
    if (found) out.push(found);
    from = i + 1;
    angle = 0;
  }
  return out;
}

function member(part, from) {
  let at = 0;
  // Attributes come first, such as `#[a(b)]`.
  for (;;) {
    while (at < part.length && isSpace(part[at])) at += 1;
    if (part[at] !== "#") break;
    let depth = 0;
    let end = -1;
    for (let i = at; i < part.length && end === -1; i += 1) {
      depth += (part[i] === "[") - (part[i] === "]");
      if (part[i] === "]" && depth === 0) end = i;
    }
    if (end === -1) return null;
    at = end + 1;
  }
  const rest = part.slice(at).join("");
  const colon = rest.indexOf(":");
  if (colon === -1) return null;
  const words = wordsOf(rest.slice(0, colon));
  const name = words.pop();
  if (name === undefined || !areNames(name)) return null;
  const isGhost = words.includes("ghost");
  let says = trim(rest.slice(colon + 1));
  if (isGhost && says.length > 1 && says.startsWith("{") && says.endsWith("}")) says = trim(says.slice(1, -1));
  return { at: from + at, isGhost, isPub: words.some((w) => w.startsWith("pub")), name, says };
}

// Whether no numbers of these types can make a claim true, or all of them do. `vars` has the
// largest value of each, or null.
function truth(claim, vars) {
  const known = evalTruth(claim, new Set(vars.keys()));
  return known === "unknown" && splitConjuncts(claim).some((c) => isBeyond(c, vars)) ? "false" : known;
}

// `256 ≤ n`, `n ≡ 300` or `255 < n` for a `u8`.
function isBeyond(claim, vars) {
  const number = (t) => (isNumber(t) && BigInt(t.replaceAll("_", "")) < 1n << 128n ? BigInt(t.replaceAll("_", "")) : null);
  return ["≡", "≤", "<"].some((sign) => {
    const at = claim.indexOf(sign);
    if (at === -1) return false;
    const [left, right] = [trim(claim.slice(0, at)), trim(claim.slice(at + 1))];
    const [n, max] = [number(left), vars.get(right) ?? null];
    if (n !== null && max !== null) return n > max || (sign === "<" && n === max);
    const [most, m] = [vars.get(left) ?? null, number(right)];
    return most !== null && m !== null && sign === "≡" && m > most;
  });
}

// Everything of this kind in one file, as { rule, at, severity, message }.
export function tricks(chars, decls, allTotal) {
  const out = [];
  const say = (rule, at, message, severity) => out.push({ rule, at, severity, message });
  const [structs, traits, impls] = ["struct", "trait", "impl"].map((w) => blocks(chars, w));
  const empty = new Set(blocks(chars, "enum").filter((b) => chars.slice(b.open + 1, b.end).every(isSpace)).map((b) => firstName(b.head)));
  types(chars, structs, empty, say);
  laws(chars, traits, say);
  headers(chars, decls, empty, say);
  neverAnswers(chars, decls, impls, traits, allTotal, say);
  models(chars, impls, structs, traits, say);
  swapped(chars, decls, impls, traits, allTotal, say);
  otherWords(chars, decls, structs, say);
  otherTypes(chars, say);
  leftOpen(chars, decls, structs, say);
  neverBelow(decls, say);
  earlyOut(chars, decls, say);
  atTheEdge(decls, say);
  return out;
}

// `result ≡ balance - amount` and `result ≡ sum / n`, where no clause says that the first
// is the larger, or that `n` isn't 0. A contract has an answer there, and it is 0.
function atTheEdge(decls, say) {
  for (const decl of decls) {
    if (!decl.isPub) continue;
    const numbers = params(decl).filter(([, of]) => unsignedTypeMax(of)).map(([n]) => n);
    for (const clause of decl.clauses) {
      const body = normalizeWs(clause.body);
      if (clause.keyword !== "ensures" || !body.startsWith("result ≡ ")) continue;
      const says = body.slice(9);
      const words = says.split(" ");
      const [a, sign, b] = words;
      if (words.length !== 3 || !["-", "/", "%"].includes(sign)) continue;
      if (!numbers.includes(b) || (sign === "-" && !numbers.includes(a))) continue;
      // Any other clause about it may settle this.
      if (decl.clauses.some((c) => c.offset !== clause.offset && has(c.body, b))) continue;
      const when = sign === "-" ? `\`${a}\` is less than \`${b}\`` : `\`${b}\` is 0`;
      say("RG061", clause.offset, `If ${when}, \`${says}\` is ${sign === "%" ? `\`${a}\`` : "0"} in a contract, with no word of it. Say that this can't be, in a \`requires\`, or what the answer is then.`, "low");
    }
  }
}

// What nobody outside should learn a piece of.
const SECRETS = [
  "mac", "hmac", "secret", "password", "passphrase", "api_key", "auth_tag", "auth_token", "access_token", "session_token",
  "csrf_token", "expected_mac", "expected_hmac", "secret_key",
];

// `given.as_slice() == mac.as_slice()`: it stops at the first byte that differs.
function earlyOut(chars, decls, say) {
  const isPath = (c) => isIdentChar(c) || ".()[]&*".includes(c);
  const bare = (side) => {
    let text = side.replace(/^[&*(]+|[&*(]+$/g, "");
    let isBytes = false;
    for (const end of [".as_slice()", ".as_bytes()", "[..]"]) {
      const at = text.indexOf(end);
      if (at === -1) continue;
      text = text.slice(0, at);
      isBytes = true;
    }
    // What a call is given isn't what is compared.
    return [/[()]/.test(text) ? "" : text.split(".").pop(), isBytes];
  };
  for (let i = 0; i + 1 < chars.length; i += 1) {
    if (chars[i + 1] !== "=" || (chars[i] !== "=" && chars[i] !== "!")) continue;
    if ("=<>".includes(chars[i - 1] ?? " ") || chars[i + 2] === "=") continue;
    // The operands, as far as a path goes: `*self.mac.as_slice()`.
    let end = i;
    while (end > 0 && chars[end - 1] === " ") end -= 1;
    let from = end;
    while (from > 0 && isPath(chars[from - 1])) from -= 1;
    const left = text(chars, from, end);
    let to = i + 2;
    while (chars[to] === " ") to += 1;
    const begin = to;
    while (to < chars.length && isPath(chars[to])) to += 1;
    // `(a == b)` leaves one of its brackets here.
    let right = text(chars, begin, to);
    while (right.split(")").length > right.split("(").length) right = right.slice(0, right.lastIndexOf(")"));
    const [[a, aBytes], [b, bBytes]] = [bare(left), bare(right)];
    const name = [a, b].find((n) => SECRETS.includes(n));
    if (name === undefined) continue;
    const other = name === a ? b : a;
    // Against a number or a text that stands in the code, there is nothing to learn, and
    // whoever types a password twice knows it.
    if (!(/^[\p{Alphabetic}_]/u.test(other) || (other === "" && aBytes && bBytes)) || /confirm|repeat|again/.test(other)) continue;
    // A `mac` is an address, a machine or a flag as often.
    if (!aBytes && !bBytes && name.endsWith("mac")) continue;
    if (["is_empty", "len()", "is_some", "is_none", "None", "Some"].some((w) => left.includes(w) || right.includes(w))) continue;
    // Whether passwords are shown is no secret.
    if ([a, b].some((n) => n && chars.join("").includes(`${n}: bool`))) continue;
    // Not in a contract.
    const decl = decls.findLast((d) => d.offset < i);
    if (!decl || decl.headerEnd >= i) continue;
    say("RG065", i, `This stops at the first byte of \`${name}\` that differs, so the time that it takes tells how much of a guess was right. No proof speaks of time.`);
  }
}

// What of an answer no clause describes: `result.0` alone of a pair, or `Some i ↦ ⊤`.
function leftOpen(chars, decls, structs, say) {
  for (const decl of decls) {
    if (!decl.isPub) continue;
    const clauses = decl.clauses.filter((c) => c.keyword === "ensures").map((c) => c.body);
    const of = normalizeWs(decl.returnType ?? "");
    const open = fieldsLeft(chars, structs, of, clauses);
    if (open) {
      const [said, left] = open;
      const more = left.length > 4 ? ` and ${left.length - 4} more` : "";
      say("RG044", decl.offset, `The contract of \`${decl.name}\` says what \`${said}\` is, and nothing of \`${left.slice(0, 4).join("`, `")}\`${more}. Any value there keeps the promise.`);
      continue;
    }
    const kind = valueLeft(of, clauses);
    if (kind) say("RG044", decl.offset, `The contract of \`${decl.name}\` says when it answers with \`${kind}\`, and nothing of the value in it. Any value there keeps the promise.`);
  }
}

// What stands behind each `result` of these clauses.
function afterResult(clauses) {
  const out = [];
  for (const body of clauses) {
    let from = 0;
    for (let at; (at = findWord(body.slice(from), "result")) !== -1;) {
      const start = from + at;
      from = start + 6;
      if (body[start - 1] !== ".") out.push(body.slice(from));
    }
  }
  return out;
}

// The parts of a tuple or a struct that no clause names, if the clauses name others and
// never the whole, with one that they do name.
function fieldsLeft(chars, structs, of, clauses) {
  // Whether a caller can read it, and its name.
  let parts;
  if (of.length > 1 && of.startsWith("(") && of.endsWith(")")) {
    parts = splitTopLevelCommas(of.slice(1, -1)).map(trim).filter(Boolean).flatMap((p, i) => (p === "()" ? [] : [[true, String(i)]]));
  } else {
    const name = trim(of.split("<")[0]);
    const block = structs.find((s) => firstName(s.head) === name);
    if (!block) return null;
    parts = members(chars, block, ",").filter((m) => !m.isGhost && !m.says.startsWith("PhantomData")).map((m) => [m.isPub, m.name]);
  }
  const named = [];
  for (const rest of afterResult(clauses)) {
    // `result` by itself stands for all of it.
    if (!rest.startsWith(".")) return null;
    named.push(firstName(rest.slice(1)));
  }
  // A model or a ghost can stand for any of the fields.
  if (!named.length || !named.every((n) => parts.some((p) => p[1] === n))) return null;
  const left = parts.filter(([isPub, p]) => isPub && !named.includes(p)).map(([, p]) => `result.${p}`);
  // In the order of the struct, so that the same is said however the clauses are laid out.
  return left.length ? [`result.${parts.find(([, p]) => named.includes(p))[1]}`, left] : null;
}

// `Some` or `Ok`, if clauses say when an answer is one, and nothing of what is in it.
function valueLeft(of, clauses) {
  const kind = of.startsWith("Option<") ? "Some" : of.startsWith("Result<") ? "Ok" : "";
  if (!kind || !of.endsWith(">")) return "";
  const first = splitTopLevelCommas(of.slice(7, -1))[0];
  if (first === undefined || ["()", "!", "bool"].includes(trim(first))) return "";
  let saysWhen = false;
  for (const raw of clauses) {
    let rest = normalizeWs(raw);
    for (let at; (at = findWord(rest, "result")) !== -1;) {
      const before = rest.slice(0, at);
      const after = rest.slice(at + 6);
      rest = after;
      if (before.endsWith(".")) return "";
      if (after.startsWith(" ≡ Err ") || after.startsWith(" ≡ None")) {
        saysWhen ||= raw.includes("↔");
        continue;
      }
      // `elim result [ Some i ↦ ⊤ | None ↦ .. ]`, with nothing around it.
      if (before !== "elim " || !after.startsWith(" [ ") || !after.slice(3).endsWith(" ]")) return "";
      let isOpen = false;
      for (const arm of arms(after.slice(3, -2))) {
        const cut = arm.indexOf("↦");
        if (cut === -1) return "";
        const isIdle = trim(arm.slice(cut + 1)) === "⊤";
        if (firstName(arm.slice(0, cut)) === kind) {
          if (!isIdle) return "";
          isOpen = true;
        } else if (!isIdle) saysWhen = true;
      }
      if (!isOpen) return "";
      break;
    }
  }
  return saysWhen ? kind : "";
}

// The parts of a list between `|`, outside of brackets.
function arms(list) {
  const out = [];
  let depth = 0;
  let from = 0;
  for (let i = 0; i < list.length; i += 1) {
    if ("([{".includes(list[i])) depth += 1;
    else if (")]}".includes(list[i])) depth -= 1;
    else if (list[i] === "|" && depth === 0) {
      out.push(list.slice(from, i));
      from = i + 1;
    }
  }
  return [...out, list.slice(from)];
}

// `0 ≤ have - cost`: numbers in a contract stop at 0, so this holds for any two of them.
function neverBelow(decls, say) {
  for (const decl of decls) {
    const types = `${decl.params} ${decl.returnType ?? ""}`;
    if (["i8", "i16", "i32", "i64", "i128", "isize", "f32", "f64"].some((t) => has(types, t))) continue;
    for (const clause of decl.clauses) {
      const body = normalizeWs(clause.body);
      for (let at = -1; (at = body.indexOf("0 ≤ ", at + 1)) !== -1;) {
        const last = Array.from(body.slice(Math.max(0, at - 2), at)).pop();
        if (last !== undefined && (isIdentChar(last) || ".+-*/ℤℚ".includes(last))) continue;
        const rest = Array.from(body.slice(at + 4));
        const end = rest.findIndex((c) => !(isIdentChar(c) || " .-+*".includes(c)));
        const claim = trim((end === -1 ? rest : rest.slice(0, end)).join(""));
        if (!claim.includes(" - ")) continue;
        say("RG061", clause.offset, `\`0 ≤ ${claim}\` always holds: a number in a contract stops at 0, so a larger one taken from a smaller one leaves 0. Compare the two, as in \`b ≤ a\`.`);
        break;
      }
    }
  }
}

// `type u32 = u8;`: a name that every reader takes for another type.
const KNOWN = ["u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64", "i128", "isize", "bool", "char", "str", "f32", "f64"];
function otherTypes(chars, say) {
  for (const word of ["type", "struct", "enum"]) {
    for (const at of lineStarts(chars, word)) {
      const name = firstName(text(chars, at, at + 60));
      if (KNOWN.includes(name)) say("RG061", at, `This makes \`${name}\` another type than the language's, for all that comes after it here. Each contract with a \`${name}\` says something else than it seems to.`, "high");
    }
  }
}

// Whether a clause holds for whatever it is about, once `(i : ℕ) →` and lengths are read.
function alwaysHolds(body, decl) {
  // That a slice keeps its length is known, but said in so many honest contracts (RG016).
  if (body.includes(".new") && body.includes(".old")) return false;
  const vars = new Set();
  const counts = [];
  const answer = trim(decl.returnType ?? "");
  for (const [name, of] of [...params(decl), ...(answer.startsWith("[") ? [["result", answer]] : [])]) {
    const bare = trim(of.replace(/^&+/, "").trimStart().replace(/^mut /, ""));
    if (unsignedTypeMax(bare) && bare === of) vars.add(name);
    const semi = bare.startsWith("[") && bare.endsWith("]") ? bare.lastIndexOf(";") : -1;
    const size = semi === -1 ? "" : trim(bare.slice(semi + 1, -1));
    for (const part of ["", ".now", ".old", ".new"]) {
      // A slice keeps its length, and an array has it in its type.
      counts.push([name + part, /^\d{1,29}$/.test(size) ? size : `size_of_${name}_${bare.startsWith("[") ? "" : part.slice(1)}`]);
    }
  }
  let rest = normalizeWs(body);
  // The longest name first, so that `x.now` isn't taken for `x`.
  counts.sort(([a], [b]) => encoder.encode(b).length - encoder.encode(a).length || byBytes(a, b));
  const isPart = (c) => c !== undefined && (isIdentChar(c) || c === ".");
  for (const [what, stands] of counts) {
    const mark = `length ${what}`;
    let out = "";
    for (let at; (at = rest.indexOf(mark)) !== -1; rest = rest.slice(at + mark.length)) {
      const isWhole = !isPart(Array.from(rest.slice(at + mark.length, at + mark.length + 2))[0]) && !isPart(Array.from(rest.slice(Math.max(0, at - 2), at)).pop());
      out += rest.slice(0, at) + (isWhole ? stands : mark);
    }
    rest = out + rest;
    if (stands.startsWith("size_of_")) vars.add(stands);
  }
  const bound = [];
  while (rest.startsWith("(")) {
    const at = rest.indexOf(" : ℕ) ");
    const names = at === -1 ? "" : rest.slice(1, at);
    if (at === -1 || !Array.from(names).every((c) => isIdentChar(c) || c === " ")) break;
    bound.push(...wordsOf(names));
    const after = rest.slice(at + 6);
    if (after.startsWith("× ")) {
      // There is always a larger number.
      const claim = after.slice(2);
      const name = wordsOf(names).pop() ?? "";
      return ["<", "≤"].some((sign) => {
        const cut = claim.indexOf(sign);
        if (cut === -1) return false;
        const small = claim.slice(0, cut);
        return trim(claim.slice(cut + 1)) === name && Array.from(trim(small)).every((c) => isIdentChar(c) || " .+*".includes(c)) && !has(small, name);
      });
    }
    if (!after.startsWith("→ ")) return false;
    rest = after.slice(2);
  }
  if (!bound.length && !body.includes("length ")) return false;
  for (const n of bound) vars.add(n);
  return evalTruth(rest, vars) === "true";
}

// Types that no value can have, and invariants that say nothing.
function types(chars, structs, empty, say) {
  for (const block of structs) {
    const name = firstName(block.head);
    const all = members(chars, block, ",");
    const vars = new Map(all.filter((m) => !m.isGhost && unsignedTypeMax(m.says)).map((m) => [m.name, unsignedTypeMax(m.says).max]));
    const ghosts = all.filter((m) => m.isGhost);
    let isNone = false;
    for (const g of ghosts) {
      const is = truth(g.says, vars);
      if (is === "false") {
        isNone = true;
        say("RG058", g.at, `No value meets the invariant \`${normalizeWs(g.says)}\` of \`${name}\`, so there is no \`${name}\`. A function that takes one can promise anything, and Rattle proves it.`);
      } else if (is === "true") say("RG020", g.at, `The invariant \`${g.name}\` of \`${name}\` always holds, so it says nothing of a value.`);
    }
    // Each may be possible, and all of them together not.
    if (!isNone && ghosts.length > 1 && truth(ghosts.map((g) => `(${g.says})`).join(" × "), vars) === "false") {
      say("RG058", ghosts[0].at, `No value meets all the invariants of \`${name}\` at once, so there is no \`${name}\`. A function that takes one can promise anything, and Rattle proves it.`);
    }
    const m = all.find((f) => !f.isGhost && empty.has(trim(f.says.replace(/^&+/, ""))));
    if (m) say("RG058", m.at, `\`${name}\` has a field of type \`${m.says}\`, which has no values, so there is no \`${name}\`. A function that takes one can promise anything, and Rattle proves it.`);
  }
}

// `ghost law: { ⊥ }` in a trait, which no type can have.
function laws(chars, traits, say) {
  for (const block of traits) {
    const name = firstName(block.head);
    for (const m of members(chars, block, ";")) {
      if (m.isGhost && truth(m.says, new Map()) === "false") say("RG058", m.at, `No type can have the \`${m.name}\` that \`${name}\` asks for, so nothing can implement it. A function for \`T: ${name}\` can promise anything, and Rattle proves it.`);
    }
  }
}

// The parameters as [name, type], without `mut`.
function params(decl) {
  const out = [];
  let [depth, from, before] = [0, 0, " "];
  for (let i = 0; i <= decl.params.length; i += 1) {
    const c = i === decl.params.length ? "," : decl.params[i];
    if ("([{<".includes(c)) depth += 1;
    else if (c === ">" && before === "-") {
      // `->` closes nothing.
    } else if (")]}>".includes(c)) depth -= 1;
    else if (c === "," && (depth <= 0 || i === decl.params.length)) {
      const part = decl.params.slice(from, i);
      const colon = part.indexOf(":");
      if (colon !== -1) out.push([trim(trim(part.slice(0, colon)).replace(/^mut /, "")), trim(part.slice(colon + 1))]);
      from = i + 1;
    }
    before = c;
  }
  return out;
}

const bodies = (decl, keyword) => decl.clauses.filter((c) => c.keyword === keyword);

// What a function asks of its callers that nobody can give.
function headers(chars, decls, empty, say) {
  for (const decl of decls.filter((d) => d.has("ensures") && d.returnType !== "!")) {
    let rest = text(chars, decl.offset, decl.headerEnd);
    for (let at; (at = findWord(rest, "ghost")) !== -1;) {
      rest = rest.slice(at + "ghost".length);
      const colon = rest.indexOf(":");
      if (colon === -1) break;
      const name = trim(rest.slice(0, colon));
      const of = rest.slice(colon + 1).trimStart();
      if (!of.startsWith("{")) continue;
      if (areNames(name) && truth(of.slice(1).split("}")[0], new Map()) === "false") say("RG058", decl.offset, `No caller can give the ghost \`${name}\` that \`${decl.name}\` asks for, so it can promise anything, and Rattle proves it.`);
    }
    const all = params(decl);
    for (const [name, of] of all) {
      const bare = trim(of.replace(/^&+/, ""));
      if (empty.has(bare)) say("RG058", decl.offset, `\`${name}\` is a \`${bare}\`, which has no values, so nobody can call \`${decl.name}\`. It can promise anything, and Rattle proves it.`, "medium");
      // `[T; 4]` has 4, whatever a clause asks.
      const semi = bare.startsWith("[") && bare.endsWith("]") ? bare.lastIndexOf(";") : -1;
      const size = semi === -1 ? "" : trim(bare.slice(semi + 1, -1));
      if (!/^\d{1,30}$/.test(size)) continue;
      const count = BigInt(size);
      const isOther = (c) => {
        const at = c.indexOf("≡");
        if (at === -1) return false;
        const [what, n] = [trim(c.slice(0, at)), trim(c.slice(at + 1))];
        return (what === `length ${name}` || what === `length ${name}.now`) && /^\d{1,30}$/.test(n) && BigInt(n) !== count;
      };
      for (const clause of bodies(decl, "requires")) {
        if (splitConjuncts(clause.body).some(isOther)) say("RG002", clause.offset, `Contradictory precondition \`requires { ${normalizeWs(clause.body)} }\`: \`${name}\` has ${count} items, whatever it is given. Any contract holds then.`);
      }
    }
    // A `&mut [T]` can't change its length.
    const ensures = bodies(decl, "ensures");
    const slices = all.filter(([, of]) => /^&*\s*mut\s*\[/.test(of)).map(([name]) => name);
    const isLength = (c) => slices.some((x) => c === `length ${x}.new ≡ length ${x}.old` || c === `length ${x}.old ≡ length ${x}.new`);
    const parts = ensures.flatMap((c) => splitConjuncts(c.body));
    if (parts.length && parts.every(isLength) && ensures.every((c) => !c.io)) say("RG016", ensures[0].offset, `\`${decl.name}\` says only that a slice keeps its length, which every \`&mut [T]\` does. What is in it can be anything.`);
  }
}

// Where a word starts that is outside of all braces of a body.
function atTop(body, word) {
  const out = [];
  let depth = 0;
  let before = "";
  let i = 0;
  for (const c of body) {
    if (depth === 0 && body.startsWith(word, i) && (before === "" || !isIdentChar(before))) out.push(i);
    depth += (c === "{") - (c === "}");
    before = c;
    i += c.length;
  }
  return out;
}

// Whether code before a place may end the function, or skip what comes there.
const mayLeave = (t) => t.includes("?") || t.includes("|") || t.includes("&&") || has(t, "return");

// The first function that a body calls whatever happens, if it is a plain call, or null.
function alwaysCalls(body, names) {
  let [depth, start, before, i] = [0, -1, "", 0];
  for (const c of `${body} `) {
    if (isIdentChar(c)) {
      if (start === -1) start = i;
      i += c.length;
      continue;
    }
    if (start !== -1) {
      const word = body.slice(start, i);
      // `return f(x);` at the top calls `f` too.
      if (word === "return" && depth !== 0) return null;
      const isPlain = !".:!".includes(body[start - 1] ?? " ") && before !== "fn";
      if (depth === 0 && isPlain && /^\s*\(/.test(body.slice(i, i + 200)) && names.has(word)) return word;
      // What comes after an answer doesn't run.
      if (before === "return" && !names.has(word)) return null;
      before = word;
      start = -1;
    }
    // Whatever comes after one of these may not run.
    if (c === "?" || c === "|" || body.startsWith("&&", i)) return null;
    depth += (c === "{") - (c === "}");
    i += c.length;
  }
  return null;
}

// Whether code loops forever whatever happens, and if so, whether the loop does nothing.
function neverEnds(body, depth) {
  if (depth > 8) return null;
  const inside = (from) => {
    const inner = Array.from(from.trimStart());
    const close = inner[0] === "{" ? closingBrace(inner, 0) : -1;
    return close === -1 ? null : [text(inner, 1, close), text(inner, close + 1, inner.length)];
  };
  for (const w of ["loop", "while true", "while !false"]) {
    for (const at of atTop(body, w)) {
      const found = inside(body.slice(at + w.length));
      if (found && !mayLeave(body.slice(0, at)) && !has(found[0], "break") && !has(found[0], "return") && !found[0].includes("?")) return trim(found[0]) === "";
    }
  }
  // `{ loop {} }`, and an `if` whose branches both loop.
  const all = trim(body);
  const block = inside(all);
  if (block) return neverEnds(block[0], depth + 1);
  if (!all.startsWith("if ") || mayLeave(all) || !all.includes("{")) return null;
  const yes = inside(all.slice(all.indexOf("{")));
  if (!yes || !yes[1].trimStart().startsWith("else")) return null;
  const no = yes[1].trimStart().slice(4).trimStart();
  const first = neverEnds(yes[0], depth + 1);
  const other = no.startsWith("if ") ? neverEnds(no, depth + 1) : inside(no) && neverEnds(inside(no)[0], depth + 1);
  return first === null || other === null ? null : first && other;
}

// Code that gives no answer, whatever it gets. A contract is about the answers.
function neverAnswers(chars, decls, impls, traits, allTotal, say) {
  const isIn = (d) => (b) => b.open < d.offset && d.offset < b.end;
  const isFree = (d) => !impls.some(isIn(d)) && !traits.some(isIn(d));
  // Two of one name are in two modules, and a call can be of either.
  const seen = new Map();
  for (const d of decls) seen.set(d.name, (seen.get(d.name) ?? 0) + 1);
  const names = new Set(decls.filter((d) => seen.get(d.name) === 1 && isFree(d)).map((d) => d.name));
  const calls = new Map();
  const told = [];
  const isPromised = (d) => d.clauses.some((c) => c.keyword === "ensures" && !c.io);
  for (const decl of decls) {
    // A proof that it ends or never panics can't be had for any of these.
    if (decl.isTotal || (allTotal && !decl.isPartial) || decl.returnType === "!") continue;
    const end = chars[decl.headerEnd] === "{" ? closingBrace(chars, decl.headerEnd) : -1;
    if (end === -1) continue;
    const body = text(chars, decl.headerEnd + 1, end);
    if (names.has(decl.name)) {
      const next = alwaysCalls(body, names);
      if (next !== null) calls.set(decl.name, next);
    }
    if (!isPromised(decl)) continue;
    const returns = decl.returnType !== null && decl.returnType !== undefined && decl.returnType !== "()";
    const endless = neverEnds(body, 0);
    // A server's loop does its work until someone stops it.
    if (endless !== null && (returns || endless)) {
      told.push([decl, "loops forever"]);
      continue;
    }
    const isCalm = decl.prefix.includes("#[never_panics") || decl.has("panics_only_if");
    const stops = ["panic!", "unreachable!"].some((w) => atTop(body, w).some((at) => !mayLeave(body.slice(0, at)))) ||
      atTop(body, "assert!").some((at) => /^\s*\(\s*false\s*[),]/.test(body.slice(at + "assert!".length)) && !mayLeave(body.slice(0, at)));
    if (stops && !isCalm && returns) told.push([decl, "always panics"]);
  }
  for (const decl of decls) {
    const first = calls.get(decl.name);
    if (first === undefined || !isPromised(decl)) continue;
    let at = first;
    for (let steps = 0; at !== decl.name && steps < 20 && calls.has(at); steps += 1) at = calls.get(at);
    if (at === decl.name) told.push([decl, first === decl.name ? "always calls itself" : `always calls \`${first}\`, which leads back to it`]);
  }
  told.sort(([a], [b]) => a.offset - b.offset);
  for (const [decl, how] of told) say("RG059", decl.offset, `\`${decl.name}\` ${how}, so it never gives an answer. Its contract is about the answers that it gives, so Rattle proves any contract for it.`);
}
const encoder = new TextEncoder();
function byBytes(a, b) {
  const [x, y] = [encoder.encode(a), encoder.encode(b)];
  for (let i = 0; i < Math.min(x.length, y.length); i += 1) if (x[i] !== y[i]) return x[i] - y[i];
  return x.length - y.length;
}

// `impl<T: Copy> Trait for Name<T>` is about `Name`.
function subject(header) {
  let of = header.trimStart();
  if (of.startsWith("<")) {
    let [depth, stop] = [0, -1];
    for (let i = 0; i < of.length && stop === -1; i += 1) {
      depth += (of[i] === "<") - (of[i] === ">");
      if (depth === 0) stop = i;
    }
    of = stop === -1 ? "" : of.slice(stop + 1);
  }
  const at = findWord(of, "for");
  return firstName(at === -1 ? of : of.slice(at + 3));
}

// `impl Model for Bag { ghost Bag = { λ n. 0 } }`: clauses see the same of every value.
function models(chars, impls, structs, traits, say) {
  for (const block of impls) {
    const at = findWord(block.head, "for");
    if (at === -1) continue;
    const isModel = has(block.head.slice(0, at), "Model");
    const name = subject(block.head);
    const hasField = structs.filter((s) => firstName(s.head) === name).some((s) => members(chars, s, ",").some((m) => !m.isGhost && !m.says.startsWith("PhantomData")));
    for (const part of text(chars, block.open + 1, block.end).split(";")) {
      const eq = part.indexOf("=");
      if (eq === -1) continue;
      const words = wordsOf(part.slice(0, eq));
      const member = words.at(-1);
      if (words.at(-2) !== "ghost" || (isModel && member !== name)) continue;
      const right = trim(part.slice(eq + 1));
      if (right.length < 2 || !right.startsWith("{") || !right.endsWith("}")) continue;
      const says = trim(right.slice(1, -1));
      const dot = says.indexOf(".");
      if (!says.startsWith("λ") || dot === -1) continue;
      const [taken, shows] = [says.slice(1, dot), says.slice(dot + 1)];
      const isPlain = Array.from(taken).every((c) => isIdentChar(c) || isSpace(c));
      // What is about something else than the type itself can be hidden by an empty one too.
      const isOfOther = !isModel && traits.filter((t) => has(block.head.slice(0, at), firstName(t.head)))
        .some((t) => members(chars, t, ";").some((m) => m.isGhost && m.name === member && !has(m.says, "Self")));
      if ((!hasField && !isOfOther) || !isPlain || wordsOf(taken).some((w) => has(shows, w))) continue;
      const size = Array.from(member).length;
      let line = 0;
      for (let i = block.open; i + size <= block.end; i += 1) {
        if (text(chars, i, i + size) === member) {
          line = i - block.open;
          break;
        }
      }
      // Such as `refl`, which is a proof and hides nothing.
      if (!isModel && !/^(true|false|⊤|⊥|\[\]|\d*)$/.test(trim(shows))) continue;
      if (!isModel) {
        say("RG060", block.open + line, `\`${member}\` is \`${normalizeWs(shows)}\` here, whatever it is given. So each contract of the trait that goes by \`${member}\` says the same of every \`${name}\`.`, "low");
        continue;
      }
      // `tt` says itself that there is nothing to see.
      say("RG060", block.open + line, `A clause sees \`${normalizeWs(shows)}\` in place of every \`${name}\`, whatever is in it. So \`result ≡ x\` holds for any two of them, and no contract can tell a right one from a wrong one.`, trim(shows) === "tt" ? "low" : undefined);
    }
  }
}

// An `impl` whose parameters have the trait's names in another order, or that drops a mark.
function swapped(chars, decls, impls, traits, allTotal, say) {
  for (const block of impls) {
    const at = findWord(block.head, "for");
    if (at === -1) continue;
    // `<T: Copy> path::Pick<u8> for S`
    let depth = 0;
    let plain = "";
    for (const c of block.head.slice(0, at)) {
      depth += c === "<";
      if (depth === 0) plain += c;
      depth -= c === ">";
    }
    const of = trim(trim(plain).split("::").pop());
    const tr = traits.find((t) => firstName(t.head) === of);
    if (!tr) continue;
    const within = (b) => decls.filter((d) => b.open < d.offset && d.offset < b.end);
    const asked = within(tr);
    for (const decl of within(block)) {
      const known = asked.find((d) => d.name === decl.name);
      if (!known) continue;
      const [here, there] = [decl, known].map((d) => params(d).map(([n]) => n));
      const isSame = [...here].sort(byBytes).join(",") === [...there].sort(byBytes).join(",");
      const isCited = known.clauses.some((c) => here.some((x, i) => i < there.length && x !== there[i] && has(c.body, there[i])));
      if (isSame && here.join(",") !== there.join(",") && isCited) {
        say("RG061", decl.offset, `\`${of}\` calls the parameters of \`${decl.name}\` \`${there.join("`, `")}\`, and here they are \`${here.join("`, `")}\`. The contract goes by the trait's names and places, so each one means the other here.`);
      }
      const isMarked = (d) => d.isTotal || d.prefix.includes("#[never_panics");
      if (chars[known.headerEnd] === "{" && isMarked(known) && !isMarked(decl) && !allTotal) {
        say("RG061", decl.offset, `\`${of}\` marks its own \`${decl.name}\` as one that ends or never panics. That doesn't bind this one, which may loop or panic.`, "low");
      }
    }
  }
}

// Clauses with words that mean something else there than in code.
function otherWords(chars, decls, structs, say) {
  const consts = lineStarts(chars, "const").map((at) => [at, firstName(text(chars, at, at + 200))]);
  const mods = blocks(chars, "mod");
  // The innermost module of a place.
  const moduleOf = (at) => mods.filter((m) => m.open < at && at < m.end).reduce((a, b) => (!a || b.open >= a.open ? b : a), null);
  const lineBefore = (at) => {
    const start = Math.max(0, chars.lastIndexOf("\n", at - 1));
    const above = start === 0 ? 0 : chars.lastIndexOf("\n", start - 1) + 1;
    return text(chars, above, start);
  };
  const owned = new Set(structs.filter((s) => members(chars, s, ",").some((m) => m.isGhost)).map((s) => firstName(s.head)));
  for (const decl of decls) {
    const end = chars[decl.headerEnd] === "{" ? closingBrace(chars, decl.headerEnd) : -1;
    const code = end === -1 ? "" : text(chars, decl.headerEnd, end);
    const taken = params(decl).map(([n]) => n);
    for (const clause of decl.clauses) {
      const { body } = clause;
      const push = (message, severity) => say("RG061", clause.offset, message, severity);
      for (const name of cited(body, "types.")) {
        const here = moduleOf(decl.offset);
        if (here && consts.some(([at, n]) => n === name && moduleOf(at)?.open === here.open)) {
          const of = firstName(here.head);
          push(`\`types.${name}\` is the constant of the crate's root, and \`${of}\` has a \`${name}\` of its own. For that one, write \`types.${of}-${name}\`.`);
        }
        const c = consts.find(([, n]) => n === name);
        if (c) {
          const semi = chars.indexOf(";", c[0]);
          const value = semi === -1 ? "" : text(chars, c[0], semi);
          const above = lineBefore(c[0]);
          if (above.includes("cfg(test)") || above.includes("cfg(not(test))") || value.replaceAll(" ", "").includes("cfg!(test)")) {
            push(`\`types.${name}\` has another value in a test build, so a test proves another contract than the program has.`);
          }
        }
      }
      // `a ^ b` in both, and only one of them is an exclusive or.
      const caret = body.indexOf("^");
      if (caret !== -1 && !/[2)\]]$/.test(body.slice(0, caret).trimEnd()) && (code.includes(" ^ ") || code.includes("^="))) {
        push("`^` is a power in a contract, and an exclusive or in code. The two say different things here.");
      }
      if (clause.keyword !== "ensures" || clause.io) continue;
      // Every length is a natural number.
      const idle = sides(body)?.find((p) => /^0 ≤ length |^length .* ≥ 0$/su.test(normalizeWs(p)));
      if (idle !== undefined) {
        say("RG001", clause.offset, `Vacuous postcondition \`ensures { ${normalizeWs(body)} }\`: \`${trim(idle)}\` holds for every list, and one side of a \`⊎\` is enough.`);
        continue;
      }
      // Beside a clause that says something, it is only a word too many.
      if (decl.clauses.filter((c) => c.keyword === "ensures").length === 1 && alwaysHolds(body, decl)) {
        say("RG001", clause.offset, `Vacuous postcondition \`ensures { ${normalizeWs(body)} }\` holds whatever the numbers in it are, so it says nothing of the answer.`);
        continue;
      }
      const settled = normalizeWs(body);
      if (settled.startsWith("result ≡ true ↔ ") && alwaysHolds(settled.slice(16), decl)) {
        say("RG061", clause.offset, "What stands after the `↔` always holds, so this only says that the answer is `true`.");
      }
      // Only a `λ` that is applied on the spot: one that is handed on is a relation.
      const lambda = normalizeWs(body).startsWith("(λ ") ? normalizeWs(body).slice(3).split(".")[0] : "";
      if (!/[→×]/.test(lambda) && has(lambda, "result")) {
        say("RG021", clause.offset, "`λ result.` takes the name for something else, so what follows isn't about the answer of this function.");
      }
      const part = alone(body, taken);
      if (part !== null) push(`\`${part}\` says nothing of this call: not of \`result\`, and not of what it was given. If it holds at all, it always does, and then the whole clause does too.`);
      const name = madeUp(body, owned);
      if (name !== null) push(`\`(.. : types.${name}) ×\` can be met with a \`${name}\` that no program could make, since a clause ignores its invariant. Ask for the invariant beside it.`, "low");
    }
  }
}

// The names after a prefix such as `types.`, once each.
function cited(body, prefix) {
  const out = [];
  for (let at = body.indexOf(prefix); at !== -1; at = body.indexOf(prefix, at + prefix.length)) {
    const before = Array.from(body.slice(Math.max(0, at - 2), at)).pop();
    if (before !== undefined && (isIdentChar(before) || before === ".")) continue;
    const name = firstName(body.slice(at + prefix.length));
    // `types.window-LIMIT` is another.
    if (name && body[at + prefix.length + name.length] !== "-" && !out.includes(name)) out.push(name);
  }
  return out;
}

// The sides of the `⊎` that a claim is, if it is one as a whole, or null.
function sides(body) {
  const parts = [];
  let [depth, from] = [0, 0];
  for (let i = 0; i < body.length; i += 1) {
    const c = body[i];
    if ("([{".includes(c)) depth += 1;
    else if (")]}".includes(c)) depth -= 1;
    // These reach over a `⊎`.
    else if (depth === 0 && "→↔λ|×".includes(c)) return null;
    else if (depth === 0 && c === "⊎") {
      parts.push(body.slice(from, i));
      from = i + 1;
    }
  }
  parts.push(body.slice(from));
  return parts.length > 1 ? parts : null;
}

// A side of `⊎` that is one definition with nothing given to it.
function alone(body, taken) {
  const parts = sides(body);
  if (!parts || taken.every((t) => !has(body, t))) return null;
  return parts.map(trim).find((p) => /^specs\.\p{Alphabetic}/u.test(p) && Array.from(p.slice(6)).every((c) => isIdentChar(c) || c === "-" || c === ".")) ?? null;
}

// `(it : types.Tally) ×`, where that type has an invariant.
function madeUp(body, owned) {
  const sign = ": types.";
  for (let at = body.indexOf(sign); at !== -1; at = body.indexOf(sign, at + sign.length)) {
    const name = firstName(body.slice(at + sign.length));
    const rest = body.slice(at + sign.length).trimStart().slice(name.length).trimStart();
    if (rest.startsWith(")") && rest.slice(1).trimStart().startsWith("×") && owned.has(name)) return name;
  }
  return null;
}
