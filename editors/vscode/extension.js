// Findings and answers for the Rattle files that are open. It reads files
// through the editor and sends nothing anywhere. It runs the `rattle-guard`
// program only for two commands, and only in a folder that the user trusts.
const { statSync } = require("node:fs");
const { delimiter, isAbsolute, join, relative } = require("node:path");
const vscode = require("vscode");
const { addPanel } = require("./panel.js");

const RULES = "https://proofgap.github.io/rattle-guard/rules/";
const DELAY = 250;

// The program from the settings or an absolute folder on the PATH, and never one
// that came with the code.
function findProgram(name, setting, folder) {
  const isFile = (path) => {
    try {
      return statSync(path).isFile();
    } catch {
      return false;
    }
  };
  const isOutside = (path) => {
    const rel = relative(folder, path);
    return rel.startsWith("..") || isAbsolute(rel);
  };
  if (setting) return isAbsolute(setting) && isFile(setting) ? setting : null;
  const file = process.platform === "win32" ? `${name}.exe` : name;
  return (process.env.PATH ?? "").split(delimiter)
    .filter((dir) => isAbsolute(dir) && isOutside(dir))
    .map((dir) => join(dir, file))
    .find(isFile) ?? null;
}

// Runs `rattle-guard` in a terminal, with no shell between.
async function runProgram(title, folder, args) {
  if (!vscode.workspace.isTrusted) {
    vscode.window.showInformationMessage("Rattle Guard runs programs only in a folder that you trust.");
    return;
  }
  const options = vscode.workspace.getConfiguration("rattleGuard");
  const program = findProgram("rattle-guard", options.get("path", ""), folder.uri.fsPath);
  if (!program) {
    const how = "How to Install";
    const picked = await vscode.window.showErrorMessage(
      "This needs the rattle-guard program. Install it, or set its full path in rattleGuard.path.",
      how,
    );
    if (picked === how) vscode.env.openExternal(vscode.Uri.parse("https://github.com/ProofGap/rattle-guard#install"));
    return;
  }
  const task = new vscode.Task(
    { type: "rattle-guard" }, folder, title, "rattle-guard", new vscode.ProcessExecution(program, args, { cwd: folder.uri.fsPath }), [],
  );
  task.presentationOptions = { reveal: vscode.TaskRevealKind.Always, clear: true, panel: vscode.TaskPanelKind.Shared };
  await vscode.tasks.executeTask(task);
}

async function activate(context) {
  const engine = await import("./check.mjs");
  const diagnostics = vscode.languages.createDiagnosticCollection("rattle-guard");
  const lenses = new Map(); // By the document's address.
  const details = new Map(); // Its fixes and what its contracts say, with the version they are for.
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
      const severity = (!f.allowed && { critical: "Error", high: "Error", medium: "Warning" }[f.severity]) || "Information";
      const item = new vscode.Diagnostic(
        new vscode.Range(line.lineNumber, start, line.lineNumber, line.text.length),
        `${f.message}\n${f.allowed ? `Allowed by a comment in the code: ${f.allowed}` : f.remediation}`,
        vscode.DiagnosticSeverity[severity],
      );
      item.source = "rattle-guard";
      item.code = { value: f.ruleId, target: vscode.Uri.parse(`${RULES}${f.ruleId.toLowerCase()}/`) };
      return item;
    }));
    lenses.set(document.uri.toString(), options.get("showAnswers", true) ? found.lenses : []);
    details.set(document.uri.toString(), { version, fixes: found.fixes, hovers: found.hovers });
    lensesChanged.fire();
  }
  const detailsOf = (document) => {
    const known = details.get(document.uri.toString());
    return known?.version === document.version ? known : { fixes: [], hovers: [] };
  };

  // The file that a command is for, with its folder on this computer.
  const current = () => {
    const document = vscode.window.activeTextEditor?.document;
    const at = document && place(document.uri);
    if (at?.folder?.uri.scheme === "file" && at.path.endsWith(".rt")) return at;
    vscode.window.showInformationMessage("Open a .rt file in a folder first.");
    return null;
  };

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
    panel.soon();
  };
  const panel = addPanel(context, engine, read);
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
      details.delete(key);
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
    vscode.languages.registerHoverProvider({ pattern: "**/*.rt" }, {
      provideHover(document, position) {
        const line = position.line + 1;
        const found = detailsOf(document).hovers.find((h) => h.line <= line && line <= h.last);
        if (!found) return null;
        // As text: names and definitions come from the files.
        const text = new vscode.MarkdownString();
        text.appendText(found.lines.join("\n\n"));
        return new vscode.Hover(text);
      },
    }),
    vscode.languages.registerCodeActionsProvider({ pattern: "**/*.rt" }, {
      provideCodeActions: (document, range, { diagnostics: here }) => [...detailsOf(document).fixes
        .filter((f) => f.lines[0] <= range.end.line + 1 && range.start.line < f.lines[1])
        .map((f) => {
          const action = new vscode.CodeAction(f.title, vscode.CodeActionKind.QuickFix);
          action.diagnostics = here.filter((d) => d.source === "rattle-guard" && f.rules.includes(d.code?.value));
          action.edit = new vscode.WorkspaceEdit();
          action.edit.replace(document.uri, new vscode.Range(document.positionAt(f.start), document.positionAt(f.end)), f.text);
          return action;
        }), ...here.filter((d) => d.source === "rattle-guard").flatMap((d) => {
          const start = engine.allowComment(document.uri.path, d.code?.value);
          if (!start) return [];
          // Without a reason it allows nothing, so the cursor goes to where that belongs.
          const line = document.lineAt(d.range.start.line);
          const indent = line.text.slice(0, line.firstNonWhitespaceCharacterIndex);
          const action = new vscode.CodeAction(`Allow ${d.code.value} here, and write why`, vscode.CodeActionKind.QuickFix);
          action.diagnostics = [d];
          action.command = { title: action.title, command: "rattleGuard.allow", arguments: [document.uri, d.range.start.line, `${indent}${start}`] };
          return [action];
        })],
    }, { providedCodeActionKinds: [vscode.CodeActionKind.QuickFix] }),
    vscode.commands.registerCommand("rattleGuard.allow", async (uri, line, text) => {
      const editor = vscode.window.activeTextEditor;
      if (editor?.document.uri.toString() !== uri?.toString() || typeof text !== "string") return;
      await editor.insertSnippet(new vscode.SnippetString().appendText(text).appendPlaceholder("why this is fine").appendText("\n"), new vscode.Position(line, 0), { undoStopBefore: true, undoStopAfter: true });
    }),
    vscode.commands.registerCommand("rattleGuard.prove", async () => {
      const at = current();
      if (!at) return;
      const antt = vscode.workspace.getConfiguration("rattleGuard").get("anttPath", "");
      const crate = engine.crateOf(at.path).replace(/\/$/, "") || ".";
      await runProgram("Prove contracts", at.folder, ["prove", ...(antt ? ["--antt", antt] : []), "--", crate]);
    }),
    vscode.commands.registerCommand("rattleGuard.mutate", async () => {
      const at = current();
      if (!at) return;
      const command = await vscode.window.showInputBox({
        title: "Test This File's Proofs with Mistakes",
        prompt: "The command that checks your code. It runs on a copy, once for each mistake.",
        placeHolder: "bazel build //...",
        value: context.workspaceState.get("mutateCommand", ""),
        ignoreFocusOut: true,
      });
      const words = engine.wordsOf(command ?? "");
      if (!words.length) return;
      await context.workspaceState.update("mutateCommand", command);
      await runProgram("Test proofs with mistakes", at.folder, ["mutate", ".", "--only", at.path, "--", ...words]);
    }),
    vscode.commands.registerCommand("rattleGuard.verify", async () => {
      const at = current();
      if (!at) return;
      const options = await vscode.window.showInputBox({
        title: "Run the Proofs, and Say What They Prove",
        prompt: "This runs the project's own build with Bazel, which can take an hour the first time. Options for Bazel, if it needs any:",
        placeHolder: "--override_module=rattle=/path/to/rattle",
        value: context.workspaceState.get("verifyOptions", ""),
        ignoreFocusOut: true,
      });
      if (options === undefined) return;
      await context.workspaceState.update("verifyOptions", options);
      const crate = engine.crateOf(at.path).replace(/\/$/, "") || ".";
      await runProgram("Run the proofs", at.folder, ["verify", crate, "--run", "--", ...engine.wordsOf(options)]);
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
