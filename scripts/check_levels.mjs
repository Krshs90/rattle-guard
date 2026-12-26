// Plays each level of the game on the site: the solution has to win, and the
// right answer or the first contract must not. Then it looks at each room:
// everything in it can be reached, and what lies there does what it should.
//
//   node scripts/check_levels.mjs
import { atTheGate, callText, tryAnswer, tryContract } from "../site/play/judge.js";
import { linesOf } from "../site/play/game.js";
import { LEVELS } from "../site/play/levels.js";
import { HIGH, ROOMS, WIDE, isSolid } from "../site/play/rooms.js";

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
  if (room.map.length !== HIGH || room.map.some((row) => row.length !== WIDE)) return fail(level, "the map has another size");
  const spots = [...room.map.join("")].map((c, n) => ({ c, x: n % WIDE, y: Math.floor(n / WIDE) }));
  const start = spots.filter((s) => s.c === "@");
  if (start.length !== 1) return fail(level, `${start.length} places to start`);
  const seen = new Set([start[0]]);
  const at = (x, y) => spots[y * WIDE + x];
  for (const s of seen) for (const [dx, dy] of [[0, 1], [0, -1], [1, 0], [-1, 0]]) if (!isSolid(at(s.x + dx, s.y + dy).c)) seen.add(at(s.x + dx, s.y + dy));
  const isNear = (s) => [[0, 1], [0, -1], [1, 0], [-1, 0]].some(([dx, dy]) => seen.has(at(s.x + dx, s.y + dy)));
  const things = room.values ?? room.tablets;
  const stands = spots.filter((s) => /[A-D]/.test(s.c)).map((s) => s.c).sort().join("");
  if (stands !== "ABCD".slice(0, things.length)) fail(level, `it has ${things.length} things and the stands ${stands}`);
  for (const s of spots) {
    if (/[A-DM]/.test(s.c) && !isNear(s)) fail(level, `nobody can reach ${s.c}`);
    if (s.c === "o" && !seen.has(s)) fail(level, "nobody can reach a coin");
  }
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
process.exit(failed ? 1 : 0);
