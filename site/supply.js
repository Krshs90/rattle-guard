// What builds the proofs: which Rattle compiler and which Bazel a project gets,
// and what it takes from a cache. The same as `src/supply.rs`, without `--diff`.

import { modules, options, workflow } from "./chain.js";

const HOME = "anthropics/rattle";
const LOW = "low";

const SCRIPTS = ["Makefile", "GNUmakefile", "makefile", "Justfile", "justfile", ".justfile"];

// Whether a path ends as the settings of a CI service do.
const isCiName = (name, folders) =>
  (/\.ya?ml$/.test(name) && folders.at(-1) === "workflows" && folders.at(-2) === ".github") ||
  [".gitlab-ci.yml", "azure-pipelines.yml", "bitbucket-pipelines.yml", "Jenkinsfile"].includes(name) ||
  (name === "config.yml" && folders.at(-1) === ".circleci") ||
  (name === "pipeline.yml" && folders.at(-1) === ".buildkite");

// Flags with which a build proves nothing.
const PROOFS_OFF = [
  "--norun_validations", "--run_validations=false", "--run_validations=0", "--run_validations=no",
  "--output_groups=code", "--output_groups=none", "--nobuild", "--unproved",
];

// The variables of a script that hold one of these flags, with that flag.
function namedFlags(lines, tools) {
  const out = [];
  for (const raw of lines) {
    const line = tools.trim(raw).replace(/^(export )+/, "");
    const [, name, value] = /^([A-Za-z0-9_]+)\s*[:=]([^]*)$/.exec(line) ?? [];
    if (!name) continue;
    const words = tools.wordsOf(value).map((w) => w.replace(/^["']+|["']+$/g, ""));
    const flag = words.find((w) => PROOFS_OFF.includes(w));
    if (flag) out.push([name, flag]);
  }
  return out;
}

// Whether a word of a command stands for this variable: `$F`, `${F}` or `${{ env.F }}`.
const usesName = (word, name) => new RegExp(`(\\$|\\$\\{|\\$\\(|env\\.)${name}(?![A-Za-z0-9_])`).test(word);

// What lets the step of a workflow fail, or keeps it from running, whatever it does.
function stepSetting(lines, at, tools) {
  const indent = (line) => line.length - line.trimStart().length;
  let first = at;
  while (first >= 0 && !(lines[first].trimStart().startsWith("- ") && indent(lines[first]) <= indent(lines[at]))) first -= 1;
  if (first < 0) return null;
  for (let i = first; i < lines.length && (i === first || !lines[i].trim() || indent(lines[i]) > indent(lines[first])); i += 1) {
    const words = tools.wordsOf(lines[i]).filter((w) => w !== "-").join(" ");
    if (words === "continue-on-error: true") return words;
    if (words === "if: false" || words === "if: ${{ false }}") return "if: false";
  }
  return null;
}

// The builds of a script that prove nothing, or that pass whatever they find, if
// it has no other that checks the proofs.
function checkScript(file, lines, tools, push) {
  const folders = file.split(/[/\\]/);
  const isCi = isCiName(folders.pop(), folders);
  const found = [];
  const off = namedFlags(lines, tools);
  let command = "";
  let start = 0;
  for (const [i, raw] of lines.entries()) {
    if (command === "") start = i + 1;
    let line = tools.trim(raw);
    if (line.startsWith("#") || line.startsWith("//")) line = "";
    if (line.includes(" #")) line = line.slice(0, line.indexOf(" #"));
    line = tools.wordsOf(line).join(" ").replace(/^- /, "").replace(/^run: /, "").replace(/^[@ ]+/, "");
    // A command goes on after a backslash.
    if (line.endsWith("\\")) {
      command += `${line.slice(0, -1)} `;
      continue;
    }
    const whole = command + line;
    command = "";
    const words = tools.wordsOf(whole).map((w) => w.replace(/^["';()`]+|["';()`]+$/g, ""));
    const builds = (isTool, steps) => words.some((w, n) => isTool(w.split("/").pop()) && steps.includes(words[n + 1]));
    const isBazel = builds((w) => ["bazel", "bazelisk", "$(BAZEL", "$BAZEL", "${BAZEL}"].includes(w), ["build", "test"]);
    // Lean or AnTT by itself checks proofs too.
    const isProver = (w) => ["lake", "lean", "antt"].includes(w.split("/").pop());
    if (isProver(words[0] ?? "") || words.some((w, n) => n > 0 && isProver(w) && ["&&", "env", "timeout", "exec"].includes(words[n - 1]))) return;
    if (["echo", "name:", "printf"].includes(words[0]) || !(isBazel || builds((w) => w === "rattle", ["build"]))) continue;
    const flag = PROOFS_OFF.find((f) => words.includes(f)) ?? off.find(([name]) => words.some((w) => usesName(w, name)))?.[1];
    const end = isCi && !whole.includes("exit 1") && ["|| true", "|| :", "|| exit 0", "|| echo", "|| printf"].find((e) => whole.includes(e));
    const setting = isCi && stepSetting(lines, start - 1, tools);
    if (flag) found.push([start, `With \`${flag}\`, this builds without checking a proof, and nothing else in this file checks them.`]);
    else if (!isBazel) continue;
    else if (end) found.push([start, `After \`${end}\`, this passes even if a proof fails, and nothing else in this file checks them.`]);
    else if (setting) found.push([start, `With \`${setting}\`, no proof that fails here stops anything, and nothing else in this file checks them.`]);
    // One build with its proofs is enough.
    else return;
  }
  for (const [line, message] of found) push("RG051", line, message, isCi ? undefined : LOW);
}

// Which of these files a path names, if any.
export function setupKind(path) {
  const parts = path.split(/[/\\]/);
  const name = parts.pop();
  if (name === "MODULE.bazel" || name.endsWith(".MODULE.bazel")) return "module";
  if (name === ".bazelversion") return "version";
  if (name === ".bazeliskrc") return "bazelisk";
  if (name === ".gitmodules") return "submodules";
  if (name === "antt-project.json") return "project";
  if (["bazel", "bazel.ps1", "bazel.bat"].includes(name) && parts.at(-1) === "tools") return "wrapper";
  if (isCiName(name, parts) || SCRIPTS.includes(name) || name.endsWith(".mk") || name.endsWith(".sh")) return "script";
  return "";
}

const place = (address) =>
  address.trim().toLowerCase().replace(/\/+$/, "").replace(/\.git$/, "").replace(/\/+$/, "");

const isHome = (address) =>
  ["https://github.com/", "ssh://git@github.com/", "git@github.com:"].some((start) => place(address) === start + HOME);

const isFromHome = (address) =>
  ["https://github.com/", "https://codeload.github.com/"].some((start) =>
    address.trim().toLowerCase().startsWith(`${start}${HOME}/`));

// The text in quotes, for each string in a value.
export function strings(value) {
  const out = [];
  const quote = /["']/g;
  for (let found = quote.exec(value); found; found = quote.exec(value)) {
    const end = value.indexOf(found[0], found.index + 1);
    if (end === -1) return out;
    out.push(value.slice(found.index + 1, end));
    quote.lastIndex = end + 1;
  }
  return out;
}

// Whether a path leaves the folder of the scan, from the file that names it.
export function leaves(file, path) {
  if (/^[/~$%]/.test(path) || path.includes(":")) return !path.startsWith("%workspace%");
  let depth = file.split("/").length - 1;
  for (const part of path.split("/")) {
    if (part === "..") depth -= 1;
    else if (part !== "" && part !== ".") depth += 1;
    if (depth < 0) return true;
  }
  return false;
}

const elsewhere = (path) =>
  `The compiler is whatever is at \`${path}\` on the machine that builds, and nothing here says which one.`;

// Each call such as `bazel_dep(name = "x")`, as where it starts and what is in it.
export const callsIn = (code, tools) => (name) => {
  const out = [];
  let from = 0;
  for (;;) {
    const at = tools.findWord(code.slice(from), name);
    if (at === -1) return out;
    const start = from + at;
    from = start + name.length;
    const open = code.slice(from).search(/\S/);
    if (open === -1 || code[from + open] !== "(") continue;
    const inner = from + open + 1;
    let depth = 1;
    let quote = "";
    let end = inner;
    for (; end < code.length; end += 1) {
      const c = code[end];
      if (quote) {
        if (c === quote) quote = "";
      } else if (c === '"' || c === "'") quote = c;
      else if ("([{".includes(c)) depth += 1;
      else if (")]}".includes(c)) depth -= 1;
      if (depth === 0) break;
    }
    out.push([start, code.slice(inner, end)]);
    from = end;
  }
};

// `tools` has what the engine reads Bazel files with.
function checkModule(file, raw, tools, say) {
  const code = tools.cleanBazel(raw, false);
  const lineOf = tools.linesOf(code);
  const resolve = tools.bazelNames(code);
  const calls = callsIn(code, tools);
  for (const rule of ["git_override", "archive_override", "local_path_override", "single_version_override"]) {
    for (const [at, call] of calls(rule)) {
      const of = (argument) => {
        const value = tools.bazelSettings(call, argument)[0];
        return value ? strings(resolve(value[1])) : [];
      };
      const has = (argument) => tools.bazelSettings(call, argument).length > 0;
      const names = of("module_name");
      if (names.length !== 1 || names[0] !== "rattle") continue;
      const line = lineOf(at);
      if (of("patches").length || of("patch_cmds").length) {
        say(line, "This patches Rattle's source, and builds the compiler that checks each proof from the result.");
      }
      const copy = (from) =>
        say(line, `Rattle comes from ${from}, and not from Anthropic, so what a proof means here is up to that copy.`);
      if (rule === "git_override") {
        const remote = of("remote")[0];
        if (remote !== undefined && !isHome(remote)) copy(`\`${remote}\``);
        if (!has("commit")) {
          say(line, "Rattle has no fixed `commit` here, so the compiler that checks the proofs can change with no edit to this project.", LOW);
        }
      } else if (rule === "archive_override") {
        const url = [...of("urls"), ...of("url")].find((u) => !isFromHome(u));
        if (url !== undefined) copy(`\`${url}\``);
        if (!has("integrity") && !has("sha256")) {
          say(line, "Rattle has no checksum here, so the compiler that checks the proofs can change with no edit to this project.", LOW);
        }
      } else if (rule === "local_path_override") {
        const path = of("path")[0];
        if (path !== undefined) say(line, leaves(file, path) ? elsewhere(path) : `The compiler is a copy in this project, at \`${path}\`, so an edit there changes what each proof means.`, LOW);
      } else {
        const registry = of("registry")[0];
        if (registry !== undefined) copy(`the registry \`${registry}\``);
      }
    }
  }
}

// Which Rattle a module asks for, in a few words, or an empty text.
export function compilerOf(file, raw, tools) {
  const code = tools.cleanBazel(raw, false);
  const resolve = tools.bazelNames(code);
  const calls = callsIn(code, tools);
  for (const rule of ["git_override", "archive_override", "local_path_override"]) {
    for (const [, call] of calls(rule)) {
      const of = (argument) => {
        const value = tools.bazelSettings(call, argument)[0];
        return value && strings(resolve(value[1]))[0];
      };
      if (of("module_name") !== "rattle") continue;
      if (of("patches") !== undefined || of("patch_cmds") !== undefined) return "patched here";
      const pinned = (isOurs, at) => (!isOurs ? "a copy, not Anthropic's" : at === undefined ? "Anthropic's, not pinned" : `Anthropic's at ${at}`);
      if (rule === "git_override") {
        const commit = of("commit");
        return pinned(isHome(of("remote") ?? ""), commit && Array.from(commit).slice(0, 8).join(""));
      }
      if (rule === "archive_override") {
        return pinned(isFromHome(of("urls") ?? of("url") ?? ""), (of("integrity") ?? of("sha256")) === undefined ? undefined : "a checksum");
      }
      const path = of("path");
      return path !== undefined && leaves(file, path) ? "whatever is installed" : "a copy in this project";
    }
  }
  return "";
}

// A version of Bazel from a fork, as `owner/version`.
function forkOf(version) {
  const at = version.trim().indexOf("/");
  const owner = version.trim().slice(0, Math.max(at, 0));
  return at > 0 && owner !== "bazelbuild" ? version.trim() : "";
}

function checkSubmodules(lines, say) {
  let isCompiler = false;
  lines.forEach((text, i) => {
    const line = text.trim();
    if (line.startsWith("[submodule")) {
      const name = line.slice(10).replace(/\]+$/, "").trim().replace(/^"+|"+$/g, "");
      isCompiler = ["rattle", "rattle-src", "rattle-upstream"].includes(name.split("/").pop());
      return;
    }
    const at = line.indexOf("=");
    if (at === -1 || line.slice(0, at).trim() !== "url") return;
    const url = line.slice(at + 1).trim();
    if (isCompiler && place(url).split(/[/:]/).pop() === "rattle" && url.includes(":") && !isHome(url)) {
      say(i + 1, `This copy of Rattle comes from \`${url}\`, and not from Anthropic. If it builds the compiler, what a proof means here is up to that copy.`, LOW);
    }
  });
}

// `push(rule, line, message, severity)` takes each finding.
export function checkSetup(file, raw, tools, metrics, push) {
  const say = (line, message, severity) => push("RG045", line, message, severity);
  const lines = tools.splitLines(raw);
  const kind = setupKind(file);
  if (kind === "script") {
    checkScript(file, lines, tools, push);
    for (const [rule, line, level, message] of workflow(file, lines, tools)) push(rule, line, message, level);
    return;
  }
  metrics.bazelFiles += 1;
  if (kind === "module") {
    checkModule(file, raw, tools, say);
    for (const [rule, line, level, message] of modules(raw, tools)) push(rule, line, message, level);
  }
  else if (kind === "version") {
    const at = lines.findIndex((l) => l.trim());
    const fork = at === -1 ? "" : forkOf(lines[at]);
    if (fork) {
      say(at + 1, `Bazelisk takes Bazel from \`${fork}\`, a fork, and Bazel runs each check of a proof, so a changed one can pass them all.`);
    }
  } else if (kind === "bazelisk") {
    lines.forEach((text, i) => {
      const at = text.indexOf("=");
      if (at === -1) return;
      const [key, value] = [text.slice(0, at).trim(), text.slice(at + 1).trim()];
      const isOther = ["BAZELISK_BASE_URL", "BAZELISK_FORMAT_URL"].includes(key)
        ? value && !value.startsWith("https://github.com/bazelbuild/")
        : key === "USE_BAZEL_VERSION" && forkOf(value);
      if (isOther) {
        say(i + 1, `Bazelisk takes Bazel from \`${value}\`, and Bazel runs each check of a proof, so a changed one can pass them all.`);
      }
    });
  } else if (kind === "wrapper") {
    say(1, "Bazelisk runs this file in place of Bazel, so it decides what `bazel build` does and what it prints.", LOW);
  } else if (kind === "submodules") checkSubmodules(lines, say);
  else if (kind === "project") {
    const lineOf = tools.linesOf(raw);
    const key = /"axioms"(\s*:\s*\[)?/g;
    for (let found = key.exec(raw); found; found = key.exec(raw)) {
      if (!found[1]) continue;
      const close = raw.indexOf("]", key.lastIndex);
      const end = close === -1 ? raw.length : close;
      const names = strings(raw.slice(key.lastIndex, end));
      key.lastIndex = end;
      if (!names.length) continue;
      metrics.axiomCount += names.length;
      const more = names.length > 8 ? ` and ${names.length - 8} more` : "";
      push("RG005", lineOf(found.index), `Each check that starts from this file may use ${names.slice(0, 8).map((n) => `\`${n}\``).join(", ")}${more}, which nothing proves.`);
    }
  }
}

// What a `.bazelrc` says of where the compiler and the checked proofs come from.
export function checkOptions(file, raw, tools, push) {
  for (const [rule, line, level, message] of options(raw, tools)) push(rule, line, message, level);
  tools.splitLines(tools.cleanBazel(raw, false)).forEach((line, i) => {
    const [first, path] = tools.wordsOf(line).map((w) => w.replace(/^["']+|["']+$/g, ""));
    if ((first === "import" || first === "try-import") && path !== undefined) {
      const isInside = path.startsWith("%workspace%");
      if (!isInside || !path.endsWith(".bazelrc")) {
        push("RG023", i + 1, `Bazel takes more options from \`${path}\`, which this scan doesn't read. One line there can skip the proofs.`, isInside && first === "import" ? undefined : LOW);
      }
    }
    for (const word of tools.wordsOf(line)) {
      const at = word.indexOf("=");
      if (at === -1) continue;
      const flag = word.slice(0, at);
      const value = word.slice(at + 1).replace(/^["']+|["']+$/g, "");
      if (flag === "--override_module" || flag === "--override_repository") {
        const path = /^rattle\+?=/.test(value) ? value.slice(value.indexOf("=") + 1) : undefined;
        if (path !== undefined && leaves(file, path)) push("RG045", i + 1, elsewhere(path), LOW);
      } else if ((flag === "--remote_cache" || flag === "--remote_executor") && value) {
        const what = flag === "--remote_cache" ? "A build takes results from" : "A build runs its checks at";
        const host = /^(http|grpc):\/\/([^]*)$/.exec(value)?.[2];
        const isOpen = host !== undefined && !["localhost", "127.0.0.1", "[::1]"].some((here) => host.startsWith(here));
        const more = isOpen
          ? "with no encryption, so anyone on the way can hand it a proof that never passed."
          : "so whoever can write there can hand it a proof that never passed.";
        push("RG046", i + 1, `${what} \`${value}\`, ${more}`, isOpen ? undefined : LOW);
      }
    }
  });
}
