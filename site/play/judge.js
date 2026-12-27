// Decides a move of the game with the engine that the rest of rattle-guard uses.
import { NOTHING, bool, list, num, some } from "../eval.js";
import { accepts, allowsFor, callOf, functionsOf, inputsOf, constantsOf, judge, show } from "../passes.js";
import { crateOf, readSpecs } from "../specs.js";

const FILE = "src/lib.rt";

function contractOf(text, specs = "") {
  const files = { [FILE]: `${text}\n{ todo() }\n`, "specs/Lib.antt": specs };
  const [found] = functionsOf(files[FILE], readSpecs(files).get(crateOf(FILE)));
  return found?.contract ?? null;
}

// The contract of a level, or null if the engine can't read it.
export const readLevel = (level) => contractOf(level.means ?? level.contract, level.specs);

// What is wrong with the call of a level, or "".
export function atMost(level, contract) {
  if (level.call.length !== contract.params.length) return `The function takes ${contract.params.length} value${contract.params.length === 1 ? "" : "s"}, and the call has ${level.call.length}.`;
  const inputs = level.call.map(readValue);
  const bad = inputs.findIndex((v, i) => !v || !fits(v, contract.params[i].type));
  if (bad !== -1) return `For ${contract.params[bad].name.replace(/\.now$/, "")}, the call needs ${wanted(contract.params[bad].type)}.`;
  return accepts(contract, inputs) ? "" : "The contract doesn't allow this call at all.";
}

// `true`, `7`, `None`, `Some(7)` or `[1, 2]`, or null.
export function readValue(text) {
  const plain = text.trim();
  const inner = /^Some\s*\(?\s*([^()]+?)\s*\)?$/i.exec(plain);
  if (inner) {
    const held = readValue(inner[1]);
    return held && (held.t === "num" || held.t === "bool") ? some(held) : null;
  }
  if (/^none$/i.test(plain)) return NOTHING;
  if (/^(true|false)$/i.test(plain)) return bool(plain.toLowerCase() === "true");
  if (/^\d{1,30}$/.test(plain)) return num(BigInt(plain));
  const items = /^\[([\d\s,]*)\]$/.exec(plain);
  if (!items) return null;
  const all = items[1].split(",").map((s) => s.trim()).filter(Boolean);
  return all.every((s) => /^\d{1,20}$/.test(s)) ? list(all.map(BigInt)) : null;
}

function fits(value, type) {
  if (type === true) return value.t === "bool";
  if (typeof type === "bigint") return value.t === "num" && value.v <= type;
  if (type.maybe !== undefined) return value.t === "option" && (value.held === null || fits(value.held, type.maybe));
  return value.t === "list" && value.items.every((n) => n <= type.list);
}

const wanted = (type) => {
  if (type === true) return "true or false";
  if (typeof type === "bigint") return `a number from 0 to ${type}`;
  if (type.maybe !== undefined) return "None, or Some with a number, such as Some(3)";
  return "a list, such as [1, 2]";
};

export const callText = (level) => callOf(contractOf(level.means ?? level.contract, level.specs), level.call.map(readValue));

// What an answer does in a "fool" level.
export function tryAnswer(level, text) {
  const contract = contractOf(level.means ?? level.contract, level.specs);
  const inputs = level.call.map(readValue);
  const value = readValue(text);
  if (!value || !fits(value, contract.result)) return { state: "idle", says: `Give ${wanted(contract.result)}.` };
  const call = `${callOf(contract, inputs)} = ${show(value)}`;
  const right = readValue(level.right);
  if (right && show(value) === show(right)) {
    return { state: "idle", says: `${show(value)} is the right answer. You need a wrong one that the contract accepts.` };
  }
  const allowed = allowsFor(contract, inputs, value);
  if (allowed === null) return { state: "idle", says: "That one is too big to check here. Try a smaller one." };
  return allowed
    ? { state: "won", says: `${call} is wrong, and the proof passes.` }
    : { state: "no", says: `The contract refuses ${call}. The proof would fail, so it did its job here.` };
}

// Whether a contract lets an answer through, and whether it should. For the wave in a "fix" room.
export function atTheGate(level, text, call, answer) {
  const inputs = call.map(readValue);
  const value = readValue(answer);
  const right = contractOf(level.solution);
  return { text: `${callOf(right, inputs)} = ${show(value)}`, passes: allowsFor(contractOf(text), inputs, value) === true, isRight: allowsFor(right, inputs, value) === true };
}

// What a contract does in a "fix" level.
export function tryContract(level, text) {
  const right = contractOf(level.solution);
  const contract = contractOf(text);
  if (!contract) return { state: "idle", says: "The game can't read this contract. Keep the first line, and use names, numbers, ≡ ≤ < × ⊎ → ↔, min and max." };
  const isSame = contract.name === right.name && contract.result === right.result
    && contract.params.map((p) => `${p.name} ${String(p.type)}`).join() === right.params.map((p) => `${p.name} ${String(p.type)}`).join();
  if (!isSame) return { state: "idle", says: "Leave the first line as it was, and change what is in ensures." };
  // Each input with an edge of either contract, so that a guess at the edges fails.
  const constants = new Set([...constantsOf(right), ...constantsOf(contract)]);
  const answers = right.result === true ? [bool(false), bool(true)] : Array.from({ length: 256 }, (_, i) => num(BigInt(i)));
  for (const input of inputsOf(right, constants)) {
    if (!accepts(contract, input)) return { state: "no", says: `Your requires leaves out ${callOf(contract, input)}, which callers may need.` };
    for (const answer of answers) {
      const should = allowsFor(right, input, answer);
      const does = allowsFor(contract, input, answer);
      if (does === null) return { state: "idle", says: "The game can't work this one out. Try it with min and max." };
      if (should === does) continue;
      const call = `${callOf(contract, input)} = ${show(answer)}`;
      return should
        ? { state: "no", says: `${call} is right, and this contract refuses it.` }
        : { state: "no", says: `This contract still accepts ${call}, which is wrong.` };
    }
  }
  const { inputs_tried: tried } = judge(contract);
  return { state: "won", says: `One answer fits each of the ${tried ?? "many"} inputs tried, and it's the right one.` };
}
