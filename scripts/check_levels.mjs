// Plays each level of the game on the site: the solution has to win, and the
// right answer or the first contract must not. Then it looks at each room:
// everything in it can be reached, and what lies there does what it should.
//
//   node scripts/check_levels.mjs
import { atTheGate, callText, tryAnswer, tryContract } from "../site/play/judge.js";
import { linesOf } from "../site/play/game.js";
import { LEVELS } from "../site/play/levels.js";
import { IDEAS, anyRoom, example, mapProblems, pack, placeAnswers, problems, unpack } from "../site/play/own.js";
import { ROOMS, isSolid } from "../site/play/rooms.js";

let failed = false;
const fail = (level, text) => {
  failed = true;
  console.error(`FAIL ${level.title}: ${text}`);
};
const check = (level, what, got, wanted) => {
  if (got.state !== wanted) fail(level, `${what} is "${got.state}" and not "${wanted}": ${got.says}`);
};
for (const level of LEVELS) {
  if (level.kind === "fool") {
    check(level, "the solution", tryAnswer(level, level.solution), "won");
    check(level, "the right answer", tryAnswer(level, level.right), "idle");
    check(level, "nonsense", tryAnswer(level, "sorted"), "idle");
    console.log(`ok   ${level.title}: ${callText(level)} = ${level.solution}`);
  } else {
    check(level, "the solution", tryContract(level, level.solution), "won");
    check(level, "the first contract", tryContract(level, level.start), "no");
    check(level, "nonsense", tryContract(level, "pub fn x() {}"), "idle");
    console.log(`ok   ${level.title}`);
  }
}

// Every tile that the fox can stand on, whatever it does with the crate: each way to push it is tried.
function everywhere(map) {
  const all = new Set();
  const seen = new Set();
  const cells = map.map((row) => [...row]);
  const find = (letter) => cells.flatMap((row, y) => row.flatMap((c, x) => (c === letter ? [[x, y]] : [])));
  const [start] = find("@");
  const plates = find("p").map(String);
  const todo = [{ crates: find("c").map(String), bridges: [], from: String(start) }];
  while (todo.length) {
    const { crates, bridges, from } = todo.pop();
    const isOpen = plates.length > 0 && plates.every((p) => crates.includes(p));
    const isFree = (spot) => {
      const [x, y] = spot.split(",").map(Number);
      const c = map[y]?.[x] ?? "#";
      if (crates.includes(spot)) return false;
      return c === "c" || (c === "g" && isOpen) || bridges.includes(spot) || !isSolid(c);
    };
    const here = new Set([from]);
    const beside = (spot, [dx, dy]) => { const [x, y] = spot.split(",").map(Number); return `${x + dx},${y + dy}`; };
    const WAYS = [[1, 0], [-1, 0], [0, 1], [0, -1]];
    for (const spot of here) for (const way of WAYS) if (isFree(beside(spot, way))) here.add(beside(spot, way));
    const key = `${[...crates].sort()}|${[...bridges].sort()}|${[...here].sort()[0]}`;
    if (seen.has(key)) continue;
    seen.add(key);
    for (const spot of here) all.add(spot);
    for (const crate of crates) {
      for (const [dx, dy] of WAYS) {
        const [behind, to] = [beside(crate, [-dx, -dy]), beside(crate, [dx, dy])];
        const [x, y] = to.split(",").map(Number);
        const isWater = map[y][x] === "~" && !bridges.includes(to);
        if (!here.has(behind) || !(isWater || (isFree(to) && ".p@c".includes(map[y][x])) || bridges.includes(to))) continue;
        const rest = crates.filter((c) => c !== crate);
        todo.push({ crates: isWater ? rest : [...rest, to], bridges: isWater ? [...bridges, to] : bridges, from: crate });
      }
    }
  }
  return all;
}

if (ROOMS.length !== LEVELS.length) fail({ title: "The rooms" }, `${ROOMS.length} for ${LEVELS.length} levels`);
ROOMS.forEach((room, i) => {
  const level = LEVELS[i];
  const things = room.values ?? room.tablets;
  if (/[cg]/.test(room.map.join(""))) {
    const spots = everywhere(room.map);
    room.map.forEach((row, y) => [...row].forEach((c, x) => {
      const isBeside = [[1, 0], [-1, 0], [0, 1], [0, -1]].some(([dx, dy]) => spots.has(`${x + dx},${y + dy}`));
      if (c === "o" ? !spots.has(`${x},${y}`) : /[A-D]/.test(c) && !isBeside) fail(level, `the fox can't reach ${c} at ${x}, ${y}`);
    }));
    if (!spots.has("7,4") && !spots.has("8,4")) fail(level, "the fox can't reach the table");
    if (room.map.join("").match(/[A-D]/g).length !== things.length) fail(level, "the answers and their places don't match");
  } else for (const why of mapProblems(room.map.map((row) => row.replace(/[mq]/g, "T")), things.length)) fail(level, why);
  if (!(room.gold > 0)) fail(level, "it has no gold time");
  // What the fox can make in the room: each number that the bells give, or each list of up to four numbers.
  const lists = (n) => (n === 0 ? [[]] : [[], ...lists(n - 1).flatMap((l) => room.values.map((v) => [...l, v]))]);
  const makes = room.dial ? Array.from({ length: room.dial.to - room.dial.from + 1 }, (_, n) => String(room.dial.from + n)) : room.list ? lists(4).map((l) => `[${l.join(", ")}]`) : room.values;
  const states = makes
    ? makes.map((v) => tryAnswer(level, v).state)
    : room.tablets.map((t) => {
      const text = level.start.replace(/ensures \{[^]*\}/, () => `ensures { ${t} }`);
      const { state } = tryContract(level, text);
      const isTight = room.wave.map(([call, value]) => atTheGate(level, text, call, value)).every((w) => w.passes === w.isRight);
      if (isTight !== (state === "won")) fail(level, `what comes to the door doesn't show that "${t}" is ${state === "won" ? "right" : "wrong"}`);
      return state;
    });
  if (!states.includes("won")) fail(level, "nothing in the room opens the door");
  if (!states.some((s) => s !== "won")) fail(level, "everything in the room opens the door");
  if (room.tablets && states.filter((s) => s === "won").length !== 1) fail(level, "more than one contract is right");
  const lines = [room.says, room.proved];
  if (lines.some((text) => !text || !/^[A-Z0-9 .,'!?-]+$/.test(text))) fail(level, "the golem says something that it has no letters for");
  if (lines.some((text) => linesOf(text).length > 2)) fail(level, "the golem says more than fits");
  if (makes && !states.includes("idle")) fail(level, "the right answer can't be made");
  console.log(`ok   room ${i + 1}: ${makes && makes.length > 4 ? `${makes.length} answers, ${states.filter((s) => s === "won").length} open the door` : things.map((t, n) => `${t} ${states[n]}`).join(", ")}`);
  return undefined;
});

// A room that a player made comes from a link, so anything can be in there.
const own = example();
const title = "A room in a link";
for (const why of problems(own).all) fail({ title }, why);
const link = pack(own);
for (const { name: _, values, call, ...rest } of IDEAS) {
  const from = { level: { ...own.level, ...rest, call }, room: { ...own.room, values, map: placeAnswers(own.room.map, values.length) } };
  for (const why of problems(from).all) fail(rest, `as an idea: ${why}`);
  if (problems(from).states.length !== values.length || !unpack(pack(from))) fail(rest, "as an idea, it has no link");
}
for (let i = 0; i < 300; i += 1) for (const things of [2, 3, 4]) for (const why of mapProblems(anyRoom(things), things)) fail({ title }, `a shuffled room: ${why}`);
if (JSON.stringify(unpack(link)) !== JSON.stringify(own)) fail({ title }, "it comes out another way than it went in");
const wrong = (change) => {
  const made = structuredClone(own);
  change(made.level, made.room);
  return pack(made);
};
const BAD = {
  "cut off": link.slice(0, -9),
  empty: "",
  "not base64": "<img src=x>",
  "too long": "A".repeat(20_000),
  "no list": btoa('{"a":1}'),
  "a contract that can't be read": wrong((level) => { level.contract = "pub fn"; }),
  "a hidden character": wrong((level) => { level.goal = "a\u202eb"; }),
  "a long title": wrong((level) => { level.title = "a".repeat(41); }),
  "no way out": wrong((_, room) => { room.map[4] = "################"; }),
  "a hole in the wall": wrong((_, room) => { room.map[5] = room.map[5].replace("#", "."); }),
  "another golem": wrong((_, room) => { room.map[5] = room.map[5].replace("#.", "#G"); }),
  "no fox": wrong((_, room) => { room.map[9] = room.map[9].replace("@", "."); }),
  "no wrong answer": wrong((_, room) => { room.values = ["4", "5"]; }),
  "a number as a title": wrong((level) => { level.title = 7; }),
  "another place": wrong((_, room) => { room.theme = "moon"; }),
  "a call that it can't take": wrong((level) => { level.call = ["900"]; }),
};
for (const [what, text] of Object.entries(BAD)) if (unpack(text) !== null) fail({ title }, `one with ${what} is read`);
// Anything at all in a link gives a room that can be won, or none.
const letters = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
let seed = 7;
const random = (n) => { seed = (seed * 48271) % 2147483647; return seed % n; };
for (let i = 0; i < 4000; i += 1) {
  const text = [...link];
  for (let k = random(3); k >= 0; k -= 1) text[random(text.length)] = letters[random(64)];
  const found = unpack(text.join(""));
  if (found && problems(found).all.length) fail({ title }, `a changed link gives a room that can't be won: ${text.join("")}`);
}
console.log(`ok   a room in a link, ${Object.keys(BAD).length} broken links, and 4,000 changed ones`);
process.exit(failed ? 1 : 0);
