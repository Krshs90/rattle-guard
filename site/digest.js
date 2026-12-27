// Makes a long report short: one finding for the same thing said of many
// functions in a file, and the few findings to read first. The same code as
// `src/digest.rs`.

// Rules that say one thing of each function, so that a file can have hundreds.
const GROUPED = {
  RG008: (n, list) => `This file has ${n} uses of \`unsafe\` that no \`SAFETY:\` comment explains, on lines ${list}.`,
  RG009: (n, list) => `${n} public functions here have no \`ensures\`: ${list}.`,
  RG010: (n, list) => `${n} public functions here omit \`#[total]\`, so they may loop or panic: ${list}.`,
  RG044: (n, list) => `${n} contracts here say what some parts of an answer or a \`&mut\` are, and nothing of the rest: ${list}.`,
  RG057: (n, list) => `${n} contracts here are met by one fixed answer, whatever the input: ${list}.`,
  RG031: (n, list) => `${n} contracts here describe \`result\` without a word about the input: ${list}.`,
  RG025: (n, list) => `${n} public functions here can change something that no \`ensures\` speaks of: ${list}.`,
  RG042: (n, list) => `${n} functions here run under other rules, such as \`asm fn\`, and only the contract ties what runs to the body: ${list}.`,
  RG036: (n, list) => `${n} foreign functions here say too little about what Rattle has to assume: ${list}.`,
};
const SHOWN = 5;

// The function that a finding is about, or its line.
function subjectOf(f) {
  if (f.ruleId === "RG008") return String(f.line);
  // `main` has a message of its own.
  const isNamed = f.message.startsWith("Public function `") || ["RG031", "RG036", "RG044", "RG057"].includes(f.ruleId)
    || (f.ruleId === "RG042" && f.message.startsWith("`"));
  return isNamed ? `\`${f.message.split("`")[1]}\`` : null;
}

// Joins findings of one rule in one file, where that rule repeats itself. The
// score is about each function, so it stays as it was.
export function groupFindings(findings) {
  const out = [];
  const groups = new Map();
  for (const f of findings) {
    const subject = GROUPED[f.ruleId] && !f.allowed ? subjectOf(f) : null;
    const key = `${f.ruleId} ${f.severity} ${f.file}`;
    if (subject === null) out.push({ ...f, count: 1 });
    else if (groups.has(key)) groups.get(key).subjects.push(subject);
    else {
      const first = { ...f, count: 1 };
      groups.set(key, { first, subjects: [subject] });
      out.push(first);
    }
  }
  for (const { first, subjects } of groups.values()) {
    const n = subjects.length;
    if (n < 2) continue;
    const more = n > SHOWN ? ` and ${n - SHOWN} more` : "";
    first.count = n;
    const list = subjects.slice(0, SHOWN).join(", ") + more;
    // The ones with a reason are a group of their own.
    first.message = first.message.includes("with a reason in a comment")
      ? `This file has ${n} uses of \`unsafe\` with a reason in a comment, on lines ${list}.`
      : GROUPED[first.ruleId](n, list);
  }
  return out;
}

// What to read first, and why it comes before the rest.
const ORDER = [
  ["RG038", "nobody knows what the rest of this file holds"],
  ["RG029", "this change edits what the audit looks at"],
  ["RG068", "only a person may change this"],
  ["RG067", "a wrong answer that was fixed once passes again"],
  ["RG066", "this text is written to steer who reads it"],
  ["RG015", "this change lets the function do more than before"],
  ["RG041", "nobody has approved this contract as it is now"],
  ["RG043", "this change lets CI pass without the check"],
  ["RG003", "nothing that this target builds is proved"],
  ["RG056", "the two sides of this call don't agree"],
  ["RG052", "every proof that uses it rests on this"],
  ["RG053", "an input can stop this program, proved or not"],
  ["RG055", "the proof may be of something that nobody meant"],
  ["RG054", "this runs as something else than it says"],
  ["RG051", "a broken proof here would go unnoticed"],
  ["RG050", "no build asks for this proof any more"],
  ["RG045", "a verdict is worth what its compiler is worth"],
  ["RG064", "someone else can change what checks these proofs"],
  ["RG019", "these modules aren't proved, so their contracts are only claims"],
  ["RG006", "a proof or a body isn't finished"],
  ["RG032", "it never returns, so any contract holds"],
  ["RG001", "this contract is met by any code"],
  ["RG059", "it gives no answer, so any contract holds"],
  ["RG002", "no call can meet this, so the proof says nothing"],
  ["RG058", "nobody can call this, so the proof says nothing"],
  ["RG040", "no right answer meets this contract"],
  ["RG021", "this contract doesn't test what it seems to test"],
  ["RG061", "this clause says something else than it seems to"],
  ["RG060", "contracts can't tell one value from another here"],
  ["RG030", "this asks callers for something that they can't promise"],
  ["RG020", "contracts that cite this say nothing"],
  ["RG024", "this text isn't what it looks like"],
  ["RG014", "this contract says nothing about the answer"],
  ["RG013", "this lets the function panic at any time"],
  ["RG036", "Rattle takes this on trust, and it says very little"],
  ["RG005", "an axiom that is false would undo every proof"],
  ["RG047", "this change lets the function reach further"],
  ["RG037", "nothing checks this code"],
  ["RG035", "these proofs may never run"],
  ["RG063", "nobody has read what is proved here"],
  ["RG046", "a proof here may never have been checked"],
  ["RG062", "this can be something else tomorrow"],
  ["RG028", "contracts mean something else now, with no edit to them"],
  ["RG027", "two different values count as equal here"],
  ["RG039", "this limit on `main` limits nothing"],
  ["RG016", "this contract only repeats the type"],
  ["RG057", "code that does nothing keeps this promise too"],
  ["RG044", "code that meets this can put anything there"],
  ["RG025", "the function can change this and nobody would know"],
  ["RG065", "the time that this takes tells what it shouldn't"],
  ["RG004", "one false contract on foreign code would undo every proof"],
  ["RG007", "the verdict rests on these axioms"],
  ["RG022", "this contract was rewritten, so check it says as much"],
  ["RG049", "a test says less than it did"],
  ["RG048", "no proof covers what this change adds"],
];
// An example or a test can be wrong on purpose.
const isTestPath = (file) => file.split("/").some((seg) => ["tests", "test", "examples", "fixtures"].includes(seg));

// Up to three findings to read first, one for each of the top rules.
export function readFirst(findings) {
  const out = [];
  for (const [rule, why] of ORDER) {
    const all = findings.filter((f) => f.ruleId === rule && f.severity !== "info" && !f.allowed);
    if (all.length) out.push({ finding: all.find((f) => !isTestPath(f.file)) ?? all[0], why });
    if (out.length === 3) break;
  }
  return out;
}

// A report without what only tests have, with its findings joined, and counts to match.
export function shorten(report) {
  const kept = report.findings.filter((f) => !f.testOnly);
  const findings = groupFindings(kept);
  const counts = { critical: 0, high: 0, medium: 0, low: 0, info: 0, total: findings.length };
  for (const f of findings) counts[f.severity] += 1;
  return { ...report, findings, counts, inTests: report.findings.length - kept.length };
}
