use std::fmt::Write;

use crate::digest;
use crate::model::AuditReport;
use crate::output::text::visible;

fn escape_html(s: &str) -> String {
    visible(s)
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

pub fn render(report: &AuditReport) -> String {
    let accent = report.hex_color();

    let circumference = 2.0 * std::f64::consts::PI * 52.0;
    let dash_offset = circumference * (1.0 - (report.trust_score as f64 / 100.0));
    let m = &report.metrics;
    let c = &report.counts;

    let mut rows = String::new();
    for f in &report.findings {
        let sev = f.severity.as_str();
        let search_blob = escape_html(&format!(
            "{} {} {} {} {}",
            f.rule_id, f.title, f.file, f.message, f.snippet
        ))
        .to_lowercase();
        let _ = writeln!(
            rows,
            r##"<div class="finding sev-{sev}" data-severity="{sev}" data-search="{search_blob}">
  <div class="finding-head">
    <span class="pill pill-{sev}">{}</span>
    <span class="rule-id">{}</span>
    <span class="finding-title">{}</span>
    <span class="sure">{}</span>
    <span class="finding-loc">{}:{}:{}</span>
  </div>
  <p class="finding-msg">{}</p>
  <pre class="snippet">{}</pre>
  <p class="fix"><strong>Fix:</strong> {}</p>
</div>"##,
            f.severity.upper_str(),
            f.rule_id,
            escape_html(f.title),
            f.sure().as_str(),
            escape_html(&f.file),
            f.line,
            f.column,
            escape_html(&f.says()),
            escape_html(&f.snippet),
            escape_html(f.remediation)
        );
    }

    if report.findings.is_empty() {
        rows.push_str(
            r##"<div class="empty">No findings. This is a text scan, so still review the contracts and run the proofs.</div>"##,
        );
    }

    let first = digest::first(&report.findings);
    let mut read_first = String::new();
    if report.findings.len() > 3 && !first.is_empty() {
        read_first.push_str("<section class=\"first\"><h2>Read first</h2><ol>");
        for (f, why) in first {
            let _ = write!(
                read_first,
                "<li><code>{}:{}</code> {}.</li>",
                escape_html(&f.file),
                f.line,
                escape_html(why)
            );
        }
        read_first.push_str("</ol></section>");
    }

    let unread = report.unread_lines();
    let unread = unread
        .split_first()
        .map(|(what, files)| format!("{what} {}", files.join(", ")));
    let notes: String = unread
        .iter()
        .chain(&report.notes)
        .map(|n| {
            format!(
                "<p class=\"fix\"><strong>Note:</strong> {}</p>",
                escape_html(n)
            )
        })
        .collect();

    format!(
        r##"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width, initial-scale=1" />
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; img-src data:;" />
<title>rattle-guard TCB Dashboard — {target}</title>
<style>
  :root {{
    --bg: #0b0f19;
    --card: #121826;
    --border: #1e293b;
    --text: #e2e8f0;
    --muted: #94a3b8;
    --accent: {accent};
  }}
  * {{ box-sizing: border-box; }}
  body {{
    margin: 0;
    font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
    background: var(--bg);
    color: var(--text);
    line-height: 1.5;
  }}
  .wrap {{ max-width: 1120px; margin: 0 auto; padding: 32px 20px 64px; }}
  header {{
    display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between;
    gap: 24px; background: var(--card); border: 1px solid var(--border);
    border-radius: 16px; padding: 24px 28px; margin-bottom: 24px;
  }}
  h1 {{ margin: 0 0 6px; font-size: 26px; letter-spacing: -0.02em; }}
  .subtitle {{ color: var(--muted); font-size: 14px; margin: 0; }}
  .verdict {{
    display: inline-block; margin-top: 10px; padding: 4px 10px; border-radius: 999px;
    font-size: 12px; font-weight: 700; letter-spacing: 0.04em;
    background: color-mix(in srgb, var(--accent) 18%, transparent);
    color: var(--accent); border: 1px solid color-mix(in srgb, var(--accent) 45%, transparent);
  }}
  .gauge {{ position: relative; width: 132px; height: 132px; flex-shrink: 0; }}
  .gauge svg {{ transform: rotate(-90deg); }}
  .gauge-text {{
    position: absolute; inset: 0; display: flex; flex-direction: column;
    align-items: center; justify-content: center; font-weight: 700;
  }}
  .gauge-score {{ font-size: 30px; color: var(--accent); line-height: 1; }}
  .gauge-grade {{ font-size: 13px; color: var(--muted); margin-top: 4px; }}
  .kpis {{
    display: grid; grid-template-columns: repeat(6, minmax(0, 1fr));
    gap: 12px; margin-bottom: 24px;
  }}
  @media (max-width: 900px) {{
    .kpis {{ grid-template-columns: repeat(3, minmax(0, 1fr)); }}
  }}
  @media (max-width: 560px) {{
    .kpis {{ grid-template-columns: repeat(2, minmax(0, 1fr)); }}
  }}
  .kpi {{
    background: var(--card); border: 1px solid var(--border);
    border-radius: 12px; padding: 16px 18px;
  }}
  .kpi-label {{ font-size: 12px; color: var(--muted); text-transform: uppercase; letter-spacing: 0.05em; }}
  .kpi-val {{ font-size: 24px; font-weight: 700; margin-top: 4px; }}
  .first {{ background: var(--card); border: 1px solid var(--border); border-radius: 12px; padding: 14px 18px; margin-bottom: 16px; }}
  .first h2 {{ font-size: 15px; margin: 0 0 8px; }}
  .first ol {{ margin: 0; padding-left: 20px; line-height: 1.7; }}
  .controls {{
    display: flex; flex-wrap: wrap; gap: 10px; align-items: center;
    justify-content: space-between; margin-bottom: 16px;
  }}
  .filters {{ display: flex; flex-wrap: wrap; gap: 8px; }}
  .btn {{
    background: var(--card); color: var(--text); border: 1px solid var(--border);
    padding: 7px 12px; border-radius: 8px; cursor: pointer; font-size: 13px; font-weight: 600;
  }}
  .btn.active {{ border-color: var(--accent); color: var(--accent); }}
  input[type="search"] {{
    background: var(--card); color: var(--text); border: 1px solid var(--border);
    padding: 8px 12px; border-radius: 8px; min-width: 240px; font-size: 13px;
  }}
  .finding {{
    background: var(--card); border: 1px solid var(--border); border-left-width: 4px;
    border-radius: 10px; padding: 14px 18px; margin-bottom: 12px;
  }}
  .sev-critical {{ border-left-color: #ef4444; }}
  .sev-high {{ border-left-color: #d946ef; }}
  .sev-medium {{ border-left-color: #eab308; }}
  .sev-low {{ border-left-color: #06b6d4; }}
  .sev-info {{ border-left-color: #64748b; }}
  .finding-head {{ display: flex; flex-wrap: wrap; gap: 10px; align-items: center; }}
  .pill {{
    font-size: 11px; font-weight: 700; padding: 2px 8px; border-radius: 999px;
    letter-spacing: 0.04em;
  }}
  .pill-critical {{ background: rgba(239,68,68,.18); color: #f87171; }}
  .pill-high {{ background: rgba(217,70,239,.18); color: #e879f9; }}
  .pill-medium {{ background: rgba(234,179,8,.18); color: #facc15; }}
  .pill-low {{ background: rgba(6,182,212,.18); color: #22d3ee; }}
  .pill-info {{ background: rgba(100,116,139,.25); color: #cbd5e1; }}
  .rule-id {{ font-family: ui-monospace, SFMono-Regular, monospace; font-weight: 700; font-size: 13px; }}
  .finding-title {{ font-weight: 600; }}
  .sure {{ font-size: 12px; color: var(--muted); }}
  .finding-loc {{ margin-left: auto; font-family: ui-monospace, SFMono-Regular, monospace; font-size: 12px; color: var(--muted); }}
  .finding-msg {{ margin: 8px 0; font-size: 14px; color: #cbd5e1; }}
  .snippet {{
    margin: 8px 0; padding: 10px 12px; background: #090d16; border: 1px solid var(--border);
    border-radius: 8px; font-family: ui-monospace, SFMono-Regular, monospace; font-size: 12px;
    overflow-x: auto; color: #f8fafc;
  }}
  .fix {{ margin: 6px 0 0; font-size: 12px; color: var(--muted); }}
  .empty {{
    background: var(--card); border: 1px solid rgba(34,197,94,.4);
    color: #4ade80; border-radius: 12px; padding: 24px; text-align: center; font-weight: 600;
  }}
  footer {{ margin-top: 32px; text-align: center; font-size: 12px; color: var(--muted); }}
</style>
</head>
<body>
<div class="wrap">
  <header>
    <div>
      <h1>rattle-guard TCB Dashboard</h1>
      <p class="subtitle">Target: <code>{target}</code> &bull; Formal Verification Audit for Anthropic's Rattle</p>
      <span class="verdict">{verdict}</span>
    </div>
    <div class="gauge">
      <svg width="132" height="132" viewBox="0 0 132 132">
        <circle cx="66" cy="66" r="52" stroke="#1e293b" stroke-width="12" fill="none" />
        <circle cx="66" cy="66" r="52" stroke="{accent}" stroke-width="12" fill="none"
          stroke-dasharray="{circ:.2}" stroke-dashoffset="{offset:.2}" stroke-linecap="round" />
      </svg>
      <div class="gauge-text">
        <span class="gauge-score">{score}</span>
        <span class="gauge-grade">Grade {grade}</span>
      </div>
    </div>
  </header>

  <section class="kpis">
    <div class="kpi"><div class="kpi-label">Files Scanned</div><div class="kpi-val">{files}</div></div>
    <div class="kpi"><div class="kpi-label">Contract Coverage</div><div class="kpi-val">{ensures_pct:.1}%</div></div>
    <div class="kpi"><div class="kpi-label">#[total] Coverage</div><div class="kpi-val">{total_pct:.1}%</div></div>
    <div class="kpi"><div class="kpi-label">Axioms / Holes</div><div class="kpi-val">{axioms} / {holes}</div></div>
    <div class="kpi"><div class="kpi-label">unsafe / extern</div><div class="kpi-val">{unsafe_n} / {extern_n}</div></div>
    <div class="kpi"><div class="kpi-label">Total Findings</div><div class="kpi-val">{findings_total}</div></div>
  </section>

  {read_first}

  <div class="controls">
    <div class="filters">
      <button class="btn active" data-filter="all">All ({findings_total})</button>
      <button class="btn" data-filter="critical">Critical ({crit})</button>
      <button class="btn" data-filter="high">High ({high})</button>
      <button class="btn" data-filter="medium">Medium ({med})</button>
      <button class="btn" data-filter="low">Low ({low})</button>
      <button class="btn" data-filter="info">Info ({info})</button>
    </div>
    <input id="search" type="search" placeholder="Search rules, files, or messages..." />
  </div>

  <main id="findings">
    {notes}
    {rows}
  </main>

  <footer>Generated by <strong>rattle-guard v{version}</strong> &bull; Zero-dependency static TCB auditor</footer>
</div>
<script>
(function() {{
  let active = 'all';
  const cards = Array.from(document.querySelectorAll('.finding'));
  const buttons = Array.from(document.querySelectorAll('.btn'));
  const search = document.getElementById('search');
  function apply() {{
    const q = (search.value || '').trim().toLowerCase();
    cards.forEach(c => {{
      const sevOk = active === 'all' || c.dataset.severity === active;
      const qOk = !q || (c.dataset.search || '').includes(q);
      c.style.display = (sevOk && qOk) ? '' : 'none';
    }});
  }}
  buttons.forEach(b => b.addEventListener('click', () => {{
    buttons.forEach(x => x.classList.remove('active'));
    b.classList.add('active');
    active = b.dataset.filter;
    apply();
  }}));
  search.addEventListener('input', apply);
}})();
</script>
</body>
</html>
"##,
        target = escape_html(&report.target),
        accent = accent,
        verdict = report.tcb_status,
        circ = circumference,
        offset = dash_offset,
        score = if report.scored {
            report.trust_score.to_string()
        } else {
            "–".to_string()
        },
        grade = escape_html(report.grade),
        files = m.total_files(),
        ensures_pct = m.contract_coverage_pct(),
        total_pct = m.total_coverage_pct(),
        axioms = m.axiom_count,
        holes = m.hole_count,
        unsafe_n = m.unsafe_count,
        extern_n = m.extern_count,
        findings_total = c.total(),
        crit = c.critical,
        high = c.high,
        med = c.medium,
        low = c.low,
        info = c.info,
        notes = notes,
        rows = rows,
        version = report.tool_version
    )
}
