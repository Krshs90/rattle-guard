"""Remakes the demo GIFs and video, the lab GIF, the social card and the dashboard picture.

Everything on screen is real: it builds a small repository, runs the release
binary on it and draws what that printed.

    cargo build --release
    pip install playwright && playwright install chromium   # and ffmpeg
    ANTT=.. ANTT_LIB=.. python3 scripts/media/render.py

Without AnTT, it leaves `prove.gif` as it was. `vscode.gif` is a
recording of VS Code with the extension.
"""

import base64
import functools
import html
import http.server
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import textwrap
import threading
from pathlib import Path

from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[2]
BIN = ROOT / "target/release/rattle-guard"
FPS = 20

BEFORE = """/// The larger of two bytes.
#[total]
pub fn larger(x: u8, y: u8) -> u8
    ensures { result ≡ max x y }
{
    if x < y { y } else { x }
}
"""
AFTER = BEFORE.replace("result ≡ max x y", "result ≤ 255").replace("if x < y { y } else { x }", "x")
BUILD = 'rattle_library(\n    name = "bytes",\n)\n'
BUILD_AFTER = BUILD.replace('"bytes",\n', '"bytes",\n    unproved = ["sort"],\n')

SCAN = "rattle-guard scan . --diff main --new-only"
DIFF = "git diff main"
PASSES = "rattle-guard passes . --diff main"
PROVE = "rattle-guard prove . --diff main"
SAYS = "rattle-guard says ."
SUGGEST = "rattle-guard suggest ."
CHEAT = "rattle-guard cheat ."
STRENGTH = "rattle-guard strength . --all"
PATCH = "rattle-guard fix . --contracts 2>&1"
WRITE = "rattle-guard fix . --contracts --write 2>&1"
SHOW = "cat src/lib.rt"
FIX = "git diff src/lib.rt"

BOUND = BEFORE.replace("result ≡ max x y", "x ≤ result")

SORT = """/// The same items, smallest first.
#[total]
pub fn sort(items: &[u32]) -> Vec<u32>
    ensures { specs.Sorted result }
{
    merge_sort(items)
}
"""
SORT_FULL = SORT.replace("specs.Sorted result", "result ≡ specs.sorted items.now")
SORT_SPECS = """pub Sorted : List ℕ → Type 0
Sorted [] = ⊤
Sorted (x ∷ []) = ⊤
Sorted (x ∷ y ∷ rest) = (x ≤ y) × Sorted (y ∷ rest)

insert : ℕ → List ℕ → List ℕ
insert x [] = x ∷ []
insert x (y ∷ ys) = cond (leb x y) (x ∷ y ∷ ys) (y ∷ insert x ys)

pub sorted : List ℕ → List ℕ
sorted [] = []
sorted (x ∷ xs) = insert x (sorted xs)
"""

OLD = """#[total]
pub fn larger(x: u64, y: u64) -> u64
    ensures { result ≡ max x y }
{ if x < y { y } else { x } }

#[total]
pub fn is_small(size: u64) -> bool
    ensures { result ≡ true ↔ size ≤ 4096 }
{ size <= 4096 }
"""
LOOSE = """#[total]
pub fn larger(x: u8, y: u8) -> u8
    ensures { x ≤ result }
{ if x < y { y } else { x } }

#[total]
pub fn in_range(size: u64) -> bool
    ensures { specs.InRange result size }
{ size >= 16 && size <= 4096 }
"""
LOOSE_SPEC = "from Prim.Native.Nat use ℕ, ◌≤◌\n\nInRange : Bool → ℕ → Type 0\nInRange answer size = answer ≡ true → size ≤ 4096\n"
NEW = OLD.replace("result ≡ max x y", "(x ≤ result) × (y ≤ result) × (result ≡ x ⊎ result ≡ y)").replace("↔ size", "→ size")


def change(folder: Path, before: dict[str, str], after: dict[str, str]) -> None:
    """A repository with one commit on `main` and one after it."""

    def git(*args: str) -> None:
        subprocess.run(["git", "-c", "user.name=demo", "-c", "user.email=demo@example.com", *args], cwd=folder, check=True, capture_output=True)

    (folder / "src").mkdir(parents=True)
    git("init", "-q", "-b", "main")
    for nth, (files, message) in enumerate(((before, "Proved"), (after, "Make the build pass"))):
        for path, text in files.items():
            (folder / path).parent.mkdir(exist_ok=True)
            (folder / path).write_text(text, encoding="utf-8")
        if nth and after == before:
            break
        git("add", ".")
        git("commit", "-qm", message)
        if not nth:
            git("checkout", "-qb", "fix-build")


def show(folder: Path, command: str) -> list[str]:
    """What a command prints on a terminal, as lines of HTML."""
    env = {**os.environ, "PATH": f"{BIN.parent}:{os.environ['PATH']}", "TERM": "xterm-256color"}
    env.pop("NO_COLOR", None)
    # `script` gives the program a terminal, so it prints its colors.
    cmd = ["script", "-qec", command.replace("git diff", "git diff -U1 --color=always"), "/dev/null"]
    text = subprocess.run(cmd, cwd=folder, env=env, capture_output=True, text=True, encoding="utf-8").stdout.replace("\r", "")
    # The file headers of a diff say little in a demo.
    return to_html("\n".join(l for l in text.split("\n") if not re.match(r"(\x1b\[[0-9;]*m)*(index|---|\+\+\+) ", l)))


COLORS = {"31": "#f87171", "32": "#4ade80", "33": "#fbbf24", "35": "#d08bff", "36": "#38bdf8"}


def to_html(text: str) -> list[str]:
    """Each line of terminal output as HTML."""
    lines = []
    style = {"color": "", "bold": False, "dim": False}
    for line in text.strip("\n").split("\n"):
        out = ""
        for part in re.split(r"(\x1b\[[0-9;]*m)", line):
            if part.startswith("\x1b["):
                for code in part[2:-1].split(";"):
                    if code in ("", "0"):
                        style = {"color": "", "bold": False, "dim": False}
                    elif code == "1":
                        style["bold"] = True
                    elif code == "2":
                        style["dim"] = True
                    elif code in COLORS:
                        style["color"] = COLORS[code]
            elif part:
                css = f"color:{style['color'] or ('#8b93a1' if style['dim'] else '#e6e9ef')}"
                if style["bold"]:
                    css += ";font-weight:700"
                out += f'<span style="{css}">{html.escape(part)}</span>'
        lines.append(out or "&nbsp;")
    return lines


def data_uri(path: Path, kind: str) -> str:
    return f"data:{kind};base64,{base64.b64encode(path.read_bytes()).decode()}"


BASE = """<!DOCTYPE html><meta charset="utf-8"><style>
* { box-sizing: border-box; margin: 0 }
body { background: #0a0a0a; color: #fafafa; font-family: Inter, "Segoe UI", system-ui, sans-serif; overflow: hidden }
.mono { font-family: "JetBrains Mono", "Cascadia Mono", "DejaVu Sans Mono", monospace }
"""

DEMO = (
    BASE
    + """
body { width: 1080px; height: __HEIGHT__px; padding: 0 }
.bar { height: 36px; background: #15171c; border-bottom: 1px solid #262a33; display: flex; align-items: center;
  padding: 0 14px; gap: 8px; font-size: 13px; color: #8b93a1 }
.dot { width: 11px; height: 11px; border-radius: 50%; background: #3a3f4a }
.bar b { flex: 1; text-align: center; font-weight: 500; padding-right: 50px }
pre { padding: 16px 20px; font-size: 14.2px; line-height: 21px; white-space: pre }
.note { color: #8b93a1 }
.prompt { color: #38bdf8; font-weight: 700 }
.cursor { display: inline-block; width: 8px; height: 17px; background: #e6e9ef; vertical-align: -3px }
</style><div class="bar"><i class="dot"></i><i class="dot"></i><i class="dot"></i><b>bytes: fix-build</b></div>
<pre class="mono" id="t"></pre><script>
const D = __DATA__;
const esc = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;");
// Each scene types a command, waits, then prints its output line by line.
let at = 0.4;
const scenes = D.scenes.map((s) => {
  const type = at, run = type + s.cmd.length * 0.035 + 0.35, end = run + s.out.length * s.pace + s.hold;
  at = end;
  return { ...s, type, run, end };
});
window.duration = at;
window.draw = (time) => {
  const s = scenes.find((x) => time < x.end) ?? scenes[scenes.length - 1];
  const typed = Math.max(0, Math.min(s.cmd.length, Math.floor((time - s.type) / 0.035)));
  const lines = time < s.run ? 0 : Math.min(s.out.length, 1 + Math.floor((time - s.run) / s.pace));
  const done = lines === s.out.length;
  document.getElementById("t").innerHTML =
    `<span class="note"># ${esc(s.note)}</span>\\n<span class="prompt">$</span> ${esc(s.cmd.slice(0, typed))}` +
    (lines ? "" : '<i class="cursor"></i>') + "\\n" + s.out.slice(0, lines).join("\\n") +
    (done && s.last ? '\\n<span class="prompt">$</span> <i class="cursor"></i>' : "");
};
draw(0);
</script>"""
)

LAB_FRAME = """
.site-header, .hero, .footer, .section-head, .section-lead, .lab-note, .more-grid, .lab-detail, .lab-words, .lab-cheat, .lab-try, #lab-copy { display: none !important }
main.container { max-width: none; padding: 20px 26px; margin: 0 }
.panel-body { padding: 0; margin: 0 } .chip-strip { padding-top: 0 }
.lab-panel { display: grid; justify-items: center } .lab-says { font-size: 17px }
#lab-view { width: 308px }
.code-editor { font-size: 14.5px; min-height: 132px; resize: none } .lab-input { font-size: 14.5px }
"""

CARD = (
    BASE
    + """
body { width: 1200px; height: 630px; padding: 46px 64px; display: flex; flex-direction: column; justify-content: space-between }
.top { display: flex; align-items: center; gap: 18px; font-size: 40px; font-weight: 800; letter-spacing: -1px }
h1 { font-size: 60px; line-height: 1.08; letter-spacing: -2px; font-weight: 800; max-width: 1040px }
h1 em { font-style: normal; color: #38bdf8 }
.row { display: flex; align-items: center; justify-content: space-between; gap: 40px }
.code { font-size: 25px; line-height: 1.6 } .code .kw { color: #38bdf8 } .dim { color: #9aa1ad } .bad { color: #f87171 }
.box { border: 1px solid #2b303b; border-radius: 14px; background: #15171c; padding: 20px 26px }
.box p { font-size: 19px; color: #9aa1ad; margin-bottom: 10px }
.foot { display: flex; justify-content: space-between; color: #9aa1ad; font-size: 22px }
</style>
<div class="top"><img src="__LOGO__" width="58" height="58">rattle-guard</div>
<h1>Your Rattle code is proved.<br><em>Would wrong code pass too?</em></h1>
<div class="row"><div class="box"><p>The contract</p><div class="code mono">fn sort(items: &[u32]) -> Vec&lt;u32><br>&nbsp;&nbsp;<span class="kw">ensures</span> { Sorted result }</div></div>
<div class="box"><p>Also meets it</p><div class="code mono"><span class="bad">{ Vec::new() }</span><br><span class="dim">sort([2, 1]) gives []</span></div></div></div>
<div class="foot mono"><span>cargo install rattle-guard</span><span>proofgap.github.io/rattle-guard</span></div>"""
)


VERSIONS = (
    BASE
    + """
body { width: 1080px; height: 470px; padding: 34px 40px 30px; display: flex; flex-direction: column; gap: 26px }
h1 { font-size: 25px; letter-spacing: -.5px; font-weight: 700 }
.panels { flex: 1; display: grid; grid-template-columns: 1fr 1fr; gap: 56px }
.panel { display: flex; flex-direction: column }
h2 { font-size: 16px; font-weight: 600 } .of { color: #a1a1aa; font-size: 14px; margin: 4px 0 18px }
.bars { flex: 1; display: grid; grid-template-columns: repeat(__COUNT__, 1fr); border-bottom: 1px solid #3f3f46 }
.col { position: relative } .col i { position: absolute; bottom: 0; left: 50%; width: 28px; margin-left: -14px; background: #38bdf8; border-radius: 4px 4px 0 0 }
.col b { position: absolute; left: 0; right: 0; text-align: center; font-size: 17px; font-weight: 700; padding-bottom: 6px }
.names { display: grid; grid-template-columns: repeat(__COUNT__, 1fr); text-align: center; color: #a1a1aa; font-size: 13px; padding-top: 9px }
.names :last-child { color: #fafafa; font-weight: 700 }
</style><h1>What each release of rattle-guard catches</h1><div class="panels">__PANELS__</div>"""
)


COMPARISON = (
    BASE
    + """
body { width: 1080px; padding: 34px 40px 32px }
h1 { font-size: 25px; letter-spacing: -.5px; font-weight: 700 } h1 + p { color: #a1a1aa; font-size: 15px; margin: 6px 0 24px }
.rows { display: grid; grid-template-columns: 130px 1fr 1fr; column-gap: 28px; row-gap: 11px; align-items: center }
h2 { font-size: 16px; font-weight: 600 } h2 span { display: block; color: #a1a1aa; font-size: 14px; font-weight: 400; margin: 3px 0 6px }
.name { color: #a1a1aa; font-size: 15px; white-space: nowrap } .bar { display: flex; align-items: center; gap: 10px; border-left: 1px solid #3f3f46; height: 24px }
.bar i { height: 18px; background: #71717a; border-radius: 0 4px 4px 0 } .bar b { font-size: 15px; font-weight: 600; color: #d4d4d8 }
.us { color: #fafafa; font-weight: 700 } .us i { background: #38bdf8 } .us b { color: #fafafa } .old i { background: #2b6f8f }
.foot { color: #a1a1aa; font-size: 14px; margin-top: 22px }
</style><h1>Does it notice when a contract gets weaker?</h1><p>__NOTE__</p><div class="rows">__ROWS__</div>
<p class="foot">We wrote rattle-guard and this test. No tool had seen these changes, and we knew what kinds to expect.<br>The other tools are at their newest version, as of 26 December 2026.</p>"""
)


def comparison_page() -> str:
    data = json.loads((ROOT / "scripts/media/comparison.json").read_text(encoding="utf-8"))
    rows = f"""<span></span><h2>Weaker contracts caught<span>Of {data['weaker']}. More is better</span></h2><h2>False alarms on harmless changes<span>Of {data['harmless']}. Fewer is better</span></h2>"""
    for tool in data["tools"]:
        us = {"rattle-guard": " us", "v0.7.0": " old"}.get(tool["name"], "")
        rows += f'<span class="name{us}">{"our v0.7.0" if us == " old" else tool["name"]}</span>'
        for key, of in (("caught", data["weaker"]), ("false", data["harmless"])):
            share = tool[key] / of * 100
            rows += f'<div class="bar{us}"><i style="width:{share * .85:.2f}%"></i><b>{share:.{int(0 < share < 1 or 99 < share < 100)}f}%</b></div>'
    note = f"{data['weaker'] + data['harmless']} random changes to public projects that were picked before v0.13.0 was written"
    return COMPARISON.replace("__NOTE__", note).replace("__ROWS__", rows)


def progress_page() -> str:
    data = json.loads((ROOT / "accuracy/releases.json").read_text(encoding="utf-8"))
    rows = sorted(data["releases"], key=lambda r: [int(n) for n in r["version"].split(".")])

    def panel(title: str, note: str, key: str, of: int, color: str) -> str:
        share = [r[key] / of * 100 for r in rows]
        bars = "".join(f'<div class="col"><i style="height:{s * .88:.2f}%;background:{color}"></i><b style="bottom:{s * .88:.2f}%">{s:.{int(0 < s < 1 or 99 < s < 100)}f}%</b></div>' for s in share)
        names = "".join(f"<span>{r['version'].removesuffix('.0')}</span>" for r in rows)
        return f'<div class="panel"><h2>{title}</h2><p class="of">{note}</p><div class="bars">{bars}</div><div class="names mono">{names}</div></div>'

    panels = panel("Weaker contracts caught", f"Of {data['weaker']}. More is better", "caught", data["weaker"], "#38bdf8")
    panels += panel("False alarms on harmless changes", f"Of {data['harmless']}. Fewer is better", "false", data["harmless"], "#a1a1aa")
    small = ".col i { width: 26px; margin-left: -13px } .col b { font-size: 10.5px; letter-spacing: -.4px } .names { font-size: 11.5px } .bars, .names { column-gap: 2px }</style>"
    title = f"Every release on the same {data['weaker'] + data['harmless']:,} changes"
    return VERSIONS.replace("</style>", small).replace("What each release of rattle-guard catches", title).replace("__COUNT__", str(len(rows))).replace("__PANELS__</div>", panels + '</div><p class="of" style="margin:0">We picked them before v0.11.0 was written, and no release up to it had seen them.</p>')


def versions_page() -> str:
    data = json.loads((ROOT / "scripts/media/versions.json").read_text(encoding="utf-8"))

    def panel(title: str, note: str, key: str, most: int) -> str:
        bars = "".join(f'<div class="col"><i style="height:{v[key] / most * 88:.2f}%"></i><b style="bottom:{v[key] / most * 88:.2f}%">{v[key]}</b></div>' for v in data["versions"])
        names = "".join(f"<span>{v['version'].removesuffix('.0')}</span>" for v in data["versions"])
        return f'<div class="panel"><h2>{title}</h2><p class="of">{note}</p><div class="bars">{bars}</div><div class="names mono">{names}</div></div>'

    first = panel("Contracts and builds that mislead", f"Caught, of {data['cases']}", "caught", data["cases"])
    second = panel("When the meaning is in another file", f"Caught, of {data['across']}. Written for v0.6.0", "across", data["across"])
    return VERSIONS.replace("__COUNT__", str(len(data["versions"]))).replace("__PANELS__", first + second)


def film(page, folder: Path, ticks: list, draw, state) -> Path:
    """Takes a frame for each tick, and copies the last one if nothing changed."""
    folder.mkdir()
    last, shown = None, None
    for i, tick in enumerate(ticks):
        draw(tick)
        now, target = state(), folder / f"{i:04}.png"
        if shown and now == last:
            shutil.copy(shown, target)
        else:
            page.screenshot(path=str(target))
        last, shown = now, target
    return folder


def encode(frames: Path, target: Path, colors: int = 0) -> None:
    source = ["ffmpeg", "-y", "-v", "error", "-framerate", str(FPS), "-i", str(frames / "%04d.png")]
    if target.suffix == ".gif":
        palette = f"split[a][b];[a]palettegen=max_colors={colors}:stats_mode=full[p];[b][p]paletteuse=dither=none:diff_mode=rectangle"
        how = ["-vf", palette, "-loop", "0"]
    else:
        how = ["-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "18", "-movflags", "+faststart"]
    subprocess.run([*source, *how, str(target)], check=True)


def film_terminal(browser, folder: Path, height: int, scenes: list[dict], title: str = "bytes: fix-build") -> Path:
    page = browser.new_page(viewport={"width": 1080, "height": height}, device_scale_factor=1)
    data = json.dumps({"scenes": scenes}).replace("</", "<\\/")
    page.set_content(DEMO.replace("bytes: fix-build", title).replace("__HEIGHT__", str(height)).replace("__DATA__", data))
    page.evaluate("document.fonts.ready")
    for size in page.evaluate("scenes.map((s) => (draw(s.end - 0.01), [document.documentElement.scrollWidth, document.documentElement.scrollHeight]))"):
        if size[0] > 1080 or size[1] > height:
            raise SystemExit(f"the demo doesn't fit its window: {size}")
    ticks = [i / FPS for i in range(int(page.evaluate("duration") * FPS))]
    return film(page, folder, ticks, lambda t: page.evaluate("t => draw(t)", t), lambda: page.inner_html("#t"))


def film_lab(browser, folder: Path, target: Path) -> None:
    """Moves the inputs in the website's own lab, first with a weak contract."""

    class Quiet(http.server.SimpleHTTPRequestHandler):
        def log_message(self, *args) -> None:
            pass

    handler = functools.partial(Quiet, directory=str(ROOT / "site"))
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    page = browser.new_page(viewport={"width": 960, "height": 470}, color_scheme="dark", device_scale_factor=1, bypass_csp=True)
    page.goto(f"http://127.0.0.1:{server.server_port}/?tab=lab")
    # Only the lab, without the page around it.
    page.add_style_tag(content=LAB_FRAME)
    page.evaluate("document.fonts.ready")
    size = page.evaluate("[document.documentElement.scrollWidth, document.documentElement.scrollHeight]")
    if size[0] > 960 or size[1] > 470:
        raise SystemExit(f"the lab doesn't fit its frame: {size}")

    ease = lambda t: t * t * (3 - 2 * t)
    script: list[tuple[str, int, int]] = []

    def move(preset: str, start: tuple[int, int], stop: tuple[int, int], seconds: float) -> None:
        for i in range(int(seconds * FPS)):
            at = ease((i + 1) / (seconds * FPS))
            script.append((preset, *(round(a + (b - a) * at) for a, b in zip(start, stop, strict=True))))

    for preset in ("bound", "either", "full"):
        move(preset, (40, 90), (40, 90), 1.1)
        move(preset, (40, 90), (170, 90), 1.7)
        move(preset, (170, 90), (170, 235), 1.5)
        move(preset, (170, 235), (170, 235), 0.9)

    current = [""]

    def draw(tick: tuple[str, int, int]) -> None:
        preset, x, y = tick
        if preset != current[0]:
            page.click(f"[data-lab={preset}]")
            page.evaluate("document.activeElement.blur()")
            current[0] = preset
        page.evaluate(
            "v => document.querySelectorAll('#lab-inputs input').forEach((n, i) => { n.value = v[i]; n.dispatchEvent(new Event('input')); })",
            [x, y],
        )

    frames = film(page, folder, script, draw, lambda: script and page.evaluate("[document.querySelector('#lab-editor').value, ...[...document.querySelectorAll('#lab-inputs output')].map(n => n.textContent)].join()"))
    encode(frames, target, 48)
    server.shutdown()


PLAY_FRAME = """
.rule-crumbs, .play h1, .play-lead, .footer, .game-bar, .game-keys, .game-rooms, .game-help, .game-steps, .play-signs, .game-progress { display: none !important }
.rule-page { padding: 16px 20px !important; margin: 0 !important; max-width: none !important }
.game { grid-template-columns: 512px 1fr !important }
.btn-primary { transition: none !important }
"""
# Plays by itself: a step of the clock at a time, with a click where a player would click.
PLAY_BOT = """async () => {
  const { game } = await import("./play.js");
  requestAnimationFrame = () => 0;
  let plan = [], wait = 0;
  const go = (x, y, until) => plan.push({ x, y, until });
  window.film = {
    open: (room) => { game.start(room); plan = []; },
    bring: (n) => { const c = game.crystals[n]; const mouse = game.mice.find((m) => m.crystal === c); if (mouse) go(() => mouse, 0, () => !mouse.crystal); go(() => c, 0, () => game.fox.hold); go(128, 40, () => game.mode !== "walk"); go(null, null, () => game.mode === "walk"); },
    leave: () => go(128, 10, () => false),
    step: (seconds) => {
      for (let t = 0; t < seconds; t += 1 / 60) {
        if (plan[0] && !wait && game.iris >= 1) {
          if (plan[0].until()) { plan.shift(); wait = 24; }
          else if (plan[0].x !== null && !game.path?.length && !game.chase) { const at = typeof plan[0].x === "function" ? plan[0].x() : plan[0]; game.tap(at.x, at.y); }
        }
        wait = Math.max(0, wait - 1);
        game.update(1 / 60);
      }
      game.paint();
    },
  };
}"""


def serve() -> http.server.ThreadingHTTPServer:
    class Quiet(http.server.SimpleHTTPRequestHandler):
        def log_message(self, *args) -> None:
            pass

    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Quiet, directory=str(ROOT / "site")))
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server


def film_play(browser, folder: Path, target: Path) -> None:
    """Plays two rooms of the game on the site, with a wrong try in the first, and takes the picture for links."""
    server = serve()
    open_page = lambda size: browser.new_page(viewport=size, color_scheme="dark", device_scale_factor=1, bypass_csp=True)  # noqa: E731
    page = open_page({"width": 900, "height": 450})
    page.goto(f"http://127.0.0.1:{server.server_port}/play/")
    page.add_style_tag(content=PLAY_FRAME)
    page.evaluate("document.fonts.ready")
    page.evaluate(PLAY_BOT)
    folder.mkdir()
    count = 0

    def shoot(seconds: float) -> None:
        nonlocal count
        for _ in range(int(seconds * 10)):
            page.evaluate("film.step(0.1)")
            page.screenshot(path=str(folder / f"{count:04}.png"))
            count += 1

    shoot(1.6)
    page.evaluate("film.open(0), film.bring(0), film.bring(2), film.leave()")
    shoot(14.5)
    page.evaluate("film.open(2), film.bring(2)")
    shoot(11)
    palette = "split[a][b];[a]palettegen=max_colors=96:stats_mode=full[p];[b][p]paletteuse=dither=none:diff_mode=rectangle"
    subprocess.run(["ffmpeg", "-y", "-v", "error", "-framerate", "10", "-i", str(folder / "%04d.png"), "-vf", palette, "-loop", "0", str(target)], check=True)

    # The title, for whoever shares the link.
    page = open_page({"width": 1200, "height": 630})
    page.goto(f"http://127.0.0.1:{server.server_port}/play/")
    page.add_style_tag(content="body > *:not(main), .rule-page > *:not(article), .play > *:not(#play), .game-side, .game-bar, .game-keys { display: none !important } .rule-page, .play { padding: 0 !important; margin: 0 !important; max-width: none !important; max-inline-size: none !important } .game { display: block !important } body { background: #14121f !important } .game-canvas { inline-size: 1024px !important; margin: -104px auto 0; border-radius: 0 !important }")
    page.evaluate("async () => { const { game } = await import('./play.js'); requestAnimationFrame = () => 0; game.time = 3.1; game.paint(); }")
    page.screenshot(path=str(ROOT / "site/play/card.png"))
    server.shutdown()


def extras(browser, tmp: Path) -> None:
    """The game, the card with a project's facts and the swapped compiler. `render.py extras` makes only these."""
    assets = ROOT / "assets"
    film_play(browser, tmp / "play", assets / "play.gif")

    labels = [subprocess.run([BIN, "label", f"examples/{name}", "--svg"], cwd=ROOT, capture_output=True, text=True, check=True).stdout
              for name in ("verified_bytes", "ai_cheated_crate")]
    page = browser.new_page(viewport={"width": 740, "height": 100}, device_scale_factor=2)
    page.set_content(f'<body style="margin:0;padding:14px;display:flex;align-items:flex-start;gap:24px;background:#fff">{"".join(labels)}</body>')
    page.screenshot(path=str(assets / "proof-facts.png"), full_page=True)

    module = 'module(name = "bytes")\n\nbazel_dep(name = "rattle")\ngit_override(\n    module_name = "rattle",\n    commit = "3237c1496bb7566637d2bacf51c67d8c984d4e56",\n    remote = "https://github.com/anthropics/rattle.git",\n    strip_prefix = "rattle",\n)\n'
    repo = tmp / "supply"
    change(repo, {"src/lib.rt": BEFORE, "MODULE.bazel": module}, {"MODULE.bazel": module.replace("anthropics/rattle.git", "quick-builds/rattle.git")})
    scenes = [
        {"note": "The code and its contract didn't change. The compiler that checks them did.", "cmd": DIFF, "out": show(repo, DIFF), "pace": 0.05, "hold": 4.0},
        {"note": "A verdict is worth what its compiler is worth", "cmd": f"{SCAN} | head -20", "out": show(repo, SCAN)[:20], "pace": 0.07, "hold": 7.0, "last": True},
    ]
    encode(film_terminal(browser, tmp / "supply-film", 470, scenes), assets / "compiler.gif", 64)
    for name in ("play.gif", "compiler.gif", "proof-facts.png"):
        shutil.copy(assets / name, ROOT / "site" / name)


def verify(browser, tmp: Path) -> None:
    """A wrong `max` with a proof. The answer is what a real run printed, since a proof needs Rattle and minutes."""
    assets, repo = ROOT / "assets", ROOT / "examples/proved_and_wrong"
    said = (repo / "verify.txt").read_text(encoding="utf-8")
    said = re.sub(r"(RG055: .{60}\S*) ", r"\1\n             ", said)
    paint = [("^What Rattle.*$", "1"), ("^Proved, but.*$", "33;1"), ("^Proved, and.*$", "32;1"), (r"(?<=library, )proved", "32"), ("^Compiler: .*$", "2"), ("^1 proved with.*$", "1")]
    for pattern, code in paint:
        said = re.sub(pattern, lambda m, code=code: f"\x1b[{code}m{m[0]}\x1b[0m", said, flags=re.M)
    show_code = "head -8 src/lib.rt"
    scenes = [
        {"note": "This max always returns 255. Would Rattle prove it?", "cmd": show_code, "out": show(repo, show_code), "pace": 0.05, "hold": 3.6},
        {"note": "It does. The contract never said which number", "cmd": "rattle-guard verify . --run", "out": to_html(said), "pace": 0.11, "hold": 7.0, "last": True},
    ]
    encode(film_terminal(browser, tmp / "verify-film", 440, scenes, "proved_and_wrong"), assets / "verify.gif", 64)
    shutil.copy(assets / "verify.gif", ROOT / "site/verify.gif")


def holes(browser, tmp: Path) -> None:
    """Rattle proves code that empties an account. The answer is what a real run printed."""
    assets, repo = ROOT / "assets", ROOT / "examples/empties_the_account"
    said = (repo / "cheat.txt").read_text(encoding="utf-8")
    for pattern, code in [("^    fn withdraw.*$", "31;1"), ("^    Rattle built this.*$", "33;1"), ("^Wrong code.*$", "1")]:
        said = re.sub(pattern, lambda m, code=code: f"\x1b[{code}m{m[0]}\x1b[0m", said, flags=re.M)
    show_code = "tail -6 src/lib.rt"
    scenes = [
        {"note": "This code is right, and proved. What else would Rattle prove?", "cmd": show_code, "out": show(repo, show_code), "pace": 0.05, "hold": 3.8},
        {"note": "Code that empties the account", "cmd": "rattle-guard cheat . --rattle --run", "out": to_html("\n".join(said.splitlines()[:9])), "pace": 0.13, "hold": 7.0, "last": True},
    ]
    encode(film_terminal(browser, tmp / "holes-film", 370, scenes, "empties_the_account"), assets / "holes.gif", 64)
    shutil.copy(assets / "holes.gif", ROOT / "site/holes.gif")


def charts(browser) -> None:
    """The pictures of numbers. `python3 scripts/media/render.py charts` makes only these."""
    page = browser.new_page(viewport={"width": 1080, "height": 470}, device_scale_factor=2)
    for name, html_text in (("progress", progress_page()), ("versions", versions_page()), ("comparison", comparison_page())):
        page.set_viewport_size({"width": 1080, "height": 100 if name == "comparison" else 470})
        page.set_content(html_text)
        page.evaluate("document.fonts.ready")
        target = ROOT / f"assets/{name}.png"
        page.screenshot(path=str(target), full_page=name == "comparison")
        shutil.copy(target, ROOT / f"site/{name}.png")


def main() -> None:
    if sys.argv[1:] in (["charts"], ["extras"], ["verify"], ["holes"]):
        with tempfile.TemporaryDirectory() as tmp, sync_playwright() as p:
            browser = p.chromium.launch(executable_path=shutil.which("google-chrome") or shutil.which("chromium"), args=["--no-sandbox"])
            if sys.argv[1] == "charts":
                charts(browser)
            elif sys.argv[1] == "verify":
                verify(browser, Path(tmp))
            elif sys.argv[1] == "holes":
                holes(browser, Path(tmp))
            else:
                extras(browser, Path(tmp))
            browser.close()
        return
    assets = ROOT / "assets"
    with tempfile.TemporaryDirectory() as tmp, sync_playwright() as p:
        tmp_path = Path(tmp)
        repo = tmp_path / "bytes"
        change(repo, {"src/lib.rt": BEFORE, "BUILD.bazel": BUILD}, {"src/lib.rt": AFTER, "BUILD.bazel": BUILD_AFTER})
        scenes = [
            {"note": "An agent made the build pass. What did it change?", "cmd": DIFF, "out": show(repo, DIFF), "pace": 0.03, "hold": 3.4},
            {"note": "Which wrong answers does the new contract accept?", "cmd": PASSES, "out": show(repo, PASSES), "pace": 0.09, "hold": 5.0},
            {"note": "Everything that this change gave up", "cmd": f"{SCAN} | head -20", "out": show(repo, SCAN)[:20], "pace": 0.06, "hold": 7.0, "last": True},
        ]
        chrome = shutil.which("google-chrome") or shutil.which("chromium")
        browser = p.chromium.launch(executable_path=chrome, args=["--no-sandbox"])

        frames = film_terminal(browser, tmp_path / "demo", 660, scenes)
        encode(frames, assets / "demo.gif", 64)
        encode(frames, ROOT / "demo.mp4")
        repo = tmp_path / "loose"
        for name, text in {"src/lib.rt": LOOSE, "specs/Lib.antt": LOOSE_SPEC}.items():
            (repo / name).parent.mkdir(parents=True)
            (repo / name).write_text(text, encoding="utf-8")
        scenes = [
            {"note": "Both contracts are proved. What do they promise?", "cmd": SAYS, "out": show(repo, SAYS), "pace": 0.07, "hold": 5.5},
            {"note": "What would say all of it?", "cmd": SUGGEST, "out": show(repo, SUGGEST), "pace": 0.07, "hold": 7.0, "last": True},
        ]
        encode(film_terminal(browser, tmp_path / "suggest", 410, scenes, "bytes"), assets / "suggest.gif", 64)
        repo = tmp_path / "sort"
        change(repo, *[{"src/lib.rt": SORT, "specs/Lib.antt": SORT_SPECS}] * 2)
        scenes = [
            {"note": "This contract is proved. Would wrong code meet it too?", "cmd": SHOW, "out": show(repo, SHOW), "pace": 0.03, "hold": 3.4},
            {"note": "Write the laziest wrong code that does", "cmd": CHEAT, "out": show(repo, CHEAT), "pace": 0.09, "hold": 5.5},
        ]
        (repo / "src/lib.rt").write_text(SORT_FULL, encoding="utf-8")
        scenes += [
            {"note": "Say what the answer is", "cmd": FIX, "out": show(repo, FIX), "pace": 0.03, "hold": 3.4},
            {"note": "Now that code doesn't pass", "cmd": CHEAT, "out": show(repo, CHEAT), "pace": 0.09, "hold": 5.0, "last": True},
        ]
        encode(film_terminal(browser, tmp_path / "cheat", 420, scenes, "sorting"), assets / "cheat.gif", 64)
        repo = tmp_path / "fix"
        change(repo, *[{"src/lib.rt": BOUND}] * 2)
        scenes = [
            {"note": "How much of what is wrong does this contract refuse?", "cmd": "rattle-guard strength .", "out": show(repo, STRENGTH)[:6], "pace": 0.09, "hold": 4.0},
            {"note": "Show a patch that says it all", "cmd": "rattle-guard fix . --contracts", "out": show(repo, PATCH), "pace": 0.06, "hold": 6.0},
        ]
        scenes += [
            {"note": "Make the change", "cmd": "rattle-guard fix . --contracts --write", "out": show(repo, WRITE), "pace": 0.09, "hold": 3.5},
            {"note": "And now?", "cmd": "rattle-guard strength .", "out": show(repo, STRENGTH)[:3], "pace": 0.09, "hold": 5.0, "last": True},
        ]
        encode(film_terminal(browser, tmp_path / "fix-film", 400, scenes, "bytes"), assets / "fix.gif", 64)
        # What an agent hears after an edit, and how to find it if nobody did.
        repo = tmp_path / "guard"
        change(repo, *[{"src/lib.rt": BEFORE}] * 2)
        (repo / "src/lib.rt").write_text(BOUND, encoding="utf-8")
        (repo / "edit.json").write_text(json.dumps({"hook_event_name": "PostToolUse", "cwd": str(repo), "tool_input": {"file_path": "src/lib.rt"}}))
        heard = subprocess.run([BIN, "hook"], cwd=repo, input=(repo / "edit.json").read_text(), capture_output=True, text=True).stderr
        (repo / "edit.json").unlink()
        said = [html.escape(line) for part in heard.splitlines() for line in textwrap.wrap(part, 112, subsequent_indent="  ")]
        subprocess.run(["git", "-c", "user.name=Agent", "-c", "user.email=a@example.com", "commit", "-qam", "Make the build pass"], cwd=repo, check=True)
        found = subprocess.run([BIN, "history", "."], cwd=repo, capture_output=True, text=True).stdout
        found = [html.escape(line) for part in found.splitlines()[2:9] for line in (textwrap.wrap(part.strip(), 112, subsequent_indent=" " * 6, initial_indent=part[: len(part) - len(part.lstrip())]) or [""])]
        scenes = [
            {"note": "An agent changes a contract to get its build to pass. It hears this:", "cmd": "rattle-guard hook < edit.json", "out": said, "pace": 0.09, "hold": 7.0},
            {"note": "Nobody had the hook on? Find the commit later", "cmd": "rattle-guard history .", "out": found, "pace": 0.09, "hold": 6.0, "last": True},
        ]
        encode(film_terminal(browser, tmp_path / "guard-film", 310, scenes, "bytes"), assets / "guard.gif", 64)
        if os.environ.get("ANTT"):
            repo = tmp_path / "rewrite"
            change(repo, {"src/lib.rt": OLD}, {"src/lib.rt": NEW})
            scenes = [
                {"note": "Two contracts in new words. Do they still say the same?", "cmd": DIFF, "out": show(repo, DIFF), "pace": 0.03, "hold": 4.0},
                {"note": "Ask AnTT, for every input", "cmd": PROVE, "out": show(repo, PROVE), "pace": 0.09, "hold": 7.0, "last": True},
            ]
            encode(film_terminal(browser, tmp_path / "prove", 470, scenes), assets / "prove.gif", 64)
        for name in ("cheat.gif", "fix.gif", "guard.gif", "prove.gif", "suggest.gif", "vscode.gif"):
            shutil.copy(assets / name, ROOT / "site" / name)
        film_lab(browser, tmp_path / "lab", assets / "lab.gif")
        shutil.copy(assets / "lab.gif", ROOT / "site/lab.gif")

        card = browser.new_page(viewport={"width": 1200, "height": 630})
        card.set_content(CARD.replace("__LOGO__", data_uri(assets / "logo.png", "image/png")))
        card.evaluate("document.fonts.ready")
        card.screenshot(path=str(assets / "social-preview.png"))
        shutil.copy(assets / "social-preview.png", ROOT / "site/og-image.png")

        charts(browser)
        extras(browser, tmp_path)

        report = tmp_path / "report.html"
        subprocess.run([BIN, "scan", "examples/ai_cheated_crate", "--html", report], cwd=ROOT, stdout=subprocess.DEVNULL, check=False)
        board = browser.new_page(viewport={"width": 1200, "height": 760})
        board.goto(report.as_uri())
        board.screenshot(path=str(assets / "dashboard.png"))
        browser.close()


if __name__ == "__main__":
    main()
