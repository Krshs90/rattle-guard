// Writes the laziest wrong function that still meets a contract. If one exists,
// a proof of the contract doesn't tell it from yours. The same code as
// `src/cheat.rs`; `scripts/check_parity.mjs` compares the two.
import { withMacros } from "./macros.js";
import { cleanRt, normalizeWs } from "./engine.js";
import { NOTHING, bool, evaluate, list, num } from "./eval.js";
import {
  allowsFor, answersTried, callOf, constantsOf, ensuresText, functionsOf, inputsOf, isPlainType, judge, scopeOf, show,
} from "./passes.js";
import { laziest, judgeChanged } from "./changed.js";
import { crateOf, readSpecs } from "./specs.js";
import { returned } from "./suggest.js";

const U32 = (1n << 32n) - 1n;
const MOST = { u8: 255n, u16: 65535n, u32: U32, u64: (1n << 64n) - 1n, u128: (1n << 128n) - 1n };

const sameType = (a, b) => a === b || Boolean(a?.maybe && a.maybe === b?.maybe) || Boolean(a?.list && a.list === b?.list);

// The type's own name, since two can have one largest value that is tried.
const nameOf = (contract) => normalizeWs(contract.resultName).replace(/^Option<(.*)>$/, "$1").trim();

// An answer as Rattle code.
function codeOf(e, contract) {
  const part = (x) => codeOf(x, contract);
  if (e.is?.t === "num" && e.is.v > 1n && MOST[nameOf(contract)] === e.is.v) return `${nameOf(contract)}::MAX`;
  if (e.is?.t === "list") return "Vec::new()";
  if (e.is) return show(e.is);
  if (e.name !== undefined) {
    if (!e.name.endsWith(".now")) return e.name;
    const name = e.name.slice(0, -4);
    return contract.result.list ? `${name}.to_vec()` : `*${name}`;
  }
  const [a, b] = (e.args ?? [e.left, e.right]).map(part);
  if (e.op) return `${a}.saturating_sub(${b})`;
  if (e.call === "Some") return `Some(${a})`;
  if (e.call === "not") return `!${a}`;
  if (e.call === "min" || e.call === "max") return `${a}.${e.call}(${b})`;
  return `${a} ${{ ltb: "<", leb: "<=", eqb: "==" }[e.call] ?? "&"} ${b}`;
}

// What a lazy function could return, the laziest first.
function answersOf(contract) {
  const { params, result } = contract;
  // A `usize` and a `u32` have one largest value to try, but aren't one type.
  const of = (type, typeName) => params.filter((p) => sameType(p.type, type) && isSize(p.typeName) === isSize(typeName)).map((p) => ({ name: p.name }));
  const constants = (type) => {
    if (type === true) return [false, true].map((b) => ({ is: bool(b) }));
    const named = [...constantsOf(contract)].filter((n) => n > 1n && n < type).sort((a, b) => (a < b ? -1 : 1));
    return [0n, 1n, type, ...named].map((n) => ({ is: num(n) }));
  };
  const name = contract.resultName;
  if (result.list) return [{ is: list([]) }, ...of(result, name)];
  if (result.maybe) {
    const held = [...constants(result.maybe), ...of(result.maybe, name)];
    return [{ is: NOTHING }, ...held.map((e) => ({ call: "Some", args: [e] })), ...of(result, name)];
  }
  const own = of(result, name);
  const out = [...constants(result), ...own];
  const pairs = (names) => names.flatMap((a, i) => names.flatMap((b, j) => (i === j ? [] : [[a, b, i < j]])));
  if (result === true) {
    out.push(...own.map((e) => ({ call: "not", args: [e] })));
    const types = [];
    for (const p of params) {
      const isKnown = types.some((t) => t.type === p.type && isSize(t.typeName) === isSize(p.typeName));
      if (typeof p.type === "bigint" && !isKnown) types.push(p);
    }
    for (const { type, typeName } of types) {
      for (const [a, b, isFirst] of pairs(of(type, typeName))) {
        out.push({ call: "ltb", args: [a, b] }, { call: "leb", args: [a, b] });
        if (isFirst) out.push({ call: "eqb", args: [a, b] });
      }
    }
    return out;
  }
  for (const [a, b, isFirst] of pairs(own)) {
    if (isFirst) out.push(...["min", "max", "bit_and"].map((call) => ({ call, args: [a, b] })));
    out.push({ op: "-", left: a, right: b });
  }
  return out;
}
const isSize = (typeName) => /\busize\b/.test(typeName);

// The first of those that meets the contract for each input, and isn't what the
// body does already.
function find(contract, body) {
  const constants = constantsOf(contract);
  const inputs = inputsOf(contract, constants);
  for (const answer of answersOf(contract)) {
    let tried = 0;
    let wrong = null;
    const fits = inputs.every((input) => {
      const scope = scopeOf(contract, input);
      const value = evaluate(answer, scope);
      if (!value) return false;
      const allowed = allowsFor(contract, input, value);
      // The contract itself can't be decided there.
      if (allowed === null) return true;
      tried += 1;
      const own = body && evaluate(body, scope);
      const differs = body
        ? Boolean(own) && !(own.t === value.t && own.v === value.v)
        // Without the body, a call that has another right answer.
        : answersTried(contract, input, constants).some((r) => r.v !== value.v && allowsFor(contract, input, r) === true);
      if (differs) wrong ??= input;
      return allowed;
    });
    if (fits && tried > 0 && wrong) return { answer, input: wrong, tried };
  }
  return null;
}

// Not `main`, and not a function that takes nothing or only reads itself. What those answer comes
// from somewhere that this can't see, so a short answer can be right.
function hasInput(decl) {
  const first = normalizeWs(decl.params).replace(/,+$/, "").trim();
  const isSelf = !first.includes(",") && first.replace(/^[& ]+/, "").split(" ").at(-1) === "self" && !first.includes("mut ");
  return decl.name !== "main" && first !== "" && !isSelf;
}

// The cheats for the public contracts of one file.
export function cheatsIn(file, raw, specs) {
  const chars = Array.from(cleanRt(withMacros(raw)));
  const out = [];
  for (const f of functionsOf(raw, specs)) {
    if (f.changed) {
      const lazy = judgeChanged(f.changed).verdict === "several" ? laziest(f.changed, codeOf) : null;
      if (lazy) {
        const gives = f.decl.returnType === null ? "" : ` -> ${f.decl.returnType}`;
        out.push({
          name: f.decl.name, file, line: f.line, ensures: ensuresText(f.decl),
          code: `fn ${f.decl.name}(${normalizeWs(f.decl.params).replace(/,+$/, "")})${gives} ${lazy.code ? `{ ${lazy.code} }` : "{}"}`,
          call: lazy.call, returns: lazy.returns, yours: null, inputs_tried: lazy.tried, has_input: hasInput(f.decl), proved: false,
        });
      }
      continue;
    }
    if (!f.contract || judge(f.contract).verdict !== "several") continue;
    const contract = { ...f.contract, resultName: f.decl.returnType };
    const isPlain = isPlainType(contract.result) && contract.params.every((p) => isPlainType(p.type) && !p.name.includes("."));
    const body = isPlain ? returned(chars, f.decl, contract.params, f.decl.returnType) : null;
    const found = find(contract, body);
    if (!found) continue;
    const scope = scopeOf(contract, found.input);
    const yours = body && evaluate(body, scope);
    out.push({
      name: f.decl.name,
      file,
      line: f.line,
      ensures: ensuresText(f.decl),
      code: `fn ${f.decl.name}(${normalizeWs(f.decl.params).replace(/,+$/, "")}) -> ${f.decl.returnType} { ${codeOf(found.answer, contract)} }`,
      call: callOf(contract, found.input),
      returns: show(evaluate(found.answer, scope)),
      yours: yours ? show(yours) : null,
      inputs_tried: found.tried,
      // Where the code itself gives another answer, there is something to compare with.
      has_input: hasInput(f.decl) || (Boolean(yours) && f.decl.name !== "main"),
      proved: false,
    });
  }
  return out;
}

export function cheats(filesMap) {
  const specs = readSpecs(filesMap);
  return Object.keys(filesMap).filter((f) => f.endsWith(".rt")).sort()
    .flatMap((file) => cheatsIn(file, filesMap[file], specs.get(crateOf(file))));
}
