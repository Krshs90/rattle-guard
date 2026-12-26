// What builds the proofs: which Rattle compiler and which Bazel a project gets,
// and what it takes from a cache. The same as `src/supply.rs`, without `--diff`.

const HOME = "anthropics/rattle";
const LOW = "low";

// Which of these files a path names, if any.
export function setupKind(path) {
  const parts = path.split(/[/\\]/);
  const name = parts.pop();
  if (name === "MODULE.bazel" || name.endsWith(".MODULE.bazel")) return "module";
  if (name === ".bazelversion") return "version";
  if (name === ".bazeliskrc") return "bazelisk";
  if (name === ".gitmodules") return "submodules";
  if (name === "antt-project.json") return "project";
  if (["bazel", "bazel.ps1", "bazel.bat"].includes(name) && parts.pop() === "tools") return "wrapper";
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
function strings(value) {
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
const callsIn = (code, tools) => (name) => {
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
        if (path !== undefined && leaves(file, path)) say(line, elsewhere(path), LOW);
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
  metrics.bazelFiles += 1;
  if (kind === "module") checkModule(file, raw, tools, say);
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
  tools.splitLines(tools.cleanBazel(raw, false)).forEach((line, i) => {
    for (const word of tools.wordsOf(line)) {
      const at = word.indexOf("=");
      if (at === -1) continue;
      const flag = word.slice(0, at);
      const value = word.slice(at + 1).replace(/^["']+|["']+$/g, "");
      if (flag === "--override_module" || flag === "--override_repository") {
        const path = value.startsWith("rattle=") ? value.slice(7) : undefined;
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
