//! `rattle-guard deps --map FILE`: the crates of a project as one picture, with
//! what each one takes on trust, and which others rest on that.

use std::collections::BTreeMap;
use std::fmt::Write;

use crate::output::json::escape_json;
use crate::output::text::visible;

/// One crate of the picture.
#[derive(Debug, Default, Clone)]
pub struct Node {
    pub label: String,
    /// The places of the crates that it uses, among all nodes.
    pub uses: Vec<usize>,
    /// What it takes on trust itself, with where that is said.
    pub trusts: Vec<(String, String)>,
    pub place: String,
    pub is_outside: bool,
}

const ROW: usize = 92;
const HEIGHT: usize = 44;
const GAP: usize = 22;
/// The widest a row gets, in pixels, before it takes another line.
const WIDEST: usize = 1_150;

fn escape(s: &str) -> String {
    visible(s)
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn cut(label: &str) -> String {
    let label = visible(label);
    let count = label.chars().count();
    if count <= 30 {
        return label;
    }
    // The end of a label says the most.
    format!("…{}", label.chars().skip(count - 29).collect::<String>())
}

fn width(node: &Node) -> usize {
    cut(&node.label).chars().count() * 8 + 28
}

/// How far each crate is from the bottom, where those are that use no other.
fn levels(nodes: &[Node]) -> Vec<usize> {
    fn level(
        at: usize,
        nodes: &[Node],
        known: &mut [Option<usize>],
        path: &mut Vec<usize>,
    ) -> usize {
        if let Some(l) = known[at] {
            return l;
        }
        // Bazel allows no circle, but a file that nobody built can have one.
        if path.contains(&at) || path.len() > 400 {
            return 0;
        }
        path.push(at);
        let below = nodes[at]
            .uses
            .iter()
            .map(|u| level(*u, nodes, known, path) + 1)
            .max();
        path.pop();
        let l = below.unwrap_or(0);
        known[at] = Some(l);
        l
    }
    let mut known = vec![None; nodes.len()];
    (0..nodes.len())
        .map(|at| level(at, nodes, &mut known, &mut Vec::new()))
        .collect()
}

/// Every crate that is reached from this one by following `next`.
fn reach(from: usize, next: &[Vec<usize>]) -> Vec<usize> {
    let mut seen = vec![false; next.len()];
    let mut queue = vec![from];
    let mut out = Vec::new();
    while let Some(at) = queue.pop() {
        for n in &next[at] {
            if !std::mem::replace(&mut seen[*n], true) {
                out.push(*n);
                queue.push(*n);
            }
        }
    }
    out
}

pub fn render(target: &str, nodes: &[Node], left_out: usize) -> String {
    let uses: Vec<Vec<usize>> = nodes.iter().map(|n| n.uses.clone()).collect();
    let mut used_by = vec![Vec::new(); nodes.len()];
    for (i, n) in nodes.iter().enumerate() {
        for u in &n.uses {
            used_by[*u].push(i);
        }
    }
    let rests = |at: usize| {
        reach(at, &uses)
            .iter()
            .any(|b| !nodes[*b].trusts.is_empty())
    };

    // Rows from the top, each in an order that keeps its lines short.
    let levels = levels(nodes);
    let top = levels.iter().copied().max().unwrap_or(0);
    let mut rows: Vec<Vec<usize>> = vec![Vec::new(); top + 1];
    for (i, l) in levels.iter().enumerate() {
        rows[top - l].push(i);
    }
    let mut spot = vec![0.0_f64; nodes.len()];
    let settle = |row: &mut Vec<usize>, spot: &mut Vec<f64>, near: &[Vec<usize>]| {
        let middle = |i: usize, spot: &[f64]| {
            let all = &near[i];
            if all.is_empty() {
                spot[i]
            } else {
                all.iter().map(|n| spot[*n]).sum::<f64>() / all.len() as f64
            }
        };
        let mut keyed: Vec<(f64, usize)> = row.iter().map(|i| (middle(*i, spot), *i)).collect();
        keyed.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        *row = keyed.into_iter().map(|(_, i)| i).collect();
        for (at, i) in row.iter().enumerate() {
            spot[*i] = (at as f64 + 0.5) / row.len() as f64;
        }
    };
    for row in &mut rows {
        settle(row, &mut spot, &used_by);
    }
    for _ in 0..4 {
        for row in rows.iter_mut().rev() {
            settle(row, &mut spot, &uses);
        }
        for row in &mut rows {
            settle(row, &mut spot, &used_by);
        }
    }

    // A long row takes several lines.
    let mut lines: Vec<Vec<usize>> = Vec::new();
    for row in rows {
        let mut line = Vec::new();
        let mut wide = 0;
        for i in row {
            let w = width(&nodes[i]) + GAP;
            if wide + w > WIDEST && !line.is_empty() {
                lines.push(std::mem::take(&mut line));
                wide = 0;
            }
            wide += w;
            line.push(i);
        }
        if !line.is_empty() {
            lines.push(line);
        }
    }
    let length = |line: &[usize]| line.iter().map(|i| width(&nodes[*i]) + GAP).sum::<usize>();
    let wide = lines.iter().map(|l| length(l)).max().unwrap_or(0).max(320) + GAP;
    let high = lines.len() * ROW + 24;
    let mut at: BTreeMap<usize, (usize, usize)> = BTreeMap::new();
    for (row, line) in lines.iter().enumerate() {
        let mut x = (wide - length(line) + GAP) / 2;
        for i in line {
            at.insert(*i, (x, row * ROW + 20));
            x += width(&nodes[*i]) + GAP;
        }
    }

    let mut picture = String::new();
    for (i, n) in nodes.iter().enumerate() {
        let (x, y) = at[&i];
        for u in &n.uses {
            let (ux, uy) = at[u];
            let (x1, y1) = (x + width(n) / 2, y + HEIGHT);
            let (x2, y2) = (ux + width(&nodes[*u]) / 2, uy);
            let bend = (y2.abs_diff(y1) / 2).max(18);
            let is_risky = !nodes[*u].trusts.is_empty() || rests(*u);
            let _ = writeln!(
                picture,
                "<path class=\"edge{}\" data-from=\"{i}\" data-to=\"{u}\" d=\"M{x1} {y1}C{x1} {} {x2} {} {x2} {y2}\"/>",
                if is_risky { " risky" } else { "" },
                y1 + bend,
                y2.saturating_sub(bend),
            );
        }
    }
    let mut data = Vec::new();
    for (i, n) in nodes.iter().enumerate() {
        let (x, y) = at[&i];
        let state = if !n.trusts.is_empty() {
            "trusts"
        } else if rests(i) {
            "rests"
        } else {
            "proved"
        };
        let what = match state {
            "trusts" => "takes something on trust",
            "rests" => "rests on something below it",
            _ => "nothing found",
        };
        let _ = writeln!(
            picture,
            "<g class=\"node {state}{}\" data-at=\"{i}\" tabindex=\"0\" role=\"button\" aria-label=\"{}, {what}\"><rect x=\"{x}\" y=\"{y}\" width=\"{}\" height=\"{HEIGHT}\" rx=\"9\"/><circle cx=\"{}\" cy=\"{}\" r=\"4\"/><text x=\"{}\" y=\"{}\">{}</text></g>",
            if n.is_outside { " outside" } else { "" },
            escape(&n.label),
            width(n),
            x + 13,
            y + HEIGHT / 2,
            x + 24,
            y + HEIGHT / 2 + 4,
            escape(&cut(&n.label)),
        );
        let trusts: Vec<String> = n
            .trusts
            .iter()
            .map(|(what, place)| {
                format!(
                    "[\"{}\",\"{}\"]",
                    escape_json(&visible(what)),
                    escape_json(&visible(place))
                )
            })
            .collect();
        data.push(format!(
            "{{\"label\":\"{}\",\"place\":\"{}\",\"state\":\"{state}\",\"uses\":{:?},\"trusts\":[{}]}}",
            escape_json(&visible(&n.label)),
            escape_json(&visible(&n.place)),
            n.uses,
            trusts.join(",")
        ));
    }
    // `</script>` in a label would end the script.
    let data = format!("[{}]", data.join(",")).replace('<', "\\u003c");

    let mut listed = String::new();
    for (i, n) in nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| !n.trusts.is_empty())
    {
        let above = reach(i, &used_by).len();
        for (what, place) in &n.trusts {
            let _ = writeln!(
                listed,
                "<li><strong>{}</strong> {}. <code>{}</code>{}</li>",
                escape(&n.label),
                escape(what),
                escape(place),
                match above {
                    0 => String::new(),
                    1 => " One crate rests on it.".to_string(),
                    n => format!(" {n} crates rest on it."),
                }
            );
        }
    }
    if listed.is_empty() {
        listed.push_str("<li>Nothing found. This reads build files as text, so it can miss macros and computed names.</li>");
    }
    let count = |state: &str| {
        (0..nodes.len())
            .filter(|i| match state {
                "trusts" => !nodes[*i].trusts.is_empty(),
                "rests" => nodes[*i].trusts.is_empty() && rests(*i),
                _ => nodes[*i].trusts.is_empty() && !rests(*i),
            })
            .count()
    };
    let more = if left_out > 0 {
        format!(
            "<p class=\"note\">{left_out} more crates aren't drawn, since they trust nothing.</p>"
        )
    } else {
        String::new()
    };
    format!(
        r##"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width, initial-scale=1" />
<meta name="color-scheme" content="light dark" />
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'" />
<title>What {name} trusts</title>
<style>
:root {{ --bg: #fff; --text: #0a0a0a; --muted: #5c5c5c; --line: #e2e2e2; --card: #fafafa; --good: #0878c4; --rest: #a15c00; --bad: #c62828; --edge: #c4c4c4; }}
@media (prefers-color-scheme: dark) {{ :root {{ --bg: #0a0a0a; --text: #f5f5f5; --muted: #a3a3a3; --line: #2a2a2a; --card: #141414; --good: #4db5f5; --rest: #f0a83a; --bad: #ff7a70; --edge: #474747; }} }}
* {{ box-sizing: border-box; }}
body {{ margin: 0; background: var(--bg); color: var(--text); font: 15px/1.55 system-ui, sans-serif; }}
main {{ max-width: 1240px; margin: 0 auto; padding: 36px 20px 60px; }}
h1 {{ font-size: 28px; letter-spacing: -.03em; margin: 0 0 6px; }}
h2 {{ font-size: 18px; letter-spacing: -.02em; margin: 34px 0 8px; }}
p {{ margin: 0; color: var(--muted); }}
code {{ font: 13px ui-monospace, monospace; }}
.legend {{ display: flex; flex-wrap: wrap; gap: 8px 22px; margin: 18px 0; padding: 0; list-style: none; }}
.legend li::before {{ content: ""; display: inline-block; width: 9px; height: 9px; border-radius: 50%; margin-right: 8px; background: var(--of); }}
.picture {{ overflow: auto; border: 1px solid var(--line); border-radius: 12px; background: var(--card); max-height: 74vh; }}
svg {{ display: block; margin: 0 auto; }}
.edge {{ fill: none; stroke: var(--edge); stroke-width: 1.3; }}
.edge.risky {{ stroke: var(--rest); stroke-dasharray: 5 4; }}
.node {{ cursor: pointer; outline: none; }}
.node rect {{ fill: var(--bg); stroke: var(--of); stroke-width: 1.4; }}
.node circle {{ fill: var(--of); }}
.node text {{ font: 13px ui-monospace, monospace; fill: var(--text); }}
.node.trusts rect {{ stroke-width: 2.4; }}
.node.outside rect {{ stroke-dasharray: 3 3; }}
.node:focus-visible rect, .node.on rect {{ stroke-width: 3.4; }}
.proved {{ --of: var(--good); }} .rests {{ --of: var(--rest); }} .trusts {{ --of: var(--bad); }}
.picking .node:not(.lit), .picking .edge:not(.lit) {{ opacity: .16; }}
#about {{ min-height: 74px; margin-top: 14px; }}
#about strong {{ color: var(--text); }}
li {{ margin: 4px 0; }}
.note {{ margin-top: 10px; }}
</style>
</head>
<body>
<main>
<h1>What {name} trusts</h1>
<p>Each crate is above the ones that it uses. A proof only holds as far as everything below it does.</p>
<ul class="legend">
<li class="trusts">{trusts} take something on trust</li>
<li class="rests">{rest} rest on one of those</li>
<li class="proved">{proved} with nothing found</li>
</ul>
<div class="picture"><svg id="map" width="{wide}" height="{high}" viewBox="0 0 {wide} {high}" role="group" aria-label="Crates and what they use">
{picture}</svg></div>
<p id="about" aria-live="polite">Pick a crate to see what it rests on, and what rests on it.</p>{more}
<h2>Taken on trust</h2>
<ul>
{listed}</ul>
<p class="note">Made by rattle-guard {version}. It reads build files as text and proves nothing.</p>
</main>
<script>
const nodes = {data};
const map = document.getElementById("map"), about = document.getElementById("about");
const usedBy = nodes.map(() => []);
nodes.forEach((n, i) => n.uses.forEach((u) => usedBy[u].push(i)));
const reach = (from, next) => {{
  const seen = new Set(), queue = [from];
  while (queue.length) for (const n of next(queue.pop())) if (!seen.has(n)) {{ seen.add(n); queue.push(n); }}
  return seen;
}};
let picked = -1;
function pick(at) {{
  picked = at === picked ? -1 : at;
  map.classList.toggle("picking", picked >= 0);
  const down = picked < 0 ? new Set() : reach(picked, (i) => nodes[i].uses);
  const up = picked < 0 ? new Set() : reach(picked, (i) => usedBy[i]);
  const inDown = (i) => i === picked || down.has(i), inUp = (i) => i === picked || up.has(i);
  for (const g of map.querySelectorAll(".node")) {{
    const i = Number(g.dataset.at);
    g.classList.toggle("on", i === picked);
    g.classList.toggle("lit", inDown(i) || inUp(i));
  }}
  for (const e of map.querySelectorAll(".edge")) {{
    const a = Number(e.dataset.from), b = Number(e.dataset.to);
    e.classList.toggle("lit", (inDown(a) && inDown(b)) || (inUp(a) && inUp(b)));
  }}
  about.textContent = "";
  if (picked < 0) {{ about.textContent = "Pick a crate to see what it rests on, and what rests on it."; return; }}
  const n = nodes[picked], name = document.createElement("strong");
  name.textContent = n.label;
  const own = n.trusts.map((t) => ` It ${{t[0]}} (${{t[1]}}).`).join("");
  const below = [...down].filter((i) => nodes[i].trusts.length).map((i) => nodes[i].label);
  about.append(name, ` ${{n.place}}.${{own}}`,
    below.length ? ` Below it, ${{below.join(", ")}} take${{below.length === 1 ? "s" : ""}} something on trust.` : own ? "" : " Nothing found in it or below it.",
    ` It uses ${{down.size}} crate${{down.size === 1 ? "" : "s"}}, and ${{up.size}} use${{up.size === 1 ? "s" : ""}} it.`);
}}
map.addEventListener("click", (e) => {{ const g = e.target.closest(".node"); pick(g ? Number(g.dataset.at) : picked); }});
map.addEventListener("keydown", (e) => {{
  const g = e.target.closest(".node");
  if (g && (e.key === "Enter" || e.key === " ")) {{ e.preventDefault(); pick(Number(g.dataset.at)); }}
}});
</script>
</body>
</html>
"##,
        name = escape(target),
        trusts = count("trusts"),
        rest = count("rests"),
        proved = count("proved"),
        version = env!("CARGO_PKG_VERSION"),
    )
}
