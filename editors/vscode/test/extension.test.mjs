// Runs the extension with a small stand-in for the editor.
import assert from "node:assert/strict";
import { createRequire } from "node:module";
import Module from "node:module";
import { test } from "node:test";

import { check, contractAt, labLink, overview, readSettings, wordsOf } from "../check.mjs";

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

test("offers fixes at the editor's own offsets", () => {
  const text = "/* 😀 */ pub fn f(x: u8, y: u8) -> u8 ensures { x ≤ result } { if x < y { y } else { x } }\n"
    + "pub fn g(x: u8) -> Option<u8> ensures { elim result [ Some n ↦ n ≡ x | Nome ↦ ⊥ ] } { h(x) }\n";
  const { fixes, hovers } = check("src/a.rt", text, {}, readSettings(""), "low");
  const apply = (f) => text.slice(0, f.start) + f.text + text.slice(f.end);
  assert.match(apply(fixes[0]), /-> u8 ensures \{ result ≡ max x y \} \{ if/);
  assert.match(apply(fixes[1]), /\| None ↦ ⊥ \]/);
  assert.deepEqual(hovers[0].lines, [
    "Promises that x is at most result.",
    "Wrong code that it accepts: fn f(x: u8, y: u8) -> u8 { u8::MAX }",
    "f(1, 2) gives 255.",
  ]);
});

test("sums up a folder for the side panel", () => {
  const files = {
    "src/lib.rt": "#[total]\npub fn f(x: u8) -> u8 ensures { x ≤ result } { x }\n#[total]\npub fn g(x: u8) -> u8 ensures { result ≡ x } { x }\n",
    "gen/a.rt": "pub fn h() -> u8 ensures { ⊤ } { 0 }\n",
    "BUILD.bazel": "rattle_binary(\n    name = \"a\",\n    proved = False,\n)\n",
  };
  const all = overview(files, 'ignore = ["gen"]\n');
  assert.equal(all.score, "49/100 (F), 100% covered");
  assert.deepEqual(all.findings.map((g) => [g.name, g.items[0].file, g.items[0].line]).at(0), ["Critical", "BUILD.bazel", 3]);
  assert.deepEqual(all.contracts.map((g) => [g.name, g.note, g.items[0].name]), [
    ["Let wrong answers through", "1 contract", "f"], ["One answer fits", "1 contract", "g"],
  ]);
  assert.match(all.contracts[0].items[0].note, /^refuses \d+%$/);
  assert.equal(overview({ "src/a.rt": "fn main() {}\n" }).score, "No score");
});

test("splits a command without a shell", () => {
  assert.deepEqual(wordsOf(`bazel build "//a b:c" --x='1 2' $HOME;rm`), ["bazel", "build", "//a b:c", "--x=1 2", "$HOME;rm"]);
  assert.deepEqual(wordsOf("  "), []);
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
  const ran = [];
  const trees = {};
  const settings = {};
  const open = (path, text) => {
    const document = {
      uri: uri(path), version: 1, isClosed: false, text,
      getText: () => document.text,
      positionAt: (n) => n,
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
    TreeItem: class { constructor(label, state) { Object.assign(this, { label, state }); } },
    TreeItemCollapsibleState: { None: 0, Collapsed: 1, Expanded: 2 },
    ThemeIcon: class { constructor(id) { this.id = id; } },
    ThemeColor: class {},
    window: { createTreeView: (id, { treeDataProvider }) => (trees[id] = { visible: true, tree: treeDataProvider, onDidChangeVisibility: () => ({ dispose() {} }), dispose() {} }), activeTextEditor: undefined, showInformationMessage() {}, showErrorMessage: async () => { on.missing = true; }, showInputBox: async () => 'bazel build "//a b"' },
    commands: { registerCommand: (name, fn) => { on[name] = fn; return { dispose() {} }; } },
    MarkdownString: class { appendText(text) { this.text = text; } },
    Hover: class { constructor(contents) { this.contents = contents; } },
    CodeAction: class { constructor(title, kind) { Object.assign(this, { title, kind }); } },
    CodeActionKind: { QuickFix: "quickfix" },
    WorkspaceEdit: class { replace(_, range, text) { Object.assign(this, { range, text }); } },
    Task: class { constructor(...parts) { [, this.folder, this.name, , this.execution] = parts; } },
    ProcessExecution: class { constructor(program, args, options) { Object.assign(this, { program, args, options }); } },
    TaskRevealKind: { Always: 1 },
    TaskPanelKind: { Shared: 1 },
    tasks: { executeTask: async (task) => { ran.push(task); } },
    languages: {
      createDiagnosticCollection: () => ({ set: (u, list) => shown.set(u.path, list), delete: (u) => shown.delete(u.path), dispose() {} }),
      registerHoverProvider: (_, p) => { on.hover = p.provideHover; return { dispose() {} }; },
      registerCodeActionsProvider: (_, p) => { on.actions = p.provideCodeActions; return { dispose() {} }; },
      registerCodeLensProvider: (_, p) => { provider = p; return { dispose() {} }; },
    },
    workspace: {
      textDocuments: documents,
      isTrusted: false,
      getWorkspaceFolder: (u) => (u.path.startsWith("/w/") ? { uri: { ...uri("/w"), scheme: "file", fsPath: "/w" } } : undefined),
      asRelativePath: (u) => u.path.slice(3),
      getConfiguration: () => ({ get: (name, fallback) => settings[name] ?? fallback }),
      workspaceFolders: [{ name: "w", uri: uri("/w"), path: "/w" }],
      findFiles: async ({ root: { path } }) => Object.keys(disk).filter((p) => p.startsWith(path)).map(uri),
      fs: { readFile: async (u) => { if (!(u.path in disk)) throw new Error("gone"); return new TextEncoder().encode(disk[u.path]); } },
      createFileSystemWatcher: () => ({ onDidChange: listen("disk"), onDidCreate: listen("made"), onDidDelete: listen("deleted"), dispose() {} }),
      onDidSaveTextDocument: listen("save"), onDidOpenTextDocument: listen("open"), onDidChangeTextDocument: listen("change"), onDidCloseTextDocument: listen("close"), onDidChangeConfiguration: listen("settings"),
    },
  };
  const load = Module._load;
  Module._load = (name, ...rest) => (name === "vscode" ? vscode : load(name, ...rest));
  const extension = createRequire(import.meta.url)("../extension.js");
  Module._load = load;

  const settle = () => new Promise((done) => setTimeout(done, 450));
  const lib = open("/w/src/lib.rt", disk["/w/src/lib.rt"]);
  const context = { subscriptions: [], workspaceState: { get: (_, d) => d, update: async () => {} } };
  await extension.activate(context);
  await settle();
  const lenses = () => provider.provideCodeLenses(lib).map((l) => l.command.title);
  assert.match(lenses()[0], /^\$\(check\) One answer fits/);

  const { tree } = trees["rattleGuard.contracts"];
  const [group] = tree.getChildren();
  const row = tree.getTreeItem(tree.getChildren(group)[0]);
  assert.deepEqual([tree.getTreeItem(group).label, row.label, row.description], ["One answer fits", "f", "refuses 100%"]);
  assert.equal(row.command.arguments[0].path, "/w/src/lib.rt");
  assert.equal(trees["rattleGuard.findings"].description, "100/100 (A+), 100% covered");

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
  on["rattleGuard.openLab"]();
  assert.equal(opened, labLink("pub fn f(x: u8) -> u8 ensures { specs.Ok x result }"));

  assert.match(on.hover(lib, { line: 0 }).contents.text, /^Promises that `specs.Ok x result` holds|^Promises that `⊤` holds/);
  assert.equal(on.hover(lib, { line: 1 }), null);
  const [fix] = on.actions(lib, { start: { line: 0 }, end: { line: 0 } }, { diagnostics: shown.get("/w/src/lib.rt").map((d) => ({ ...d, source: "rattle-guard" })) });
  assert.deepEqual([fix.title, fix.edit.text, fix.diagnostics.length], ["Say `ensures { result ≡ x }`, as the body does", "{ result ≡ x }", 1]);

  // A comment that allows a finding, with the cursor where the reason goes.
  settings.minimumSeverity = "low";
  const oneWay = open("/x/b.rt", "#[total]\npub fn f(x: u8) -> bool\n    ensures { result ≡ true → x < 9 }\n{ x < 5 }\n");
  on.open(oneWay);
  await settle();
  const at = { start: { line: 1 }, end: { line: 1 } };
  const mine = shown.get("/x/b.rt").filter((d) => d.code.value === "RG057").map((d) => ({ ...d, source: "rattle-guard", range: at }));
  const offered = on.actions(oneWay, at, { diagnostics: mine });
  assert.deepEqual(offered.map((a) => a.title), ["Say `ensures { result ≡ ltb x 5 }`, as the body does", "Say it both ways: `result ≡ true ↔ x < 9`", "Allow RG057 here, and write why"]);
  assert.equal(offered[1].diagnostics.length, 1);
  assert.equal(offered[2].command.arguments[2], "// rattle-guard: allow RG057 -- ");
  delete settings.minimumSeverity;

  // A program runs only in a trusted folder, and never one from the folder.
  await on["rattleGuard.prove"]();
  assert.equal(ran.length, 0);
  vscode.workspace.isTrusted = true;
  settings.path = "rattle-guard";
  await on["rattleGuard.prove"]();
  assert.ok(on.missing && ran.length === 0);
  settings.path = process.execPath;
  await on["rattleGuard.prove"]();
  await on["rattleGuard.mutate"]();
  assert.deepEqual(ran.map((t) => t.execution.args), [
    ["prove", "--", "."], ["mutate", ".", "--only", "src/lib.rt", "--", "bazel", "build", "//a b"],
  ]);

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
