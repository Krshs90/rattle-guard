// Contracts of functions that change something in place, as `f(x: &mut u8)` does.
// What such a function gives is what it returns, and what each `&mut` holds
// afterwards. The same code as `src/changed.rs`; `scripts/check_parity.mjs` compares
// the two.
import { splitTopLevelCommas, trim } from "./engine.js";
import { NOTHING, bool, evaluate, isPlainName, list, num, parse, some } from "./eval.js";
import {
  areAll, blankContract, callOf, compareValues, constantsOf, ensuresText, full, inputsOf, isPlainType, least, listOf, pinnedTo,
  hiddenOf, readParams, readType, resultsOf, scopeOf, show, withParams,
} from "./passes.js";
import { citesOwn, expand } from "./specs.js";

// What a `&mut` points to, or null for another type.
function behindMut(ty) {
  const found = /^\s*&\s*(?:'[\p{Alphabetic}\p{N}\p{ID_Continue}_]*\s*)?mut\s+([^]*)$/u.exec(ty);
  return found && trim(found[1]);
}
const hasMut = (ty) => ty.includes("&mut ") || ty.includes(" mut ") || ty.includes("*mut");

export const placeOf = (out) => (out.name.endsWith(".new") ? out.name.slice(0, -4) : null);
const isSlice = (out) => placeOf(out) !== null && out.ty.startsWith("[");
const nameOf = (out) => placeOf(out) ?? "result";

// All that a function gives, if one of it is a `&mut`. Null if there is none, or if
// one is somewhere that this doesn't follow, as in `Option<&mut T>`.
export function outsOf(decl) {
  const outs = [];
  const returned = decl.returnType === null ? "()" : trim(decl.returnType);
  if (returned !== "()") {
    if (hasMut(returned)) return null;
    outs.push({ name: "result", ty: returned });
  }
  const first = outs.length;
  for (const text of splitTopLevelCommas(decl.params)) {
    const param = trim(text);
    if (!param) continue;
    const idx = param.indexOf(":");
    if (idx === -1) {
      // `self`, `&self` or `&mut self`.
      if (behindMut(param) === "self") outs.push({ name: "self.new", ty: "Self" });
      else if (param !== "self" && param !== "mut self" && !param.startsWith("&")) return null;
      continue;
    }
    const name = trim(trim(param.slice(0, idx)).replace(/^mut /, ""));
    const ty = param.slice(idx + 1);
    const inner = behindMut(ty);
    if (inner !== null) {
      if (hasMut(inner) || !isPlainName(name) || name === "result") return null;
      outs.push({ name: `${name}.new`, ty: inner });
    } else if (hasMut(ty)) return null;
  }
  // A proof by hand can say what nothing here reads.
  return outs.length > first && outs.length <= 4 && !decl.clauses.some((c) => c.keyword === "spec") ? outs : null;
}

// Whether a text has this name, and not only as a part of another.
function hasName(text, name) {
  const isPart = (c) => c !== undefined && /[\p{Alphabetic}\p{N}\p{ID_Continue}_'-]/u.test(c);
  for (let at = text.indexOf(name); at !== -1; at = text.indexOf(name, at + name.length)) {
    const before = Array.from(text.slice(Math.max(0, at - 2), at)).at(-1);
    const after = Array.from(text.slice(at + name.length, at + name.length + 2))[0];
    if (!(isPart(before) || before === ".") && !isPart(after)) return true;
  }
  return false;
}

// What the contract says outright, if it does so for all of them.
export function pinnedOuts(decl, outs) {
  const parts = [];
  for (const { name, ty } of outs) {
    const to = pinnedTo(decl, name, ty);
    if (to === null || outs.some((o) => hasName(to, o.name))) return null;
    parts.push(`${name} ≡ ${to}`);
  }
  return parts.join(" and ");
}

// The parameters that the contract says nothing about afterwards.
export function openOuts(decl, outs) {
  // A closure or a type argument may have nothing in it to change.
  const isVague = (ty) => (new TextEncoder().encode(ty).length <= 2 && /^[A-Z]/.test(ty)) || ty.startsWith("impl ") || ty.startsWith("dyn ");
  return outs.filter((o) => placeOf(o) !== null && !isVague(o.ty) && !decl.clauses.some((c) => hasName(c.body, o.name))).map(placeOf);
}

// `x.new` as a name, and `x.old` as `x.now`. A clause about what comes after has no
// `x.now`, and one about what was before no `x.new`. Null for another one.
function rename(e, outs, isAfter) {
  const all = (items) => {
    const out = items.map((x) => rename(x, outs, isAfter));
    return out.includes(null) ? null : out;
  };
  if (e.own !== undefined) {
    const dot = e.own.indexOf(".");
    const home = e.own.slice(0, dot);
    if (dot !== -1 && outs.some((o) => placeOf(o) === home)) {
      const part = e.own.slice(dot + 1);
      if (e.args.length) return null;
      if (part === "new" && isAfter) return { name: e.own };
      if (part === "old") return { own: `${home}.now`, args: [] };
      return part === "now" && !isAfter ? e : null;
    }
    const args = all(e.args);
    return args && { own: e.own, args };
  }
  if (e.args) {
    const args = all(e.args);
    return args && { ...e, args };
  }
  if (e.elim) {
    const of = rename(e.elim, outs, isAfter);
    const bodies = all(e.cases.map(([, body]) => body));
    return of && bodies && { elim: of, cases: e.cases.map(([p], i) => [p, bodies[i]]) };
  }
  if (!e.op) return e;
  const both = all([e.left, e.right]);
  return both && { op: e.op, left: both[0], right: both[1] };
}

const scopeFor = (changed, inputs, given) => {
  const scope = scopeOf(changed.base, inputs);
  changed.outs.forEach((o, i) => scope.set(o.name, given[i]));
  return scope;
};

export function readChanged(decl, line, specs, outs) {
  const typed = outs.map((o) => ({ ...o, type: readType(o.ty) }));
  if (typed.some((o) => o.type === null)) return null;
  // As if each `&mut` were a `&`, which has `x.now`.
  const plain = splitTopLevelCommas(decl.params).map((p) => {
    const idx = p.indexOf(":");
    const inner = idx === -1 ? null : behindMut(p.slice(idx + 1));
    return inner === null ? p : `${p.slice(0, idx)}: &${inner}`;
  }).join(", ");
  const params = readParams({ ...decl, params: plain });
  if (!params) return null;
  const base = { ...blankContract(decl.name, line, params, typed[0].type), ensures: [], hidden: hiddenOf({ ...decl, params: plain }) };
  for (const { keyword, io, body } of decl.clauses) {
    if (!io && (keyword === "ensures" || keyword === "requires")) {
      let expr = parse(body);
      expr &&= rename(expr, outs, keyword === "ensures");
      expr &&= withParams(expr, params);
      if (expr && citesOwn(expr)) expr = specs ? expand(specs, expr) : null;
      if (!expr) return null;
      base[keyword].push(expr);
    } else if (keyword !== "panics_only_if" && keyword !== "total_if") return null;
  }
  if (!base.ensures.length) return null;
  // The places that the contract never speaks of.
  const changed = { base, outs: typed, open: openOuts(decl, outs) };
  const areClaims = (of) => {
    const scope = scopeFor(changed, params.map((p) => of(p.type)), typed.map((o) => of(o.type)));
    return [...base.requires, ...base.ensures].every((e) => evaluate(e, scope)?.t === "prop");
  };
  return areClaims(least) && areClaims(full) ? changed : null;
}

const allowsAll = (changed, inputs, given) => areAll(changed.base.ensures, scopeFor(changed, inputs, given));

// What a `&mut` held before.
function beforeOf(changed, out, inputs) {
  const at = changed.base.params.findIndex((p) => p.name === `${placeOf(out)}.now`);
  return at === -1 ? null : inputs[at];
}

function callsOf(changed, constants) {
  const all = inputsOf(changed.base, constants);
  return changed.outs.length > 1 ? all.slice(0, 24) : all;
}

// The answers to try, each with one value for each thing that it gives.
function answersOf(changed, inputs, constants) {
  const { outs, base } = changed;
  const most = [0, Infinity, 63, 15, 7][outs.length];
  let all = [[]];
  for (const out of outs) {
    let values = resultsOf({ ...base, result: out.type }, inputs, constants, outs.length === 1);
    // Leaving it as it was is always worth a try.
    const old = beforeOf(changed, out, inputs);
    if (old) values = [old, ...values.filter((v) => !(v.t === old.t && v.v === old.v))];
    // `[T]` keeps its length.
    if (isSlice(out) && old) values = values.filter((v) => v.items.length === old.items.length);
    values = values.slice(0, most);
    if (outs.length === 1) values.sort(compareValues);
    all = all.flatMap((head) => values.map((v) => [...head, v]));
  }
  return all;
}

const triesAll = ({ outs }) => outs.length === 1 && [true, 255n].includes(outs[0].type.maybe ?? outs[0].type);
const showAll = (changed, given) => changed.outs.map((o, i) => `${nameOf(o)} = ${show(given[i])}`).join(" and ");

function listed(changed, fit) {
  if (changed.outs.length === 1) return `${nameOf(changed.outs[0])} = ${listOf(fit.map((row) => row[0]))}`;
  const out = fit.slice(0, 2).map((row) => showAll(changed, row));
  if (fit.length > 2) out.push("something else");
  return out.join(", or ");
}

export function judgeChanged(changed) {
  const constants = constantsOf(changed.base);
  let several = null;
  let nothing = null;
  let unsure = false;
  let decided = 0;
  let wrong = 0;
  let refused = 0;
  each: for (const input of callsOf(changed, constants)) {
    const tried = answersOf(changed, input, constants);
    const fit = [];
    for (const given of tried) {
      const allowed = allowsAll(changed, input, given);
      if (allowed === null) continue each;
      if (allowed) fit.push(given);
    }
    decided += 1;
    if (!fit.length) {
      if (!triesAll(changed)) unsure = true;
      else nothing ??= { verdict: "nothing", call: callOf(changed.base, input) };
      continue;
    }
    wrong += tried.length - 1;
    refused += tried.length - fit.length;
    if (fit.length > 1) several ??= { verdict: "several", tried_all: triesAll(changed), call: callOf(changed.base, input), answers: listed(changed, fit) };
  }
  if (several) return { ...several, strength: Math.floor((refused * 100) / Math.max(wrong, 1)) };
  if (nothing) return nothing;
  return unsure || !decided ? { verdict: "unknown" } : { verdict: "one", inputs_tried: decided };
}

// The verdict for a function that changes something, whatever its types.
export function verdictOfChanged(decl, outs, changed) {
  const known = changed && judgeChanged(changed);
  if (known && known.verdict !== "unknown") return known;
  const places = openOuts(decl, outs);
  if (places.length && ensuresText(decl).length) return { verdict: "open", places };
  const to = pinnedOuts(decl, outs);
  return to === null ? { verdict: "unknown" } : { verdict: "pinned", to };
}

const U32 = (1n << 32n) - 1n;
const KEEP = { keep: true };

// What could be left in a place or returned, the laziest first.
function stepsFor(changed, out) {
  const { base, outs } = changed;
  const { type, ty } = out;
  // Where nothing asks for that, leaving it alone would be right, so it comes last.
  const isOpen = placeOf(out) !== null && changed.open.includes(placeOf(out));
  const steps = placeOf(out) === null || isOpen ? [] : [KEEP];
  if (isSlice(out)) return [KEEP];
  // Another place may have changed by then, so only what stays as it is.
  const isChanged = (name) => outs.some((o) => placeOf(o) !== null && name === `${placeOf(o)}.now`);
  const isSize = (name) => /\busize\b/.test(name);
  const same = (a, b) => a === b || Boolean(a?.maybe && a.maybe === b?.maybe) || Boolean(a?.list && a.list === b?.list);
  const names = (wanted) => base.params
    .filter((p) => same(p.type, wanted) && isSize(p.typeName) === isSize(ty) && !isChanged(p.name)).map((p) => ({ name: p.name }));
  const plain = (wanted) => [...(wanted === true ? [bool(false), bool(true)] : [0n, 1n, wanted > U32 && isSize(ty) ? U32 : wanted].map(num)).map((is) => ({ is })), ...names(wanted)];
  if (type.list) steps.push({ is: list([]) });
  else if (type.maybe) steps.push({ is: NOTHING }, ...plain(type.maybe).map((e) => (e.is ? { is: some(e.is) } : { call: "Some", args: [e] })));
  else steps.push(...plain(type));
  if (!isPlainType(type)) steps.push(...names(type));
  return [...steps.slice(0, outs.length === 1 ? 40 : 8), ...(isOpen ? [KEEP] : [])];
}

// The laziest thing that meets the contract for each call, where another answer is
// right too. `codeOf` writes one value.
export function laziest(changed, codeOf) {
  const { base, outs } = changed;
  const constants = constantsOf(base);
  const inputs = callsOf(changed, constants);
  let all = [[]];
  for (const out of outs) {
    const steps = stepsFor(changed, out);
    all = all.flatMap((head) => steps.map((s) => [...head, s]));
  }
  for (const steps of all) {
    let tried = 0;
    let wrong = null;
    const fits = inputs.every((input) => {
      const scope = scopeOf(base, input);
      const given = steps.map((step, i) => (step.keep ? beforeOf(changed, outs[i], input) : evaluate(step, scope)));
      if (given.includes(null)) return false;
      const allowed = allowsAll(changed, input, given);
      if (allowed === null) return true;
      tried += 1;
      if (allowed && !wrong) {
        const isSame = (row) => row.every((v, i) => v.t === given[i].t && v.v === given[i].v);
        if (answersOf(changed, input, constants).some((row) => !isSame(row) && allowsAll(changed, input, row) === true)) wrong = { input, given };
      }
      return allowed;
    });
    if (!fits || !tried || !wrong) continue;
    const code = [];
    let last = null;
    steps.forEach((step, i) => {
      if (step.keep) return;
      const value = codeOf(step, { ...base, result: outs[i].type, resultName: outs[i].ty });
      if (placeOf(outs[i]) === null) last = value;
      else code.push(`*${placeOf(outs[i])} = ${value};`);
    });
    if (last !== null) code.push(last);
    return { code: code.join(" "), call: callOf(base, wrong.input), returns: showAll(changed, wrong.given), tried };
  }
  return null;
}
