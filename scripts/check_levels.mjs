// Plays each level of the game on the site: the solution has to win, and the
// right answer or the first contract must not. Then it looks at each room:
// everything in it can be reached, and what lies there does what it should.
//
//   node scripts/check_levels.mjs
import { atTheGate, callText, tryAnswer, tryContract } from "../site/play/judge.js";
import { linesOf } from "../site/play/game.js";
import { LEVELS } from "../site/play/levels.js";
import { example, mapProblems, pack, problems, unpack } from "../site/play/own.js";
import { ROOMS } from "../site/play/rooms.js";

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

if (ROOMS.length !== LEVELS.length) fail({ title: "The rooms" }, `${ROOMS.length} for ${LEVELS.length} levels`);
ROOMS.forEach((room, i) => {
  const level = LEVELS[i];
  const things = room.values ?? room.tablets;
  for (const why of mapProblems(room.map, things.length)) fail(level, why);
  const states = room.values
    ? room.values.map((v) => tryAnswer(level, v).state)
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
  console.log(`ok   room ${i + 1}: ${things.map((t, n) => `${t} ${states[n]}`).join(", ")}`);
  return undefined;
});

// A room that a player made comes from a link, so anything can be in there.
const own = example();
const title = "A room in a link";
for (const why of problems(own).all) fail({ title }, why);
const link = pack(own);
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
