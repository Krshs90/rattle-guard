// Findings and answers for the Rattle files that are open. It reads files
// through the editor, runs nothing, and sends nothing anywhere.
const vscode = require("vscode");

const RULES = "https://github.com/Krshs90/rattle-guard/blob/main/docs/rules.md";
const DELAY = 250;

async function activate(context) {
  const engine = await import("./check.mjs");
  const diagnostics = vscode.languages.createDiagnosticCollection("rattle-guard");
  const lenses = new Map(); // By the document's address.
  const lensesChanged = new vscode.EventEmitter();
  const timers = new Map();
  const texts = new Map(); // Files that aren't open, until they change.

  const read = async (uri) => {
    const key = uri.toString();
    const open = vscode.workspace.textDocuments.find((d) => d.uri.toString() === key);
    if (open) return open.getText();
    if (!texts.has(key)) {
      const bytes = await vscode.workspace.fs.readFile(uri).then((b) => b, () => null);
      texts.set(key, bytes && new TextDecoder().decode(bytes));
    }
    return texts.get(key);
  };

  // Where a file is, as the command line would say it.
  const place = (uri) => {
    const folder = vscode.workspace.getWorkspaceFolder(uri);
    const path = folder ? vscode.workspace.asRelativePath(uri, false) : uri.path.split("/").pop();
    return { folder, path: path.replace(/\\/g, "/") };
  };

  // The specs and constants of the same crate.
  const crateFiles = async ({ folder, path }) => {
    const files = {};
    if (!folder || !/\.(rt|antt)$/.test(path)) return files;
    const crate = engine.crateOf(path);
    const root = vscode.Uri.joinPath(folder.uri, crate);
    const pattern = new vscode.RelativePattern(root, "{specs/**/*.antt,src/lib.rt,src/main.rt}");
    for (const uri of await vscode.workspace.findFiles(pattern, null, 500)) {
      const text = await read(uri);
      if (text !== null) files[place(uri).path] = text;
    }
    return files;
  };

  async function check(document) {
    const at = place(document.uri);
    if (!engine.isScannablePath(at.path)) return;
    const version = document.version;
    const options = vscode.workspace.getConfiguration("rattleGuard", document.uri);
    const toml = at.folder && (await read(vscode.Uri.joinPath(at.folder.uri, "rattle-guard.toml")));
    const files = await crateFiles(at);
    if (document.isClosed || document.version !== version) return;

    const found = engine.check(at.path, document.getText(), files, engine.readSettings(toml ?? ""), options.get("minimumSeverity", "medium"));
    diagnostics.set(document.uri, found.findings.map((f) => {
      const line = document.lineAt(Math.min(Math.max(f.line, 1), document.lineCount) - 1);
      const start = Math.min(f.column > 1 ? f.column - 1 : line.firstNonWhitespaceCharacterIndex, line.text.length);
      const severity = { critical: "Error", high: "Error", medium: "Warning" }[f.severity] ?? "Information";
      const item = new vscode.Diagnostic(
        new vscode.Range(line.lineNumber, start, line.lineNumber, line.text.length),
        `${f.message}\n${f.remediation}`,
        vscode.DiagnosticSeverity[severity],
      );
      item.source = "rattle-guard";
      item.code = { value: f.ruleId, target: vscode.Uri.parse(`${RULES}#${f.ruleId.toLowerCase()}`) };
      return item;
    }));
    lenses.set(document.uri.toString(), options.get("showAnswers", true) ? found.lenses : []);
    lensesChanged.fire();
  }

  function soon(document) {
    const key = document.uri.toString();
    clearTimeout(timers.get(key));
    timers.set(key, setTimeout(() => {
      timers.delete(key);
      check(document).catch((error) => console.error("rattle-guard:", error));
    }, DELAY));
  }
  const all = () => vscode.workspace.textDocuments.forEach(soon);

  // A definition in one file can change what a contract in another says.
  const changed = (uri) => {
    texts.delete(uri.toString());
    all();
  };
  const watcher = vscode.workspace.createFileSystemWatcher("**/{*.rt,*.antt,rattle-guard.toml}");

  context.subscriptions.push(
    diagnostics,
    lensesChanged,
    watcher,
    watcher.onDidChange(changed),
    watcher.onDidCreate(changed),
    watcher.onDidDelete(changed),
    { dispose: () => timers.forEach(clearTimeout) },
    vscode.workspace.onDidOpenTextDocument(soon),
    vscode.workspace.onDidChangeTextDocument((e) => {
      if (!e.contentChanges.length) return;
      if (/\.(rt|antt|toml)$/.test(e.document.uri.path)) all();
      else soon(e.document);
    }),
    vscode.workspace.onDidCloseTextDocument((document) => {
      const key = document.uri.toString();
      clearTimeout(timers.get(key));
      timers.delete(key);
      texts.delete(key);
      lenses.delete(key);
      diagnostics.delete(document.uri);
    }),
    vscode.workspace.onDidChangeConfiguration((e) => e.affectsConfiguration("rattleGuard") && all()),
    vscode.languages.registerCodeLensProvider({ pattern: "**/*.rt" }, {
      onDidChangeCodeLenses: lensesChanged.event,
      provideCodeLenses: (document) => (lenses.get(document.uri.toString()) ?? [])
        .filter((l) => l.line <= document.lineCount)
        .map((l) => {
          const title = `${l.loose ? "$(info)" : "$(check)"} ${l.text}`;
          // The lab gets only the contract, so not one that needs other files.
          const command = l.isWhole
            ? { title, tooltip: "Try this contract in the rattle-guard lab", command: "rattleGuard.openLab", arguments: [l.line] }
            : { title, command: "" };
          return new vscode.CodeLens(document.lineAt(l.line - 1).range, command);
        }),
    }),
    vscode.commands.registerCommand("rattleGuard.openLab", (line) => {
      const editor = vscode.window.activeTextEditor;
      const contract = editor && engine.contractAt(editor.document.getText(), line ?? editor.selection.active.line + 1);
      if (contract) vscode.env.openExternal(vscode.Uri.parse(engine.labLink(contract), true));
      else vscode.window.showInformationMessage("Put the cursor on the line of a function first.");
    }),
  );
  all();
}

module.exports = { activate, deactivate() {} };
