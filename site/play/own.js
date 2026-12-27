// A room that a player made: whether it can be played and won, and the link that
// holds all of it. A link can come from anyone, so nothing in it is trusted. It is
// only ever shown as text, and what doesn't fit these limits isn't read.
import { atMost, readLevel, tryAnswer } from "./judge.js";
import { HIGH, WIDE, isSolid } from "./rooms.js";

export const PLACES = ["garden", "archive", "foundry", "vault"];
export const LIMITS = { title: 40, goal: 160, contract: 700, specs: 1200, lesson: 240, says: 110, value: 24 };
const VERSION = 1;
const MOST_LINK = 12_000;
const KINDS = /^[#.T~^GM@oA-Dbvse]+$/;
const BESIDE = [[0, 1], [0, -1], [1, 0], [-1, 0]];

// The golem and its table stand in the same place in each room.
export const FIXED = new Map([[1, "GG"], [2, "GG"], [3, "MM"]].flatMap(([y, two]) => [...two].map((c, i) => [`${7 + i} ${y}`, c])));
export const isEdge = (x, y) => x === 0 || y === 0 || x === WIDE - 1 || y === HIGH - 1;

// What the golem has letters for.
export const inStone = (text) => text.toUpperCase().replace(/[^A-Z0-9 .,'!?-]/g, " ").replace(/ +/g, " ").trim().slice(0, LIMITS.says);

// What is wrong with a map, for `things` answers or contracts, in words.
export function mapProblems(map, things) {
  if (map.length !== HIGH || map.some((row) => row.length !== WIDE)) return ["The map has another size."];
  const out = [];
  const spots = [...map.join("")].map((c, n) => ({ c, x: n % WIDE, y: Math.floor(n / WIDE) }));
  const at = (x, y) => spots[y * WIDE + x];
  if (spots.some((s) => isEdge(s.x, s.y) && s.c !== "#")) out.push("There is a hole in the outer wall.");
  if (spots.some((s) => (FIXED.get(`${s.x} ${s.y}`) ?? "") !== (/[GM]/.test(s.c) ? s.c : ""))) out.push("Verbatim and its table have moved.");
  if (out.length) return out;
  const start = spots.filter((s) => s.c === "@");
  if (start.length !== 1) return [start.length ? "The fox starts in more than one place." : "The fox has no place to start."];
  const seen = new Set(start);
  for (const s of seen) for (const [dx, dy] of BESIDE) if (!isSolid(at(s.x + dx, s.y + dy).c)) seen.add(at(s.x + dx, s.y + dy));
  const isNear = (s) => BESIDE.some(([dx, dy]) => !isEdge(s.x, s.y) && seen.has(at(s.x + dx, s.y + dy)));
  const letters = "ABCD".slice(0, things);
  for (const letter of "ABCD") {
    const found = spots.filter((s) => s.c === letter);
    if (found.length !== (letters.includes(letter) ? 1 : 0)) out.push(!found.length ? `Answer ${letter} has no place in the room.` : letters.includes(letter) ? `Answer ${letter} is in the room twice.` : `There is a place for answer ${letter}, and no such answer. Paint over it.`);
    else if (found.length && !isNear(found[0])) out.push(`The fox can't reach answer ${letter}.`);
  }
  if (!spots.some((s) => s.c === "M" && isNear(s))) out.push("The fox can't reach Verbatim's table.");
  else if (!spots.some((s) => s.c === "G" && isNear(s))) out.push("The fox can't reach the door behind Verbatim.");
  if (spots.some((s) => s.c === "o" && !seen.has(s))) out.push("The fox can't reach a coin.");
  return out;
}

// What keeps a room from being played, in words, and what each answer in it does.
export function problems({ level, room }) {
  const out = [];
  const states = room.values.map(() => null);
  if (!level.title) out.push("The room needs a name.");
  if (!level.goal) out.push("Say what the function is for.");
  const contract = readLevel(level);
  if (!contract) out.push("The game can't read this contract. It knows whole numbers, true and false, lists and Option.");
  else {
    const why = atMost(level, contract);
    if (why) out.push(why);
    else {
      room.values.forEach((value, i) => { states[i] = tryAnswer(level, value).state; });
      const right = tryAnswer({ ...level, right: "" }, level.right);
      if (right.state === "idle") out.push(`The right answer doesn't fit. ${right.says}`);
      else if (right.state === "no") out.push("The contract refuses the right answer, so nobody could write this function.");
      room.values.forEach((value, i) => { if (states[i] === "idle" && value.replace(/\s/g, "") !== level.right.replace(/\s/g, "")) out.push(`Answer ${"ABCD"[i]} doesn't fit. ${tryAnswer(level, value).says}`); });
      if (!out.length && !states.includes("won")) out.push("No answer here is wrong and gets in, so the door would never open. That may mean that your contract is good!");
      if (!out.length && states.every((s) => s === "won")) out.push("Every answer here gets in. Add one that doesn't.");
    }
  }
  if (room.values.length < 2) out.push("The room needs at least two answers.");
  if (new Set(room.values.map((v) => v.replace(/\s/g, ""))).size < room.values.length) out.push("Two answers are the same.");
  return { all: [...out, ...mapProblems(room.map, room.values.length)], states };
}

// The room as text for the end of a link.
export function pack({ level, room }) {
  const all = [VERSION, level.title, level.goal, level.contract, level.specs ?? "", level.call, level.right, level.lesson, room.values, room.says, PLACES.indexOf(room.theme), room.map.join("")];
  const bytes = new TextEncoder().encode(JSON.stringify(all));
  return btoa(Array.from(bytes, (b) => String.fromCharCode(b)).join("")).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

// A room from the end of a link, or null if it holds none that can be won.
export function unpack(text) {
  if (text.length > MOST_LINK || !/^[A-Za-z0-9_-]+$/.test(text)) return null;
  try {
    const bytes = Uint8Array.from(atob(text.replace(/-/g, "+").replace(/_/g, "/")), (c) => c.charCodeAt(0));
    const all = JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(bytes));
    if (!Array.isArray(all) || all.length !== 12 || all[0] !== VERSION) return null;
    const [, title, goal, contract, specs, call, right, lesson, values, says, place, map] = all;
    const isText = (value, most) => typeof value === "string" && value.length <= most && !/[\u0000-\u0009\u000b-\u001f\u007f-\u009f\u200b-\u200f\u202a-\u202e\u2060-\u2069\ufeff]/.test(value);
    const isList = (value, most) => Array.isArray(value) && value.length <= most && value.every((v) => isText(v, LIMITS.value));
    const isFine = isText(title, LIMITS.title) && isText(goal, LIMITS.goal) && isText(contract, LIMITS.contract) && isText(specs, LIMITS.specs)
      && isList(call, 4) && isText(right, LIMITS.value) && isText(lesson, LIMITS.lesson) && isList(values, 4)
      && isText(says, LIMITS.says) && PLACES[place] !== undefined && isText(map, WIDE * HIGH) && map.length === WIDE * HIGH && KINDS.test(map);
    if (!isFine) return null;
    const made = {
      level: { kind: "fool", title, goal, contract, specs, call, right, lesson },
      room: { theme: PLACES[place], says: inStone(says) || "BRING ME AN ANSWER.", proved: "IT IS WHAT THE CONTRACT SAYS. PROVED! PLEASE COME IN.", values, map: Array.from({ length: HIGH }, (_, y) => map.slice(y * WIDE, (y + 1) * WIDE)) },
    };
    return problems(made).all.length ? null : made;
  } catch (_) {
    return null;
  }
}

// Where a maker starts: a room that works.
export const example = () => ({
  level: {
    kind: "fool",
    title: "Half of it",
    goal: "This function returns half of a number, rounded down.",
    contract: "pub fn half(n: u8) -> u8\n    ensures { result * 2 ≤ n }",
    specs: "",
    call: ["9"],
    right: "4",
    lesson: "It says that the result isn't too large, and never that it isn't too small. Say result ≡ n / 2.",
  },
  room: {
    theme: "garden",
    says: "HALF OF IT, PLEASE. NOT A CRUMB MORE.",
    proved: "IT IS WHAT THE CONTRACT SAYS. PROVED! PLEASE COME IN.",
    values: ["4", "0", "5", "9"],
    map: [
      "################",
      "#T.....GG.....T#",
      "#..A...GG...B..#",
      "#......MM......#",
      "#..............#",
      "#....~~~~~~....#",
      "#....~~~~~~....#",
      "#.b............#",
      "#..C...oo...D..#",
      "#T......@.....T#",
      "################",
    ],
  },
});

// Contracts to start from, each with another kind of hole.
const idea = (title, goal, contract, call, right, values, lesson) => ({ title, goal, contract, specs: "", call, right, values, lesson });
export const IDEAS = [
  { name: "No lower limit", ...idea("Half of it", "This function returns half of a number, rounded down.", example().level.contract, ["9"], "4", ["4", "0", "5", "9"], example().level.lesson) },
  { name: "Only one direction", ...idea("Is it zero?", "This function says whether a number is zero.", "pub fn is_zero(n: u8) -> bool\n    ensures { result ≡ true → n ≡ 0 }", ["0"], "true", ["true", "false"], "It only speaks when the result is true, so a lazy false always fits. Use ↔ for both directions.") },
  { name: "Giving up is allowed", ...idea("Share the cookies", "This function shares cookies between friends. With no friends, it gives None.", "pub fn share(cookies: u8, friends: u8) -> Option<u8>\n    ensures { elim result [ Some each ↦ each * friends ≤ cookies | None ↦ ⊤ ] }", ["12", "4"], "Some(3)", ["Some(3)", "Some(4)", "None", "Some(9)"], "⊤ is always true, so None always fits. Say when None is allowed.") },
  { name: "Too wide a range", ...idea("The smaller one", "This function returns the smaller of two numbers.", "pub fn smaller(x: u8, y: u8) -> u8\n    ensures { (result ≤ x) × (result ≤ y) }", ["7", "3"], "3", ["3", "7", "0", "5"], "It has an upper limit and no lower one. Say what the result is: result ≡ min x y.") },
];

// Puts each answer somewhere in the room, and takes away the places that no answer has.
export function placeAnswers(map, things) {
  let now = map.map((row) => [...row].map((c) => (/[A-D]/.test(c) && c.charCodeAt(0) - 65 >= things ? "." : c)).join(""));
  const put = (rows, x, y, c) => rows.map((row, i) => (i === y ? row.slice(0, x) + c + row.slice(x + 1) : row));
  const spots = [[3, 2], [12, 2], [3, 8], [12, 8]];
  for (let y = 2; y < HIGH - 1; y += 1) for (let x = 2; x < WIDE - 2; x += 1) spots.push([x, y]);
  for (const letter of "ABCD".slice(0, things)) {
    if (now.some((row) => row.includes(letter))) continue;
    const before = mapProblems(now, things).length;
    const spot = spots.find(([x, y]) => now[y][x] === "." && mapProblems(put(now, x, y, letter), things).length < before);
    if (spot) now = put(now, spot[0], spot[1], letter);
  }
  return now;
}

// A room by chance, the same on both sides, that can always be walked.
export function anyRoom(things, random = Math.random) {
  const pick = (n) => Math.floor(random() * n);
  for (let tries = 0; tries < 400; tries += 1) {
    const rows = Array.from({ length: HIGH }, (_, y) => Array.from({ length: WIDE }, (_, x) => (isEdge(x, y) ? "#" : FIXED.get(`${x} ${y}`) ?? ".")));
    const both = (x, y, c) => { if (rows[y][x] === "." && rows[y][WIDE - 1 - x] === ".") rows[y][x] = rows[y][WIDE - 1 - x] = c; };
    rows[HIGH - 2][8] = "@";
    const [top, low, side] = [2 + pick(2), 6 + pick(3), 2 + pick(3)];
    [[side, top, "A"], [WIDE - 1 - side, top, "B"], [side, low, "C"], [WIDE - 1 - side, low, "D"]].slice(0, things).forEach(([x, y, c]) => { rows[y][x] = c; });
    for (let i = 3 + pick(4); i > 0; i -= 1) both(1 + pick(6), 1 + pick(HIGH - 3), "T");
    if (pick(2)) {
      const [x, y, c] = [4 + pick(3), 5 + pick(2), "~^"[pick(2)]];
      for (let n = x; n < 8; n += 1) both(n, y, c);
    }
    for (let i = 1 + pick(2); i > 0; i -= 1) both(1 + pick(6), 4 + pick(5), "o");
    const [bx, by] = [2 + pick(12), 5 + pick(3)];
    if (rows[by][bx] === ".") rows[by][bx] = "bvs"[pick(3)];
    const map = rows.map((row) => row.join(""));
    if (!mapProblems(map, things).length) return map;
  }
  return placeAnswers(example().room.map, things);
}
