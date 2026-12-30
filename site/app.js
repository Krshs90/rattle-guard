import {
  RULES,
  SURE_MEANS,
  sureOf,
  isLeftOut,
  readSettings,
  TOOL_VERSION,
  TOOLS,
  auditFiles,
  badgeMarkdown,
  isC,
  isScannablePath,
  toSarif,
} from "./engine.js";
import { readFirst, shorten } from "./digest.js";
import { compilerIn, labelSvg } from "./label.js";
import { linkedContract, startLab } from "./lab.js";
import { startTour } from "./tour.js";
import { AI_CHEATED as BUILTIN_AI_CHEATED, VERIFIED as BUILTIN_CLEAN } from "./examples.js";

const CLEAN_SANDBOX = {
  "src/lib.rt": BUILTIN_CLEAN["src/lib.rt"],
  "BUILD.bazel": BUILTIN_CLEAN["BUILD.bazel"],
  "proofs/lib.antt": BUILTIN_CLEAN["proofs/Lib.antt"],
};

// A report that also knows which Rattle the files ask for.
const audit = (files, target, ...more) => ({ ...auditFiles(files, target, ...more), compiler: compilerIn(files, TOOLS) });

function save(text, type, name) {
  const url = URL.createObjectURL(new Blob([text], { type }));
  const a = el("a", { href: url, download: name });
  document.body.append(a);
  a.click();
  a.remove();
  URL.revokeObjectURL(url);
}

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
  const offset = circ * (1 - (score ?? 0) / 100);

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
  ring.setAttribute("stroke", statusClass === "clean" ? "var(--clean)" : statusClass === "part" ? "var(--accent)" : statusClass === "review" ? "var(--warn)" : "var(--crit)");
  ring.setAttribute("stroke-width", "7");
  ring.setAttribute("stroke-linecap", "round");
  ring.setAttribute("stroke-dasharray", circ.toFixed(2));
  ring.setAttribute("stroke-dashoffset", offset.toFixed(2));

  svg.append(track, ring);

  return el("div", { className: "gauge", "aria-label": score === null ? "Not scored" : `Score ${score} out of 100, ${grade === "N/A" ? "for a part of it" : `grade ${grade}`}` }, [
    svg,
    el("div", { className: "gauge-center" }, [
      el("span", { className: `gauge-num ${statusClass}`, textContent: score === null ? "–" : String(score) }),
      el("span", { className: "gauge-grade", textContent: statusClass === "part" || (score !== null && grade === "N/A") ? "part" : grade }),
    ]),
  ]);
}

const siteMenu = document.getElementById("site-menu");
const wideMq = window.matchMedia("(min-width: 720px)");
wideMq.addEventListener("change", (e) => {
  if (e.matches && siteMenu && typeof siteMenu.hidePopover === "function") {
    try { siteMenu.hidePopover(); } catch (_) {}
  }
});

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
    } else if (["home", "auditor", "sandbox", "rules"].includes(targetTab.id.slice(4)) && !u.searchParams.has("repo") && !u.searchParams.has("demo")) {
      const name = targetTab.id.slice(4);
      if (name === "home") u.searchParams.delete("tab");
      else u.searchParams.set("tab", name);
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

function renderReport(mount, fullReport, state) {
  const report = shorten(fullReport);
  mount.replaceChildren();
  const statusClass = statusClassFor(report.tcbStatus);

  const header = el("div", { className: "report-header" }, [
    el("div", { className: "report-meta" }, [
      el("p", { className: "report-target", textContent: report.target }),
      el("span", { className: `badge badge-${statusClass}`, textContent: report.tcbStatus }),
    ]),
    buildGauge(report.trustScore, report.grade, report.trustScore !== null && report.grade === "N/A" && statusClass === "clean" ? "part" : statusClass),
  ]);

  const m = report.metrics;
  const kpiGrid = el(
    "div",
    { className: "kpi-grid" },
    [
      ["Files", String(m.totalFiles)],
      ["Covered", report.coveredPct === null ? "–" : `${report.coveredPct}%`],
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
          renderReport(mount, fullReport, state);
        },
      })
    )
  );

  const shareUrlForReport = () => {
    const base = "https://proofgap.github.io/rattle-guard/";
    if (report.target === "examples/verified_bytes") return `${base}?demo=clean`;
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
    onClick: () => save(toSarif(report), "application/sarif+json", "rattle-guard.sarif"),
  });

  // The proof facts of the project, as a picture that a README can show.
  const facts = el("div", { className: "facts-card", hidden: true });
  const factsBtn = report.compiler && !report.isPartial ? el("button", {
    type: "button",
    className: "btn-secondary",
    textContent: "Proof Facts",
    "aria-expanded": "false",
    onClick: (e) => {
      if (!facts.firstChild) {
        const svg = labelSvg(report, report.target, report.compiler);
        facts.append(
          el("img", { src: `data:image/svg+xml,${encodeURIComponent(svg)}`, width: "340", alt: `The proof facts of ${report.target}, with the numbers from this report` }),
          el("div", {}, [
            el("p", { textContent: "What this project's files say of its proofs, on one card. Save it, and add it to a README or a release." }),
            el("button", { type: "button", className: "btn-primary", textContent: "Save as SVG", onClick: () => save(svg, "image/svg+xml", "proof-facts.svg") }),
          ]),
        );
      }
      facts.hidden = !facts.hidden;
      e.currentTarget.setAttribute("aria-expanded", String(!facts.hidden));
    },
  }) : null;

  const toolbar = el("div", { className: "report-toolbar" }, [
    filterStrip,
    el("div", { className: "action-row" }, [copyLinkBtn, ...(report.isPartial ? [] : [copyBtn]), ...(factsBtn ? [factsBtn] : []), sarifBtn]),
  ]);

  const first = report.findings.length > 3 ? readFirst(report.findings) : [];
  const readFirstList = first.length === 0 ? null : el("section", { className: "read-first" }, [
    el("h3", { textContent: "Read first" }),
    el("ol", {}, first.map(({ finding, why }) =>
      el("li", {}, [
        el("code", { textContent: `${finding.file}:${finding.line}` }),
        el("span", { textContent: ` ${why}.` }),
      ]))),
  ]);

  const coverNote = report.trustScore !== null && report.coveredPct !== null && report.coveredPct < 50
    ? `The score is about the ${report.coveredPct}% of public functions that have a contract. The rest promise nothing, so there is no grade.`
    : report.trustScore === null && !report.notParsed.length ? "There is no score, since no public function here has a contract." : null;
  const badgeNote = report.badgeNote ? el("p", { className: "badge-warning", role: "alert", textContent: report.badgeNote }) : null;
  const card = el("div", { className: "report-card" }, [badgeNote, header, kpiGrid, coverNote && el("p", { className: "status-line", textContent: coverNote }), readFirstList, toolbar, facts].filter(Boolean));

  const visible =
    state.filter === "all"
      ? report.findings
      : report.findings.filter((f) => f.severity === state.filter);

  if (report.metrics.foreignFiles > 0) {
    card.append(el("p", {
      className: "status-line",
      textContent: `${report.metrics.foreignFiles} file(s) that end in .rt are Lean or a web template, not Rattle, and weren't read.`,
    }));
  }
  if (report.inTests > 0) {
    card.append(el("p", {
      className: "status-line",
      textContent: `${report.inTests} finding(s) in tests, or in folders named as wrong on purpose, count for nothing and aren't shown.`,
    }));
  }
  if (report.findings.length === 0) {
    card.append(
      el("div", {
        className: "clean-banner",
        textContent: report.isPartial
          ? "Nothing found in the files that were read. Some weren't, so this doesn't say that the project is clean."
          : "Clean — no TCB gaps, vacuous specs, axioms, or unproved targets found.",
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
              el("span", { className: "finding-sure", title: SURE_MEANS[sureOf(f.ruleId)], textContent: sureOf(f.ruleId) }),
            ]),
            el("p", { className: "finding-msg", textContent: f.message }),
            f.allowed ? el("p", { className: "finding-msg", textContent: `Allowed by a comment in the code: ${f.allowed}` }) : null,
            f.snippet ? el("code", { className: "finding-snippet", textContent: f.snippet }) : null,
          ])
        )
      )
    );
  }

  mount.append(card);
}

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
  selectTab(tabAuditor);
  auditorState.filter = "all";
  showcaseGrid.hidden = true;
  auditResults.hidden = false;
  if (kind === "clean") {
    const r = audit(BUILTIN_CLEAN, "examples/verified_bytes");
    setStatus("Showing built-in clean example crate.");
    renderReport(auditResults, r, auditorState);
  } else {
    const r = audit(BUILTIN_AI_CHEATED, "examples/ai_cheated_crate");
    setStatus(`Showing built-in AI-cheated example crate (${new Set(r.findings.map((f) => f.ruleId)).size} of the ${RULES.length} rules triggered).`);
    renderReport(auditResults, r, auditorState);
  }
}

const MAX_AUDIT_FILES = 400;
const MAX_AUDIT_BYTES = 1024 * 1024;

// What to read first when a repository is too large to read whole: builds and
// code, then specs, then proofs, with tests after the rest.
function pickFiles(sources) {
  const rank = ({ path }) => {
    const isTest = /(^|\/)tests?\//.test(path);
    // Code comes before what is read beside it.
    if (isC(path) || /\.(sh|mk|ya?ml)$|file$/i.test(path)) return 6;
    const kind = !path.endsWith(".antt") ? 0 : /(^|\/)specs\//.test(path) ? 1 : 2;
    return (isTest ? 3 : 0) + kind;
  };
  // C files are only for comparing declarations, so a large C project goes without.
  const fromC = sources.filter(({ path }) => isC(path)).length;
  return sources
    .filter((item) => (item.size || 0) <= MAX_AUDIT_BYTES && !(isC(item.path) && fromC > 40))
    .map((item, i) => ({ item, i, rank: rank(item) }))
    .sort((a, b) => a.rank - b.rank || a.i - b.i)
    .slice(0, MAX_AUDIT_FILES)
    .map(({ item }) => item);
}

// Other projects have Bazel files too, and some have their own kind of `.rt`.
const hasRattle = (files) =>
  Object.entries(files).some(([path, text]) =>
    path.endsWith(".rt") ? /\bfn\s+\w/.test(text)
      : /\.(antt|verdict\.axioms)$/.test(path) || /rattle/i.test(text)
  );

const NO_SLUG = "Enter a valid GitHub repo like owner/repo or https://github.com/owner/repo.";

// The score that a project's own badge shows: the one that the Action keeps, or
// a picture in the README. Anyone can write either by hand, so it is compared.
function claimedScore(text) {
  const badge = text && /img\.shields\.io\/badge\/rattle(?:--|-|%20|_)guard-([^)\s"'>]*)/i.exec(text);
  const score = badge && /(\d{1,3})(?:%2F|\/)100/i.exec(badge[1]);
  return score ? Number(score[1]) : null;
}

async function checkBadge(report, readme, kept) {
  let claimed = claimedScore(readme);
  if (/rattle-guard-badge(?:\/|%2F)badge\.json/i.test(readme ?? "")) {
    const score = /(\d{1,3})\/100/.exec((await kept()) ?? "");
    if (score) claimed = Number(score[1]);
  }
  if (claimed === null || claimed === report.trustScore) return "";
  const now = report.trustScore === null ? "no score" : `${report.trustScore}/100`;
  return `Its badge says ${claimed}/100, but this check of the code as it is now gives ${now}. The badge may be out of date, from another version of rattle-guard, or written by hand. Go by this check.`;
}

// Downloads a public repository's files and checks them. `say` gets each step.
async function auditGithub(slug, say) {
  say(`Fetching repository tree for ${slug}...`);
  const metaResp = await fetch(`https://api.github.com/repos/${slug}`);
  if (metaResp.status === 404) throw new Error(`Repository '${slug}' not found. It may be private, renamed or deleted.`);
  if (metaResp.status === 403 || metaResp.status === 429) {
    throw new Error("GitHub allows 60 lookups an hour without a login, and they're used up. Try again later, or use the sandbox.");
  }
  if (!metaResp.ok) throw new Error(`GitHub API error (${metaResp.status}).`);
  const meta = await metaResp.json();
  const branch = meta.default_branch || "main";

  const treeResp = await fetch(`https://api.github.com/repos/${slug}/git/trees/${encodeURIComponent(branch)}?recursive=1`);
  if (!treeResp.ok) throw new Error(`Could not list files on branch '${branch}'.`);
  const treeData = await treeResp.json();

  const encodePath = (path) => path.split("/").map(encodeURIComponent).join("/");
  const download = async (path, from = branch) => {
    try {
      const r = await fetch(`https://raw.githubusercontent.com/${slug}/${encodePath(from)}/${encodePath(path)}`);
      return r.ok ? await r.text() : null;
    } catch (_) {
      return null;
    }
  };

  // Mode 120000 is a symbolic link, whose content is only a path.
  const files = (treeData.tree || []).filter((item) => item.type === "blob" && item.mode !== "120000");
  const readable = files.filter((item) => isScannablePath(item.path));
  // Code that is in another repository, or behind a link, isn't read here.
  const elsewhere = (treeData.tree || []).filter((item) => item.type === "commit").map((item) => item.path);
  const known = new Set((treeData.tree || []).map((item) => item.path));
  const links = (treeData.tree || []).filter((item) => item.mode === "120000");
  const mayHide = links.filter(({ path }) => isScannablePath(path) || !/\.[^/.]+$/.test(path));
  await Promise.all(mayHide.slice(0, 40).map(async ({ path }) => {
    const target = await download(path);
    const parts = path.split("/").slice(0, -1);
    for (const part of (target ?? "/").trim().split("/")) {
      if (part === "..") parts.pop();
      else if (part !== "." && part !== "") parts.push(part);
    }
    // What it leads to is in this list too, under its own name.
    if (target === null || target.startsWith("/") || !known.has(parts.join("/")) || (isScannablePath(path) && !isScannablePath(parts.join("/")))) elsewhere.push(path);
  }));
  elsewhere.push(...mayHide.slice(40).map((item) => item.path));
  if (readable.length === 0) {
    throw new Error(`${slug} has no Rattle code. This only checks Rattle (.rt), AnTT (.antt) and their Bazel files, so there is nothing to score.`);
  }

  // The project's own settings, as the command line reads them.
  let settings = readSettings("");
  let settingsNote = "";
  if (files.some((item) => item.path === "rattle-guard.toml")) {
    const text = await download("rattle-guard.toml");
    try {
      if (text === null) throw new Error("it didn't download");
      settings = readSettings(text);
    } catch (err) {
      settingsNote = ` Its rattle-guard.toml wasn't used: ${err.message}.`;
    }
  }
  const sources = readable.filter((item) => !isLeftOut(settings, item.path));
  const skipped = readable.length - sources.length;
  if (skipped > 0) settingsNote += ` Its settings leave out ${skipped} file(s): ${settings.ignore.join(", ")}.`;
  if (settings.disableRules.length > 0) settingsNote += ` They turn off ${settings.disableRules.join(", ")}.`;
  if (settings.ownRules > 0) settingsNote += ` It has ${settings.ownRules} rule(s) of its own, which only the command line checks.`;
  const wanted = pickFiles(sources);
  if (wanted.length === 0) throw new Error(`There is nothing to check in ${slug}.${settingsNote}`);

  const filesMap = {};
  for (let i = 0; i < wanted.length; i += 16) {
    say(`Reading ${slug}: ${i} of ${wanted.length} files...`);
    await Promise.all(
      wanted.slice(i, i + 16).map(async (item) => {
        const text = await download(item.path);
        if (text !== null) filesMap[item.path] = text;
      })
    );
  }
  const read = Object.keys(filesMap).length;
  if (read === 0) throw new Error(`Could not download any files from ${slug}. Try again in a minute.`);

  if (read === wanted.length && !hasRattle(filesMap)) {
    throw new Error(`${slug} has no Rattle code that this can read. Its ${read} file(s) with such names belong to something else, so there is no score.`);
  }

  const report = audit(filesMap, slug, settings);
  // A score for some of the files must not pass for the repository's.
  const isPartial = read < sources.length || treeData.truncated || elsewhere.length > 0;
  report.isPartial = isPartial;
  if (isPartial) report.grade = "N/A";
  report.isLess = skipped > 0 || settings.disableRules.length > 0;
  const readme = files.find((item) => /^readme\.md$/i.test(item.path));
  if (!isPartial && readme) {
    report.badgeNote = await checkBadge(report, await download(readme.path), () => download("badge.json", "rattle-guard-badge"));
  }
  const total = treeData.truncated ? `more than ${sources.length}` : sources.length;
  say((
    isPartial
      ? `Partial audit: ${read} of ${total} files${elsewhere.length > 0 ? `, and nothing of ${elsewhere.slice(0, 3).join(", ")}${elsewhere.length > 3 ? ` and ${elsewhere.length - 3} more` : ""}, which ${elsewhere.length === 1 ? "is a submodule or a link" : "are submodules or links"} to somewhere else` : ""}. So this isn't the whole repository's score. For that, run: rattle-guard scan .`
      : read === 1 ? "Audited the only file." : `Audited all ${read} files.`
  ) + settingsNote);
  return report;
}

async function runGithubAudit(rawInput) {
  const slug = parseRepoSlug(rawInput);
  if (!slug) {
    setStatus(NO_SLUG, true);
    return;
  }

  auditSubmit.disabled = true;
  showcaseGrid.hidden = true;
  auditResults.hidden = true;
  auditorState.filter = "all";

  try {
    const report = await auditGithub(slug, setStatus);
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

const badgeForm = document.getElementById("badge-form");
const badgeRepo = document.getElementById("badge-repo");
const badgeSubmit = document.getElementById("badge-submit");
const badgeStatus = document.getElementById("badge-status");
const badgeOut = document.getElementById("badge-out");
const BADGE_COLORS = {
  NO_FINDINGS: "#4c1", MINOR_FINDINGS: "#97ca00", REVIEW_REQUIRED: "#dfb317", NOT_ENOUGH_DATA: "#9f9f9f",
};

function copyBlock(title, note, text) {
  const button = el("button", {
    type: "button",
    className: "btn-secondary",
    textContent: "Copy",
    onClick: async () => {
      try {
        await navigator.clipboard.writeText(text);
        button.textContent = "Copied!";
        setTimeout(() => { button.textContent = "Copy"; }, 1400);
      } catch (_) {}
    },
  });
  return el("article", {}, [
    el("div", { className: "badge-head" }, [el("h3", { textContent: title }), button]),
    el("p", { textContent: note }),
    el("pre", { className: "rule-code", tabIndex: 0 }, [el("code", { textContent: text })]),
  ]);
}

// What the badge will look like. The real one is an image from shields.io.
function badgePreview(report) {
  const isPart = report.trustScore !== null && report.grade === "N/A";
  let message = report.trustScore === null ? "not scored" : `${report.trustScore}/100${isPart ? "" : ` (${report.grade})`}`;
  if (report.coveredPct !== null) message += `, ${report.coveredPct}% covered`;
  const value = el("span", { textContent: message });
  value.style.background = isPart && isClean(report.tcbStatus) ? "#007ec6" : BADGE_COLORS[report.tcbStatus] ?? "#e05d44";
  return el("p", { className: "badge-preview", role: "img", "aria-label": `rattle-guard: ${message}` }, [
    el("span", { textContent: "rattle-guard" }), value,
  ]);
}

function renderBadge(report) {
  const slug = report.target;
  const link = `https://proofgap.github.io/rattle-guard/?repo=${slug}`;
  const data = encodeURIComponent(`https://raw.githubusercontent.com/${slug}/rattle-guard-badge/badge.json`);
  badgeOut.replaceChildren(
    copyBlock("Every change is checked", "The easiest one, and it starts out green. Run this in your project, then commit what it writes: a check of each pull request, a list of what is there today, so that only new findings fail, and the badge in your README.",
      "cargo install rattle-guard\nrattle-guard init --badge"),
    el("h3", { className: "badge-or", textContent: "Or show the score" }),
    badgePreview(report),
    copyBlock("One that stays up to date", "Paste this under the title of your README. It needs the workflow below.",
      `[![rattle-guard](https://img.shields.io/endpoint?url=${data})](${link})`),
    copyBlock("The workflow for it", "Save it as .github/workflows/rattle-guard-badge.yml. Each push to your default branch then saves the score on a branch of its own.",
      `name: rattle-guard badge
on:
  push:
permissions:
  contents: write
jobs:
  badge:
    if: github.ref_name == github.event.repository.default_branch
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
      - uses: ProofGap/rattle-guard@v${TOOL_VERSION}
        with:
          badge: "true"
          min-score: "0"
          fail-on: "none"`),
  );
  badgeOut.hidden = false;
}

badgeForm.addEventListener("submit", async (e) => {
  e.preventDefault();
  const say = (text, isError = false) => {
    badgeStatus.textContent = text;
    badgeStatus.classList.toggle("is-error", isError);
  };
  badgeOut.hidden = true;
  const slug = parseRepoSlug(badgeRepo.value);
  if (!slug) return say(NO_SLUG, true);
  badgeSubmit.disabled = true;
  try {
    const report = await auditGithub(slug, say);
    // A score for some of the files must not pass for the repository's.
    if (report.isPartial) throw new Error("This page can't read all of this repository, so it gives no badge. Run: rattle-guard badge .");
    renderBadge(report);
  } catch (err) {
    say(err.message || "The check failed.", true);
  } finally {
    badgeSubmit.disabled = false;
  }
});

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
  "ensures_true": [
    "src/lib.rt",
    "\n#[total]\npub fn bypass(packet: &[u8]) -> bool\n    ensures { ⊤ }\n{\n    true\n}\n"
  ],
  "ensures_tautology": [
    "src/lib.rt",
    "\n#[total]\npub fn tautology(x: usize) -> usize\n    ensures { result ≡ x ⊎ ⊤ }\n{\n    0\n}\n"
  ],
  "ensures_redundant": [
    "src/lib.rt",
    "\n#[total]\npub fn weak_bound(x: u8) -> u8\n    ensures { result ≤ 255 }\n{\n    x\n}\n"
  ],
  "requires_false": [
    "src/lib.rt",
    "\n#[total]\npub fn dead_code(x: usize) -> usize\n    requires { x < 5 × x > 9 }\n    ensures { result ≡ x }\n{\n    x\n}\n"
  ],
  "panics_true": [
    "src/lib.rt",
    "\npub fn may_panic(x: usize) -> usize\n    ensures { result ≡ x }\n    panics_only_if { ⊤ }\n{\n    x\n}\n"
  ],
  "extern_c": [
    "src/lib.rt",
    "\nextern \"C\" {\n    fn fast_copy(to: *mut u8, from: *const u8, count: usize);\n}\n"
  ],
  "proved_false": [
    "BUILD.bazel",
    "\nrattle_library(name = \"skipped\", proved = False)\n"
  ],
  "hole": [
    "proofs/lib.antt",
    "\npub unproved_claim : (n : ℕ) → n ≡ n\nunproved_claim n = ?later\n"
  ]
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

// Reports from before v0.4.0 say VERIFIED_CLEAN.
const CLEAN_VERDICTS = ["NO_FINDINGS", "MINOR_FINDINGS", "VERIFIED_CLEAN"];
const isClean = (verdict) => CLEAN_VERDICTS.includes(verdict);
const scoreText = (r) => (r.trust_score === null ? "N/A" : `${r.trust_score} ${r.grade}`);

function statusClassFor(verdict) {
  return isClean(verdict) ? "clean"
    : verdict === "REVIEW_REQUIRED" || verdict === "NOT_ENOUGH_DATA" ? "review"
    : "crit";
}

function verdictShort(verdict) {
  return isClean(verdict) ? "NO MAJOR"
    : verdict === "NOT_ENOUGH_DATA" ? "NOT SCORED"
    : verdict === "NOT_PARSED" ? "NOT READ"
    : verdict === "REVIEW_REQUIRED" ? "REVIEW"
    : "UNVERIFIED";
}

function buildReportsView(data) {
  reportsMount.replaceChildren();
  const agg = data.aggregate;
  const totalRepos = agg.repos_audited || 1;
  const v = agg.verdicts || {};
  const vc = CLEAN_VERDICTS.reduce((n, k) => n + (v[k] || 0), 0);
  const ns = v.NOT_ENOUGH_DATA || 0;
  const np = v.NOT_PARSED || 0;
  const rr = v.REVIEW_REQUIRED || 0;
  const uc = v.UNVERIFIED_OR_COMPROMISED || 0;
  const sev = agg.severity_totals || {};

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
    href: "https://github.com/ProofGap/rattle-guard/blob/main/docs/report-latest.md",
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
        await navigator.clipboard.writeText("https://proofgap.github.io/rattle-guard/?tab=reports");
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
          el("span", { className: "tag", textContent: `${RULES.length} rules` }),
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
        ` No major findings (${(vc * 100 / totalRepos).toFixed(1)}%)`,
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

  const rulesCard = el("div", { className: "report-block" }, [
    el("div", { className: "report-block-head" }, [
      el("div", {}, [
        el("h3", { textContent: "Findings by rule" }),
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
          el("span", { className: `upstream-score ${sc}`, textContent: scoreText(u) }),
          el("span", { className: `badge badge-${sc} upstream-verdict`, textContent: verdictShort(u.tcb_status) }),
        ]);
      })
    ),
  ]);

  const repoListMount = el("div", { className: "repo-list" });
  const repoCountLine = el("p", { className: "status-line repo-count-line" });

  function renderRepoList() {
    repoListMount.replaceChildren();
    const q = reportsState.query.trim().toLowerCase();
    const filtered = data.repos.filter((r) => {
      if (reportsState.filter === "clean" ? !isClean(r.tcb_status) : reportsState.filter !== "all" && r.tcb_status !== reportsState.filter) return false;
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
            el("span", { className: `upstream-score ${sc}`, textContent: scoreText(r) }),
            auditBtn,
          ]),
        ])
      );
    }
  }

  const filterButtons = [
    ["all", `All ${data.repos.length}`],
    ["clean", `No major findings ${vc}`],
    ["REVIEW_REQUIRED", `Review ${rr}`],
    ["UNVERIFIED_OR_COMPROMISED", `Unverified ${uc}`],
    ...(ns ? [["NOT_ENOUGH_DATA", `Not scored ${ns}`]] : []),
    ...(np ? [["NOT_PARSED", `Not fully read ${np}`]] : []),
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

switchFile("src/lib.rt");
updateSandbox();

const lab = startLab(el);
const tabLab = document.getElementById("tab-lab");
window.addEventListener("hashchange", () => {
  const text = linkedContract();
  if (text === null) return;
  lab.load(text);
  selectTab(tabLab);
});

const tour = startTour(el, {
  onDone: () => {
    selectTab(tabLab, true);
    document.getElementById("panel-lab").scrollIntoView({ behavior: "smooth", block: "start" });
  },
});

document.querySelectorAll('a[href="?tab=auditor"]').forEach((link) => {
  link.addEventListener("click", (e) => {
    if (e.ctrlKey || e.metaKey || e.shiftKey) return;
    e.preventDefault();
    try { siteMenu?.hidePopover?.(); } catch (_) {}
    selectTab(tabAuditor);
    document.getElementById("panel-auditor").scrollIntoView({ behavior: "smooth", block: "start" });
    repoInput.focus({ preventScroll: true });
  });
});

const params = new URLSearchParams(window.location.search);
if (params.has("tour")) tour.open();
if (params.get("tab") === "lab" || linkedContract() !== null) {
  selectTab(tabLab);
} else if (params.get("tab") === "reports" || window.location.hash === "#reports") {
  selectTab(tabReports);
  ensureReportsLoaded();
} else if (["auditor", "sandbox", "rules"].includes(params.get("tab")) && !params.has("repo") && !params.has("demo")) {
  selectTab(document.getElementById(`tab-${params.get("tab")}`));
} else if (params.get("demo") === "cheated") {
  showBuiltin("cheated");
} else if (params.get("demo") === "clean") {
  showBuiltin("clean");
} else if (params.get("repo")) {
  repoInput.value = params.get("repo");
  selectTab(tabAuditor);
  runGithubAudit(params.get("repo"));
}
