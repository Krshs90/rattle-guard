// Runs the extension with a small stand-in for the editor.
import assert from "node:assert/strict";
import { createRequire } from "node:module";
import Module from "node:module";
import { test } from "node:test";

import { check, contractAt, labLink, readSettings } from "../check.mjs";

const LOOSE = "pub fn f(x: u8) -> u8 ensures { x ≤ result } { x }\n";

test("reads the settings that turn something off", () => {
  const { ignore, disabled } = readSettings('# ignore = ["no"]\nignore = [\n  "gen/", # "no2"\n  \'old\',\n]\ndisable_rules = ["RG001"]\n');
  assert.deepEqual(ignore, ["gen/", "old"]);
  assert.deepEqual([...disabled], ["RG001"]);
  assert.deepEqual(readSettings("ignore = 3\nx = [").ignore, []);
});

test("shows only what was asked for", () => {
  const text = "pub fn f() -> u8 ensures { true } { 0 }\n";
  const rules = (toml, least) => check("src/a.rt", text, {}, readSettings(toml), least).findings.map((f) => f.ruleId);
  assert.deepEqual(rules("", "high"), ["RG001"]);
  assert.ok(rules("", "info").includes("RG010"));
  assert.deepEqual(rules('disable_rules = ["RG001"]', "high"), []);
  assert.deepEqual(rules('ignore = ["src/"]', "info"), []);
  assert.deepEqual(rules('ignore = ["sr"]', "high"), ["RG001"]);
});

test("takes a contract without its body", () => {
  const text = "// é\n#[total]\npub fn g(a: u8)\n    -> u8\n    ensures { a ≤ result }\n{\n    a\n}\npub fn h() -> u8 ensures { result ≡ 1 } { 1 }\n";
  assert.equal(contractAt(text, 3), "pub fn g(a: u8)\n    -> u8\n    ensures { a ≤ result }");
  assert.equal(contractAt(text, 9), "pub fn h() -> u8 ensures { result ≡ 1 }");
  assert.equal(contractAt(text, 1), null);
  const code = labLink("≡").split("#lab=")[1];
  assert.equal(Buffer.from(code, "base64url").toString(), "≡");
});

test("follows the editor", async () => {
  const disk = { "/w/src/lib.rt": "pub fn f(x: u8) -> u8 ensures { specs.Ok x result } { x }\n", "/w/specs/Lib.antt": "pub Ok : ℕ → ℕ → Type 0\nOk x r = r ≡ x\n" };
  const on = {};
  const listen = (name) => (fn) => { on[name] = fn; return { dispose() {} }; };
  const uri = (path) => ({ path, toString: () => `file://${path}` });
  const documents = [];
  const shown = new Map();
  let provider;
  let opened;
  const open = (path, text) => {
    const document = {
      uri: uri(path), version: 1, isClosed: false, text,
      getText: () => document.text,
      get lineCount() { return document.text.split("\n").length; },
      lineAt: (n) => { const t = document.text.split("\n")[n]; return { text: t, lineNumber: n, range: [n], firstNonWhitespaceCharacterIndex: t.search(/\S|$/) }; },
    };
    documents.push(document);
    return document;
  };
  const vscode = {
    DiagnosticSeverity: { Error: 0, Warning: 1, Information: 2 },
    Range: class { constructor(...at) { this.at = at; } },
    Diagnostic: class { constructor(range, message, severity) { Object.assign(this, { range, message, severity }); } },
    CodeLens: class { constructor(range, command) { Object.assign(this, { range, command }); } },
    RelativePattern: class { constructor(root, pattern) { Object.assign(this, { root, pattern }); } },
    EventEmitter: class { event = () => ({ dispose() {} }); fire() {} dispose() {} },
    Uri: { parse: (text) => ({ toString: () => text }), joinPath: (base, ...parts) => uri([base.path, ...parts].join("/").replace(/\/+/g, "/").replace(/(.)\/$/, "$1")) },
    env: { openExternal: (to) => { opened = String(to); } },
    window: { activeTextEditor: undefined, showInformationMessage() {} },
    commands: { registerCommand: (_, fn) => { on.command = fn; return { dispose() {} }; } },
    languages: {
      createDiagnosticCollection: () => ({ set: (u, list) => shown.set(u.path, list), delete: (u) => shown.delete(u.path), dispose() {} }),
      registerCodeLensProvider: (_, p) => { provider = p; return { dispose() {} }; },
    },
    workspace: {
      textDocuments: documents,
      getWorkspaceFolder: (u) => (u.path.startsWith("/w/") ? { uri: uri("/w") } : undefined),
      asRelativePath: (u) => u.path.slice(3),
      getConfiguration: () => ({ get: (_, fallback) => fallback }),
      findFiles: async ({ root }) => Object.keys(disk).filter((p) => p.startsWith(root.path)).map(uri),
      fs: { readFile: async (u) => { if (!(u.path in disk)) throw new Error("gone"); return new TextEncoder().encode(disk[u.path]); } },
      createFileSystemWatcher: () => ({ onDidChange: listen("disk"), onDidCreate: listen("made"), onDidDelete: listen("deleted"), dispose() {} }),
      onDidOpenTextDocument: listen("open"), onDidChangeTextDocument: listen("change"), onDidCloseTextDocument: listen("close"), onDidChangeConfiguration: listen("settings"),
    },
  };
  const load = Module._load;
  Module._load = (name, ...rest) => (name === "vscode" ? vscode : load(name, ...rest));
  const extension = createRequire(import.meta.url)("../extension.js");
  Module._load = load;

  const settle = () => new Promise((done) => setTimeout(done, 450));
  const lib = open("/w/src/lib.rt", disk["/w/src/lib.rt"]);
  const context = { subscriptions: [] };
  await extension.activate(context);
  await settle();
  const lenses = () => provider.provideCodeLenses(lib).map((l) => l.command.title);
  assert.match(lenses()[0], /^\$\(check\) One answer fits/);

  // The definition gets weaker on disk, and then again in an open editor.
  disk["/w/specs/Lib.antt"] = "pub Ok : ℕ → ℕ → Type 0\nOk x r = x ≤ r\n";
  on.disk(uri("/w/specs/Lib.antt"));
  await settle();
  assert.deepEqual(lenses(), ["$(info) f(1) may return 1, 2, 3 … 255"]);
  const spec = open("/w/specs/Lib.antt", "pub Ok : ℕ → ℕ → Type 0\nOk x r = ⊤\n");
  on.change({ document: spec, contentChanges: [1] });
  await settle();
  assert.deepEqual(shown.get("/w/src/lib.rt").map((d) => [d.code.value, d.severity]), [["RG001", 0]]);

  vscode.window.activeTextEditor = { document: lib, selection: { active: { line: 0 } } };
  on.command();
  assert.equal(opened, labLink("pub fn f(x: u8) -> u8 ensures { specs.Ok x result }"));

  // A file outside any folder is checked by itself.
  const alone = open("/x/a.rt", LOOSE);
  on.open(alone);
  await settle();
  assert.equal(provider.provideCodeLenses(alone)[0].command.command, "rattleGuard.openLab");
  assert.equal(provider.provideCodeLenses(lib)[0]?.command.command ?? "", "", "it needs the specs");

  lib.isClosed = true;
  documents.splice(documents.indexOf(lib), 1);
  on.close(lib);
  await settle();
  assert.equal(shown.has("/w/src/lib.rt"), false);
  assert.deepEqual(lenses(), []);
  for (const s of context.subscriptions) s.dispose();
});
