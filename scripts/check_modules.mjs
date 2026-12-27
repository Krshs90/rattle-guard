// Loads each module of the site by itself. They need each other in a circle, so one
// that runs something from another as it loads can fail for some pages only.
//
//   node scripts/check_modules.mjs
import { execFileSync } from "node:child_process";
import { readdirSync } from "node:fs";

const site = new URL("../site/", import.meta.url);
const pages = ["app.js", "play/play.js"]; // These need a browser.
let failed = false;
for (const folder of ["", "play/"]) {
  for (const name of readdirSync(new URL(folder, site)).filter((f) => f.endsWith(".js"))) {
    if (pages.includes(folder + name)) continue;
    try {
      execFileSync(process.execPath, ["--input-type=module", "-e", `await import(${JSON.stringify(new URL(folder + name, site).href)})`], { stdio: "pipe" });
      console.log(`ok   ${folder}${name}`);
    } catch (e) {
      failed = true;
      console.error(`FAIL ${folder}${name}: ${String(e.stderr).split("\n").find((l) => l.includes("Error")) ?? e}`);
    }
  }
}
process.exit(failed ? 1 : 0);
