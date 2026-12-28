// Copies the website's engine in, so that the editor, the website and the
// command line all give the same answers.
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const site = join(here, "../../site");
mkdirSync(join(here, "engine"), { recursive: true });
for (const name of ["allow.js", "always.js", "cdecl.js", "chain.js", "changed.js", "cheat.js", "engine.js", "eval.js", "intent.js", "macros.js", "passes.js", "says.js", "settings.js", "speaks.js", "specs.js", "suggest.js", "supply.js", "sure.js", "tricks.js"]) copyFileSync(join(site, name), join(here, "engine", name));
writeFileSync(join(here, "engine/package.json"), '{ "type": "module" }\n');
copyFileSync(join(here, "../../LICENSE"), join(here, "LICENSE"));

const version = JSON.parse(readFileSync(join(here, "package.json"), "utf8")).version;
const engine = /TOOL_VERSION = "(.*?)"/.exec(readFileSync(join(site, "engine.js"), "utf8"))[1];
if (version !== engine) throw new Error(`package.json has ${version}, and the engine is ${engine}`);
