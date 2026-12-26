#!/usr/bin/env python3
"""Play the whole game on the site in a browser, as a player would, and fail if a room can't be won.

    python3 scripts/play_game.py [--shots FOLDER]

It needs Playwright and Chrome. In each room it walks to every thing by clicking, brings it to the golem,
and checks what happens. Then it goes through the door. It does this on a desktop and on a phone.
"""

import argparse
import functools
import http.server
import sys
import threading
from pathlib import Path

from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[1]
SIZES = {"desktop": {"viewport": {"width": 1280, "height": 860}}, "phone": {"viewport": {"width": 390, "height": 844}, "has_touch": True, "is_mobile": True, "device_scale_factor": 2}}

# The game runs by the clock, so this runs it by hand: a step at a time, with nobody waiting.
BOT = """async (index) => {
  const { game } = await import("./play.js");
  const { LEVELS } = await import("./levels.js");
  const { ROOMS } = await import("./rooms.js");
  const { tryAnswer, tryContract } = await import("./judge.js");
  const room = ROOMS[index], level = LEVELS[index], notes = [];
  const run = (seconds, until) => { for (let t = 0; t < seconds; t += 1 / 60) { game.update(1 / 60); if (until?.()) return true; } return !until; };
  // Walks by clicks, and swings at what comes near, as a player would.
  const go = (x, y, until) => {
    for (let tries = 0; tries < 40; tries += 1) {
      game.tap(x, y);
      if (run(3, () => { if (game.beasts.some((b) => b.stun === 0 && Math.hypot(b.x - game.fox.x, b.y - game.fox.y) < 22)) { game.path && game.use(); } return until(); })) return true;
    }
    return false;
  };
  game.enter(index);
  if (game.mode !== "walk") return ["the room doesn't start"];
  const wanted = game.crystals.map((c) => room.values ? tryAnswer(level, c.value).state : tryContract(level, level.start.replace(/ensures \\{[^]*\\}/, () => `ensures { ${c.value} }`)).state);
  const order = game.crystals.map((c, i) => i).sort((a, b) => (wanted[a] === "won") - (wanted[b] === "won"));
  for (const i of order) {
    const c = game.crystals[i];
    if (!go(c.x, c.y, () => game.fox.hold?.n === c.n)) { notes.push(`can't pick up ${c.value}`); continue; }
    if (!go(128, 40, () => game.mode !== "walk")) { notes.push(`can't give ${c.value}`); continue; }
    if (!run(30, () => game.mode === "walk")) notes.push(`${c.value} never ends`);
    if (game.isOpen !== (wanted[i] === "won")) notes.push(`${c.value} is ${wanted[i]}, and the door is ${game.isOpen ? "open" : "shut"}`);
    if (game.isOpen) break;
  }
  for (const coin of game.coins) if (coin.isHere && !go(coin.x, coin.y, () => !coin.isHere)) notes.push("can't get a coin");
  const before = game.index;
  if (!go(128, 10, () => game.index !== before || game.mode === "end")) notes.push("can't leave");
  return notes;
}"""


def serve():
    class Quiet(http.server.SimpleHTTPRequestHandler):
        def log_message(self, *args) -> None:
            pass

    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Quiet, directory=str(ROOT / "site")))
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--shots", type=Path)
    args = p.parse_args()
    server, bad = serve(), 0
    with sync_playwright() as play:
        browser = play.chromium.launch(channel="chrome")
        for name, size in SIZES.items():
            page = browser.new_context(**size).new_page()
            errors: list[str] = []
            page.on("pageerror", lambda e: errors.append(str(e)))
            page.on("console", lambda m: errors.append(m.text) if m.type == "error" else None)
            page.goto(f"http://127.0.0.1:{server.server_port}/play/")
            shot = lambda what: args.shots and page.screenshot(path=str(args.shots / f"{name}-{what}.png"))  # noqa: E731
            page.wait_for_timeout(400)
            shot("title")
            page.click(".game-side .btn-primary")
            page.wait_for_timeout(1500)
            for i in range(13):
                if args.shots:
                    page.evaluate("async (i) => { const { game } = await import('./play.js'); game.start(i); }", i)
                    page.wait_for_timeout(1300)
                    shot(f"room{i + 1}")
                for note in page.evaluate(BOT, i):
                    bad += 1
                    print(f"FAIL {name}, room {i + 1}: {note}")
            shot("end")
            if page.evaluate("document.documentElement.scrollWidth > innerWidth"):
                errors.append("the page is wider than the screen")
            for text in errors:
                bad += 1
                print(f"FAIL {name}: {text}")
            print(f"{name}: {page.locator('.play-title').inner_text()} {page.locator('.play-goal').first.inner_text()}")
        browser.close()
    server.shutdown()
    sys.exit(bad > 0)


if __name__ == "__main__":
    main()
