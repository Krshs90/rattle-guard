// The side panel: what is wrong in the whole folder, and how much each contract
// refuses. It reads files through the editor, and only while it is open.
const vscode = require("vscode");

const MOST_FILES = 4000;
const WANTED = "**/{*.rt,*.antt,BUILD,BUILD.bazel,*.bzl,*.bazelrc,*.verdict.axioms,MODULE.bazel,*.MODULE.bazel,.bazelversion,.bazeliskrc,.gitmodules,antt-project.json,tools/bazel}";
const SKIPPED = "**/{node_modules,target,.git,bazel-*}/**";
const ICONS = {
  critical: ["error", "list.errorForeground"], high: ["error", "list.errorForeground"],
  medium: ["warning", "list.warningForeground"], low: ["info"], info: ["question"], good: ["pass", "testing.iconPassed"],
};

const icon = (severity) => {
  const [name, color] = ICONS[severity] ?? ICONS.info;
  return new vscode.ThemeIcon(name, color && new vscode.ThemeColor(color));
};

// One of the two lists. `groups` gives what it shows.
class List {
  constructor(changed) {
    this.onDidChangeTreeData = changed.event;
    this.groups = [];
  }

  getChildren(node) {
    return node ? node.items ?? [] : this.groups;
  }

  getTreeItem(node) {
    const isGroup = Boolean(node.items);
    const state = vscode.TreeItemCollapsibleState;
    const item = new vscode.TreeItem(node.name, !isGroup ? state.None : node.severity === "good" || node.severity === "info" || node.severity === "low" ? state.Collapsed : state.Expanded);
    item.description = node.note;
    if (isGroup) {
      item.iconPath = icon(node.severity);
      return item;
    }
    // As text, since it comes from the files.
    item.tooltip = `${node.name}, ${node.file}:${node.line}\n\n${node.about}`;
    item.command = { title: "Open", command: "vscode.open", arguments: [node.uri, { selection: new vscode.Range(node.line - 1, 0, node.line - 1, 0), preview: true }] };
    return item;
  }
}

function addPanel(context, engine, read) {
  const changed = new vscode.EventEmitter();
  const findings = new List(changed);
  const contracts = new List(changed);
  const views = [
    vscode.window.createTreeView("rattleGuard.findings", { treeDataProvider: findings, showCollapseAll: true }),
    vscode.window.createTreeView("rattleGuard.contracts", { treeDataProvider: contracts, showCollapseAll: true }),
  ];
  let timer;
  let run = 0;

  async function refresh() {
    const mine = ++run;
    const folders = vscode.workspace.workspaceFolders ?? [];
    const found = [];
    for (const folder of folders) {
      const uris = await vscode.workspace.findFiles(new vscode.RelativePattern(folder, WANTED), new vscode.RelativePattern(folder, SKIPPED), MOST_FILES);
      const files = {};
      const places = {};
      for (let i = 0; i < uris.length; i += 32) {
        await Promise.all(uris.slice(i, i + 32).map(async (uri) => {
          const path = vscode.workspace.asRelativePath(uri, false).replace(/\\/g, "/");
          const text = await read(uri);
          if (text !== null) [files[path], places[path]] = [text, uri];
        }));
        if (mine !== run) return;
      }
      if (!Object.keys(files).some((path) => path.endsWith(".rt"))) continue;
      const toml = await read(vscode.Uri.joinPath(folder.uri, "rattle-guard.toml"));
      const all = engine.overview(files, toml ?? "");
      for (const group of [...all.findings, ...all.contracts]) for (const item of group.items) item.uri = places[item.file];
      found.push({ name: folder.name, isPart: uris.length === MOST_FILES, ...all });
    }
    if (mine !== run) return;
    const one = found.length === 1 ? found[0] : null;
    const shown = (key) => (one ? one[key] : found.map((f) => ({ name: f.name, note: f.score, severity: "low", items: f[key] })));
    findings.groups = shown("findings");
    contracts.groups = shown("contracts");
    views[0].description = one?.score ?? "";
    views[0].message = !found.length ? "There is no Rattle code in this folder."
      : found.some((f) => f.isPart) ? `This looked at the first ${MOST_FILES} files.`
      : findings.groups.length ? undefined : "No findings. This reads text and proves nothing.";
    views[1].message = contracts.groups.length || !found.length ? undefined : "No public function has a contract that this could try.";
    changed.fire();
  }

  // Reading a whole folder takes a moment, so only for someone who looks.
  const soon = (wait = 800) => {
    clearTimeout(timer);
    if (views.some((v) => v.visible)) timer = setTimeout(() => refresh().catch((error) => console.error("rattle-guard:", error)), wait);
  };
  context.subscriptions.push(
    changed, ...views,
    ...views.map((v) => v.onDidChangeVisibility((e) => e.visible && soon(0))),
    { dispose: () => clearTimeout(timer) },
    vscode.commands.registerCommand("rattleGuard.refresh", () => soon(0)),
    vscode.workspace.onDidSaveTextDocument((document) => engine.isScannablePath(document.uri.path) && soon()),
  );
  soon(0);
  return { soon, refresh };
}

module.exports = { addPanel };
