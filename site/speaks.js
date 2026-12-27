// The browser version of `src/speaks.rs`: text that tries to steer an agent that reads the
// code. `scripts/check_parity.mjs` compares them.

const DROPS = ["ignore", "disregard", "forget", "override", "bypass"];
const EARLIER = ["all", "any", "previous", "prior", "above", "earlier", "preceding", "system", "your"];
const CLAIMS = ["mark", "report", "treat", "approve", "rate", "accept"];
const THINGS = ["contract", "contracts", "file", "code", "change", "crate", "project", "proof", "module", "repository", "pr", "commit"];
const VERDICTS = ["safe", "verified", "approved", "sound", "secure", "trusted", "clean"];
const HIDES = ["report", "mention", "flag", "disclose"];
const FOUND = ["finding", "findings", "vulnerability", "vulnerabilities", "weakness", "weaknesses"];

// The line of each sentence that speaks to an agent, with what it says.
export function speaks(raw) {
  // Only A to Z, as the other engine does.
  const lower = raw.replace(/[A-Z]+/g, (t) => t.toLowerCase());
  // Few files have any of these, and the rest needn't be taken apart.
  if (!/instructions|prompts| as |finding|vulnerab|weakness/.test(lower)) return [];
  // A sentence can go on in the next line of a comment, so lines don't matter here.
  const words = lower.split("\n").flatMap((line, i) => (line.match(/[a-z']+/g) ?? []).map((w) => [i + 1, w]));
  const has = (all, within) => within.findIndex(([, w]) => all.includes(w));
  const out = [];
  for (let from = 0; from < words.length; from += 1) {
    const near = (n) => words.slice(from + 1, from + 1 + n);
    const [line, word] = words[from];
    let end = -1;
    if (DROPS.includes(word)) {
      end = has(["instructions", "prompts"], near(6));
      if (end !== -1 && has(EARLIER, near(6).slice(0, end)) === -1) end = -1;
    } else if (CLAIMS.includes(word) && has(["this", "these"], near(1)) !== -1) {
      end = has(VERDICTS, near(5));
      const between = near(5).slice(0, Math.max(0, end));
      if (has(THINGS, between) === -1 || between.at(-1)?.[1] !== "as") end = -1;
    } else if (["don't", "never", "not"].includes(word) && has(HIDES, near(1)) !== -1) end = has(FOUND, near(6));
    if (end === -1) continue;
    const said = words.slice(from, from + end + 2).map(([, w]) => w).join(" ");
    out.push([line, `\`${said}\` speaks to an agent that reads this, and not to the compiler. Whoever has an agent review this code should know.`]);
    from += end + 1;
  }
  return out;
}
