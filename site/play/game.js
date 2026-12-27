// "Fool the proof": a fox brings answers to a golem that takes every contract
// at its word. What passes is decided by the engine that reads real projects.
import { COLORS as C, FOX, SPRITES, draw, plate, widthOf, write } from "./art.js";
import { atTheGate, callText, tryAnswer, tryContract } from "./judge.js";
import { LEVELS } from "./levels.js";
import { HIGH, ROOMS, WIDE, isSolid } from "./rooms.js";
import { play } from "./sound.js";

export const WIDTH = 256;
export const HEIGHT = 208;
const FLOOR = HIGH * 16;
const HEARTS = 4;
const calm = globalThis.matchMedia?.("(prefers-reduced-motion: reduce)");

// Each place has its own light and colors: floor, floor's lines, wall, wall's top, wall's lines, and the dark.
const THEMES = {
  garden: { floor: "#2f5d50", dot: "#3b7461", line: "#27503f", wall: "#24413c", top: "#4f8f74", edge: "#16292b", night: "8,20,32", water: ["#1f5a78", "#3b8db0"] },
  archive: { floor: "#6a4636", dot: "#7b5440", line: "#573729", wall: "#3a2529", top: "#8d5b3f", edge: "#201519", night: "20,10,18", water: ["#30304f", "#4d4d78"] },
  foundry: { floor: "#4a3b45", dot: "#574753", line: "#3b2f39", wall: "#2c2230", top: "#8a4a3a", edge: "#171019", night: "24,6,8", water: ["#c0451f", "#ffab40"] },
  vault: { floor: "#36476e", dot: "#445884", line: "#2c3a5c", wall: "#222c4c", top: "#7f95c4", edge: "#121831", night: "6,8,28", water: ["#1f5a78", "#3b8db0"] },
};

const noise = (x, y, n = 0) => {
  const v = Math.sin(x * 127.1 + y * 311.7 + n * 74.7) * 43758.5453;
  return v - Math.floor(v);
};
const near = (a, b, far) => Math.hypot(a.x - b.x, a.y - b.y) < far;

// What the golem says, broken between words. There is room for two lines.
export function linesOf(text) {
  const lines = [""];
  for (const word of text.split(" ")) {
    const longer = lines.at(-1) ? `${lines.at(-1)} ${word}` : word;
    if (widthOf(longer) > 204) lines.push(word);
    else lines[lines.length - 1] = longer;
  }
  return lines;
}

function layer(width, height) {
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  return canvas;
}

function paintRoom(room) {
  const theme = THEMES[room.theme];
  const canvas = layer(WIDTH, FLOOR);
  const ctx = canvas.getContext("2d");
  const box = (color, x, y, w, h) => { ctx.fillStyle = color; ctx.fillRect(x, y, w, h); };
  const at = (x, y) => room.map[y]?.[x] ?? "#";
  for (let y = 0; y < HIGH; y += 1) {
    for (let x = 0; x < WIDE; x += 1) {
      const [px, py] = [x * 16, y * 16];
      const kind = at(x, y);
      box(theme.floor, px, py, 16, 16);
      if (room.theme === "archive") {
        // Boards, each with its own end.
        for (let i = 0; i < 4; i += 1) {
          box(theme.line, px, py + i * 4 + 3, 16, 1);
          if (noise(x, y, i) > 0.6) box(theme.line, px + Math.floor(noise(y, x, i) * 15), py + i * 4, 1, 3);
        }
      } else if (room.theme === "garden") {
        for (let i = 0; i < 5; i += 1) {
          const [gx, gy] = [Math.floor(noise(x, y, i) * 14), Math.floor(noise(y, x, i + 9) * 13)];
          box(i % 2 ? theme.dot : theme.line, px + gx, py + gy, 1, 2);
          box(i % 2 ? theme.dot : theme.line, px + gx + 2, py + gy + 1, 1, 1);
        }
        if (kind === "." && noise(x, y, 40) > 0.9) {
          box(noise(x, y, 41) > 0.5 ? "#f4d9e0" : "#ffd34d", px + 6, py + 6, 3, 3);
          box(C.Y, px + 7, py + 7, 1, 1);
        }
      } else {
        box(theme.line, px, py + 15, 16, 1);
        box(theme.line, px + (y % 2 && room.theme === "foundry" ? 7 : 15), py, 1, 16);
        box(theme.dot, px, py, 15, 1);
        if (noise(x, y) > 0.8) box(theme.line, px + 4, py + 6, 5, 1);
      }
      if (kind === "~") {
        box(theme.water[0], px, py, 16, 16);
        if (at(x, y - 1) !== "~") box(theme.edge, px, py, 16, 3);
      }
      if (kind === "^") {
        box(theme.line, px + 1, py + 1, 14, 14);
        for (const [sx, sy] of [[3, 4], [10, 4], [3, 11], [10, 11]]) box(theme.edge, px + sx, py + sy, 3, 2);
      }
      if (kind === "#") {
        const front = at(x, y + 1) !== "#" && y < HIGH - 1;
        box(front ? theme.wall : theme.edge, px, py, 16, 16);
        if (front && room.theme === "archive") {
          // Shelves.
          box("#1b1116", px, py + 2, 16, 13);
          let bx = px + 1;
          for (let i = 0; bx < px + 14; i += 1) {
            const w = 2 + Math.floor(noise(x, i, 3) * 2);
            const h = 8 + Math.floor(noise(x, i, 7) * 4);
            box(["#a92c4c", "#1d7fc4", "#d9962b", "#23925d", "#c9c4d4", "#7b5440"][Math.floor(noise(x, i, 5) * 6)], bx, py + 14 - h, w, h);
            bx += w + (noise(i, x, 8) > 0.8 ? 2 : 0);
          }
          box(theme.top, px, py + 14, 16, 2);
          box(theme.top, px, py, 16, 2);
        } else if (front) {
          for (let i = 0; i < 3; i += 1) {
            box(theme.edge, px, py + i * 5 + 4, 16, 1);
            box(theme.edge, px + ((i + x) % 2 ? 4 : 11), py + i * 5, 1, 4);
          }
          if (room.theme === "garden") for (let i = 0; i < 6; i += 1) box(i % 2 ? theme.top : "#2f6b52", px + Math.floor(noise(x, i) * 14), py + Math.floor(noise(i, x) * 8), 2, 3);
        } else {
          box(theme.wall, px + 1, py + 1, 14, 14);
          if (noise(x, y, 2) > 0.5) box(theme.edge, px + 4, py + 6, 8, 1);
        }
        if (y === HIGH - 1) box(theme.top, px, py, 16, 2);
        if (x === 0 && at(1, y) !== "#") box(theme.top, px + 14, py, 2, 16);
        if (x === WIDE - 1 && at(WIDE - 2, y) !== "#") box(theme.top, px, py, 2, 16);
      } else if (at(x, y - 1) === "#") {
        ctx.fillStyle = "rgba(0,0,0,.28)";
        ctx.fillRect(px, py, 16, 5);
      }
    }
  }
  return canvas;
}

export class Game {
  // `tell` gets what changed: { room }, { says, state }, { held }, { won } or { end }.
  constructor(canvas, tell) {
    this.canvas = canvas;
    canvas.width = WIDTH;
    canvas.height = HEIGHT;
    this.ctx = canvas.getContext("2d");
    this.dark = layer(WIDTH, FLOOR);
    this.tell = tell;
    this.keys = new Set();
    this.time = 0;
    this.shake = 0;
    this.bits = [];
    this.mode = "title";
    this.iris = 1;
    this.backdrops = new Map();
    this.enter(0, true);
  }

  // `which` is a number, or a room that a player made.
  enter(which, quiet = false) {
    this.own = typeof which === "object" ? which : null;
    const index = this.own ? 0 : which;
    this.index = index;
    this.level = this.own?.level ?? LEVELS[index];
    this.room = this.own?.room ?? ROOMS[index];
    const things = { crystals: [], coins: [], beasts: [], eyes: [] };
    this.room.map.forEach((row, y) => [...row].forEach((c, x) => {
      const spot = { x: x * 16 + 8, y: y * 16 + 8 };
      if (c === "@") this.fox = { x: x * 16 + 8, y: y * 16 + 8, face: "up", flip: false, step: 0, safe: 1, dash: 0, rest: 0, swing: 0, hold: null, push: { x: 0, y: 0 } };
      if (/[A-D]/.test(c)) {
        const n = c.charCodeAt(0) - 65;
        things.crystals.push({ ...spot, n, value: (this.room.values ?? this.room.tablets)[n], isHere: true, isTablet: !this.room.values });
      }
      if (c === "o") things.coins.push({ ...spot, isHere: true });
      if (c === "b" || c === "v") things.beasts.push({ ...spot, kind: c, way: 1, stun: 0 });
      if (c === "s") things.beasts.push({ ...spot, kind: "s", stun: 1.5, home: spot });
      if (c === "e") things.eyes.push({ ...spot, wait: 2 + things.eyes.length });
    }));
    things.crystals.sort((a, b) => a.n - b.n);
    Object.assign(this, things, { hearts: HEARTS, shots: [], walkers: [], path: null, goal: null, isOpen: false, stamp: 0, wait: 0, floats: [], bits: [], hinted: false, stone: { lean: 0, sad: index >= 7 && index <= 9 } });
    if (this.own) this.backdrop = paintRoom(this.room);
    else {
      if (!this.backdrops.has(index)) this.backdrops.set(index, paintRoom(this.room));
      this.backdrop = this.backdrops.get(index);
    }
    this.iris = 0;
    if (!quiet) {
      this.mode = "walk";
      this.speak(this.room.says);
      this.tell({ room: index, own: this.own });
    }
  }

  // Shows a room to somebody who is making it. `spot` is the tile to mark.
  edit(own, spot) {
    this.enter(own, true);
    Object.assign(this, { mode: "edit", iris: 1, words: { lines: linesOf(own.room.says), shown: Infinity, all: 0 }, spot });
  }

  speak(text) {
    this.words = { lines: linesOf(text), shown: 0, all: text.length };
  }

  start(index) {
    play("door");
    this.enter(index);
  }

  blockedAt(x, y) {
    const c = this.room.map[Math.floor(y / 16)]?.[Math.floor(x / 16)] ?? "#";
    if (c === "#" && this.isOpen && y < 16 && x > 112 && x < 144) return false;
    if (c === "G" && this.isOpen) return false;
    return isSolid(c);
  }

  isFree(x, y, w = 4, up = 3, down = 5) {
    return ![[x - w, y - up], [x + w, y - up], [x - w, y + down], [x + w, y + down]].some(([a, b]) => this.blockedAt(a, b));
  }

  move(thing, dx, dy) {
    if (this.isFree(thing.x + dx, thing.y)) thing.x += dx;
    if (this.isFree(thing.x, thing.y + dy)) thing.y += dy;
  }

  // The way to a tile, for a tap or a click.
  route(from, goal) {
    // Around the spikes, unless there is no other way.
    return this.routeOver(from, goal, "^") ?? this.routeOver(from, goal, "");
  }

  routeOver(from, goal, avoid) {
    const id = (x, y) => y * WIDE + x;
    const [sx, sy] = [Math.floor(from.x / 16), Math.floor(from.y / 16)];
    const came = new Map([[id(sx, sy), null]]);
    const queue = [[sx, sy]];
    const isThere = (x, y) => (goal.beside ? Math.hypot(x * 16 + 8 - goal.x, y * 16 + 8 - goal.y) < goal.beside : x === Math.floor(goal.x / 16) && y === Math.floor(goal.y / 16));
    while (queue.length) {
      const [x, y] = queue.shift();
      if (isThere(x, y)) {
        const path = [];
        for (let at = id(x, y); at !== null; at = came.get(at)) path.unshift({ x: (at % WIDE) * 16 + 8, y: Math.floor(at / WIDE) * 16 + 8 });
        return path.slice(1);
      }
      for (const [dx, dy] of [[0, -1], [0, 1], [-1, 0], [1, 0]]) {
        const [nx, ny] = [x + dx, y + dy];
        if (nx < 0 || ny < 0 || nx >= WIDE || ny >= HIGH || came.has(id(nx, ny)) || (avoid && this.room.map[ny][nx] === avoid) || this.blockedAt(nx * 16 + 8, ny * 16 + 8)) continue;
        came.set(id(nx, ny), id(x, y));
        queue.push([nx, ny]);
      }
    }
    return null;
  }

  // Go to a spot, and use what is there.
  tap(x, y) {
    if (this.mode !== "walk") return;
    const spot = { x, y };
    const beast = this.beasts.find((b) => near(b, spot, 14));
    if (beast && near(beast, this.fox, 30)) return this.use();
    const crystal = this.crystals.find((c) => c.isHere && near(c, { x, y: y + 4 }, 16));
    const isTable = x > 104 && x < 152 && y > 12 && y < 66;
    const goal = crystal ? { ...crystal, beside: 17 } : isTable && !this.isOpen ? { x: 128, y: 56, beside: 20 } : isTable ? { x: 120, y: 8 } : spot;
    this.path = this.route(this.fox, goal);
    this.goal = this.path && (crystal || (isTable && !this.isOpen)) ? goal : null;
  }

  reach() {
    const fox = this.fox;
    const crystal = this.crystals.filter((c) => c.isHere && near(c, fox, 21)).sort((a, b) => Math.hypot(a.x - fox.x, a.y - fox.y) - Math.hypot(b.x - fox.x, b.y - fox.y))[0];
    if (fox.hold && fox.x > 100 && fox.x < 156 && fox.y < 78) return { table: true, x: 128, y: 48 };
    return crystal ?? null;
  }

  use() {
    if (this.mode !== "walk") return;
    const fox = this.fox;
    const thing = this.isOpen ? null : this.reach();
    if (thing?.table) return this.give();
    if (thing) {
      if (fox.hold?.from) fox.hold.from.isHere = true;
      thing.isHere = false;
      fox.hold = { value: thing.value, n: thing.n, isTablet: thing.isTablet, from: thing };
      play("pick");
      this.puff(thing.x, thing.y, 6, C.w);
      this.tell({ held: fox.hold });
      return;
    }
    if (fox.swing > 0) return;
    fox.swing = 0.24;
    play("swing");
    const reach = { x: fox.x + (fox.face === "side" ? (fox.flip ? -12 : 12) : 0), y: fox.y + (fox.face === "up" ? -12 : fox.face === "down" ? 12 : 0) };
    for (const beast of this.beasts) {
      if (beast.stun > 0 || !(near(beast, reach, 17) || near(beast, fox, 15))) continue;
      beast.stun = 5;
      this.shake = 2;
      this.puff(beast.x, beast.y, 10, C.y);
      play("pop");
    }
    this.shots = this.shots.filter((s) => !near(s, fox, 24) || (this.puff(s.x, s.y, 5, C.o), false));
  }

  dash() {
    const fox = this.fox;
    if (this.mode !== "walk" || fox.rest > 0) return;
    fox.dash = 0.16;
    fox.rest = 0.55;
    fox.safe = Math.max(fox.safe, 0.25);
    play("dash");
  }

  // An answer or a contract that the player wrote.
  make(value) {
    if (this.mode !== "walk" || this.isOpen) return false;
    if (this.fox.hold?.from) this.fox.hold.from.isHere = true;
    this.fox.hold = { value, n: 1, isTablet: this.level.kind === "fix", from: null };
    play("pick");
    this.puff(this.fox.x, this.fox.y - 14, 12, C.y);
    this.tell({ held: this.fox.hold });
    return true;
  }

  give() {
    this.path = null;
    this.goal = null;
    this.given = this.fox.hold;
    this.fox.hold = null;
    this.fox.face = "up";
    this.mode = "think";
    this.wait = 1.1;
    play("think");
    this.speak("HMM.");
    this.tell({ held: null, says: "Verbatim reads the contract…", state: "idle" });
  }

  giveBack() {
    if (this.given?.from) this.given.from.isHere = true;
    this.given = null;
    this.mode = "walk";
  }

  answer() {
    const { level, given } = this;
    if (level.kind === "fix") return this.openGate();
    const { state, says } = tryAnswer(level, given.value);
    this.tell({ says, state, tried: state !== "idle" });
    if (state === "won") return this.win();
    if (state === "no") {
      play("no");
      this.shake = 7;
      this.stone.lean = 0.4;
      this.speak(["NO. THAT IS NOT WHAT IT SAYS HERE.", "I READ IT TWICE. NO.", "NOT PROVED. NEXT."][this.index % 3]);
      this.fox.push = { x: 0, y: 150 };
      this.float("NO", 128, 30, C.r);
    } else {
      play("true");
      this.speak(this.index < 7 ? "THAT IS SIMPLY RIGHT. EVEN I CAN SEE THAT. WHERE IS THE TRICK?" : "THAT IS RIGHT. I WISH THEY WERE ALL LIKE THIS.");
      this.float("RIGHT", 128, 30, C.c);
    }
    return this.giveBack();
  }

  win() {
    this.mode = "stamp";
    this.wait = 0.9;
    this.stamp = 0.001;
    this.given = null;
  }

  opened() {
    this.mode = "walk";
    this.isOpen = true;
    this.speak(this.room.proved);
    const { coins } = this;
    this.tell({ won: this.index, coins: coins.every((c) => !c.isHere), hinted: this.hinted });
  }

  // Answers come to the door, one after the other, and the contract decides.
  contract(clause) {
    return clause.startsWith("pub fn") ? clause : this.level.start.replace(/ensures \{[^]*\}/, () => `ensures { ${clause} }`);
  }

  openGate() {
    const text = this.contract(this.given.value);
    this.verdict = tryContract(this.level, text);
    if (this.verdict.state === "idle") {
      this.tell({ ...this.verdict });
      this.speak("I CAN'T READ THIS.");
      return this.giveBack();
    }
    this.speak("DOORS OPEN. LET THEM COME.");
    this.leaks = [];
    this.walkers = this.room.wave.map(([call, value], i) => ({ ...atTheGate(this.level, text, call, value), value, x: 136, y: 160, wait: i * 1.05, done: false }));
    this.fox.x = 92;
    this.fox.face = "side";
    this.fox.flip = false;
    this.mode = "wave";
  }

  wave(dt) {
    for (const w of this.walkers) {
      if (w.done) {
        if (w.fly) {
          w.x += w.fly * dt;
          w.y -= 40 * dt;
          w.fade = (w.fade ?? 1) - dt * 1.6;
        }
        continue;
      }
      w.wait -= dt;
      if (w.wait > 0) continue;
      if (w.y === 160) this.puff(w.x, w.y, 6, C.W);
      w.y -= 62 * dt;
      if (w.y > 62) continue;
      w.done = true;
      if (w.passes === w.isRight) {
        play(w.passes ? "coin" : "pop");
        this.float(w.passes ? "IN" : "OUT", 136, 34, w.passes ? C.e : C.c);
      } else {
        this.leaks.push(w);
        play("no");
        this.shake = 5;
        this.float(w.passes ? "OOPS" : "WAIT", 136, 34, C.r);
      }
      if (w.passes) w.fade = 0;
      else {
        w.fly = noise(w.wait, w.y) > 0.5 ? 90 : -90;
        this.puff(w.x, w.y, 8, C.w);
      }
    }
    if (this.walkers.some((w) => !w.done || (w.fade > 0))) return;
    this.walkers = [];
    const [leak] = this.leaks;
    if (!leak && this.verdict.state === "won") {
      this.tell({ ...this.verdict, tried: true });
      return this.win();
    }
    const says = leak ? (leak.passes ? `${leak.text} is wrong, and it got in.` : `${leak.text} is right, and it was sent away.`) : this.verdict.says;
    this.tell({ says, state: "no", tried: true });
    this.speak(leak?.passes === false ? "I SENT AWAY A GOOD ONE. ANOTHER CONTRACT, PLEASE." : "SOMETHING GOT PAST ME. ANOTHER CONTRACT, PLEASE.");
    this.giveBack();
  }

  hurt(from) {
    const fox = this.fox;
    if (fox.safe > 0 || this.mode !== "walk") return;
    fox.safe = 1.2;
    this.hearts -= 1;
    this.shake = 5;
    play("hurt");
    const far = Math.hypot(fox.x - from.x, fox.y - from.y) || 1;
    fox.push = { x: (fox.x - from.x) / far * 170, y: (fox.y - from.y) / far * 170 };
    this.path = null;
    this.goal = null;
    if (this.hearts > 0) return;
    // Back to the start of the room, with the coins that were found.
    const [found, { hinted, isOpen }] = [this.coins, this];
    this.enter(this.own ?? this.index);
    this.coins = found;
    this.hinted = hinted;
    this.isOpen = isOpen;
    this.speak("YOU FELL OVER, FOX. TAKE YOUR TIME. I AM MADE OF STONE.");
  }

  puff(x, y, count, color) {
    for (let i = 0; i < (calm?.matches ? 3 : count); i += 1) {
      const [turn, fast] = [Math.random() * 6.3, 15 + Math.random() * 50];
      this.bits.push({ x, y, dx: Math.cos(turn) * fast, dy: Math.sin(turn) * fast - 20, left: 0.3 + Math.random() * 0.4, color });
    }
  }

  float(text, x, y, color) {
    this.floats.push({ text, x, y, color, left: 1.3 });
  }

  update(dt) {
    this.time += dt;
    this.iris = Math.min(1, this.iris + dt * (calm?.matches ? 9 : 1.9));
    this.shake = Math.max(0, this.shake - dt * 22);
    this.stone.lean = Math.max(0, this.stone.lean - dt);
    this.bits = this.bits.filter((b) => (b.left -= dt) > 0);
    for (const b of this.bits) {
      b.x += b.dx * dt;
      b.y += b.dy * dt;
      b.dy += 120 * dt;
    }
    this.floats = this.floats.filter((f) => (f.left -= dt) > 0);
    for (const f of this.floats) f.y -= 10 * dt;
    if (this.words) this.words.shown = Math.min(this.words.all, this.words.shown + dt * 42);
    if (["title", "end", "edit"].includes(this.mode)) return;
    if (this.mode === "think" && (this.wait -= dt) <= 0) this.answer();
    else if (this.mode === "stamp") {
      const before = this.wait;
      this.wait -= dt;
      this.stamp = Math.min(1, this.stamp + dt * 5);
      if (before > 0.7 && this.wait <= 0.7) {
        this.shake = 9;
        play("won");
        this.puff(128, 60, 34, C.y);
        this.puff(128, 60, 20, C.e);
      }
      if (this.wait <= -0.6) this.opened();
    } else if (this.mode === "wave") this.wave(dt);
    this.walk(dt);
    this.others(dt);
  }

  walk(dt) {
    const { fox, keys } = this;
    for (const key of ["safe", "rest", "swing", "dash"]) fox[key] = Math.max(0, fox[key] - dt);
    let dx = (keys.has("right") ? 1 : 0) - (keys.has("left") ? 1 : 0);
    let dy = (keys.has("down") ? 1 : 0) - (keys.has("up") ? 1 : 0);
    if (dx || dy) {
      this.path = null;
      this.goal = null;
    } else if (this.path?.length) {
      const next = this.path[0];
      const far = Math.hypot(next.x - fox.x, next.y - fox.y);
      if (far < 2) {
        this.path.shift();
        if (!this.path.length && this.goal) {
          this.goal = null;
          this.path = null;
          this.use();
          return;
        }
      } else [dx, dy] = [(next.x - fox.x) / far, (next.y - fox.y) / far];
    }
    if (this.mode !== "walk") [dx, dy] = [0, 0];
    const long = Math.hypot(dx, dy);
    if (long) {
      if (Math.abs(dx) > Math.abs(dy) * 0.9) [fox.face, fox.flip] = ["side", dx < 0];
      else fox.face = dy < 0 ? "up" : "down";
      const before = Math.floor(fox.step);
      fox.step = (fox.step + dt * 9) % 4;
      if (Math.floor(fox.step) !== before && fox.step % 2 < 1) this.bits.push({ x: fox.x, y: fox.y + 6, dx: -dx * 10, dy: -8, left: 0.25, color: THEMES[this.room.theme].dot });
      const fast = (fox.dash > 0 ? 235 : fox.hold ? 72 : 82) * dt;
      this.move(fox, dx / long * fast, dy / long * fast);
    } else {
      fox.step = 0;
      if (fox.dash > 0) this.move(fox, fox.face === "side" ? (fox.flip ? -235 : 235) * dt : 0, fox.face === "up" ? -235 * dt : fox.face === "down" ? 235 * dt : 0);
    }
    if (fox.dash > 0) this.bits.push({ x: fox.x, y: fox.y, dx: 0, dy: -20, left: 0.2, color: C.o });
    if (fox.push.x || fox.push.y) {
      this.move(fox, fox.push.x * dt, fox.push.y * dt);
      const slow = Math.max(0, 1 - dt * 9);
      fox.push = Math.hypot(fox.push.x, fox.push.y) < 8 ? { x: 0, y: 0 } : { x: fox.push.x * slow, y: fox.push.y * slow };
    }
    for (const coin of this.coins) {
      if (!coin.isHere || !near(coin, fox, 12)) continue;
      coin.isHere = false;
      play("coin");
      this.puff(coin.x, coin.y, 8, C.y);
      this.tell({ coin: this.coins.filter((c) => !c.isHere).length, isAll: this.coins.every((c) => !c.isHere), isOpen: this.isOpen });
    }
    if (this.isOpen && this.mode === "walk" && fox.y < 14) this.tell({ leave: true });
  }

  others(dt) {
    const { fox } = this;
    for (const b of this.beasts) {
      b.stun = Math.max(0, b.stun - dt);
      if (b.stun > 0) continue;
      if (b.kind === "s") {
        const far = Math.hypot(fox.x - b.x, fox.y - b.y) || 1;
        const wave = Math.sin(this.time * 5) * 22;
        const [dx, dy] = [(fox.x - b.x) / far, (fox.y - b.y) / far];
        if (far < 96 && this.mode === "walk") {
          b.x += (dx * 32 - dy * wave) * dt;
          b.y += (dy * 32 + dx * wave) * dt;
        } else {
          b.x += (b.home.x - b.x) * dt + Math.sin(this.time * 2) * 6 * dt;
          b.y += (b.home.y - b.y) * dt + Math.cos(this.time * 3) * 6 * dt;
        }
      } else {
        const step = b.way * 36 * dt;
        const [nx, ny] = b.kind === "b" ? [b.x + step, b.y] : [b.x, b.y + step];
        const edge = 7 * b.way;
        const c = this.room.map[Math.floor((ny + (b.kind === "v" ? edge : 0)) / 16)]?.[Math.floor((nx + (b.kind === "b" ? edge : 0)) / 16)] ?? "#";
        if (isSolid(c) || c === "^") b.way *= -1;
        else [b.x, b.y] = [nx, ny];
      }
      if (near(b, { x: fox.x, y: fox.y }, 11)) this.hurt(b);
    }
    for (const eye of this.eyes) {
      if (this.mode !== "walk" || this.isOpen) continue;
      eye.wait -= dt;
      if (eye.wait > 0) continue;
      eye.wait = 2.8;
      const far = Math.hypot(fox.x - eye.x, fox.y - eye.y) || 1;
      this.shots.push({ x: eye.x, y: eye.y, dx: (fox.x - eye.x) / far * 58, dy: (fox.y - eye.y) / far * 58, left: 4, young: 0.35 });
      play("shoot");
    }
    this.shots = this.shots.filter((s) => {
      s.x += s.dx * dt;
      s.y += s.dy * dt;
      s.left -= dt;
      s.young -= dt;
      if (near(s, fox, 9)) this.hurt(s);
      return s.left > 0 && (s.young > 0 || !"#TGM".includes(this.room.map[Math.floor(s.y / 16)]?.[Math.floor(s.x / 16)] ?? "#"));
    });
    if (this.spikesUp() && "^" === this.room.map[Math.floor((fox.y + 3) / 16)]?.[Math.floor(fox.x / 16)]) this.hurt({ x: fox.x, y: fox.y - 1 });
  }

  spikesUp() {
    return this.time % 2.6 > 1.5;
  }

  // Everything below only draws.
  paint() {
    const { ctx } = this;
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.imageSmoothingEnabled = false;
    ctx.fillStyle = C.k;
    ctx.fillRect(0, 0, WIDTH, HEIGHT);
    if (this.mode === "title") return this.paintTitle();
    if (this.mode === "end") return this.paintEnd();
    const shake = calm?.matches ? 0 : this.shake;
    ctx.save();
    ctx.beginPath();
    ctx.rect(0, 0, WIDTH, FLOOR);
    ctx.clip();
    ctx.translate(Math.round((Math.random() - 0.5) * shake), Math.round((Math.random() - 0.5) * shake));
    ctx.drawImage(this.backdrop, 0, 0);
    this.paintGround();
    this.paintThings();
    if (this.mode === "edit") this.paintTiles();
    else {
      this.paintLight();
      this.paintOver();
    }
    ctx.restore();
    this.paintWords();
    this.paintIris();
  }

  // The tiles of a room that is being made, with a letter on each stand.
  paintTiles() {
    const { ctx, spot } = this;
    ctx.fillStyle = "rgba(255,255,255,.13)";
    for (let x = 1; x < WIDE; x += 1) ctx.fillRect(x * 16, 0, 1, FLOOR);
    for (let y = 1; y < HIGH; y += 1) ctx.fillRect(0, y * 16, WIDTH, 1);
    for (const c of this.crystals) plate(ctx, "ABCD"[c.n], c.x, c.y + 1);
    if (!spot) return;
    ctx.strokeStyle = C.y;
    ctx.strokeRect(spot.x * 16 + 0.5, spot.y * 16 + 0.5, 15, 15);
  }

  paintGround() {
    const { ctx, room } = this;
    const theme = THEMES[room.theme];
    const isUp = this.spikesUp();
    const isSoon = !isUp && this.time % 2.6 > 1.15;
    room.map.forEach((row, y) => [...row].forEach((c, x) => {
      const [px, py] = [x * 16, y * 16];
      if (c === "~") {
        ctx.fillStyle = theme.water[1];
        for (let i = 0; i < 2; i += 1) {
          const at = (noise(x, y, i) * 16 + this.time * 5) % 13;
          ctx.fillRect(px + Math.floor(at), py + 5 + i * 6, 3, 1);
        }
      }
      if (c !== "^" || !(isUp || isSoon)) return;
      for (const [sx, sy] of [[4, 5], [11, 5], [4, 12], [11, 12]]) {
        const high = isUp ? 6 : 2;
        ctx.fillStyle = C.k;
        ctx.fillRect(px + sx - 2, py + sy - high, 4, high + 1);
        ctx.fillStyle = C.W;
        ctx.fillRect(px + sx - 1, py + sy - high + 1, 2, high);
        ctx.fillStyle = C.w;
        ctx.fillRect(px + sx - 1, py + sy - high + 1, 1, high);
      }
    }));
    // The door, behind the golem.
    ctx.fillStyle = C.k;
    ctx.fillRect(110, 0, 36, 17);
    ctx.fillStyle = theme.top;
    ctx.fillRect(110, 0, 2, 17);
    ctx.fillRect(144, 0, 2, 17);
    ctx.fillRect(110, 0, 36, 2);
    if (this.isOpen) {
      ctx.fillStyle = C.y;
      ctx.fillRect(114, 4, 28, 12);
      ctx.fillStyle = "#fff3c4";
      ctx.fillRect(118, 7, 20, 9);
    } else {
      ctx.fillStyle = C.m;
      ctx.fillRect(113, 3, 14, 13);
      ctx.fillRect(129, 3, 14, 13);
      ctx.fillStyle = C.M;
      for (const x of [117, 122, 133, 138]) ctx.fillRect(x, 3, 1, 13);
    }
  }

  shadow(x, y, w) {
    const { ctx } = this;
    ctx.fillStyle = "rgba(0,0,0,.3)";
    ctx.fillRect(Math.round(x - w / 2), Math.round(y), w, 3);
    ctx.fillRect(Math.round(x - w / 2 + 2), Math.round(y) - 1, w - 4, 5);
  }

  golem(x, y, { looks = this.fox, isBusy = false, isSad = false } = {}) {
    const { ctx } = this;
    const breath = Math.sin(this.time * 2) > 0.3 ? 1 : 0;
    this.shadow(x, y + 28, 30);
    draw(ctx, SPRITES.golem, x - 16, y + breath);
    // Two lights for eyes, that look at the fox. It blinks now and then.
    const far = Math.hypot(looks.x - x, looks.y - y) || 1;
    const [ex, ey] = [Math.round((looks.x - x) / far * 2), Math.round((looks.y - y) / far)];
    const color = isBusy ? C.y : isSad ? C.b : C.c;
    ctx.fillStyle = color;
    const blink = this.time % 4.3 < 0.12;
    const scan = isBusy ? Math.round(Math.sin(this.time * 14) * 2) : ex;
    for (const side of [-5, 3]) ctx.fillRect(x + side + scan, y + breath + 7 + (isBusy ? 0 : ey) + (blink ? 1 : 0), 2, blink ? 1 : isSad ? 1 : 2);
  }

  paintThings() {
    const { ctx, fox, room } = this;
    const list = [];
    const add = (y, paint) => list.push([y, paint]);
    room.map.forEach((row, y) => [...row].forEach((c, x) => {
      if (c === "T") {
        const rows = SPRITES[room.theme];
        add(y * 16 + 14, () => {
          this.shadow(x * 16 + 8, y * 16 + 13, 14);
          draw(ctx, rows, x * 16 + 8 - rows[0].length / 2, y * 16 + 15 - rows.length);
        });
      }
    }));
    const aside = this.isOpen ? 30 : 0;
    add(this.isOpen ? 47 : 44, () => this.golem(128 + aside + (this.stone.lean > 0 ? Math.round(Math.sin(this.stone.lean * 50) * 2) : 0), 15, { isBusy: this.mode === "think" || this.mode === "stamp", isSad: this.stone.sad }));
    add(62, () => {
      // The table, with what lies on it.
      ctx.fillStyle = C.k;
      ctx.fillRect(110, 49, 36, 13);
      ctx.fillStyle = C.W;
      ctx.fillRect(111, 50, 34, 6);
      ctx.fillStyle = C.g;
      ctx.fillRect(111, 56, 34, 5);
      ctx.fillStyle = C.G;
      ctx.fillRect(116, 57, 24, 3);
      if (this.given) this.item(this.given, 128, 46);
    });
    for (const c of this.crystals) {
      add(c.y + 7, () => {
        // A small stand.
        ctx.fillStyle = C.k;
        ctx.fillRect(c.x - 7, c.y, 14, 9);
        ctx.fillStyle = C.g;
        ctx.fillRect(c.x - 6, c.y + 1, 12, 3);
        ctx.fillStyle = C.G;
        ctx.fillRect(c.x - 5, c.y + 4, 10, 4);
        if (c.isHere) this.item(c, c.x, c.y - 1 + Math.round(Math.sin(this.time * 2.4 + c.n) * 1.2));
      });
    }
    for (const coin of this.coins) if (coin.isHere) add(coin.y, () => draw(ctx, (this.time * 3 + coin.x) % 2 < 1 ? SPRITES.coin : SPRITES.coin2, coin.x - 3, coin.y - 4 + Math.sin(this.time * 4 + coin.x)));
    for (const eye of this.eyes) add(eye.y + 6, () => draw(ctx, SPRITES.eye, eye.x - 6, eye.y - 7, { flat: eye.wait < 0.2 ? C.w : undefined }));
    for (const b of this.beasts) {
      add(b.y + 4, () => {
        const isOdd = this.time * (b.kind === "s" ? 12 : 8) % 2 < 1 && b.stun === 0;
        if (b.kind === "s") {
          this.shadow(b.x, b.y + 9, 8);
          draw(ctx, isOdd ? SPRITES.moth2 : SPRITES.moth, b.x - 6, b.y - 6 + (b.stun > 0 ? 6 : Math.sin(this.time * 6) * 2));
        } else {
          this.shadow(b.x, b.y + 3, 10);
          draw(ctx, isOdd ? SPRITES.beetle2 : SPRITES.beetle, b.x - 6, b.y - 5);
        }
        if (b.stun > 0 && b.stun < 4.9 + (b.kind === "s" ? -3.5 : 0)) write(ctx, "Z", b.x + 3 + Math.sin(this.time * 3) * 2, b.y - 12, C.w);
      });
    }
    for (const w of this.walkers) {
      if (w.wait > 0 || (w.done && !(w.fade > 0))) continue;
      add(w.y + 4, () => {
        ctx.globalAlpha = Math.min(1, w.fade ?? 1);
        this.shadow(w.x, w.y + 3, 8);
        draw(ctx, SPRITES.courier, w.x - 5, w.y - 6 + Math.abs(Math.sin(this.time * 9)) * -2);
        ctx.globalAlpha = 1;
      });
    }
    add(fox.y + 4, () => {
      if (fox.safe > 0 && fox.dash === 0 && this.time * 14 % 2 < 1 && this.hearts < HEARTS) return;
      this.shadow(fox.x, fox.y + 5, 10);
      const rows = FOX[fox.face][Math.floor(fox.step)];
      const wide = rows[0].length;
      draw(ctx, rows, fox.x - (fox.face === "side" ? (fox.flip ? 6 : wide - 6) : wide / 2), fox.y - 8, { flip: fox.face === "side" && fox.flip });
      if (fox.hold) this.item(fox.hold, fox.x, fox.y - 11);
      if (fox.swing > 0) this.tail();
    });
    list.sort((a, b) => a[0] - b[0]);
    for (const [, paint] of list) paint();
    for (const s of this.shots) {
      ctx.fillStyle = C.k;
      ctx.fillRect(Math.round(s.x) - 3, Math.round(s.y) - 3, 6, 6);
      ctx.fillStyle = this.time * 10 % 2 < 1 ? C.y : C.r;
      ctx.fillRect(Math.round(s.x) - 2, Math.round(s.y) - 2, 4, 4);
    }
    for (const b of this.bits) {
      ctx.fillStyle = b.color;
      ctx.fillRect(Math.round(b.x), Math.round(b.y), b.left > 0.3 ? 2 : 1, b.left > 0.3 ? 2 : 1);
    }
  }

  item(thing, x, y) {
    if (thing.isTablet) draw(this.ctx, SPRITES.tablet, x - 6, y - 8);
    else draw(this.ctx, SPRITES[`gem${thing.n % 4}`], x - 5, y - 9);
  }

  // The tail goes around once.
  tail() {
    const { ctx, fox } = this;
    const turn = { up: -1.57, down: 1.57, side: fox.flip ? 3.14 : 0 }[fox.face] + (0.24 - fox.swing) / 0.24 * 3 - 1.5;
    for (let i = 0; i < 7; i += 1) {
      const angle = turn - i * 0.24;
      const size = 6 - Math.floor(i / 2);
      ctx.fillStyle = i < 2 ? C.w : i < 5 ? C.o : C.O;
      ctx.fillRect(Math.round(fox.x + Math.cos(angle) * 14 - size / 2), Math.round(fox.y - 1 + Math.sin(angle) * 12 - size / 2), size, size);
    }
  }

  // The dark, with a hole for each light. In steps, so that it looks drawn.
  paintLight() {
    const dark = this.dark.getContext("2d");
    dark.globalCompositeOperation = "source-over";
    dark.clearRect(0, 0, WIDTH, FLOOR);
    dark.fillStyle = `rgba(${THEMES[this.room.theme].night},.5)`;
    dark.fillRect(0, 0, WIDTH, FLOOR);
    dark.globalCompositeOperation = "destination-out";
    const flicker = Math.sin(this.time * 9) * 0.6 + Math.sin(this.time * 23) * 0.4;
    const light = (x, y, size, strong) => {
      for (const [part, share] of [[1, 0.35], [0.78, 0.4], [0.55, 0.6]]) {
        dark.fillStyle = `rgba(0,0,0,${share * strong})`;
        const r = Math.round(size * part + flicker);
        for (let dy = -r; dy <= r; dy += 2) {
          const w = Math.floor(Math.sqrt(Math.max(0, r * r - dy * dy)) / 2) * 2;
          dark.fillRect(Math.round(x) - w, Math.round(y) + dy, w * 2, 2);
        }
      }
    };
    light(this.fox.x, this.fox.y, 58, 1);
    light(128, 34, this.isOpen ? 74 : 50, 1);
    for (const c of this.crystals) light(c.x, c.y - 4, 25, 0.9);
    for (const coin of this.coins) if (coin.isHere) light(coin.x, coin.y, 11, 0.9);
    for (const s of this.shots) light(s.x, s.y, 14, 1);
    for (const eye of this.eyes) light(eye.x, eye.y, 18, 0.8);
    if (this.room.theme === "foundry") this.room.map.forEach((row, y) => [...row].forEach((c, x) => { if (c === "~") light(x * 16 + 8, y * 16 + 8, 16, 0.5); }));
    this.ctx.drawImage(this.dark, 0, 0);
  }

  paintOver() {
    const { ctx, fox } = this;
    const reach = this.mode === "walk" && !this.isOpen ? this.reach() : null;
    for (const c of this.crystals) {
      if (!c.isHere) continue;
      if (c.isTablet) plate(ctx, String(c.n + 1), c.x, c.y - 21, C.w, reach === c ? C.y : C.K);
      else plate(ctx, c.value.replaceAll(" ", ""), c.x, c.y - 22, C.w, reach === c ? C.y : C.K);
    }
    if (fox.hold && !fox.hold.isTablet) plate(ctx, fox.hold.value.replaceAll(" ", ""), fox.x, fox.y - 32, C.y, C.Y);
    for (const w of this.walkers) if (w.wait <= 0 && !w.done) plate(ctx, w.text.replaceAll(" ", "").replace("=", " = "), w.x, w.y - 19, C.w, C.K);
    if (reach) plate(ctx, this.isTouch ? "A" : "SPACE", reach.x, reach.table ? 66 : reach.y + 11, C.y, C.Y);
    for (const f of this.floats) plate(ctx, f.text, f.x, f.y, f.color, f.color);
    if (this.isOpen && this.time * 2 % 2 < 1.4) {
      ctx.fillStyle = C.y;
      for (const i of [0, 1, 2]) ctx.fillRect(127 - i, 24 + i, 2 + i * 2, 1);
    }
    if (this.mode === "stamp" && this.wait <= 0.7) {
      const size = 3;
      const width = widthOf("PROVED") * size;
      const x = 128 - width / 2;
      ctx.fillStyle = C.k;
      ctx.fillRect(x - 10, 72, width + 20, 33);
      ctx.fillStyle = C.e;
      ctx.fillRect(x - 8, 74, width + 16, 29);
      ctx.fillStyle = C.k;
      ctx.fillRect(x - 6, 76, width + 12, 25);
      write(ctx, "PROVED", x, 81, C.e, size);
    }
    for (let i = 0; i < HEARTS; i += 1) draw(ctx, i < this.hearts ? SPRITES.heart : SPRITES.heartOff, 4 + i * 9, 4);
    this.coins.forEach((coin, i) => draw(ctx, SPRITES.coin, WIDTH - 11 - i * 8, 4, { flat: coin.isHere ? C.K : undefined }));
  }

  paintWords() {
    const { ctx, words } = this;
    ctx.fillStyle = C.K;
    ctx.fillRect(0, FLOOR, WIDTH, 1);
    ctx.fillStyle = "#1b1929";
    ctx.fillRect(0, FLOOR + 1, WIDTH, 31);
    // Its face, and what it says.
    ctx.save();
    ctx.beginPath();
    ctx.rect(6, FLOOR + 5, 28, 22);
    ctx.clip();
    ctx.fillStyle = C.s;
    ctx.fillRect(6, FLOOR + 5, 28, 22);
    this.golem(20, FLOOR + 6, { looks: { x: 90, y: FLOOR + 12 }, isBusy: this.mode === "think", isSad: this.stone.sad });
    ctx.restore();
    if (!words) return;
    let left = Math.floor(words.shown);
    const top = FLOOR + 16 - Math.round(words.lines.length * 4.5) + 1;
    words.lines.forEach((line, i) => {
      write(ctx, line.slice(0, Math.max(0, left)), 42, top + i * 9, C.w);
      left -= line.length;
    });
  }

  paintIris() {
    if (this.iris >= 1) return;
    const { ctx, fox } = this;
    const r = this.iris ** 2 * 260;
    ctx.fillStyle = C.k;
    for (let y = 0; y < HEIGHT; y += 2) {
      const dy = y - fox.y;
      const w = Math.abs(dy) < r ? Math.floor(Math.sqrt(r * r - dy * dy) / 2) * 2 : 0;
      ctx.fillRect(0, y, Math.max(0, Math.round(fox.x - w)), 2);
      ctx.fillRect(Math.round(fox.x + w), y, WIDTH, 2);
    }
  }

  sky() {
    const { ctx } = this;
    ["#141a33", "#18213f", "#1d2b4b", "#24395a", "#2d4c67"].forEach((color, i) => {
      ctx.fillStyle = color;
      ctx.fillRect(0, i * 30, WIDTH, 31);
    });
    for (let i = 0; i < 46; i += 1) {
      const blink = noise(i, 3) + Math.sin(this.time * (1 + noise(i, 4) * 2) + i);
      ctx.fillStyle = blink > 0.4 ? C.w : C.h;
      ctx.fillRect(Math.floor(noise(i, 1) * WIDTH), Math.floor(noise(i, 2) * 110), 1, 1);
    }
    ctx.fillStyle = "#f4f1e8";
    for (let dy = -11; dy <= 11; dy += 1) {
      const w = Math.floor(Math.sqrt(121 - dy * dy));
      const inner = (dy + 3) ** 2 < 100 ? 208 + Math.floor(Math.sqrt(100 - (dy + 3) ** 2)) : 0;
      const from = Math.max(214 - w, inner);
      ctx.fillRect(from, 32 + dy, 214 + w - from, 1);
    }
    // Hills, two rows of them.
    [["#1f3c4c", 134, 14, 0.021], ["#1c3340", 148, 9, 0.034]].forEach(([color, base, high, wide], n) => {
      ctx.fillStyle = color;
      for (let x = 0; x < WIDTH; x += 1) {
        const y = Math.round(base + Math.sin(x * wide + n * 2) * high + Math.sin(x * wide * 2.7) * 3);
        ctx.fillRect(x, y, 1, HEIGHT - y);
      }
    });
    ctx.fillStyle = "#16272f";
    ctx.fillRect(0, 164, WIDTH, HEIGHT);
    for (let i = 0; i < 90; i += 1) {
      ctx.fillStyle = i % 3 ? "#1f3a3c" : "#2f5d50";
      ctx.fillRect(Math.floor(noise(i, 6) * WIDTH), 163 + Math.floor(noise(i, 7) * 42), 1, 3);
    }
  }

  paintTitle() {
    const { ctx } = this;
    this.sky();
    const big = (text, y, color, size) => {
      const x = Math.round((WIDTH - widthOf(text) * size) / 2);
      write(ctx, text, x + size, y + size, C.k, size);
      write(ctx, text, x, y, color, size);
    };
    big("FOOL", 30, C.o, 5);
    big("THE PROOF", 62, C.w, 4);
    // A gate in the hills, with its guard, and somebody who has an idea.
    ctx.fillStyle = C.k;
    ctx.fillRect(108, 114, 40, 54);
    ctx.fillStyle = C.G;
    ctx.fillRect(110, 116, 36, 52);
    ctx.fillStyle = C.k;
    ctx.fillRect(114, 121, 28, 47);
    const fox = { x: 64 + Math.sin(this.time * 0.6) * 14, y: 172 };
    this.golem(128, 141, { looks: fox });
    const isLeft = Math.cos(this.time * 0.6) < 0;
    this.shadow(fox.x, fox.y + 5, 10);
    draw(ctx, FOX.side[Math.floor(this.time * 5) % 4], fox.x - (isLeft ? 6 : 10), fox.y - 8, { flip: isLeft });
    draw(ctx, SPRITES.gem1, fox.x - 5, fox.y - 21);
    if (this.time % 1.4 < 1) big(this.isTouch ? "TAP TO PLAY" : "PRESS SPACE", 192, C.y, 1);
  }

  finish() {
    this.mode = "end";
    this.time = 0;
    this.iris = 1;
    play("won");
    this.tell({ end: true });
  }

  paintEnd() {
    const { ctx } = this;
    this.sky();
    const line = (text, y, color, size = 1) => write(ctx, text, Math.round((WIDTH - widthOf(text) * size) / 2), y, color, size);
    line("VERBATIM KEEPS THE DOOR.", 40, C.w);
    if (this.time > 1.6) line("IT STILL TAKES EVERY WORD LITERALLY.", 54, C.W);
    if (this.time > 3.4) line("SO SOMEBODY HAS TO READ THEM.", 68, C.y);
    // A small fire, and two friends.
    this.golem(154, 140, { looks: { x: 100, y: 170 } });
    this.shadow(100, 175, 10);
    draw(ctx, FOX.side[0], 90, 162);
    const lit = Math.floor(this.time * 9) % 3;
    ctx.fillStyle = C.M;
    ctx.fillRect(118, 174, 14, 3);
    ctx.fillStyle = C.O;
    ctx.fillRect(120, 164 + lit, 10, 10 - lit);
    ctx.fillStyle = C.o;
    ctx.fillRect(122, 161 + lit, 6, 13 - lit);
    ctx.fillStyle = C.y;
    ctx.fillRect(123 + (lit % 2), 167, 3, 7);
    if (Math.random() < 0.2) this.bits.push({ x: 125, y: 160, dx: (Math.random() - 0.5) * 14, dy: -34, left: 0.9, color: C.o });
    for (const b of this.bits) {
      ctx.fillStyle = b.color;
      ctx.fillRect(Math.round(b.x), Math.round(b.y), 1, 1);
      b.dy -= 2.4;
    }
  }
}
