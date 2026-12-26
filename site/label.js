// What a project's files say of its proofs, on one small card, like the label on
// food. The same as `src/label.rs`; `scripts/check_parity.mjs` compares them.
import { compilerOf } from "./supply.js";

function rows(report, compiler) {
  const m = report.metrics;
  const all = m.pubFnCount;
  const ofAll = (n) => (all ? `${n} (${Math.floor((n * 100) / all)}%)` : String(n));
  const plain = (name, value) => ({ name, value, isOpen: false });
  const trust = (name, n) => ({ name, value: String(n), isOpen: n > 0 });
  const weak = report.findings.filter((f) => ["critical", "high", "medium"].includes(f.severity)).length;
  return [
    plain("Public functions", String(all)),
    plain("With a contract", ofAll(m.ensuresCount)),
    plain("Never panic or loop", ofAll(m.totalCount)),
    plain("Taken on trust", ""),
    trust("Axioms", m.axiomCount),
    trust("Foreign functions", m.externCount),
    trust("Unsafe blocks", m.unsafeCount),
    trust("Unfinished proofs", m.holeCount),
    trust("Targets without proofs", m.unprovedTargets),
    plain("Checked by", ""),
    { name: "Rattle", value: compiler, isOpen: !compiler.startsWith("Anthropic's at") },
    trust("Findings to look at", weak),
  ];
}

const escape = (text) => text.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;");

// At most this many characters, with a mark where some are missing.
function short(text, most) {
  const chars = Array.from(text).filter((c) => !/\p{Cc}/u.test(c));
  return chars.length <= most ? chars.join("") : `${chars.slice(0, most - 1).join("")}…`;
}

// The compiler that the module nearest to the top asks for.
export function compilerIn(files, tools) {
  const depth = (path) => path.split("/").length;
  const modules = Object.keys(files)
    .filter((path) => /(^|\/)([^/]*\.)?MODULE\.bazel$/.test(path))
    .sort((a, b) => depth(a) - depth(b) || (a < b ? -1 : a > b ? 1 : 0));
  for (const path of modules) {
    const found = compilerOf(path, files[path], tools);
    if (found) return found;
  }
  return "not said";
}

export function labelSvg(report, title, compiler) {
  const name = escape(short(title, 34));
  let body = "";
  let y = 103;
  for (const row of rows(report, compiler)) {
    if (!row.value) {
      body += `  <rect x="14" y="${y - 9}" width="312" height="5"/>\n  <text x="14" y="${y + 12}" font-size="12" font-weight="700">${row.name}</text>\n`;
      y += 34;
      continue;
    }
    const color = row.isOpen ? ' fill="#b91c1c"' : "";
    body += `  <text x="14" y="${y}" font-size="14">${row.name}</text>\n  <text x="326" y="${y}" font-size="14" font-weight="${row.isOpen ? 700 : 400}" text-anchor="end"${color}>${escape(short(row.value, 28))}</text>\n`;
    body += `  <rect x="14" y="${y + 7}" width="312" height="1" fill="#a1a1aa"/>\n`;
    y += 24;
  }
  const height = y + 38;
  return `<svg xmlns="http://www.w3.org/2000/svg" width="340" height="${height}" viewBox="0 0 340 ${height}" role="img" aria-label="Proof facts of ${name}" font-family="Helvetica,Arial,sans-serif" fill="#09090b">
  <rect x="1" y="1" width="338" height="${height - 2}" fill="#fff" stroke="#09090b" stroke-width="2"/>
  <text x="14" y="50" font-size="55" font-weight="800" textLength="312" lengthAdjust="spacingAndGlyphs">Proof Facts</text>
  <text x="14" y="72" font-size="13">${name}</text>
  <rect x="14" y="80" width="312" height="5"/>
${body}  <text x="14" y="${y + 6}" font-size="10.5" fill="#52525b">Counted from the text by rattle-guard ${report.version}.</text>
  <text x="14" y="${y + 21}" font-size="10.5" fill="#52525b">Only Rattle checks the proofs. A person reads the contracts.</text>
</svg>
`;
}
