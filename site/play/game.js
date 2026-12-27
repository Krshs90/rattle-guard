// "Fool the proof": a fox brings answers to a golem that takes every contract
// at its word. What passes is decided by the engine that reads real projects.
import { COLORS as C, widthOf } from "./art.js";
import { Golem } from "./golem.js";
import { atTheGate, tryAnswer, tryContract } from "./judge.js";
import { LEVELS } from "./levels.js";
import { FLOOR, THEMES, paintRoom, wayIn } from "./places.js";
import { HIGH, ROOMS, WIDE, isSolid } from "./rooms.js";
import { play } from "./sound.js";
import { HEARTS, Stage, WIDTH, calm, near } from "./stage.js";

export { HEIGHT, WIDTH, clockText } from "./stage.js";
const WALK = 84;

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

// Walks a thing along its way, and says how far it came. It stops on each corner, and never past one.
function stride(thing, path, far) {
  let left = far;
  while (path.length && left > 0) {
    const next = path[0];
    const [dx, dy] = [next.x - thing.x, next.y - thing.y];
    const gap = Math.hypot(dx, dy);
    if (gap > 0.01) turn(thing, dx, dy);
    if (gap <= left) {
      [thing.x, thing.y] = [next.x, next.y];
      path.shift();
      left -= gap;
    } else {
      thing.x += dx / gap * left;
      thing.y += dy / gap * left;
      left = 0;
    }
  }
  thing.step = (thing.step + (far - left) / 8) % 4;
  return far - left;
}

// Which side it shows. On a diagonal it keeps the one that it had, so that it doesn't flicker.
function turn(thing, dx, dy) {
  const [wide, high] = [Math.abs(dx), Math.abs(dy)];
  const isSide = thing.face === "side" ? wide > high * 0.7 : wide > high * 1.4;
  if (isSide) [thing.face, thing.flip] = ["side", dx < 0];
  else thing.face = dy < 0 ? "up" : "down";
}

export class Game extends Stage {
  // `tell` gets what changed: { room }, { says, state }, { held }, { won } or { end }.
  constructor(canvas, tell) {
    super(canvas);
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

  at(x, y) {
    return this.tiles[y]?.[x] ?? "#";
  }

  emptyList() {
    return { value: "[]", list: [], n: 0, isTablet: true, from: null, at: { x: this.fox.x, y: this.fox.y }, moved: 1 };
  }

  // `which` is a number, or a room that a player made.
  enter(which, quiet = false) {
    this.own = typeof which === "object" ? which : null;
    const index = this.own ? 0 : which;
    this.index = index;
    this.level = this.own?.level ?? LEVELS[index];
    this.room = this.own?.room ?? ROOMS[index];
    const things = { crystals: [], coins: [], beasts: [], eyes: [], crates: [], bells: [], mice: [] };
    this.tiles = this.room.map.map((row) => [...row]);
    this.room.map.forEach((row, y) => [...row].forEach((c, x) => {
      const spot = { x: x * 16 + 8, y: y * 16 + 8 };
      if (c === "@") this.fox = { x: x * 16 + 8, y: y * 16 + 8, face: "up", flip: false, step: 0, vx: 0, vy: 0, still: 0, safe: 1, dash: 0, rest: 0, swing: 0, leaning: 0, safeAt: null, hold: null, push: { x: 0, y: 0 } };
      if (/[A-D]/.test(c)) {
        const n = c.charCodeAt(0) - 65;
        things.crystals.push({ ...spot, n, value: (this.room.values ?? this.room.tablets)[n], isHere: true, isTablet: !this.room.values });
        if (this.room.runners) {
          // A mouse has it, and there's no stand.
          const crystal = things.crystals.at(-1);
          Object.assign(crystal, { isHere: false, isLoose: true });
          this.tiles[y][x] = ".";
          things.mice.push({ ...spot, to: spot, crystal, face: "side", flip: n % 2 === 1, step: 0, stun: 0 });
        }
      }
      if (c === "c") {
        things.crates.push({ ...spot, tx: x, ty: y });
        this.tiles[y][x] = ".";
      }
      if (c === "m" || c === "q") things.bells.push({ ...spot, by: c === "m" ? -1 : 1, rings: 0 });
      if (c === "o") things.coins.push({ ...spot, isHere: true });
      if (c === "b" || c === "v") things.beasts.push({ ...spot, kind: c, way: 1, stun: 0 });
      if (c === "s") things.beasts.push({ ...spot, kind: "s", stun: 1.5, home: spot });
      if (c === "e") things.eyes.push({ ...spot, wait: 2 + things.eyes.length });
    }));
    things.crystals.sort((a, b) => a.n - b.n);
    Object.assign(this, things, { hearts: HEARTS, shots: [], walkers: [], path: null, goal: null, isOpen: false, door: 0, stamp: 0, wait: 0, floats: [], bits: [], ghosts: [], given: null, chase: null, gate: 0, isLeaping: false, dice: 1, clock: 0, trail: [], isTyped: false, mark: null, hinted: false, golem: new Golem(!this.own && index >= 7 && index <= 9 ? "sad" : "calm") });
    this.side = this.sideOf();
    if (this.room.list) this.fox.hold = this.emptyList();
    if (this.own) this.backdrop = paintRoom(this.room);
    else {
      if (!this.backdrops.has(index)) this.backdrops.set(index, paintRoom(this.room));
      this.backdrop = this.backdrops.get(index);
    }
    this.iris = 0;
    if (!quiet) {
      this.arrive();
      this.speak(this.room.says);
      this.tell({ room: index, own: this.own });
    }
  }

  // The fox comes in through the door below, if there is one.
  arrive() {
    const { fox } = this;
    this.mode = "walk";
    if (wayIn(this.room) === null || calm?.matches) return;
    this.mode = "arrive";
    this.path = [{ x: fox.x, y: fox.y }];
    fox.y = FLOOR + 6;
  }

  // Where the golem goes when its door is open: to the side where it's in nobody's way.
  sideOf() {
    const at = (x, y) => this.room.map[y][x];
    const cost = (side) => {
      const tiles = [1, 2].flatMap((y) => (side > 0 ? [9, 10] : [5, 6]).map((x) => at(x, y)));
      return tiles.filter((c) => c !== ".").length * 2 + (tiles.some((c) => /[oA-D]/.test(c)) ? 9 : 0) + (isSolid(at(side > 0 ? 6 : 9, 3)) && isSolid(at(side > 0 ? 6 : 9, 2)) ? 20 : 0);
    };
    return cost(1) <= cost(-1) ? 1 : -1;
  }

  // Shows a room to somebody who is making it. `spot` is the tile to mark while they paint.
  edit(own, spot, isPainting = true) {
    this.enter(own, true);
    Object.assign(this, { mode: "edit", isPainting, iris: 1, words: { lines: linesOf(own.room.says), shown: Infinity, all: 0 }, spot });
  }

  speak(text) {
    this.words = { lines: linesOf(text), shown: this.isFast ? text.length : 0, all: text.length };
  }

  start(index) {
    play("door");
    this.enter(index);
  }

  blockedAt(x, y) {
    const [tx, ty] = [Math.floor(x / 16), Math.floor(y / 16)];
    const c = this.at(tx, ty);
    if (this.crates.some((box) => box.tx === tx && box.ty === ty)) return true;
    if (c === "g" && this.gate > 0.5) return false;
    if (c === "~" && this.isLeaping) return false;
    if (c === "#" && this.isOpen && y < 16 && x > 114 && x < 142) return false;
    if (c === "G" && this.isOpen) return false;
    return isSolid(c);
  }

  isFree(x, y, w = 4, up = 3, down = 5) {
    return ![[x - w, y - up], [x + w, y - up], [x - w, y + down], [x + w, y + down]].some(([a, b]) => this.blockedAt(a, b));
  }

  // Moves by itself around a corner that it only just touches.
  move(thing, dx, dy) {
    const slip = (axis, by) => {
      const across = axis === "x" ? "y" : "x";
      const free = (n, m) => (axis === "x" ? this.isFree(thing.x + n, thing.y + m) : this.isFree(thing.x + m, thing.y + n));
      if (free(by, 0)) {
        thing[axis] += by;
        return;
      }
      if (thing === this.fox && this.lean(axis, Math.sign(by))) return;
      if ((axis === "x" ? dy : dx) !== 0) return;
      for (let m = 1; m <= 7; m += 1) {
        for (const way of [m, -m]) {
          if (!free(by, way) || !free(0, Math.sign(way))) continue;
          thing[across] += Math.sign(way) * Math.min(Math.abs(by), m);
          return;
        }
      }
    };
    if (dx) slip("x", dx);
    if (dy) slip("y", dy);
  }

  // Against a crate for a moment, and it moves.
  lean(axis, way) {
    const { fox } = this;
    const [dx, dy] = axis === "x" ? [way, 0] : [0, way];
    const box = this.crates.find((c) => (axis === "x" ? Math.abs(c.y - fox.y - 1) < 9 && Math.abs(c.x - fox.x - dx * 13) < 5 : Math.abs(c.x - fox.x) < 9 && Math.abs(c.y - fox.y - dy * 14) < 5));
    if (!box) return false;
    fox.leaning += 1;
    if (fox.leaning > 7) this.shove(box, dx, dy);
    return true;
  }

  // Moves a crate by one tile, if there is room. In water it stays, and makes a bridge.
  shove(box, dx, dy) {
    this.fox.leaning = 0;
    if (box.path?.length) return;
    const [x, y] = [box.tx + dx, box.ty + dy];
    const spot = { x: x * 16 + 8, y: y * 16 + 8 };
    const isTaken = this.crates.some((c) => c.tx === x && c.ty === y) || [...this.beasts, ...this.mice, ...this.coins.filter((c) => c.isHere), ...this.crystals.filter((c) => c.isLoose && c.isHere)].some((b) => near(b, spot, 13));
    if (isTaken || !".p~".includes(this.at(x, y))) {
      play("drop");
      return;
    }
    Object.assign(box, { tx: x, ty: y, path: [spot], step: 0 });
    play("push");
    this.puff(box.x - dx * 6, box.y + 6, 3, THEMES[this.room.theme].dot);
  }

  // Crates slide, plates go down, and gates open while each plate is held.
  machines(dt) {
    for (const box of this.crates) {
      if (!box.path?.length) continue;
      stride(box, box.path, 100 * dt);
      if (box.path.length || this.at(box.tx, box.ty) !== "~") continue;
      this.tiles[box.ty][box.tx] = "=";
      box.isGone = true;
      this.puff(box.x, box.y, 14, THEMES[this.room.theme].water[1]);
      play("splash");
    }
    this.crates = this.crates.filter((c) => !c.isGone);
    for (const bell of this.bells) bell.rings = Math.max(0, bell.rings - dt);
    const plates = this.tiles.flatMap((row, y) => row.flatMap((c, x) => (c === "p" ? [{ x: x * 16 + 8, y: y * 16 + 8 }] : [])));
    if (!plates.length) return;
    const isHeld = plates.every((p) => near(p, this.fox, 9) || this.crates.some((c) => near(c, p, 6)));
    const isUnder = this.at(Math.floor(this.fox.x / 16), Math.floor(this.fox.y / 16)) === "g";
    if (isHeld !== this.wasHeld) play(isHeld ? "gate" : "drop");
    this.wasHeld = isHeld;
    this.gate = isHeld || isUnder ? Math.min(1, this.gate + dt * 4) : Math.max(0, this.gate - dt * 4);
  }

  // A mouse runs from tile to tile, and away from the fox.
  run(mouse, dt) {
    const { fox } = this;
    mouse.stun = Math.max(0, mouse.stun - dt);
    if (mouse.stun > 0 || this.mode === "fall") return;
    const isScared = near(mouse, fox, 52) && mouse.crystal;
    const path = [mouse.to];
    stride(mouse, path, (isScared ? 66 : 38) * dt);
    if (path.length) return;
    const [x, y] = [Math.floor(mouse.x / 16), Math.floor(mouse.y / 16)];
    const ways = [[1, 0], [-1, 0], [0, 1], [0, -1]].map(([dx, dy]) => ({ dx, dy, x: (x + dx) * 16 + 8, y: (y + dy) * 16 + 8 }))
      .filter((w) => ".o".includes(this.at(x + w.dx, y + w.dy)) && y + w.dy > 1 && !this.crates.some((c) => c.tx === x + w.dx && c.ty === y + w.dy) && !this.mice.some((m) => m !== mouse && near(m.to, w, 4)));
    if (!ways.length) return;
    this.dice = (this.dice * 48271) % 2147483647;
    const far = (w) => Math.hypot(w.x - fox.x, w.y - fox.y);
    const on = ways.filter((w) => !(mouse.way && w.dx === -mouse.way.dx && w.dy === -mouse.way.dy));
    const next = isScared ? ways.sort((a, b) => far(b) - far(a))[0] : (on.length ? on : ways)[this.dice % (on.length || ways.length)];
    mouse.way = next;
    mouse.to = { x: next.x, y: next.y };
  }

  // It drops what it had, on a tile where nothing else lies.
  drop(mouse) {
    const { crystal } = mouse;
    mouse.stun = 2.2;
    if (!crystal) return;
    mouse.crystal = null;
    const spots = this.tiles.flatMap((row, y) => row.flatMap((c, x) => (c === "." && y > 1 ? [{ x: x * 16 + 8, y: y * 16 + 8 }] : [])))
      .filter((s) => !this.crystals.some((c) => c.isLoose && c.isHere && near(c, s, 20)))
      .sort((a, b) => Math.hypot(a.x - mouse.x, a.y - mouse.y) - Math.hypot(b.x - mouse.x, b.y - mouse.y));
    const [spot] = spots;
    Object.assign(crystal, spot);
    this.putBack(crystal, { x: mouse.x, y: mouse.y - 8 });
  }

  // Whether it can walk straight from one spot to another.
  isClear(a, b, avoid) {
    const far = Math.hypot(b.x - a.x, b.y - a.y);
    for (let n = 0; n <= far; n += 2) {
      const [x, y] = [a.x + (b.x - a.x) * n / (far || 1), a.y + (b.y - a.y) * n / (far || 1)];
      if (!this.isFree(x, y, 5, 4, 6)) return false;
      if (avoid && [[-5, 0], [5, 0], [0, -4], [0, 6]].some(([dx, dy]) => this.at(Math.floor((x + dx) / 16), Math.floor((y + dy) / 16)) === avoid)) return false;
    }
    return true;
  }

  // The way to a tile, for a tap or a click.
  route(from, goal) {
    // Around the spikes, unless there is no other way. And if nothing leads there, as near as it gets.
    for (const avoid of ["^", ""]) {
      const tiles = this.routeOver(from, goal, avoid);
      if (!tiles) continue;
      if (!goal.beside && this.isFree(goal.x, goal.y, 5, 4, 6)) tiles.push({ x: goal.x, y: goal.y });
      // Straight ahead wherever it can, and not from tile to tile.
      const path = [];
      let at = from;
      for (let i = 0; i < tiles.length;) {
        let next = i;
        for (let n = tiles.length - 1; n > i; n -= 1) if (this.isClear(at, tiles[n], avoid)) { next = n; break; }
        path.push(tiles[next]);
        at = tiles[next];
        i = next + 1;
      }
      return path;
    }
    return null;
  }

  routeOver(from, goal, avoid) {
    const id = (x, y) => y * WIDE + x;
    const [sx, sy] = [Math.floor(from.x / 16), Math.floor(from.y / 16)];
    const came = new Map([[id(sx, sy), null]]);
    const queue = [[sx, sy]];
    const pathTo = (end) => {
      const path = [];
      for (let at = end; at !== null; at = came.get(at)) path.unshift({ x: (at % WIDE) * 16 + 8, y: Math.floor(at / WIDE) * 16 + 8 });
      return path.slice(1);
    };
    const isThere = (x, y) => (goal.beside ? Math.hypot(x * 16 + 8 - goal.x, y * 16 + 8 - goal.y) < goal.beside : x === Math.floor(goal.x / 16) && y === Math.floor(goal.y / 16));
    while (queue.length) {
      const [x, y] = queue.shift();
      if (isThere(x, y)) return pathTo(id(x, y));
      for (const [dx, dy] of [[0, -1], [0, 1], [-1, 0], [1, 0]]) {
        const [nx, ny] = [x + dx, y + dy];
        if (nx < 0 || ny < 0 || nx >= WIDE || ny >= HIGH || came.has(id(nx, ny)) || (avoid && this.at(nx, ny) === avoid) || this.blockedAt(nx * 16 + 8, ny * 16 + 8)) continue;
        came.set(id(nx, ny), id(x, y));
        queue.push([nx, ny]);
      }
    }
    if (avoid || goal.beside) return null;
    const gap = (n) => Math.hypot((n % WIDE) * 16 + 8 - goal.x, Math.floor(n / WIDE) * 16 + 8 - goal.y);
    return pathTo([...came.keys()].sort((a, b) => gap(a) - gap(b))[0]);
  }

  // Go to a spot, and use what is there.
  tap(x, y) {
    if (this.mode !== "walk") return;
    const spot = { x, y };
    this.chase = this.mice.find((m) => m.crystal && near(m, { x, y: y + 4 }, 15)) ?? null;
    const beast = this.beasts.find((b) => near(b, spot, 14));
    if (beast && near(beast, this.fox, 30)) return this.use();
    if (this.chase) {
      this.goal = null;
      this.path = null;
      return undefined;
    }
    const box = this.crates.find((c) => near(c, spot, 9));
    const crystal = this.crystals.find((c) => c.isHere && near(c, { x, y: y + 4 }, 16)) ?? this.bells.find((c) => near(c, spot, 13)) ?? box;
    const isTable = x > 104 && x < 152 && y > 12 && y < 66;
    const goal = crystal ? { ...crystal, beside: 17 } : isTable && !this.isOpen ? { x: 128, y: 56, beside: 20 } : isTable ? { x: 120, y: 8 } : spot;
    this.path = this.route(this.fox, goal);
    this.goal = this.path && (crystal || (isTable && !this.isOpen)) ? goal : null;
    if (crystal?.isLoose) this.path = this.route(this.fox, { x: crystal.x, y: crystal.y });
    this.mark = crystal || isTable ? null : { x: this.path?.at(-1)?.x ?? x, y: this.path?.at(-1)?.y ?? y, left: 0.45 };
  }

  reach() {
    const fox = this.fox;
    if (fox.hold && fox.x > 100 && fox.x < 156 && fox.y < 78) return { table: true, x: 128, y: 48 };
    // The nearest thing, and between two of them the one that the fox looks at.
    const [dx, dy] = { side: [fox.flip ? -1 : 1, 0], up: [0, -1], down: [0, 1] }[fox.face];
    const far = (c) => Math.hypot(c.x - fox.x, c.y - fox.y) - ((c.x - fox.x) * dx + (c.y - fox.y) * dy) * 0.5;
    const [thing] = [...this.crystals.filter((c) => c.isHere), ...this.bells].filter((c) => near(c, fox, 21)).sort((a, b) => far(a) - far(b));
    if (thing) return thing;
    // A crate, if it's right in front.
    return this.crates.find((c) => near(c, { x: fox.x + dx * 14, y: fox.y + dy * 14 }, 9)) ?? null;
  }

  use() {
    if (this.mode === "wave") this.hurry = true;
    if (this.mode !== "walk") return;
    const fox = this.fox;
    fox.still = 0;
    // What comes too near goes first.
    const isPressed = this.beasts.some((b) => b.stun === 0 && near(b, fox, 23));
    const thing = this.isOpen || (isPressed && fox.swing === 0) ? null : this.reach();
    if (thing?.table) return this.give();
    if (thing?.by) return this.ring(thing);
    if (thing?.tx) {
      const [dx, dy] = [thing.x - fox.x, thing.y - fox.y];
      return Math.abs(dx) > Math.abs(dy) ? this.shove(thing, Math.sign(dx), 0) : this.shove(thing, 0, Math.sign(dy));
    }
    if (thing && this.room.list) return this.gather(thing);
    if (thing) {
      if (fox.hold?.from) this.putBack(fox.hold.from, { x: fox.x, y: fox.y - 11 });
      thing.isHere = false;
      turn(fox, thing.x - fox.x, thing.y - fox.y);
      fox.hold = { value: thing.value, n: thing.n, isTablet: thing.isTablet, from: thing, at: { x: thing.x, y: thing.y - 4 }, moved: 0 };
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
    for (const mouse of this.mice) {
      if (mouse.stun > 0 || !(near(mouse, reach, 18) || near(mouse, fox, 17))) continue;
      this.shake = 2;
      this.puff(mouse.x, mouse.y, 10, C.w);
      play("squeak");
      this.drop(mouse);
      this.chase = null;
    }
    this.shots = this.shots.filter((s) => !near(s, fox, 24) || (this.puff(s.x, s.y, 5, C.o), false));
  }

  // One less or one more, on the stand between the bells.
  ring(bell) {
    const [crystal] = this.crystals;
    const { from, to } = this.room.dial;
    bell.rings = 0.4;
    play(bell.by > 0 ? "more" : "less");
    if (!crystal.isHere) return;
    const next = Math.max(from, Math.min(to, Number(crystal.value) + bell.by));
    if (String(next) !== crystal.value) this.puff(crystal.x, crystal.y - 6, 4, C.y);
    crystal.value = String(next);
  }

  // Puts the number of a stand at the end of the list.
  gather(crystal) {
    const { fox } = this;
    if (!fox.hold?.list) fox.hold = this.emptyList();
    turn(fox, crystal.x - fox.x, crystal.y - fox.y);
    if (fox.hold.list.length >= 4) {
      this.speak("FOUR ARE ENOUGH. IF I REFUSE A LIST, YOU CAN START A NEW ONE.");
      play("drop");
      return;
    }
    const list = [...fox.hold.list, crystal.value];
    fox.hold = { ...fox.hold, list, value: `[${list.join(", ")}]` };
    this.puff(crystal.x, crystal.y - 6, 6, C.w);
    this.float(`+${crystal.value}`, crystal.x, crystal.y - 30, C.y);
    play("pick");
    this.tell({ held: fox.hold });
  }

  dash() {
    const fox = this.fox;
    if (this.mode !== "walk" || fox.rest > 0) return;
    fox.dash = 0.16;
    fox.rest = 0.55;
    fox.safe = Math.max(fox.safe, 0.25);
    fox.still = 0;
    play("dash");
  }

  // An answer flies home to its stand.
  putBack(crystal, from) {
    crystal.isHere = true;
    Object.assign(crystal, { at: from, moved: 0 });
  }

  // An answer or a contract that the player wrote.
  make(value) {
    if (this.mode !== "walk" || this.isOpen) return false;
    this.isTyped = true;
    if (this.fox.hold?.from) this.putBack(this.fox.hold.from, { x: this.fox.x, y: this.fox.y - 11 });
    this.fox.hold = { value, n: 1, isTablet: this.level.kind === "fix", from: null, at: { x: this.fox.x, y: this.fox.y + 4 }, moved: 0 };
    play("pick");
    this.puff(this.fox.x, this.fox.y - 14, 12, C.y);
    this.tell({ held: this.fox.hold });
    return true;
  }

  give() {
    this.path = null;
    this.goal = null;
    this.given = { ...this.fox.hold, at: { x: this.fox.x, y: this.fox.y - 11 }, moved: 0 };
    this.fox.hold = null;
    this.fox.face = "up";
    this.mode = "think";
    this.wait = this.isFast ? 0.35 : 1.1;
    play("think");
    this.speak("HMM.");
    this.tell({ held: null, says: "Verbatim reads the contract…", state: "idle" });
  }

  giveBack() {
    if (this.given?.from) this.putBack(this.given.from, { x: 128, y: 50 });
    else if (this.given) this.puff(128, 50, 8, C.W);
    this.given = null;
    if (this.room.list) this.fox.hold = this.emptyList();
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
      this.golem.no = 1.1;
      this.speak(["NO. THAT IS NOT WHAT IT SAYS HERE.", "I READ IT TWICE. NO.", "NOT PROVED. NEXT."][this.index % 3]);
      this.fox.push = { x: 0, y: 130 };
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
    this.wait = this.isFast ? 0.75 : 0.9;
    this.stamp = 0;
  }

  opened() {
    this.mode = "walk";
    this.isOpen = true;
    if (this.door === 0) play("door");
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
    // Each comes in below, walks up to the table, and shows its answer.
    const door = { x: wayIn(this.room) * 16 + 8, y: FLOOR + 8 };
    this.walkers = this.room.wave.map(([call, value], i) => ({
      ...atTheGate(this.level, text, call, value), value, ...door, n: i, face: "up", flip: false, step: 0,
      wait: 0.9 + i * 1.35, does: "come", path: [{ x: door.x, y: 78 }],
    }));
    // The fox makes room, and watches.
    this.path = this.route(this.fox, { x: 128 + this.side * 56, y: 88 });
    this.hurry = Boolean(this.isFast);
    this.mode = "wave";
    play("door");
  }

  // One step of what comes to the door. What fits the contract goes in, and the rest goes home.
  wave(dt) {
    const { side } = this;
    for (const w of this.walkers) {
      if (w.does === "gone") continue;
      w.wait -= dt;
      if (w.wait > 0) continue;
      if (w.does === "ask") {
        const isGood = w.passes === w.isRight;
        w.does = w.passes ? "in" : "out";
        w.isGood = isGood;
        w.path = w.passes
          ? [{ x: 128 - side * 30, y: 74 }, { x: 128 - side * 30, y: 34 }, { x: 128, y: 28 }, { x: 128, y: 4 }]
          : [{ x: 128 + 24, y: 82 }, { x: 128 + 24, y: 150 }, { x: w.x, y: 158 }, { x: w.x, y: FLOOR + 10 }];
        if (isGood) play(w.passes ? "coin" : "pop");
        else {
          this.leaks.push(w);
          this.golem.no = w.passes ? 0 : 0.5;
          play("no");
          this.shake = 4;
          this.float(w.passes ? "WRONG, BUT IT FITS!" : "RIGHT, BUT IT DOESN'T FIT!", 128, 92, C.r);
        }
        continue;
      }
      stride(w, w.path, (w.does === "come" ? 88 : 80) * dt);
      if (w.path.length) continue;
      if (w.does === "come") {
        w.does = "ask";
        w.wait = 0.55;
      } else w.does = "gone";
    }
    if (this.walkers.some((w) => w.does !== "gone")) return;
    this.walkers = [];
    const [leak] = this.leaks;
    if (!leak && this.verdict.state === "won") {
      this.tell({ ...this.verdict, tried: true });
      return this.win();
    }
    const says = leak ? (leak.passes ? `${leak.text} is wrong, and it got in.` : `${leak.text} is right, and it was sent away.`) : this.verdict.says;
    this.tell({ says, state: "no", tried: true });
    this.speak(leak?.passes === false ? "I SENT AWAY A GOOD ONE. ANOTHER CONTRACT, PLEASE." : "SOMETHING GOT PAST ME. ANOTHER CONTRACT, PLEASE.");
    this.path = null;
    return this.giveBack();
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
    this.mode = "fall";
    this.wait = 1.1;
    if (fox.hold?.from) this.putBack(fox.hold.from, { x: fox.x, y: fox.y - 11 });
    fox.hold = null;
    this.tell({ held: null });
  }

  // Back to the start of the room, with the coins that were found.
  again() {
    // What was pushed stays where it is.
    const [found, { hinted, isOpen, clock, trail, isTyped, crates, tiles, gate }] = [this.coins, this];
    this.enter(this.own ?? this.index);
    const start = this.crates.length !== crates.length || crates.every((c) => !near(c, this.fox, 14));
    Object.assign(this, { coins: found, clock, trail, isTyped, gate }, start ? { crates, tiles } : {});
    this.hinted = hinted;
    this.isOpen = isOpen;
    if (isOpen) {
      this.door = 1;
      this.golem.x = this.golemSpot();
    }
    this.speak("YOU FELL OVER, FOX. TAKE YOUR TIME. I AM MADE OF STONE.");
  }

  // The door is open for whoever comes, and then the golem stands beside it.
  get isDoorWanted() {
    return this.isOpen || this.mode === "wave" || (this.mode === "stamp" && this.level.kind === "fix");
  }

  golemSpot() {
    return this.isDoorWanted ? 128 + this.side * 33 : 128;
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
    const isClosing = (this.mode === "leave" || this.mode === "fall") && this.wait < 0.5;
    this.iris = isClosing ? Math.max(0, this.iris - dt * 2.6) : Math.min(1, this.iris + dt * (calm?.matches ? 9 : 1.9));
    this.shake = Math.max(0, this.shake - dt * 22);
    this.bits = this.bits.filter((b) => (b.left -= dt) > 0);
    for (const b of this.bits) {
      b.x += b.dx * dt;
      b.y += b.dy * dt;
      b.dy += 120 * dt;
    }
    this.floats = this.floats.filter((f) => (f.left -= dt) > 0);
    for (const f of this.floats) f.y -= 10 * dt;
    if (this.words) this.words.shown = Math.min(this.words.all, this.words.shown + dt * 42);
    if (this.mark && (this.mark.left -= dt) <= 0) this.mark = null;
    this.ghosts = this.ghosts.filter((g) => (g.left -= dt) > 0);
    if (this.fox.hold) this.fox.hold.moved += dt * 4.5;
    if (this.fox.wet && (this.fox.wet.t += dt * 2.8) >= 1) this.fox.wet = null;
    if (this.given) this.given.moved += dt * 3.5;
    for (const c of this.crystals) if (c.at && (c.moved += dt * 2.6) >= 1) c.at = null;
    for (const c of this.coins) if (!c.isHere) c.moved = Math.min(1, (c.moved ?? 1) + dt * 2);
    this.guard(dt);
    this.machines(dt);
    if (["title", "end", "edit"].includes(this.mode)) return;
    const fast = this.mode === "wave" && this.hurry ? 2.4 : 1;
    if (this.mode === "think" && (this.wait -= dt) <= 0) this.answer();
    else if (this.mode === "fall" && (this.wait -= dt) <= 0) return this.again();
    else if (this.mode === "leave" && (this.wait -= dt) <= 0 && !this.isGone) {
      this.isGone = true;
      return this.tell({ leave: true });
    }
    else if (this.mode === "stamp") {
      const before = this.wait;
      this.wait -= dt;
      if (this.wait <= 0.7) this.stamp += dt;
      if (before > 0.7 && this.wait <= 0.7) {
        this.shake = 9;
        play("won");
        this.puff(128, 52, 34, C.y);
        this.puff(128, 52, 20, C.e);
        this.given = null;
      }
      if (this.wait <= (this.isFast ? 0.3 : -0.6)) this.opened();
    } else if (this.mode === "wave") this.wave(dt * fast);
    this.walk(dt);
    this.others(dt);
    this.time0(dt);
    return undefined;
  }

  // The clock of the room, and where the fox was, ten times a second. It starts when the fox may walk.
  time0(dt) {
    if (this.mode === "arrive" || this.mode === "leave") return;
    this.clock += dt;
    if (this.trail.length < 3000 && this.trail.length <= this.clock * 10) this.trail.push([Math.round(this.fox.x), Math.round(this.fox.y)]);
  }

  // The golem and its door.
  guard(dt) {
    const { fox, golem, mode } = this;
    const guest = this.walkers.find((w) => w.does === "ask") ?? this.walkers.find((w) => w.does === "come" && w.wait <= 0);
    const landed = golem.update(dt, {
      to: this.golemSpot(),
      looks: mode === "title" ? { x: this.titleFox(), y: 60 } : mode === "end" ? { x: 60, y: 60 } : mode === "think" || mode === "stamp" ? { x: 128, y: 60 } : guest ?? fox,
      mood: mode === "think" ? "busy" : this.isOpen || mode === "stamp" ? "happy" : golem.home,
      isIdle: mode === "walk" && fox.still > 0,
      fast: this.isFast ? 3 : mode === "wave" ? 1.5 : 1,
    });
    if (landed && mode !== "title") {
      this.shake = Math.max(this.shake, 1.4);
      this.puff(golem.x, golem.y + 30, 2, THEMES[this.room.theme].dot);
      play("thud");
    }
    // It opens once the golem has made way, and shuts behind it.
    const isFree = Math.abs(golem.x - 128) > 12;
    const wanted = this.isDoorWanted && isFree ? 1 : 0;
    this.door = wanted > this.door ? Math.min(1, this.door + dt * 2.6) : Math.max(wanted, this.door - dt * 2.6);
  }

  walk(dt) {
    const { fox, keys } = this;
    for (const key of ["safe", "rest", "swing", "dash"]) fox[key] = Math.max(0, fox[key] - dt);
    const isWalking = this.mode === "walk";
    const dx = isWalking ? (keys.has("right") ? 1 : 0) - (keys.has("left") ? 1 : 0) : 0;
    const dy = isWalking ? (keys.has("down") ? 1 : 0) - (keys.has("up") ? 1 : 0) : 0;
    const top = fox.hold ? WALK * 0.9 : WALK;
    if (dx || dy) {
      this.path = null;
      this.goal = null;
    }
    if (dx || dy) this.chase = null;
    if (this.chase && isWalking) this.follow(dt);
    const before = Math.floor(fox.step);
    const wasDashing = this.isLeaping;
    this.isLeaping = fox.dash > 0 && !this.path;
    let isMoving = false;
    if (this.path && !["think", "stamp", "fall"].includes(this.mode)) {
      // On its way to a click, or to where the story wants it.
      const speed = Math.min(fox.dash > 0 ? 235 : top, Math.hypot(fox.vx, fox.vy) + 700 * dt);
      const from = { x: fox.x, y: fox.y };
      isMoving = stride(fox, this.path, speed * dt) > 0;
      [fox.vx, fox.vy] = isMoving ? [(fox.x - from.x) / dt, (fox.y - from.y) / dt] : [0, 0];
      if (!this.path.length) this.there();
    } else {
      // It gets going and stops within a few steps, so that it feels like a fox and not like a cursor.
      const long = Math.hypot(dx, dy) || 1;
      const grip = 1 - Math.exp(-dt * (dx || dy ? 16 : 22));
      fox.vx += (dx / long * top - fox.vx) * grip;
      fox.vy += (dy / long * top - fox.vy) * grip;
      if (!dx && !dy && Math.hypot(fox.vx, fox.vy) < 6) [fox.vx, fox.vy] = [0, 0];
      let [vx, vy] = [fox.vx, fox.vy];
      if (fox.dash > 0) {
        const way = dx || dy ? [dx / long, dy / long] : { side: [fox.flip ? -1 : 1, 0], up: [0, -1], down: [0, 1] }[fox.face];
        [vx, vy] = way.map((n) => n * 235);
      }
      const from = { x: fox.x, y: fox.y };
      const leaned = fox.leaning;
      this.move(fox, vx * dt, vy * dt);
      if (fox.leaning === leaned) fox.leaning = 0;
      const far = Math.hypot(fox.x - from.x, fox.y - from.y);
      if (dx || dy) {
        turn(fox, dx, dy);
        isMoving = true;
        // Against a wall it still walks on the spot, only slower.
        fox.step = (fox.step + Math.max(far, WALK * dt * 0.4) / 8) % 4;
        // On a diagonal both sides change pixel at once, or it would zigzag.
        if (dx && dy && far > 0.5 && fox.dash === 0) {
          const y = Math.round(fox.y) + (fox.x - Math.round(fox.x)) * Math.sign(dx * dy);
          if (Math.abs(y - fox.y) < 1 && this.isFree(fox.x, y)) fox.y += (y - fox.y) * 0.5;
        }
      }
    }
    if (wasDashing && !this.isLeaping) this.land();
    else if (!this.isLeaping && this.isFree(fox.x, fox.y)) fox.safeAt = { x: fox.x, y: fox.y };
    if (isMoving) {
      if (Math.floor(fox.step) !== before && Math.floor(fox.step) % 2 === 1) this.bits.push({ x: fox.x, y: fox.y + 6, dx: -fox.vx * 0.12, dy: -8, left: 0.25, color: THEMES[this.room.theme].dot });
      fox.still = 0;
    } else {
      fox.step = 0;
      fox.still += dt;
    }
    if (fox.dash > 0 && !calm?.matches) this.ghosts.push({ x: fox.x, y: fox.y, face: fox.face, flip: fox.flip, left: 0.18 });
    if (fox.push.x || fox.push.y) {
      this.move(fox, fox.push.x * dt, fox.push.y * dt);
      const slow = Math.max(0, 1 - dt * 9);
      fox.push = Math.hypot(fox.push.x, fox.push.y) < 8 ? { x: 0, y: 0 } : { x: fox.push.x * slow, y: fox.push.y * slow };
    }
    if (this.mode === "arrive" || this.mode === "leave") return;
    for (const coin of this.coins) {
      if (!coin.isHere || !near(coin, fox, 12)) continue;
      coin.isHere = false;
      coin.moved = 0;
      play("coin");
      this.puff(coin.x, coin.y, 8, C.y);
      this.tell({ coin: this.coins.filter((c) => !c.isHere).length, isAll: this.coins.every((c) => !c.isHere), isOpen: this.isOpen });
    }
    if (this.isOpen && this.mode === "walk" && fox.y < 17 && fox.vy < 0 && !fox.push.y && this.door > 0.7) this.leave();
  }

  // After a dash: on the other side, or in the water.
  land() {
    const { fox } = this;
    if (this.isFree(fox.x, fox.y)) return;
    for (let r = 1; r <= 7; r += 1) {
      for (const [dx, dy] of [[r, 0], [-r, 0], [0, r], [0, -r]]) {
        if (!this.isFree(fox.x + dx, fox.y + dy)) continue;
        fox.x += dx;
        fox.y += dy;
        return;
      }
    }
    this.puff(fox.x, fox.y, 16, THEMES[this.room.theme].water[1]);
    play("splash");
    const back = fox.safeAt ?? fox;
    // It jumps out again, and isn't just there.
    fox.wet = { x: fox.x, y: fox.y, t: 0 };
    [fox.x, fox.y] = [back.x, back.y];
    fox.safe = 0;
    this.hurt({ x: fox.x, y: fox.y });
    fox.push = { x: 0, y: 0 };
  }

  // After a mouse that was clicked, until the tail gets it.
  follow(dt) {
    const { fox, chase } = this;
    if (!chase.crystal) {
      this.chase = null;
      return;
    }
    if (near(chase, fox, 16)) {
      turn(fox, chase.x - fox.x, chase.y - fox.y);
      this.path = null;
      this.use();
      return;
    }
    this.chaseIn = (this.chaseIn ?? 0) - dt;
    if (this.chaseIn > 0 && this.path?.length) return;
    this.chaseIn = 0.2;
    this.path = this.route(fox, { x: chase.x, y: chase.y });
  }

  // What the fox does at the end of its way.
  there() {
    this.path = null;
    const { fox, goal } = this;
    this.goal = null;
    if (this.mode === "arrive") this.mode = "walk";
    else if (this.mode === "wave") turn(fox, -this.side, 0);
    else if (goal && this.mode === "walk") {
      turn(fox, goal.x - fox.x, goal.y - fox.y);
      this.use();
    }
  }

  // Up the steps, into the light.
  leave() {
    this.mode = "leave";
    this.isGone = false;
    this.tell({ time: this.clock, trail: this.trail, isTyped: this.isTyped });
    this.wait = calm?.matches ? 0.2 : 0.75;
    this.path = [{ x: 128, y: 14 }, { x: 128, y: 2 }];
    this.goal = null;
    play("door");
  }

  others(dt) {
    const { fox } = this;
    for (const b of this.beasts) {
      b.stun = Math.max(0, b.stun - dt);
      // It waits for whoever crosses its way.
      if (b.stun > 0 || this.mode === "fall" || this.walkers.some((w) => w.wait <= 0 && near(w, b, 22))) continue;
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
        const [tx, ty] = [Math.floor((nx + (b.kind === "b" ? edge : 0)) / 16), Math.floor((ny + (b.kind === "v" ? edge : 0)) / 16)];
        const c = this.at(tx, ty);
        if (isSolid(c) || c === "^" || this.crates.some((box) => box.tx === tx && box.ty === ty)) b.way *= -1;
        else [b.x, b.y] = [nx, ny];
      }
      if (near(b, { x: fox.x, y: fox.y }, 11)) this.hurt(b);
    }
    for (const mouse of this.mice) this.run(mouse, dt);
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
      return s.left > 0 && (s.young > 0 || !("#TGMg".includes(this.at(Math.floor(s.x / 16), Math.floor(s.y / 16))) || this.crates.some((box) => Math.abs(box.x - s.x) < 9 && Math.abs(box.y - s.y) < 9)));
    });
    if (this.spikesUp() && "^" === this.at(Math.floor(fox.x / 16), Math.floor((fox.y + 3) / 16))) this.hurt({ x: fox.x, y: fox.y - 1 });
  }

  spikesUp() {
    return this.mode !== "wave" && this.time % 2.6 > 1.5;
  }

  finish() {
    this.mode = "end";
    this.time = 0;
    this.iris = 1;
    play("won");
    this.tell({ end: true });
  }
}
