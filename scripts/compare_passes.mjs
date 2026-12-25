// Compares what the command line printed as JSON with the answers of the
// website's own code. Each returns the first difference, or "".
import { cheats } from "../site/cheat.js";
import { passes } from "../site/passes.js";
import { says } from "../site/says.js";
import { suggestions } from "../site/suggest.js";

// With its keys in one order, all the way down.
const sorted = (value) => {
  if (Array.isArray(value)) return value.map(sorted);
  if (value === null || typeof value !== "object") return value;
  return Object.fromEntries(Object.keys(value).sort().map((key) => [key, sorted(value[key])]));
};

function difference(what, cliList, webList) {
  const text = (list) => list.map((f) => JSON.stringify(sorted(f))).sort();
  const cli = text(cliList);
  const web = text(webList);
  const inCli = new Set(cli);
  const inWeb = new Set(web);
  const onlyCli = cli.filter((line) => !inWeb.has(line));
  const onlyWeb = web.filter((line) => !inCli.has(line));
  if (!onlyCli.length && !onlyWeb.length && cli.length === web.length) return "";
  return `${what}: CLI ${cli.length}, web ${web.length}\n  only CLI: ${onlyCli.slice(0, 3).join("\n    ")}\n  only web: ${onlyWeb.slice(0, 3).join("\n    ")}`;
}

export const differingPasses = (json, files) => difference("passes", JSON.parse(json).functions, passes(files).functions);
export const differingSays = (json, files) => difference(
  "says",
  JSON.parse(json).contracts,
  says(files).contracts.map(({ last, ...rest }) => rest),
);
export const differingSuggestions = (json, files) => difference(
  "suggest",
  JSON.parse(json).suggestions,
  suggestions(files).map((s) => ({ ...s, clauses: s.clauses.map((c) => c.clause) })),
);

// What each command prints as JSON, with its comparison.
export const differingCheats = (json, files) => difference("cheat", JSON.parse(json).cheats, cheats(files).map(({ ensures, ...rest }) => rest));
export const COMPARED = { cheat: differingCheats, passes: differingPasses, says: differingSays, suggest: differingSuggestions };
