// Compares what `rattle-guard passes --format json` printed with the answers
// of the website's own code. Returns the first difference, or "".
import { passes } from "../site/passes.js";

export function differingPasses(json, files) {
  const text = (list) => list.map((f) => JSON.stringify(f, Object.keys(f).sort())).sort();
  const cli = text(JSON.parse(json).functions);
  const web = text(passes(files).functions);
  const inCli = new Set(cli);
  const inWeb = new Set(web);
  const onlyCli = cli.filter((line) => !inWeb.has(line));
  const onlyWeb = web.filter((line) => !inCli.has(line));
  if (!onlyCli.length && !onlyWeb.length && cli.length === web.length) return "";
  return `passes: CLI ${cli.length} functions, web ${web.length}\n  only CLI: ${onlyCli.slice(0, 3).join("\n    ")}\n  only web: ${onlyWeb.slice(0, 3).join("\n    ")}`;
}
