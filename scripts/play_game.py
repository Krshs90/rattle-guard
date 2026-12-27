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
# With `isRun` it goes straight for an answer that opens the door, with the clock of a speedrun, and returns the time.
BOT = """async ([index, isRun]) => {
  // -1 is the room that is in the address.
  const own = index === -1 ? (await import("./own.js")).unpack(location.hash.slice(6)) : null;
  const { game } = await import("./play.js");
  const { LEVELS } = await import("./levels.js");
  const { ROOMS } = await import("./rooms.js");
  const { tryAnswer, tryContract } = await import("./judge.js");
  const room = own?.room ?? ROOMS[index], level = own?.level ?? LEVELS[index], notes = [];
  const run = (seconds, until) => { for (let t = 0; t < seconds; t += 1 / 60) { game.update(1 / 60); if (until?.()) return true; } return !until; };
  // Walks by clicks, and swings at what comes near, as a player would.
  const go = (x, y, until) => {
    for (let tries = 0; tries < 40; tries += 1) {
      const at = typeof x === "function" ? x() : { x, y };
      game.tap(at.x, at.y);
      if (run(3, () => { if (game.beasts.some((b) => b.stun === 0 && Math.hypot(b.x - game.fox.x, b.y - game.fox.y) < 22)) { game.path && game.use(); } return until() || game.mode === "fall"; })) {
        if (game.mode !== "fall") return true;
        run(4, () => game.mode === "walk");
      }
    }
    return false;
  };
  // Pushes with the arrow keys, from beside the crate.
  const push = (x, y, key, until) => {
    if (!go(x * 16 + 8, y * 16 + 8, () => Math.hypot(game.fox.x - x * 16 - 8, game.fox.y - y * 16 - 8) < 2)) return false;
    game.keys.add(key);
    const isDone = run(6, until);
    game.keys.clear();
    run(0.4);
    return isDone;
  };
  const PUSHES = {
    1: () => push(6, 6, "right", () => game.at(8, 6) === "="),
    9: () => push(8, 5, "left", () => game.crates[0].tx === 3) && push(3, 4, "down", () => game.crates[0].ty === 7),
  };
  Object.assign(game, { isFast: isRun, showsTime: false, before: 0, rival: null });
  game.enter(own ?? index);
  if (!run(2, () => game.mode === "walk")) return ["the room doesn't start"];
  if (!own && PUSHES[index] && !PUSHES[index]()) notes.push("the crate doesn't get where it should");
  const judged = (value) => room.values ? tryAnswer(level, value).state : tryContract(level, level.start.replace(/ensures \\{[^]*\\}/, () => `ensures { ${value} }`)).state;

  // Each answer to try, with how to get hold of it. One that opens the door comes last.
  const isHeld = (value) => () => game.fox.hold?.value === value;
  const taken = (c) => () => {
    const mouse = game.mice.find((m) => m.crystal === c);
    if (mouse && !go(() => ({ x: mouse.x, y: mouse.y - 4 }), 0, () => !mouse.crystal)) return false;
    run(0.5);
    return go(c.x, c.y, isHeld(c.value));
  };
  let answers = [];
  if (room.dial) {
    const [stand] = game.crystals;
    const set = (wanted) => () => {
      while (Number(stand.value) !== wanted) {
        const before = stand.value;
        const bell = game.bells.find((b) => b.by === Math.sign(wanted - Number(before)));
        if (!go(bell.x, bell.y, () => stand.value !== before)) return false;
      }
      return go(stand.x, stand.y, isHeld(String(wanted)));
    };
    const all = Array.from({ length: room.dial.to - room.dial.from + 1 }, (_, n) => room.dial.from + n);
    const near = (state) => all.filter((n) => judged(String(n)) === state).sort((a, b) => Math.abs(a - stand.value) - Math.abs(b - stand.value))[0];
    answers = ["no", "idle", "won"].map((state) => near(state)).map((n) => [String(n), set(n)]);
  } else if (room.list) {
    const build = (items) => () => {
      for (let tries = 0; tries < 30; tries += 1) {
        const has = game.fox.hold?.list ?? [];
        if (has.join() === items.join()) return true;
        if (has.some((item, i) => item !== items[i])) {
          // One too many was picked up. A list that is handed in starts again.
          go(128, 40, () => game.mode === "think");
          run(5, () => game.mode === "walk");
          if (game.isOpen) return false;
          continue;
        }
        const c = game.crystals.find((one) => one.value === items[has.length]);
        go(c.x, c.y, () => (game.fox.hold?.list?.length ?? 0) !== has.length);
      }
      return false;
    };
    const items = (text) => text.replace(/[\\[\\] ]/g, "").split(",").filter(Boolean);
    const backwards = [...items(level.right)].reverse().join(", ");
    answers = [`[${backwards}]`, level.right, level.solution].map((value) => [value, build(items(value))]);
  } else answers = game.crystals.map((c) => [c.value, taken(c)]).sort((a, b) => (judged(a[0]) === "won") - (judged(b[0]) === "won"));
  if (isRun) answers = answers.slice(-1);

  for (const [value, take] of answers) {
    // The fox can fall over on its way. Then it starts again, as a player would.
    let isGiven = false;
    for (let tries = 0; tries < 5 && !isGiven; tries += 1) {
      if (!take()) { notes.push(`can't pick up ${value}`); break; }
      go(128, 40, () => game.mode === "think" || game.mode === "wave" || !game.fox.hold || (room.list && game.fox.hold.value !== value));
      isGiven = game.mode === "think" || game.mode === "wave";
    }
    if (!isGiven) { notes.push(`can't give ${value}`); continue; }
    const wanted = judged(value);
    if (!run(40, () => game.mode === "walk")) notes.push(`${value} never ends`);
    if (game.isOpen !== (wanted === "won")) notes.push(`${value} is ${wanted}, and the door is ${game.isOpen ? "open" : "shut"}`);
    if (game.isOpen) break;
  }
  if (!isRun) for (const coin of game.coins) if (coin.isHere && !go(coin.x, coin.y, () => !coin.isHere)) notes.push(`can't get the coin at ${coin.x}, ${coin.y}`);
  const before = game.index;
  let time = 0;
  if (!go(128, 10, () => { if (game.mode === "leave") time = game.clock; return game.index !== before || ["end", "title"].includes(game.mode); })) notes.push("can't leave");
  return isRun && !notes.length ? time : notes;
}"""


def speedrun(page, shot) -> list[str]:
    """Runs through all rooms on one clock, twice, so that the second run has a ghost to race."""
    notes = []
    for lap in (1, 2):
        page.get_by_role("button", name="Speedrun" if lap == 1 else "Run it again").first.click()
        page.wait_for_timeout(300)
        for i in range(13):
            if i == 2:
                page.wait_for_timeout(1500)
                shot(f"run{lap}")
            result = page.evaluate(BOT, [i, True])
            if isinstance(result, list):
                notes += [f"room {i + 1}: {note}" for note in result]
        title = page.locator(".play-title").inner_text()
        if "for all 13 rooms" not in title or page.locator(".game-splits tbody tr").count() != 13:
            notes.append(f"it ends with {title}")
            break
        shot(f"run{lap}-end")
    if page.evaluate("JSON.parse(localStorage.getItem('rattle-guard-play')).run?.length") != 13:
        notes.append("the best run isn't kept")
    if not page.evaluate("localStorage.getItem('rattle-guard-play-trail-4')"):
        notes.append("a room has no ghost")
    page.get_by_role("button", name="Back to the start").click()
    return notes


def make_a_room(page, shot, errors: list[str]) -> list[str]:
    """Builds a room by hand, sends its link to a new page, and wins it there."""
    notes = []
    page.get_by_role("button", name="Make your own room").first.click()
    status, link, checks = page.locator(".game-rest .play-says"), page.locator(".maker-link"), page.locator(".maker-checks")
    step = lambda n: page.click(f'[data-step="{n}"]')  # noqa: E731
    if "can be won" not in status.inner_text():
        notes.append("the first room doesn't work")
    for n in range(page.locator(".maker-idea").count()):
        page.locator(".maker-idea").nth(n).click()
        if "can be won" not in status.inner_text() or not page.locator('.maker-fate[data-state="won"]').count():
            notes.append(f"idea {n + 1} doesn't work")
    page.locator(".maker-idea").first.click()
    canvas = page.locator(".game-canvas")

    def tile(x: int, y: int) -> None:
        box = canvas.bounding_box()
        canvas.click(position={"x": (x + 0.5) * box["width"] / 16, "y": (y + 0.5) * box["height"] / 13})

    step(2)
    page.get_by_role("button", name="Shuffle the room").click()
    if "can be won" not in status.inner_text():
        notes.append("a shuffled room doesn't work")
    page.get_by_role("button", name="Undo").click()
    page.click('[data-tool="T"]')
    for x, y in ((8, 9), (8, 0), (7, 2)):
        tile(x, y)
    if "can be won" not in status.inner_text():
        notes.append("the fox, the wall or the golem can be painted over")
    for x, y in ((7, 9), (9, 9), (8, 8), (7, 8)):
        tile(x, y)
    if "can't reach" not in checks.inner_text() or link.is_visible():
        notes.append("a room without a way gets a link")
    for _ in range(4):
        page.get_by_role("button", name="Undo").click()
    if "can be won" not in status.inner_text():
        notes.append("undo doesn't bring the room back")
    page.click('[data-tool="@"]')
    tile(9, 9)
    step(1)
    page.fill("#maker-contract", "pub fn half(n: u8) -> u8\n    ensures { result ≡ n / 2 }")
    if "never open" not in checks.inner_text():
        notes.append("a contract without a hole gets a link")
    page.fill("#maker-contract", "pub fn half(n: u8) -> u8\n    ensures { result")
    page.click('.maker-signs button:has-text("≤")')
    page.keyboard.type("n }")
    page.locator(".maker-drop").nth(3).click()
    for n, value in enumerate(("4", "10", "1")):
        page.fill(f"#maker-value-{n}", value)
    fates = page.locator(".maker-fate").all_inner_texts()
    if fates != ["the right answer", "refused", "wrong, and it gets in"]:
        notes.append(f"it says {fates}")
    step(3)
    page.fill("#maker-title", '<img src=x onerror="alert(1)">')
    if "can be won" not in status.inner_text():
        return [*notes, f"it says {status.inner_text()} {checks.inner_text()}"]
    shot("maker")
    address = link.input_value()
    other = page.context.new_page()
    other.on("pageerror", lambda e: errors.append(str(e)))
    other.on("dialog", lambda d: (errors.append("a room ran a script"), d.dismiss()))
    other.goto(address)
    other.wait_for_timeout(400)
    if "<img" not in other.locator(".play-title").inner_text():
        notes.append("the name of the room isn't there as text")
    other.click(".game-side .btn-primary")
    other.wait_for_timeout(1300)
    notes += other.evaluate(BOT, [-1, False])
    if "You got in" not in other.locator(".play-title").inner_text():
        notes.append("nothing says that the room is won")
    other.goto(address[:-7])
    other.reload()
    if "holds no room" not in other.locator(".play-says").first.inner_text():
        notes.append("a link that was cut off says nothing")
    other.close()
    return notes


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
    p.add_argument("--times", action="store_true", help="only say how long a straight run through each room takes")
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
            if args.times:
                print([page.evaluate(BOT, [i, True]) for i in range(13)])
                break
            page.click(".game-side .btn-primary")
            page.wait_for_timeout(1500)
            for i in range(13):
                if args.shots:
                    page.evaluate("async (i) => { const { game } = await import('./play.js'); game.start(i); }", i)
                    page.wait_for_timeout(1300)
                    shot(f"room{i + 1}")
                for note in page.evaluate(BOT, [i, False]):
                    bad += 1
                    print(f"FAIL {name}, room {i + 1}: {note}")
            shot("end")
            said = f"{name}: {page.locator('.play-title').inner_text()} {page.locator('.play-goal').first.inner_text()}"
            for note in speedrun(page, shot):
                bad += 1
                print(f"FAIL {name}, speedrun: {note}")
            for note in make_a_room(page, shot, errors):
                bad += 1
                print(f"FAIL {name}, making a room: {note}")
            if page.evaluate("document.documentElement.scrollWidth > innerWidth"):
                errors.append("the page is wider than the screen")
            for text in errors:
                bad += 1
                print(f"FAIL {name}: {text}")
            print(said)
        browser.close()
    server.shutdown()
    sys.exit(bad > 0)


if __name__ == "__main__":
    main()
