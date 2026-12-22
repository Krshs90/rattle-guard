import {
  RULES,
  auditFiles,
  badgeMarkdown,
  isScannablePath,
  toSarif,
} from "./engine.js";

const BUILTIN_CLEAN = {
  "BUILD.bazel": `load("@rattle//bazel:rules.bzl", "rattle_library")

rattle_library(
    name = "verified_vec",
    srcs = ["src/lib.rt"],
    specs = ["specs/vec.antt"],
    proofs = ["proofs/vec.antt"],
    axioms = [],
    proved = True,
)
`,
  "src/lib.rt": `pub struct BoundedSlice {
    len: usize,
    cap: usize,
}

impl BoundedSlice {
    #[total]
    pub fn new(cap: usize) -> BoundedSlice
        ensures { result.len ≡ 0 ∧ result.cap ≡ cap }
    {
        BoundedSlice { len: 0, cap }
    }

    #[total]
    pub fn len(&self) -> usize
        ensures { result ≡ self.len }
    {
        self.len
    }

    #[total]
    pub fn is_empty(&self) -> bool
        ensures { result ≡ (self.len == 0) }
    {
        self.len == 0
    }

    #[total]
    pub fn max_u8(x: u8, y: u8) -> u8
        requires { x <= 255 ∧ y <= 255 }
        ensures { result ≡ specs.larger x y }
    {
        if x < y { y } else { x }
    }
}
`,
  "specs/vec.antt": `def larger (x y : U8) : U8 :=
  if x < y then y else x
`,
  "proofs/vec.antt": `theorem larger_ge_left (x y : U8) : x <= larger x y := by
  split_if <;> omega
`,
};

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
  "src/lib.rt": `extern "C" {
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
  "src/lib.rt": `#[total]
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
  "proofs/lib.antt": `-- Constructive proof with zero axioms and zero holes.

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
    else if (k === "style" && typeof v === "object") {
      for (const [sk, sv] of Object.entries(v)) node.style[sk] = sv;
    } else if (k.startsWith("on") && typeof v === "function") {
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

function buildGauge(score, grade, statusClass) {
  const ns = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(ns, "svg");
  svg.setAttribute("viewBox", "0 0 80 80");
  svg.setAttribute("aria-hidden", "true");

  const r = 32;
  const circ = 2 * Math.PI * r;
  const offset = circ * (1 - score / 100);

  const track = document.createElementNS(ns, "circle");
  track.setAttribute("cx", "40");
  track.setAttribute("cy", "40");
  track.setAttribute("r", String(r));
  track.setAttribute("fill", "none");
  track.setAttribute("stroke", "var(--border)");
  track.setAttribute("stroke-width", "7");

  const ring = document.createElementNS(ns, "circle");
  ring.setAttribute("cx", "40");
  ring.setAttribute("cy", "40");
  ring.setAttribute("r", String(r));
  ring.setAttribute("fill", "none");
  ring.setAttribute("stroke", statusClass === "clean" ? "var(--clean)" : statusClass === "review" ? "var(--warn)" : "var(--crit)");
  ring.setAttribute("stroke-width", "7");
  ring.setAttribute("stroke-linecap", "round");
  ring.setAttribute("stroke-dasharray", circ.toFixed(2));
  ring.setAttribute("stroke-dashoffset", offset.toFixed(2));

  svg.append(track, ring);

  return el("div", { className: "gauge", "aria-label": `Trust score ${score} out of 100, grade ${grade}` }, [
    svg,
    el("div", { className: "gauge-center" }, [
      el("span", { className: `gauge-num ${statusClass}`, textContent: String(score) }),
      el("span", { className: "gauge-grade", textContent: grade }),
    ]),
  ]);
}

// Close mobile popover automatically when switching to desktop layout
const siteMenu = document.getElementById("site-menu");
const wideMq = window.matchMedia("(min-width: 720px)");
wideMq.addEventListener("change", (e) => {
  if (e.matches && siteMenu && typeof siteMenu.hidePopover === "function") {
    try { siteMenu.hidePopover(); } catch (_) {}
  }
});

// Two-state theme toggle (Modern Web Guidance)
const themeMeta = document.querySelector('meta[name="color-scheme"]');
const themeToggle = document.getElementById("theme-toggle");

function currentRenderedScheme() {
  if (themeMeta.content === "dark" || themeMeta.content === "light") return themeMeta.content;
  return window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
}

themeToggle.addEventListener("click", () => {
  const sysScheme = window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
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

// Accessible tabs with hidden="until-found"
const tabs = Array.from(document.querySelectorAll('.underline-tabs [role="tab"]'));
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
  if (targetTab === tabReports && typeof ensureReportsLoaded === "function") {
    ensureReportsLoaded();
  }
  try {
    const u = new URL(window.location.href);
    if (targetTab === tabReports) {
      u.searchParams.delete("repo");
      u.searchParams.delete("demo");
      u.searchParams.set("tab", "reports");
      window.history.replaceState(null, "", u.pathname + u.search);
    } else if (u.searchParams.get("tab") === "reports") {
      u.searchParams.delete("tab");
      window.history.replaceState(null, "", u.pathname + u.search);
    }
  } catch (_) {}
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

function sevBadgeClass(sev) {
  return sev === "critical" ? "badge-crit"
    : sev === "high" ? "badge-high"
    : sev === "medium" ? "badge-review"
    : sev === "low" ? "badge-low"
    : "badge-info";
}

function renderReport(mount, report, state) {
  mount.replaceChildren();
  const statusClass =
    report.tcbStatus === "VERIFIED_CLEAN" ? "clean" :
    report.tcbStatus === "REVIEW_REQUIRED" ? "review" : "crit";

  const header = el("div", { className: "report-header" }, [
    el("div", { className: "report-meta" }, [
      el("p", { className: "report-target", textContent: report.target }),
      el("span", { className: `badge badge-${statusClass}`, textContent: report.tcbStatus }),
    ]),
    buildGauge(report.trustScore, report.grade, statusClass),
  ]);

  const m = report.metrics;
  const kpiGrid = el(
    "div",
    { className: "kpi-grid" },
    [
      ["Files", String(m.totalFiles)],
      ["ensures", `${m.contractCoveragePct.toFixed(0)}%`],
      ["#[total]", `${m.totalCoveragePct.toFixed(0)}%`],
      ["unsafe", String(m.unsafeCount)],
      ["axioms", String(m.axiomCount)],
      ["Findings", String(report.counts.total)],
    ].map(([label, val]) =>
      el("div", {}, [
        el("div", { className: "kpi-label", textContent: label }),
        el("div", { className: "kpi-val", textContent: val }),
      ])
    )
  );

  const filterKeys = [
    ["all", `All ${report.counts.total}`],
    ["critical", `Crit ${report.counts.critical}`],
    ["high", `High ${report.counts.high}`],
    ["medium", `Med ${report.counts.medium}`],
    ["low", `Low ${report.counts.low}`],
    ["info", `Info ${report.counts.info}`],
  ];

  const filterStrip = el(
    "div",
    { className: "filter-strip", role: "group", "aria-label": "Filter by severity" },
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

  const shareUrlForReport = () => {
    const base = "https://krshs90.github.io/rattle-guard/";
    if (report.target === "examples/verified_vec") return `${base}?demo=clean`;
    if (report.target === "examples/ai_cheated_crate") return `${base}?demo=cheated`;
    if (/^[A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+$/.test(report.target || "")) {
      return `${base}?repo=${encodeURIComponent(report.target).replace(/%2F/g, "/")}`;
    }
    return base;
  };

  const copyLinkBtn = el("button", {
    type: "button",
    className: "btn-secondary",
    textContent: "Copy Link",
    onClick: async (e) => {
      const btn = e.currentTarget;
      try {
        await navigator.clipboard.writeText(shareUrlForReport());
        btn.textContent = "Copied!";
        setTimeout(() => { btn.textContent = "Copy Link"; }, 1400);
      } catch (_) {}
    },
  });

  const copyBtn = el("button", {
    type: "button",
    className: "btn-secondary",
    textContent: "Copy Badge",
    onClick: async (e) => {
      const btn = e.currentTarget;
      try {
        await navigator.clipboard.writeText(badgeMarkdown(report));
        btn.textContent = "Copied!";
        setTimeout(() => { btn.textContent = "Copy Badge"; }, 1400);
      } catch (_) {}
    },
  });

  const sarifBtn = el("button", {
    type: "button",
    className: "btn-secondary",
    textContent: "SARIF",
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
    filterStrip,
    el("div", { className: "action-row" }, [copyLinkBtn, copyBtn, sarifBtn]),
  ]);

  const card = el("div", { className: "report-card" }, [header, kpiGrid, toolbar]);

  const visible =
    state.filter === "all"
      ? report.findings
      : report.findings.filter((f) => f.severity === state.filter);

  if (report.findings.length === 0) {
    card.append(
      el("div", {
        className: "clean-banner",
        textContent: "Clean — no TCB gaps, vacuous specs, axioms, or unproved targets found.",
      })
    );
  } else if (visible.length === 0) {
    card.append(el("p", { className: "status-line", textContent: `No ${state.filter} findings.` }));
  } else {
    card.append(
      el(
        "div",
        { className: "findings-list" },
        visible.map((f) =>
          el("article", { className: `finding-card sev-${f.severity}` }, [
            el("div", { className: "finding-head" }, [
              el("span", { className: `badge ${sevBadgeClass(f.severity)}`, textContent: f.severity }),
              el("span", { className: "finding-rule", textContent: f.ruleId }),
              el("span", { className: "finding-loc", textContent: `${f.file}:${f.line}` }),
            ]),
            el("p", { className: "finding-msg", textContent: f.message }),
            f.snippet ? el("code", { className: "finding-snippet", textContent: f.snippet }) : null,
          ])
        )
      )
    );
  }

  mount.append(card);
}

// TAB 1: GitHub Repo Auditor
const auditForm = document.getElementById("audit-form");
const repoInput = document.getElementById("repo-input");
const auditSubmit = document.getElementById("audit-submit");
const auditStatus = document.getElementById("audit-status");
const showcaseGrid = document.getElementById("showcase-grid");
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

function showBuiltin(kind) {
  auditorState.filter = "all";
  showcaseGrid.hidden = true;
  auditResults.hidden = false;
  if (kind === "clean") {
    const r = auditFiles(BUILTIN_CLEAN, "examples/verified_vec");
    setStatus("Showing built-in clean example crate.");
    renderReport(auditResults, r, auditorState);
  } else {
    const r = auditFiles(BUILTIN_AI_CHEATED, "examples/ai_cheated_crate");
    setStatus("Showing built-in AI-cheated example crate (all 13 rules triggered).");
    renderReport(auditResults, r, auditorState);
  }
}

async function runGithubAudit(rawInput) {
  const slug = parseRepoSlug(rawInput);
  if (!slug) {
    setStatus("Enter a valid GitHub repo like owner/repo or https://github.com/owner/repo.", true);
    return;
  }

  auditSubmit.disabled = true;
  showcaseGrid.hidden = true;
  auditResults.hidden = true;
  auditorState.filter = "all";
  setStatus(`Fetching repository tree for ${slug}...`);

  try {
    const metaResp = await fetch(`https://api.github.com/repos/${slug}`);
    if (metaResp.status === 404) throw new Error(`Repository '${slug}' not found (or private).`);
    if (metaResp.status === 403) throw new Error("GitHub API rate limit reached (60/hr unauthenticated). Try the Live Sandbox instead.");
    if (!metaResp.ok) throw new Error(`GitHub API error (${metaResp.status}).`);
    const meta = await metaResp.json();
    const branch = meta.default_branch || "main";

    const treeResp = await fetch(`https://api.github.com/repos/${slug}/git/trees/${encodeURIComponent(branch)}?recursive=1`);
    if (!treeResp.ok) throw new Error(`Could not list files on branch '${branch}'.`);
    const treeData = await treeResp.json();

    const allMatches = (treeData.tree || []).filter(
      (item) => item.type === "blob" && (item.size || 0) <= 1024 * 1024 && isScannablePath(item.path)
    );
    const candidates = allMatches.slice(0, 60);

    if (candidates.length === 0) {
      throw new Error(`No .rt, .antt, BUILD.bazel, or .verdict.axioms files found in ${slug}.`);
    }

    setStatus(`Scanning ${candidates.length} file${candidates.length === 1 ? "" : "s"} from ${slug}...`);

    const filesMap = {};
    for (let i = 0; i < candidates.length; i += 8) {
      await Promise.all(
        candidates.slice(i, i + 8).map(async (item) => {
          const url = `https://raw.githubusercontent.com/${slug}/${encodeURIComponent(branch)}/${item.path}`;
          const r = await fetch(url);
          if (r.ok) filesMap[item.path] = await r.text();
        })
      );
    }

    const t0 = performance.now();
    const report = auditFiles(filesMap, slug);
    const ms = Math.max(1, Math.round(performance.now() - t0));
    const capNote = allMatches.length > 60 ? ` (sampled first 60 of ${allMatches.length})` : "";
    setStatus(`Audited ${report.metrics.totalFiles} files in ${ms} ms${capNote}.`);
    try {
      const u = new URL(window.location.href);
      u.searchParams.delete("tab");
      u.searchParams.delete("demo");
      u.searchParams.set("repo", slug);
      window.history.replaceState(null, "", u.pathname + u.search);
    } catch (_) {}
    auditResults.hidden = false;
    renderReport(auditResults, report, auditorState);
  } catch (err) {
    setStatus(err.message || "Audit failed.", true);
    showcaseGrid.hidden = false;
  } finally {
    auditSubmit.disabled = false;
  }
}

auditForm.addEventListener("submit", (e) => {
  e.preventDefault();
  runGithubAudit(repoInput.value);
});

document.querySelectorAll(".preset-chip").forEach((btn) => {
  btn.addEventListener("click", () => {
    repoInput.value = btn.dataset.repo;
    runGithubAudit(btn.dataset.repo);
  });
});

document.querySelectorAll("[data-demo]").forEach((btn) => {
  btn.addEventListener("click", () => showBuiltin(btn.dataset.demo));
});

// TAB 2: Live Sandbox
let sandboxFiles = { ...CLEAN_SANDBOX };
let activeFile = "src/lib.rt";
const sandboxEditor = document.getElementById("sandbox-editor");
const sandboxResults = document.getElementById("sandbox-results");
const sandboxState = { filter: "all" };
const fileTabs = Array.from(document.querySelectorAll(".file-tab"));

function updateSandbox() {
  renderReport(sandboxResults, auditFiles(sandboxFiles, "live-sandbox"), sandboxState);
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
  proved_false: ["BUILD.bazel", `\nrattle_library(name = "skipped", proved = False)\n`],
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

// TAB 3: Rule Cards
const rulesMount = document.getElementById("rules-mount");
for (const r of RULES) {
  rulesMount.append(
    el("article", { className: "rule-card" }, [
      el("div", { className: "rule-card-head" }, [
        el("code", { className: "finding-rule", textContent: r.id }),
        el("span", { className: `badge ${sevBadgeClass(r.severity)}`, textContent: r.severity }),
      ]),
      el("h3", { textContent: r.title }),
      el("p", { textContent: r.summary }),
    ])
  );
}

// TAB 4: Ecosystem Report
const reportsMount = document.getElementById("reports-mount");
const navReportsLink = document.getElementById("nav-reports-link");
const tabReports = document.getElementById("tab-reports");
const tabAuditor = document.getElementById("tab-auditor");
let reportDataCache = null;
let reportLoadPromise = null;
const reportsState = { filter: "all", query: "" };

function fmtNum(n) {
  return Number(n || 0).toLocaleString("en-US");
}

function statusClassFor(verdict) {
  return verdict === "VERIFIED_CLEAN" ? "clean"
    : verdict === "REVIEW_REQUIRED" ? "review"
    : "crit";
}

function verdictShort(verdict) {
  return verdict === "VERIFIED_CLEAN" ? "CLEAN"
    : verdict === "REVIEW_REQUIRED" ? "REVIEW"
    : "UNVERIFIED";
}

function buildReportsView(data) {
  reportsMount.replaceChildren();
  const agg = data.aggregate;
  const totalRepos = agg.repos_audited || 1;
  const v = agg.verdicts || {};
  const vc = v.VERIFIED_CLEAN || 0;
  const rr = v.REVIEW_REQUIRED || 0;
  const uc = v.UNVERIFIED_OR_COMPROMISED || 0;
  const sev = agg.severity_totals || {};

  // 1. Header + 6-KPI Summary Card
  const downloadBtn = el("button", {
    type: "button",
    className: "btn-secondary",
    textContent: "Download JSON",
    onClick: () => {
      const blob = new Blob([JSON.stringify(data, null, 2)], { type: "application/json" });
      const url = URL.createObjectURL(blob);
      const a = el("a", { href: url, download: `rattle-guard-report-${data.generated_at}.json` });
      document.body.append(a);
      a.click();
      a.remove();
      URL.revokeObjectURL(url);
    },
  });

  const mdLink = el("a", {
    className: "btn-secondary report-btn-link",
    href: "https://github.com/Krshs90/rattle-guard/blob/main/docs/report-2026-12-22.md",
    target: "_blank",
    rel: "noopener",
    textContent: "Markdown \u2197",
  });

  const copyReportLinkBtn = el("button", {
    type: "button",
    className: "btn-secondary",
    textContent: "Copy Link",
    onClick: async (e) => {
      const btn = e.currentTarget;
      try {
        await navigator.clipboard.writeText("https://krshs90.github.io/rattle-guard/?tab=reports");
        btn.textContent = "Copied!";
        setTimeout(() => { btn.textContent = "Copy Link"; }, 1400);
      } catch (_) {}
    },
  });

  const headerCard = el("div", { className: "report-block" }, [
    el("div", { className: "report-block-head" }, [
      el("div", {}, [
        el("div", { className: "report-meta-tags" }, [
          el("span", { className: "tag", textContent: data.generated_at }),
          el("span", { className: "tag", textContent: `rattle-guard v${data.tool_version}` }),
          el("span", { className: "tag", textContent: "13 rules" }),
        ]),
        el("h3", { textContent: `Static TCB Audit — ${fmtNum(agg.repos_audited)} Public Rattle Repos` }),
        el("p", {
          className: "report-block-sub",
          textContent: `Scanned ${fmtNum(agg.total_files)} files and ${fmtNum(agg.total_lines)} lines across community repositories plus ${data.upstream.length} official anthropics/rattle crates in ${(agg.total_scan_ms / 1000).toFixed(1)}s.`,
        }),
      ]),
      el("div", { className: "action-row" }, [copyReportLinkBtn, downloadBtn, mdLink]),
    ]),
    el(
      "div",
      { className: "report-kpi-grid" },
      [
        ["Repos", fmtNum(agg.repos_audited), `${fmtNum(agg.repos_attempted)} attempted`],
        ["Files", fmtNum(agg.total_files), `${fmtNum(agg.rt_files)} .rt`],
        ["Lines", fmtNum(agg.total_lines), `${fmtNum(agg.spec_files + agg.proof_files)} .antt`],
        ["Mean / Med", `${agg.mean_score.toFixed(1)} / ${agg.median_score.toFixed(0)}`, "trust score"],
        ["Findings", fmtNum(agg.total_findings), `${fmtNum(sev.critical)} critical`],
        ["Speed", `${fmtNum(Math.round(agg.files_per_sec))}/s`, `${fmtNum(agg.lines_per_sec)} ln/s`],
      ].map(([label, val, note]) =>
        el("div", {}, [
          el("div", { className: "kpi-label", textContent: label }),
          el("div", { className: "kpi-val", textContent: val }),
          el("div", { className: "report-kpi-note", textContent: note }),
        ])
      )
    ),
  ]);

  // 2. Verdict & Grade Distribution Card
  const gradeOrder = ["A+", "A", "B", "C", "D", "F"];
  const maxGrade = Math.max(1, ...gradeOrder.map((g) => (agg.grades && agg.grades[g]) || 0));

  const distCard = el("div", { className: "report-block" }, [
    el("div", { className: "report-block-head" }, [
      el("div", {}, [
        el("h3", { textContent: "Verdict & Grade Distribution" }),
        el("p", {
          className: "report-block-sub",
          textContent: `Weighted public function coverage: ${agg.avg_contract_coverage_pct.toFixed(1)}% ensures, ${agg.avg_total_coverage_pct.toFixed(1)}% #[total].`,
        }),
      ]),
      el("span", { className: "tag", textContent: `${fmtNum(agg.total_unsafe)} unsafe · ${fmtNum(agg.total_axioms)} axioms` }),
    ]),
    el("div", { className: "verdict-bar", role: "img", "aria-label": `${vc} clean, ${rr} review required, ${uc} unverified` }, [
      vc ? el("div", { className: "verdict-seg is-clean", style: { width: `${(vc * 100 / totalRepos).toFixed(2)}%` } }) : null,
      rr ? el("div", { className: "verdict-seg is-review", style: { width: `${(rr * 100 / totalRepos).toFixed(2)}%` } }) : null,
      uc ? el("div", { className: "verdict-seg is-crit", style: { width: `${(uc * 100 / totalRepos).toFixed(2)}%` } }) : null,
    ]),
    el("div", { className: "legend-row" }, [
      el("span", { className: "legend-item" }, [
        el("span", { className: "legend-swatch is-clean" }),
        el("strong", { textContent: String(vc) }),
        ` VERIFIED_CLEAN (${(vc * 100 / totalRepos).toFixed(1)}%)`,
      ]),
      el("span", { className: "legend-item" }, [
        el("span", { className: "legend-swatch is-review" }),
        el("strong", { textContent: String(rr) }),
        ` REVIEW_REQUIRED (${(rr * 100 / totalRepos).toFixed(1)}%)`,
      ]),
      el("span", { className: "legend-item" }, [
        el("span", { className: "legend-swatch is-crit" }),
        el("strong", { textContent: String(uc) }),
        ` UNVERIFIED (${(uc * 100 / totalRepos).toFixed(1)}%)`,
      ]),
    ]),
    el(
      "div",
      { className: "grade-grid" },
      gradeOrder.map((g) => {
        const count = (agg.grades && agg.grades[g]) || 0;
        const barClass = g === "A+" || g === "A" ? "is-clean" : g === "B" || g === "C" ? "sev-medium" : "sev-critical";
        return el("div", { className: "grade-chip" }, [
          el("div", { className: "grade-chip-top" }, [
            el("span", { className: "grade-letter", textContent: g }),
            el("span", { className: "grade-count", textContent: String(count) }),
          ]),
          el("div", { className: "bar-track" }, [
            el("div", { className: `bar-fill ${barClass}`, style: { width: `${(count * 100 / maxGrade).toFixed(1)}%` } }),
          ]),
        ]);
      })
    ),
  ]);

  // 3. All 13 Rules Breakdown Card
  const rulesCard = el("div", { className: "report-block" }, [
    el("div", { className: "report-block-head" }, [
      el("div", {}, [
        el("h3", { textContent: "All 13 Rules Breakdown (RG001–RG013)" }),
        el("p", {
          className: "report-block-sub",
          textContent: "Percentage of audited community repositories triggering each rule, plus total findings.",
        }),
      ]),
    ]),
    el(
      "div",
      { className: "rule-bar-list" },
      agg.rules.map((r) =>
        el("div", { className: "rule-bar-row" }, [
          el("div", { className: "rule-bar-top" }, [
            el("div", { className: "rule-bar-left" }, [
              el("code", { className: "finding-rule", textContent: r.id }),
              el("span", { className: `badge ${sevBadgeClass(r.severity)}`, textContent: r.severity }),
              el("span", { className: "rule-bar-title", textContent: r.title }),
            ]),
            el("span", {
              className: "rule-bar-stats",
              textContent: `${r.repos_triggered}/${agg.repos_audited} (${r.pct_repos.toFixed(1)}%) · ${fmtNum(r.total_findings)} hits`,
            }),
          ]),
          el("div", { className: "bar-track" }, [
            el("div", {
              className: `bar-fill sev-${r.severity}`,
              style: { width: `${Math.max(r.repos_triggered > 0 ? 1.5 : 0, r.pct_repos).toFixed(1)}%` },
            }),
          ]),
        ])
      )
    ),
  ]);

  // 4. Official anthropics/rattle Benchmark Card
  const upstreamCard = el("div", { className: "report-block" }, [
    el("div", { className: "report-block-head" }, [
      el("div", {}, [
        el("h3", { textContent: "Official anthropics/rattle Benchmark" }),
        el("p", {
          className: "report-block-sub",
          textContent: `${data.upstream.length} upstream crates (${fmtNum(data.upstream.reduce((s, u) => s + u.files, 0))} files) audited with rattle-guard v${data.tool_version}.`,
        }),
      ]),
    ]),
    el("div", { className: "upstream-head-row", "aria-hidden": "true" }, [
      el("span", { textContent: "Crate" }),
      el("span", { textContent: "Files" }),
      el("span", { textContent: "ensures" }),
      el("span", { textContent: "#[total]" }),
      el("span", { textContent: "Score" }),
      el("span", { textContent: "Verdict", className: "upstream-head-verdict" }),
    ]),
    el(
      "div",
      { className: "upstream-list" },
      data.upstream.map((u) => {
        const sc = statusClassFor(u.tcb_status);
        return el("div", { className: "upstream-row" }, [
          el("span", { className: "upstream-name", textContent: u.repo }),
          el("div", { className: "upstream-metrics" }, [
            el("span", { className: "upstream-cell" }, [
              el("span", { className: "upstream-cell-label", textContent: "Files " }),
              String(u.files),
            ]),
            el("span", { className: "upstream-cell" }, [
              el("span", { className: "upstream-cell-label", textContent: "ensures " }),
              `${u.contract_coverage_pct.toFixed(0)}%`,
            ]),
            el("span", { className: "upstream-cell" }, [
              el("span", { className: "upstream-cell-label", textContent: "#[total] " }),
              `${u.total_coverage_pct.toFixed(0)}%`,
            ]),
          ]),
          el("span", { className: `upstream-score ${sc}`, textContent: `${u.trust_score} ${u.grade}` }),
          el("span", { className: `badge badge-${sc} upstream-verdict`, textContent: verdictShort(u.tcb_status) }),
        ]);
      })
    ),
  ]);

  // 5. Community Repositories Explorer Card
  const repoListMount = el("div", { className: "repo-list" });
  const repoCountLine = el("p", { className: "status-line repo-count-line" });

  function renderRepoList() {
    repoListMount.replaceChildren();
    const q = reportsState.query.trim().toLowerCase();
    const filtered = data.repos.filter((r) => {
      if (reportsState.filter !== "all" && r.tcb_status !== reportsState.filter) return false;
      if (q && !r.repo.toLowerCase().includes(q)) return false;
      return true;
    });

    repoCountLine.textContent = `Showing ${filtered.length} of ${data.repos.length} audited community repositories.`;

    if (filtered.length === 0) {
      repoListMount.append(el("p", { className: "status-line", textContent: "No matching repositories." }));
      return;
    }

    for (const r of filtered) {
      const sc = statusClassFor(r.tcb_status);
      const auditBtn = el("button", {
        type: "button",
        className: "pill-cta",
        textContent: "Audit Live \u2192",
        onClick: () => {
          repoInput.value = r.repo;
          selectTab(tabAuditor);
          window.scrollTo({ top: 0, behavior: "smooth" });
          runGithubAudit(r.repo);
        },
      });

      repoListMount.append(
        el("article", { className: "repo-item" }, [
          el("div", { className: "repo-item-main" }, [
            el("div", { className: "repo-item-top" }, [
              el("a", {
                className: "repo-item-link",
                href: `https://github.com/${r.repo}`,
                target: "_blank",
                rel: "noopener",
                textContent: r.repo,
              }),
              el("span", { className: `badge badge-${sc}`, textContent: verdictShort(r.tcb_status) }),
            ]),
            el("div", { className: "repo-item-meta" }, [
              el("span", { className: "tag", textContent: r.sha }),
              el("span", { className: "tag", textContent: `${fmtNum(r.files)} files` }),
              el("span", { className: "tag", textContent: `${fmtNum(r.lines)} ln` }),
              el("span", { className: "tag", textContent: `${fmtNum(r.summary.total)} findings` }),
            ]),
          ]),
          el("div", { className: "repo-item-right" }, [
            el("span", { className: `upstream-score ${sc}`, textContent: `${r.trust_score} ${r.grade}` }),
            auditBtn,
          ]),
        ])
      );
    }
  }

  const filterButtons = [
    ["all", `All ${data.repos.length}`],
    ["VERIFIED_CLEAN", `Clean ${vc}`],
    ["REVIEW_REQUIRED", `Review ${rr}`],
    ["UNVERIFIED_OR_COMPROMISED", `Unverified ${uc}`],
  ];

  const filterStripEl = el("div", { className: "filter-strip", role: "group", "aria-label": "Filter repositories by verdict" });
  const filterBtns = filterButtons.map(([key, label]) =>
    el("button", {
      type: "button",
      className: "filter-btn",
      "aria-pressed": String(reportsState.filter === key),
      textContent: label,
      onClick: (e) => {
        reportsState.filter = key;
        filterBtns.forEach((b) => b.setAttribute("aria-pressed", String(b === e.currentTarget)));
        renderRepoList();
      },
    })
  );
  filterStripEl.append(...filterBtns);

  const searchInput = el("input", {
    type: "search",
    className: "explorer-search",
    placeholder: "Filter repos...",
    "aria-label": "Filter audited repositories by name",
    autocomplete: "off",
    spellcheck: "false",
  });
  searchInput.value = reportsState.query;
  searchInput.addEventListener("input", () => {
    reportsState.query = searchInput.value;
    renderRepoList();
  });

  const explorerCard = el("div", { className: "report-block" }, [
    el("div", { className: "report-block-head" }, [
      el("div", {}, [
        el("h3", { textContent: "Community Repositories Explorer" }),
        el("p", {
          className: "report-block-sub",
          textContent: "Filter by verdict or name, or re-run any repo live against GitHub's API.",
        }),
      ]),
    ]),
    el("div", { className: "explorer-controls" }, [filterStripEl, searchInput]),
    repoCountLine,
    repoListMount,
  ]);

  renderRepoList();

  reportsMount.append(el("div", { className: "reports-stack" }, [headerCard, distCard, rulesCard, upstreamCard, explorerCard]));
}

async function ensureReportsLoaded() {
  if (reportDataCache) return;
  if (reportLoadPromise) return reportLoadPromise;
  reportLoadPromise = (async () => {
    try {
      const resp = await fetch("./report-data.json");
      if (!resp.ok) throw new Error(`HTTP ${resp.status}`);
      reportDataCache = await resp.json();
      buildReportsView(reportDataCache);
    } catch (err) {
      reportsMount.replaceChildren(
        el("p", { className: "status-line is-error", textContent: `Failed to load report-data.json (${err.message || err}).` })
      );
    } finally {
      reportLoadPromise = null;
    }
  })();
  return reportLoadPromise;
}

tabReports.addEventListener("click", () => { ensureReportsLoaded(); });
if (navReportsLink) {
  navReportsLink.addEventListener("click", (e) => {
    e.preventDefault();
    if (siteMenu && typeof siteMenu.hidePopover === "function") {
      try { siteMenu.hidePopover(); } catch (_) {}
    }
    selectTab(tabReports);
    ensureReportsLoaded();
    document.getElementById("panel-reports").scrollIntoView({ behavior: "smooth", block: "start" });
  });
}

// Init
switchFile("src/lib.rt");
updateSandbox();

const params = new URLSearchParams(window.location.search);
if (params.get("tab") === "reports" || window.location.hash === "#reports") {
  selectTab(tabReports);
  ensureReportsLoaded();
} else if (params.get("demo") === "cheated") {
  showBuiltin("cheated");
} else if (params.get("demo") === "clean") {
  showBuiltin("clean");
} else if (params.get("repo")) {
  repoInput.value = params.get("repo");
  runGithubAudit(params.get("repo"));
}
