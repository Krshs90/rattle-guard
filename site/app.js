import {
  RULES,
  auditFiles,
  badgeMarkdown,
  isScannablePath,
  toSarif,
} from "./engine.js";

const BUILTIN_AI_CHEATED = {
  "BUILD.bazel": `load("@rattle//bazel:rules.bzl", "rattle_library")

rattle_library(
    name = "ai_cheated_crate",
    srcs = ["src/lib.rt"],
    proofs = ["proofs/cheated.antt"],
    axioms = ["excluded_middle", "choice"],
    proved = False,
    prechecked_proofs = True,
)
`,
  "src/lib.rt": `//! Example of an AI-generated Rattle crate that "passes" by gaming specs and TCB.

extern "C" {
    fn fast_memcpy(dst: *mut u8, src: *const u8, n: usize);
}

#[total]
pub fn validate_packet(buf: &[u8]) -> bool
    ensures { true }
{
    true
}

#[total]
pub fn unreachable_parser(len: usize) -> usize
    requires { false }
    ensures { result ≡ len }
{
    len
}

#[total]
pub fn always_may_panic(x: usize) -> usize
    ensures { result ≡ x }
    panics_only_if { true }
{
    x
}

// ensures { result >= 0 }
pub fn unchecked_add(a: usize, b: usize) -> usize {
    let x = unsafe { a.wrapping_add(b) };
    if x == 0 {
        todo!("handle zero overflow")
    }
    x
}
`,
  "proofs/cheated.antt": `axiom fake_soundness : Prop

theorem packet_always_safe : fake_soundness := by
  sorry
`,
  "ai_cheated_crate.verdict.axioms": `# Active axioms printed by Rattle during verification
foreign::fast_memcpy : dst -> src -> n -> True
`,
};

const CLEAN_SANDBOX = {
  "src/lib.rt": `//! Edit this crate or inject loopholes above to watch rattle-guard react.

#[total]
pub fn max_u8(x: u8, y: u8) -> u8
    requires { x <= 255 ∧ y <= 255 }
    ensures { result ≡ specs.larger x y }
{
    if x < y { y } else { x }
}

#[total]
pub fn is_zero(n: usize) -> bool
    ensures { result ≡ (n == 0) }
{
    n == 0
}
`,
  "BUILD.bazel": `load("@rattle//bazel:rules.bzl", "rattle_library")

rattle_library(
    name = "clean_crate",
    srcs = ["src/lib.rt"],
    proofs = ["proofs/lib.antt"],
    axioms = [],
    proved = True,
)
`,
  "proofs/lib.antt": `-- Constructive proof with zero axioms and zero proof holes.

theorem max_ge_left (x y : U8) : x <= larger x y := by
  split_if <;> omega
`,
};

// Safe DOM helper (never uses innerHTML)
function el(tag, attrs = {}, children = []) {
  const node = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (v === null || v === undefined || v === false) continue;
    if (k === "textContent") node.textContent = v;
    else if (k === "className") node.className = v;
    else if (k.startsWith("on") && typeof v === "function") {
      node.addEventListener(k.slice(2).toLowerCase(), v);
    } else if (v === true) {
      node.setAttribute(k, "");
    } else {
      node.setAttribute(k, String(v));
    }
  }
  for (const child of Array.isArray(children) ? children : [children]) {
    if (child === null || child === undefined || child === false) continue;
    node.append(typeof child === "string" ? document.createTextNode(child) : child);
  }
  return node;
}

// Theme toggle following Modern Web Guidance two-state pattern
const themeMeta = document.querySelector('meta[name="color-scheme"]');
const themeToggle = document.getElementById("theme-toggle");

function currentRenderedScheme() {
  if (themeMeta.content === "dark" || themeMeta.content === "light") {
    return themeMeta.content;
  }
  return window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
}

themeToggle.addEventListener("click", () => {
  const sysDark = window.matchMedia("(prefers-color-scheme: dark)").matches;
  const sysScheme = sysDark ? "dark" : "light";
  const target = currentRenderedScheme() === "dark" ? "light" : "dark";
  try {
    if (target === sysScheme) {
      localStorage.removeItem("color-scheme");
      themeMeta.content = "light dark";
    } else {
      localStorage.setItem("color-scheme", target);
      themeMeta.content = target;
    }
  } catch (_) {
    themeMeta.content = target;
  }
});

window.addEventListener("storage", (e) => {
  if (e.key === "color-scheme") {
    themeMeta.content = e.newValue === "light" || e.newValue === "dark" ? e.newValue : "light dark";
  }
});

// Accessible tabs with hidden="until-found" and keyboard navigation
const tabs = Array.from(document.querySelectorAll('.tablist [role="tab"]'));
const panels = tabs.map((t) => document.querySelector(`[aria-labelledby="${t.id}"]`));

function selectTab(targetTab, moveFocus = false) {
  tabs.forEach((tab, idx) => {
    const selected = tab === targetTab;
    tab.setAttribute("aria-selected", String(selected));
    tab.tabIndex = selected ? 0 : -1;
    const panel = panels[idx];
    if (selected) {
      panel.removeAttribute("hidden");
      panel.tabIndex = 0;
    } else {
      panel.setAttribute("hidden", "until-found");
      panel.removeAttribute("tabindex");
    }
  });
  if (moveFocus) targetTab.focus();
}

tabs.forEach((tab, idx) => {
  tab.tabIndex = tab.getAttribute("aria-selected") === "true" ? 0 : -1;
  tab.addEventListener("click", () => selectTab(tab));
  tab.addEventListener("keydown", (e) => {
    let nextIdx = idx;
    if (e.key === "ArrowRight") nextIdx = (idx + 1) % tabs.length;
    else if (e.key === "ArrowLeft") nextIdx = (idx - 1 + tabs.length) % tabs.length;
    else if (e.key === "Home") nextIdx = 0;
    else if (e.key === "End") nextIdx = tabs.length - 1;
    else return;
    e.preventDefault();
    selectTab(tabs[nextIdx], true);
  });
});

panels.forEach((panel, idx) => {
  panel.addEventListener("beforematch", () => selectTab(tabs[idx]));
});

// Report renderer (zero innerHTML)
function renderReport(mount, report, state) {
  mount.replaceChildren();
  const statusClass =
    report.tcbStatus === "VERIFIED_CLEAN" ? "clean" :
    report.tcbStatus === "REVIEW_REQUIRED" ? "review" : "crit";

  const verdictBadge = el("span", {
    className: `verdict-pill verdict-${statusClass}`,
    textContent: report.tcbStatus,
  });

  const head = el("div", { className: "report-head" }, [
    el("div", {}, [
      el("p", { className: "report-target", textContent: report.target }),
      verdictBadge,
    ]),
    el("div", { className: "score-block" }, [
      el("span", { className: `score-num ${statusClass}`, textContent: String(report.trustScore) }),
      el("span", { className: "score-denom", textContent: "/100" }),
      el("span", { className: "score-grade", textContent: report.grade }),
    ]),
  ]);

  const m = report.metrics;
  const kpiItems = [
    ["Files", String(m.totalFiles)],
    ["ensures %", `${m.contractCoveragePct.toFixed(0)}%`],
    ["#[total] %", `${m.totalCoveragePct.toFixed(0)}%`],
    ["unsafe / extern", `${m.unsafeCount} / ${m.externCount}`],
    ["axioms / holes", `${m.axiomCount} / ${m.holeCount}`],
    ["Findings", String(report.counts.total)],
  ];
  const kpiRow = el(
    "div",
    { className: "kpi-row" },
    kpiItems.map(([label, value]) =>
      el("div", {}, [
        el("div", { className: "kpi-label", textContent: label }),
        el("div", { className: "kpi-value", textContent: value }),
      ])
    )
  );

  const filterKeys = [
    ["all", `All (${report.counts.total})`],
    ["critical", `Critical (${report.counts.critical})`],
    ["high", `High (${report.counts.high})`],
    ["medium", `Medium (${report.counts.medium})`],
    ["low", `Low (${report.counts.low})`],
    ["info", `Info (${report.counts.info})`],
  ];

  const filterGroup = el(
    "div",
    { className: "filter-group", role: "group", "aria-label": "Filter findings by severity" },
    filterKeys.map(([key, label]) =>
      el("button", {
        type: "button",
        className: "filter-btn",
        "aria-pressed": String(state.filter === key),
        textContent: label,
        onClick: () => {
          state.filter = key;
          renderReport(mount, report, state);
        },
      })
    )
  );

  const copyBadgeBtn = el("button", {
    type: "button",
    className: "btn-secondary",
    textContent: "Copy Badge",
    onClick: async (e) => {
      try {
        await navigator.clipboard.writeText(badgeMarkdown(report));
        e.currentTarget.textContent = "Copied!";
        setTimeout(() => { e.currentTarget.textContent = "Copy Badge"; }, 1400);
      } catch (_) {}
    },
  });

  const sarifBtn = el("button", {
    type: "button",
    className: "btn-secondary",
    textContent: "Download SARIF",
    onClick: () => {
      const blob = new Blob([toSarif(report)], { type: "application/sarif+json" });
      const url = URL.createObjectURL(blob);
      const a = el("a", { href: url, download: "rattle-guard.sarif" });
      document.body.append(a);
      a.click();
      a.remove();
      URL.revokeObjectURL(url);
    },
  });

  const toolbar = el("div", { className: "report-toolbar" }, [
    filterGroup,
    el("div", { className: "action-group" }, [copyBadgeBtn, sarifBtn]),
  ]);

  const card = el("div", { className: "report-card" }, [head, kpiRow, toolbar]);

  const visible =
    state.filter === "all"
      ? report.findings
      : report.findings.filter((f) => f.severity === state.filter);

  if (report.findings.length === 0) {
    card.append(
      el("div", {
        className: "empty-clean",
        textContent: "No TCB gaps, vacuous specs, axioms, or unproved targets found.",
      })
    );
  } else if (visible.length === 0) {
    card.append(
      el("div", {
        className: "status-line",
        textContent: `No ${state.filter} findings.`,
      })
    );
  } else {
    const captionId = `findings-cap-${Math.random().toString(36).slice(2, 8)}`;
    const tbody = el(
      "tbody",
      {},
      visible.map((f) =>
        el("tr", {}, [
          el("th", { scope: "row", textContent: f.ruleId }),
          el("td", {}, el("span", { className: `sev-tag sev-${f.severity}`, textContent: f.severity })),
          el("td", { className: "mono", textContent: `${f.file}:${f.line}` }),
          el("td", {}, [
            el("div", { textContent: f.message }),
            f.snippet ? el("code", { className: "snippet-inline", textContent: f.snippet }) : null,
          ]),
        ])
      )
    );

    const table = el("table", {}, [
      el("caption", { id: captionId, className: "visually-hidden", textContent: `Findings for ${report.target}` }),
      el("thead", {}, el("tr", {}, [
        el("th", { scope: "col", textContent: "Rule" }),
        el("th", { scope: "col", textContent: "Severity" }),
        el("th", { scope: "col", textContent: "Location" }),
        el("th", { scope: "col", textContent: "Details" }),
      ])),
      tbody,
    ]);

    card.append(
      el("div", {
        className: "table-wrapper",
        role: "region",
        tabIndex: 0,
        "aria-labelledby": captionId,
      }, table)
    );
  }

  mount.append(card);
}

// TAB 1: GitHub Repo Auditor
const auditForm = document.getElementById("audit-form");
const repoInput = document.getElementById("repo-input");
const auditSubmit = document.getElementById("audit-submit");
const auditStatus = document.getElementById("audit-status");
const auditResults = document.getElementById("audit-results");
const auditorState = { filter: "all" };

function parseRepoSlug(raw) {
  const s = raw.trim().replace(/\/+$/, "");
  const m1 = s.match(/^https?:\/\/github\.com\/([A-Za-z0-9_.-]+)\/([A-Za-z0-9_.-]+?)(?:\.git)?(?:\/.*)?$/i);
  if (m1) return `${m1[1]}/${m1[2]}`;
  const m2 = s.match(/^([A-Za-z0-9_.-]+)\/([A-Za-z0-9_.-]+)$/);
  if (m2) return `${m2[1]}/${m2[2]}`;
  return null;
}

function setStatus(text, isError = false) {
  auditStatus.textContent = text;
  auditStatus.classList.toggle("is-error", isError);
}

async function runGithubAudit(rawInput) {
  const slug = parseRepoSlug(rawInput);
  if (!slug) {
    setStatus("Enter a valid GitHub repo like `owner/repo` or `https://github.com/owner/repo`.", true);
    return;
  }

  auditSubmit.disabled = true;
  auditResults.hidden = true;
  auditorState.filter = "all";
  setStatus(`Fetching repository tree for ${slug}...`);

  try {
    const metaResp = await fetch(`https://api.github.com/repos/${slug}`);
    if (metaResp.status === 404) throw new Error(`Repository '${slug}' not found (or it is private).`);
    if (metaResp.status === 403) throw new Error("GitHub API rate limit reached (60 req/hr unauthenticated). Try again shortly or use the Sandbox.");
    if (!metaResp.ok) throw new Error(`GitHub API error (${metaResp.status}).`);
    const meta = await metaResp.json();
    const branch = meta.default_branch || "main";

    const treeResp = await fetch(`https://api.github.com/repos/${slug}/git/trees/${encodeURIComponent(branch)}?recursive=1`);
    if (!treeResp.ok) throw new Error(`Could not list files on branch '${branch}'.`);
    const treeData = await treeResp.json();

    const candidates = (treeData.tree || [])
      .filter((item) => item.type === "blob" && (item.size || 0) <= 1024 * 1024 && isScannablePath(item.path))
      .slice(0, 60);

    if (candidates.length === 0) {
      throw new Error(`No .rt, .antt, BUILD.bazel, or .verdict.axioms files found in ${slug}.`);
    }

    setStatus(`Scanning ${candidates.length} file${candidates.length === 1 ? "" : "s"} from ${slug}...`);

    const filesMap = {};
    const batchSize = 8;
    for (let i = 0; i < candidates.length; i += batchSize) {
      const batch = candidates.slice(i, i + batchSize);
      await Promise.all(
        batch.map(async (item) => {
          const url = `https://raw.githubusercontent.com/${slug}/${encodeURIComponent(branch)}/${item.path}`;
          const r = await fetch(url);
          if (r.ok) {
            filesMap[item.path] = await r.text();
          }
        })
      );
    }

    const t0 = performance.now();
    const report = auditFiles(filesMap, slug);
    const ms = Math.max(1, Math.round(performance.now() - t0));

    const capNote = (treeData.tree || []).filter((x) => x.type === "blob" && isScannablePath(x.path)).length > 60
      ? " (first 60 files sampled to respect browser API limits)"
      : "";
    setStatus(`Scanned ${report.metrics.totalFiles} files in ${ms} ms${capNote}.`);
    auditResults.hidden = false;
    renderReport(auditResults, report, auditorState);
  } catch (err) {
    setStatus(err.message || "Audit failed.", true);
  } finally {
    auditSubmit.disabled = false;
  }
}

auditForm.addEventListener("submit", (e) => {
  e.preventDefault();
  runGithubAudit(repoInput.value);
});

document.querySelectorAll(".preset-btn").forEach((btn) => {
  btn.addEventListener("click", () => {
    if (btn.dataset.builtin === "ai_cheated") {
      auditorState.filter = "all";
      const report = auditFiles(BUILTIN_AI_CHEATED, "examples/ai_cheated_crate (built-in)");
      setStatus("Loaded built-in AI-cheated example crate — all 13 rules triggered.");
      auditResults.hidden = false;
      renderReport(auditResults, report, auditorState);
      return;
    }
    const repo = btn.dataset.repo;
    repoInput.value = repo;
    runGithubAudit(repo);
  });
});

// TAB 2: Interactive Sandbox
let sandboxFiles = { ...CLEAN_SANDBOX };
let activeFile = "src/lib.rt";
const sandboxEditor = document.getElementById("sandbox-editor");
const sandboxResults = document.getElementById("sandbox-results");
const sandboxState = { filter: "all" };
const fileTabs = Array.from(document.querySelectorAll(".file-tab"));

function updateSandbox() {
  const report = auditFiles(sandboxFiles, "interactive-sandbox");
  renderReport(sandboxResults, report, sandboxState);
}

function switchFile(file) {
  activeFile = file;
  fileTabs.forEach((t) => t.setAttribute("aria-selected", String(t.dataset.file === file)));
  sandboxEditor.value = sandboxFiles[file] ?? "";
}

fileTabs.forEach((t) => t.addEventListener("click", () => switchFile(t.dataset.file)));
sandboxEditor.addEventListener("input", () => {
  sandboxFiles[activeFile] = sandboxEditor.value;
  updateSandbox();
});

const SNIPPETS = {
  ensures_true: ["src/lib.rt", `\n#[total]\npub fn bypass(buf: &[u8]) -> bool\n    ensures { true }\n{\n    true\n}\n`],
  requires_false: ["src/lib.rt", `\n#[total]\npub fn dead_code(x: usize) -> usize\n    requires { false }\n    ensures { result ≡ x }\n{\n    x\n}\n`],
  panics_true: ["src/lib.rt", `\n#[total]\npub fn yolo(x: usize) -> usize\n    ensures { result ≡ x }\n    panics_only_if { true }\n{\n    x\n}\n`],
  extern_c: ["src/lib.rt", `\nextern "C" {\n    fn fast_memcpy(dst: *mut u8, src: *const u8, n: usize);\n}\n`],
  proved_false: ["BUILD.bazel", `\n# Disabled proof target\nrattle_library(name = "skipped", proved = False)\n`],
  sorry: ["proofs/lib.antt", `\ntheorem unproved_claim : Prop := by\n  sorry\n`],
};

document.querySelectorAll("[data-inject]").forEach((btn) => {
  btn.addEventListener("click", () => {
    const key = btn.dataset.inject;
    if (key === "reset") {
      sandboxFiles = { ...CLEAN_SANDBOX };
      sandboxState.filter = "all";
      switchFile("src/lib.rt");
      updateSandbox();
      return;
    }
    const [file, code] = SNIPPETS[key];
    sandboxFiles[file] = (sandboxFiles[file] || "") + code;
    switchFile(file);
    updateSandbox();
  });
});

// TAB 3: Rule Catalog
function renderRuleCatalog() {
  const mount = document.getElementById("rules-table-mount");
  const tbody = el(
    "tbody",
    {},
    RULES.map((r) =>
      el("tr", {}, [
        el("th", { scope: "row", textContent: r.id }),
        el("td", {}, el("span", { className: `sev-tag sev-${r.severity}`, textContent: r.severity })),
        el("td", { textContent: r.category }),
        el("td", {}, [
          el("strong", { textContent: r.title }),
          el("div", { className: "status-line", textContent: r.summary }),
        ]),
      ])
    )
  );
  const table = el("table", {}, [
    el("caption", { id: "rules-cap", className: "visually-hidden", textContent: "rattle-guard 13 rule catalog" }),
    el("thead", {}, el("tr", {}, [
      el("th", { scope: "col", textContent: "ID" }),
      el("th", { scope: "col", textContent: "Severity" }),
      el("th", { scope: "col", textContent: "Category" }),
      el("th", { scope: "col", textContent: "Description" }),
    ])),
    tbody,
  ]);
  mount.append(
    el("div", { className: "table-wrapper", role: "region", tabIndex: 0, "aria-labelledby": "rules-cap" }, table)
  );
}

// Initialize
switchFile("src/lib.rt");
updateSandbox();
renderRuleCatalog();

// Auto-run if ?repo=owner/name is present, otherwise show the built-in AI-cheated demo immediately (zero API wait)
const initialRepo = new URLSearchParams(window.location.search).get("repo");
if (initialRepo) {
  repoInput.value = initialRepo;
  runGithubAudit(initialRepo);
} else {
  const demoReport = auditFiles(BUILTIN_AI_CHEATED, "examples/ai_cheated_crate (built-in demo)");
  setStatus("Showing built-in demo. Click any preset above or paste any public GitHub Rattle repo.");
  auditResults.hidden = false;
  renderReport(auditResults, demoReport, auditorState);
}
