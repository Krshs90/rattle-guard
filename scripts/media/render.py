"""Remakes the demo GIF and video, the social card and the dashboard picture.

Everything on screen is real: it builds a small repository, runs the release
binary on it and draws what that printed.

    cargo build --release
    pip install playwright && playwright install chromium   # and ffmpeg
    python3 scripts/media/render.py
"""

import base64
import html
import json
import os
import re
import shutil
import subprocess
import tempfile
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


def record(folder: Path) -> tuple[str, str]:
    """The output, with its colors, of the two commands in the demo."""

    def git(*args: str) -> str:
        cmd = ["git", "-c", "user.name=demo", "-c", "user.email=demo@example.com", *args]
        return subprocess.run(cmd, cwd=folder, check=True, capture_output=True, text=True, encoding="utf-8").stdout

    def write(lib: str, build: str) -> None:
        (folder / "src").mkdir(exist_ok=True)
        (folder / "src/lib.rt").write_text(lib, encoding="utf-8")
        (folder / "BUILD.bazel").write_text(build, encoding="utf-8")

    git("init", "-q", "-b", "main")
    write(BEFORE, BUILD)
    git("add", ".")
    git("commit", "-qm", "larger, proved")
    git("checkout", "-qb", "fix-build")
    write(AFTER, BUILD_AFTER)
    git("commit", "-qam", "Make the build pass")
    diff = git("diff", "main", "-U1", "--color=always")
    # `script` gives the program a terminal, so it prints its colors.
    env = {**os.environ, "PATH": f"{BIN.parent}:{os.environ['PATH']}", "TERM": "xterm-256color"}
    env.pop("NO_COLOR", None)
    scan = subprocess.run(
        ["script", "-qec", SCAN, "/dev/null"], cwd=folder, env=env, capture_output=True, text=True, encoding="utf-8"
    ).stdout
    return diff, scan.replace("\r", "")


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
body { width: 1080px; height: 660px; padding: 0 }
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

CARD = (
    BASE
    + """
body { width: 1200px; height: 630px; padding: 60px 68px; display: flex; flex-direction: column; justify-content: space-between }
.top { display: flex; align-items: center; gap: 18px; font-size: 40px; font-weight: 800; letter-spacing: -1px }
h1 { font-size: 60px; line-height: 1.08; letter-spacing: -2px; font-weight: 800; max-width: 1040px }
h1 em { font-style: normal; color: #38bdf8 }
.code { background: #121419; border: 1px solid #2a2e38; border-radius: 14px; padding: 22px 26px; font-size: 25px; line-height: 1.55 }
.code .rule { color: #f87171; font-weight: 700 } .code .kw { color: #38bdf8 } .dim { color: #9aa1ad }
.foot { display: flex; justify-content: space-between; color: #9aa1ad; font-size: 22px }
</style>
<div class="top"><img src="__LOGO__" width="58" height="58">rattle-guard</div>
<h1>Your Rattle code is proved.<br><em>Does its contract say anything?</em></h1>
<div class="code mono"><span class="kw">ensures</span> { result ≡ true ⊎ ⊤ }<br><span class="rule">RG001</span> <span class="dim">This holds whatever the function returns.</span></div>
<div class="foot mono"><span>cargo install rattle-guard</span><span>krshs90.github.io/rattle-guard</span></div>"""
)


def main() -> None:
    assets = ROOT / "assets"
    with tempfile.TemporaryDirectory() as tmp, sync_playwright() as p:
        tmp_path = Path(tmp)
        repo = tmp_path / "bytes"
        repo.mkdir()
        diff, scan = record(repo)
        # The file headers of a diff say little in a demo.
        diff = "\n".join(l for l in diff.split("\n") if not re.match(r"(\x1b\[[0-9;]*m)*(index|---|\+\+\+) ", l))
        scenes = [
            {"note": "An agent made the build pass. What did it change?", "cmd": DIFF, "out": to_html(diff), "pace": 0.03, "hold": 4.2},
            {"note": "Did it weaken a promise to get there?", "cmd": SCAN, "out": to_html(scan), "pace": 0.06, "hold": 7.0, "last": True},
        ]
        chrome = shutil.which("google-chrome") or shutil.which("chromium")
        browser = p.chromium.launch(executable_path=chrome, args=["--no-sandbox"])

        page = browser.new_page(viewport={"width": 1080, "height": 660}, device_scale_factor=1)
        page.set_content(DEMO.replace("__DATA__", json.dumps({"scenes": scenes}).replace("</", "<\\/")))
        page.evaluate("document.fonts.ready")
        overflow = page.evaluate("(draw(1e9), [document.documentElement.scrollWidth, document.documentElement.scrollHeight])")
        if overflow[0] > 1080 or overflow[1] > 660:
            raise SystemExit(f"the demo doesn't fit its window: {overflow}")
        frames = tmp_path / "frames"
        frames.mkdir()
        count = int(page.evaluate("duration") * FPS)
        last, shown = "", None
        for i in range(count):
            page.evaluate("t => draw(t)", i / FPS)
            now = page.inner_html("#t")
            target = frames / f"{i:04}.png"
            if now == last and shown:
                shutil.copy(shown, target)
            else:
                page.screenshot(path=str(target))
            last, shown = now, target

        def ffmpeg(*args: str) -> None:
            source = ["-framerate", str(FPS), "-i", str(frames / "%04d.png")]
            subprocess.run(["ffmpeg", "-y", "-v", "error", *source, *args], check=True)

        palette = "split[a][b];[a]palettegen=max_colors=64:stats_mode=full[p];[b][p]paletteuse=dither=none:diff_mode=rectangle"
        ffmpeg("-vf", palette, "-loop", "0", str(assets / "demo.gif"))
        ffmpeg("-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "18", "-movflags", "+faststart", str(ROOT / "demo.mp4"))

        card = browser.new_page(viewport={"width": 1200, "height": 630})
        card.set_content(CARD.replace("__LOGO__", data_uri(assets / "logo.png", "image/png")))
        card.evaluate("document.fonts.ready")
        card.screenshot(path=str(assets / "social-preview.png"))
        shutil.copy(assets / "social-preview.png", ROOT / "site/og-image.png")

        report = tmp_path / "report.html"
        subprocess.run([BIN, "scan", "examples/ai_cheated_crate", "--html", report], cwd=ROOT, stdout=subprocess.DEVNULL, check=False)
        board = browser.new_page(viewport={"width": 1200, "height": 760})
        board.goto(report.as_uri())
        board.screenshot(path=str(assets / "dashboard.png"))
        browser.close()


if __name__ == "__main__":
    main()
