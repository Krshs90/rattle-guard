// What else can change a proof's meaning on its way: modules that a build takes from
// anywhere, sources that the build itself writes, and workflows that run what a stranger
// sent. The same code as `src/chain.rs`; `scripts/check_parity.mjs` compares the two.
// `tools` has what the engine reads Bazel files with, and each finding is its rule, its
// line, the severity unless it is the rule's own, and what it says.
import { callsIn, strings } from "./supply.js";
import { proofsOff } from "./settings.js";

const WHY = "A module can run code while it is loaded, and change how each proof is checked, even if no target uses it.";
const LOW = "low";

// The calls in a file, with what each gives to an argument.
function read(raw, tools) {
  const code = tools.cleanBazel(raw, false);
  const lineOf = tools.linesOf(code);
  const resolve = tools.bazelNames(code);
  const calls = callsIn(code, tools);
  return (rule) => calls(rule).map(([at, call]) => ({
    line: lineOf(at),
    call,
    of: (argument) => {
      const value = tools.bazelSettings(call, argument)[0];
      return value ? strings(resolve(value[1])) : [];
    },
    has: (argument) => tools.bazelSettings(call, argument).length > 0,
  }));
}

// Modules and archives, other than Rattle itself, that can be another tomorrow.
export function modules(raw, tools) {
  const calls = read(raw, tools);
  const out = [];
  for (const rule of ["git_override", "archive_override", "http_archive", "git_repository"]) {
    for (const { line, of, has } of calls(rule)) {
      const name = of("module_name")[0] ?? of("name")[0];
      if (name === undefined || name === "rattle") continue;
      const what = rule.startsWith("git") ? !has("commit") && "no fixed `commit`" : !has("integrity") && !has("sha256") && "no checksum";
      if (what) out.push(["RG062", line, undefined, `\`${name}\` has ${what} here, so it can change with no edit to this project. ${WHY}`]);
    }
  }
  return out;
}

// What the options for Bazel say of where modules and results come from.
export function options(raw, tools) {
  const out = [];
  tools.splitLines(tools.cleanBazel(raw, false)).forEach((line, i) => {
    const words = tools.wordsOf(line).map((w) => w.replace(/^["']+|["']+$/g, ""));
    words.forEach((word, n) => {
      // `--define=checked=take` or `--define checked=take`
      const defined = word.startsWith("--define=") ? word.slice(9) : word === "--define" ? words[n + 1] ?? "" : "";
      if (defined === "checked=take") out.push(["RG011", i + 1, undefined, "With `checked=take`, the proofs of Rattle's library are copied from `build/checked`, and nothing checks them again."]);
      // Under a name, such as `build:fast`, it is only for who asks for it.
      if (!words[0].includes(":") && (word === "--nobuild" || word.startsWith("--build=") || word.startsWith("--output_groups")) && proofsOff(word, words[n + 1] ?? "")) {
        const shown = word.includes("=") || word === "--nobuild" ? word : `${word} ${words[n + 1] ?? ""}`;
        out.push(["RG035", i + 1, undefined, `With \`${shown}\`, a build doesn't check the proofs, and it passes all the same.`]);
      }
      if (word === "--build_tests_only") {
        out.push(["RG035", i + 1, LOW, "With `--build_tests_only`, a library without a test isn't built, so nothing checks its proofs."]);
      }
      const [, flag, value] = /^(--build_tag_filters|--deleted_packages)=([^]+)$/.exec(word) ?? [];
      if (flag) out.push(["RG035", i + 1, LOW, `With \`${flag}=${value}\`, \`bazel build //...\` leaves targets out without a word. Something else has to check their proofs.`]);
      if (!word.startsWith("--registry=")) return;
      const from = word.slice(11);
      const isKnown = ["https://bcr.bazel.build", "https://raw.githubusercontent.com/bazelbuild/bazel-central-registry/"].some((k) => from.startsWith(k));
      if (!isKnown && from) out.push(["RG062", i + 1, undefined, `Modules come from the registry \`${from}\`, so whoever can write there picks them. ${WHY}`]);
    });
  });
  return out;
}

// What a build file makes of the sources and rules that a proof rests on.
export function build(raw, tools) {
  const calls = read(raw, tools);
  const out = [];
  for (const rule of ["genrule", "write_file", "copy_file", "expand_template", "run_binary"]) {
    for (const { line, of } of calls(rule)) {
      const file = [...of("outs"), ...of("out")].find((f) => f.endsWith(".rt") || f.endsWith(".antt") || (f.startsWith("src/") && f.endsWith(".rs")));
      if (file !== undefined) out.push(["RG063", line, undefined, `The build writes ${file.startsWith(".") ? `a \`${file}\` file` : `\`${file}\``} itself, so it isn't in the project for anyone to read, and no scan sees it.`]);
    }
  }
  // `rattle_library` from anywhere else can be a rule that checks nothing.
  for (const { line, call } of calls("load")) {
    const [from, ...texts] = strings(call);
    const name = texts.find((n) => n === "rattle_library" || n === "rattle_binary");
    if (from === undefined || name === undefined || from.startsWith("@rattle//") || from.startsWith("@@rattle")) continue;
    out.push(["RG045", line, LOW, `\`${name}\` here comes from \`${from}\`, and not from Rattle, so that file decides if a proof is checked at all.`]);
  }
  for (const rule of ["rattle_library", "rattle_binary"]) {
    for (const { line, call, of } of calls(rule)) {
      if (of("tags").includes("manual")) {
        out.push(["RG035", line, LOW, `\`${of("name")[0] ?? "this target"}\` has the tag \`manual\`, so \`bazel build //...\` skips it without a word. Something has to build it by its name.`]);
      }
      if (!fitsNothing(of("target_compatible_with"))) continue;
      if (tools.findWord(tools.bazelSettings(call, "target_compatible_with")[0][1], "select") !== -1) continue;
      out.push(["RG035", line, undefined, `\`${of("name")[0] ?? "this target"}\` fits no machine (\`target_compatible_with\`), so \`bazel build //...\` skips it without a word, and nothing checks its proofs.`]);
    }
  }
  return out;
}

// Whether no machine has all of these, as with two systems at once.
function fitsNothing(fits) {
  const kinds = fits.map((f) => /^@*platforms\/\/([^:]+):([^]*)$/.exec(f)).filter(Boolean);
  return fits.some((f) => f.endsWith(":incompatible")) || kinds.some((a) => kinds.some((b) => a[1] === b[1] && a[2] !== b[2]));
}

const indent = (l) => l.length - l.trimStart().length;

// The lines of a workflow that a shell runs, each with its place.
function commands(lines) {
  const out = [];
  let block = null;
  lines.forEach((line, i) => {
    if (block !== null) {
      if (!line.trim() || indent(line) > block) {
        out.push([i, line]);
        return;
      }
      block = null;
    }
    let text = line.trimStart();
    if (text.startsWith("- ")) text = text.slice(2).trimStart();
    if (!text.startsWith("run:")) return;
    const rest = text.slice(4);
    if (/^\s*[|>]/.test(rest)) block = line.length - text.length;
    else out.push([i, rest]);
  });
  return out;
}

// Whether a line runs `bazel build` or `bazel test`.
function isBuild(line) {
  const words = line.split(/\s+/).filter(Boolean);
  return words.some((w, n) => ["bazel", "bazelisk"].includes(w.split("/").pop()) && ["build", "test"].includes(words[n + 1]));
}

// What anyone can write into an issue, a pull request or a commit.
const WRITTEN = [
  "github.event.issue.title", "github.event.issue.body", "github.event.pull_request.title", "github.event.pull_request.body",
  "github.event.pull_request.head.ref", "github.event.pull_request.head.label", "github.event.comment.body", "github.event.review.body",
  "github.event.discussion.title", "github.event.discussion.body", "github.event.head_commit.message", "github.head_ref",
];

// A workflow of GitHub's that lets a stranger's code or text run with the project's rights,
// or that hides a proof that fails.
export function workflow(file, raw, tools) {
  if (!/(^|[/\\])\.github[/\\]workflows[/\\]/.test(file)) return [];
  const lines = raw.map((l) => (l.trimStart().startsWith("#") ? "" : l));
  const has = (line, word) => tools.findWord(line, word) !== -1;
  const out = [];
  if (lines.some((l) => has(l, "pull_request_target") || l.trimStart().startsWith("workflow_run:"))) {
    lines.forEach((line, i) => {
      const text = line.trimStart().replace(/^- /, "");
      const theirs = ["pull_request.head.", "github.head_ref", "workflow_run.head_", "refs/pull/", "pull_request.merge_commit_sha"];
      const isRef = [...text.matchAll(/ref:|repository:/g)].some(({ index }) => (index === 0 || /[{,"']$/.test(text.slice(0, index).trimEnd())) && theirs.some((w) => text.slice(index).includes(w)));
      const isFetched = (has(text, "gh") && text.includes("pr checkout")) ||
        (has(text, "git") && ["fetch", "pull", "checkout", "switch", "clone"].some((w) => has(text, w)) && (text.includes("pull/") || theirs.some((w) => text.includes(w))));
      if (isRef || (isFetched && !text.startsWith("name:"))) {
        out.push(["RG064", i + 1, undefined, "This checks out what a stranger's pull request has, in a workflow that runs with this project's own rights and secrets. A build runs that code."]);
      }
    });
  }
  const run = commands(lines);
  for (const [i, line] of run.filter(([, l]) => isBuild(l))) {
    // One of these is `supply`'s to say, which knows of the other builds.
    for (const [rule, , level, message] of options(line, tools)) if (rule !== "RG035" || level) out.push([rule, i + 1, level, message]);
  }
  for (const [i, line] of run) {
    let rest = line;
    for (let at; (at = rest.indexOf("${{")) !== -1;) {
      const close = rest.indexOf("}}", at);
      const end = close === -1 ? rest.length : close;
      const inner = rest.slice(at + 3, end);
      const what = WRITTEN.find((w) => inner.includes(w));
      if (what !== undefined) {
        out.push(["RG064", i + 1, undefined, `Anyone can write \`${what}\`, and here it becomes part of a command, so what they write runs. Pass it through \`env:\`.`]);
        break;
      }
      rest = rest.slice(end);
    }
    const isPiped = ["| sh", "| bash", "| sudo sh", "| sudo bash"].some((p) => {
      const at = line.indexOf(p);
      return at !== -1 && !/^[\p{Alphabetic}\p{N}]/u.test(line.slice(at + p.length));
    });
    if (isPiped && (has(line, "curl") || has(line, "wget"))) {
      out.push(["RG064", i + 1, LOW, "This runs whatever that address gives on the day, before the proofs are checked. Pin a version, and compare its checksum."]);
    }
  }
  // `bash -e` is what GitHub runs, and that takes the last command's word for a pipe.
  if (lines.some((l) => l.includes("pipefail") || l.includes("PIPESTATUS") || l.trim().replace(/^(- )+/, "") === "shell: bash")) return out;
  for (const [i, line] of run) {
    const at = line.indexOf(" | ");
    if (at === -1) continue;
    const to = tools.wordsOf(line.slice(at + 3))[0] ?? "";
    if (isBuild(line.slice(0, at)) && ["tee", "tail", "head", "cat"].includes(to)) {
      out.push(["RG051", i + 1, undefined, `The result of this line is that of \`${to}\`, so it passes even if a proof fails. Start with \`set -o pipefail\`.`]);
    }
  }
  return out;
}
