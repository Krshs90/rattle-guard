// Plays each level of the game on the site: the solution has to win, and the
// right answer or the first contract must not.
//
//   node scripts/check_levels.mjs
import { callText, tryAnswer, tryContract } from "../site/play/judge.js";
import { LEVELS } from "../site/play/levels.js";

let failed = false;
const check = (level, what, got, wanted) => {
  if (got.state === wanted) return;
  failed = true;
  console.error(`FAIL ${level.title}: ${what} is "${got.state}" and not "${wanted}": ${got.says}`);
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
process.exit(failed ? 1 : 0);
