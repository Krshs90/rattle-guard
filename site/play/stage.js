// Draws the game: the room, what is in it, the light, the words and the clock.
// Nothing here changes how a room goes. That is in game.js.
import { COLORS as C, COURIERS, FOX, FOX_IDLE, SPRITES, STANDS, TABLES, TAIL, TAIL_UP, draw, plate, widthOf, write } from "./art.js";
import { FLOOR, THEMES, WIDTH, layer, noise, paintAir, paintDoor, paintGlow } from "./places.js";
import { HIGH, WIDE } from "./rooms.js";

export { WIDTH };
export const HEIGHT = 208;
export const HEARTS = 4;
export const calm = globalThis.matchMedia?.("(prefers-reduced-motion: reduce)");
// 83.42 as 1:23.4.
export const clockText = (seconds) => `${seconds >= 60 ? `${Math.floor(seconds / 60)}:${seconds % 60 < 10 ? "0" : ""}` : ""}${(Math.floor((seconds % 60) * 10) / 10).toFixed(1)}`;
export const near = (a, b, far) => Math.hypot(a.x - b.x, a.y - b.y) < far;
const ease = (t) => 1 - (1 - Math.max(0, Math.min(1, t))) ** 3;
// Between two spots, with a jump on the way.
const arc = (from, to, t, high = 14) => ({ x: from.x + (to.x - from.x) * ease(t), y: from.y + (to.y - from.y) * ease(t) - Math.sin(Math.max(0, Math.min(1, t)) * Math.PI) * high });

export class Stage {
  // It's drawn small, and then shown at a whole number of times its size, so that each pixel is as large as the next.
  constructor(canvas) {
    this.canvas = canvas;
    this.view = layer(WIDTH, HEIGHT);
    this.ctx = this.view.getContext("2d");
    this.screen = canvas.getContext("2d");
    this.dark = layer(WIDTH, FLOOR);
    this.size(1);
  }

  size(times) {
    if (this.canvas.width === WIDTH * times) return;
    this.canvas.width = WIDTH * times;
    this.canvas.height = HEIGHT * times;
  }

  paint() {
    const { ctx } = this;
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.imageSmoothingEnabled = false;
    ctx.fillStyle = C.k;
    ctx.fillRect(0, 0, WIDTH, HEIGHT);
    if (this.mode === "title") this.paintTitle();
    else if (this.mode === "end") this.paintEnd();
    else this.paintAll();
    this.screen.imageSmoothingEnabled = false;
    this.screen.drawImage(this.view, 0, 0, this.canvas.width, this.canvas.height);
  }

  paintAll() {
    const { ctx } = this;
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
      if (!calm?.matches) paintAir(ctx, this.room.theme, this.time);
      this.paintOver();
    }
    ctx.restore();
    this.paintWords();
    this.paintIris();
  }

  // The tiles of a room that is being made, with a letter on each stand.
  paintTiles() {
    const { ctx, spot, isPainting } = this;
    ctx.fillStyle = "rgba(255,255,255,.13)";
    if (isPainting) for (let x = 1; x < WIDE; x += 1) ctx.fillRect(x * 16, 0, 1, FLOOR);
    if (isPainting) for (let y = 1; y < HIGH; y += 1) ctx.fillRect(0, y * 16, WIDTH, 1);
    for (const c of this.crystals) plate(ctx, isPainting ? "ABCD"[c.n] : c.value.replaceAll(" ", ""), c.x, c.y - 27);
    if (!spot || !isPainting) return;
    ctx.strokeStyle = C.y;
    ctx.strokeRect(spot.x * 16 + 0.5, spot.y * 16 + 0.5, 15, 15);
  }

  paintGround() {
    const { ctx, room } = this;
    const theme = THEMES[room.theme];
    // They look out first, then come up, and go back down.
    const now = this.mode === "wave" ? 0.5 : this.time % 2.6;
    const high = Math.round(now > 1.5 ? Math.min(5, 2 + (now - 1.5) * 50) : now > 1.15 ? 2 : Math.max(0, 5 - now * 40));
    this.tiles.forEach((row, y) => row.forEach((c, x) => {
      const [px, py] = [x * 16, y * 16];
      if (c === "~") {
        ctx.fillStyle = theme.water[1];
        for (let i = 0; i < 2; i += 1) {
          const at = (noise(x, y, i) * 16 + this.time * 5) % 13;
          ctx.fillRect(px + Math.floor(at), py + 5 + i * 6, 3, 1);
        }
      }
      if (c === "=") draw(ctx, SPRITES.planks, px, py);
      if (c === "p") {
        const isHeld = near({ x: px + 8, y: py + 8 }, this.fox, 9) || this.crates.some((b) => near(b, { x: px + 8, y: py + 8 }, 6));
        draw(ctx, SPRITES.plate, px, py + 3 + (isHeld ? 1 : 0));
      }
      if (c !== "^" || !high) return;
      for (const [sx, sy] of [[4, 5], [11, 5], [4, 12], [11, 12]]) {
        ctx.fillStyle = C.k;
        ctx.fillRect(px + sx - 2, py + sy - high + 1, 4, high);
        ctx.fillRect(px + sx - 1, py + sy - high - 1, 2, 2);
        ctx.fillStyle = C.W;
        ctx.fillRect(px + sx - 1, py + sy - high + 1, 2, high - 1);
        ctx.fillStyle = C.w;
        ctx.fillRect(px + sx - 1, py + sy - high, 1, high);
      }
    }));
    paintDoor(ctx, room.theme, this.door, this.time);
    paintGlow(ctx, this.door);
    if (this.mark) {
      // Where a click sends the fox.
      const r = Math.round(3 + (0.45 - this.mark.left) * 9);
      ctx.fillStyle = C.y;
      for (const [sx, sy] of [[-1, -1], [1, -1], [-1, 1], [1, 1]]) {
        ctx.fillRect(Math.round(this.mark.x + sx * r) - (sx > 0 ? 1 : 0), Math.round(this.mark.y + sy * r), 2, 1);
        ctx.fillRect(Math.round(this.mark.x + sx * r), Math.round(this.mark.y + sy * r) - (sy > 0 ? 1 : 0), 1, 2);
      }
    }
  }

  shadow(x, y, w) {
    const { ctx } = this;
    ctx.fillStyle = "rgba(0,0,0,.3)";
    ctx.fillRect(Math.round(x - w / 2), Math.round(y), w, 3);
    ctx.fillRect(Math.round(x - w / 2 + 2), Math.round(y) - 1, w - 4, 5);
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
    const { golem } = this;
    const isTalking = this.words && this.words.shown < this.words.all && this.mode !== "edit";
    add(golem.y + 30, () => {
      this.shadow(golem.x, golem.y + 28, 28);
      golem.paint(ctx, { isTalking });
      if (golem.isAsleep) write(ctx, "Z", golem.x + 14 + Math.sin(this.time * 2) * 2, golem.y - 2, C.w);
    });
    add(62, () => {
      // The table, with what lies on it.
      this.shadow(128, 62, 32);
      draw(ctx, TABLES[room.theme], 110, 47);
      if (this.mode === "think" || this.mode === "stamp") {
        ctx.fillStyle = this.time * 8 % 2 < 1 ? C.y : C.w;
        ctx.fillRect(118, 51, 20, 1);
      }
      if (!this.given) return;
      const at = arc(this.given.at, { x: 128, y: 50 }, this.given.moved);
      this.item(this.given, at.x, at.y + (this.mode === "think" && this.given.moved >= 1 ? Math.round(Math.sin(this.time * 9)) : 0));
    });
    for (const c of this.crystals) {
      add(c.y + 7, () => {
        if (c.isLoose) {
          if (!c.isHere || c.at) return;
          this.shadow(c.x, c.y + 5, 8);
          this.item(c, c.x, c.y + 2 + Math.round(Math.sin(this.time * 3 + c.n)));
          return;
        }
        this.shadow(c.x, c.y + 9, 16);
        draw(ctx, STANDS[room.theme], c.x - 8, c.y - 6);
        if (!c.isHere || c.at) return;
        const lift = Math.round(Math.sin(this.time * 2.4 + c.n * 1.7) * 1.4);
        ctx.fillStyle = "rgba(20,18,31,.35)";
        ctx.fillRect(c.x - 3 + (lift < 0 ? 1 : 0), c.y - 3, lift < 0 ? 4 : 6, 1);
        this.item(c, c.x, c.y - 5 + lift);
        // A glint, now and then.
        const glint = (this.time * 0.6 + c.n * 0.37) % 1;
        if (glint < 0.12 && !c.isTablet) {
          ctx.fillStyle = "#fff";
          ctx.fillRect(c.x - 2, c.y - 13 + lift, 1, 3);
          ctx.fillRect(c.x - 3, c.y - 12 + lift, 3, 1);
        }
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
      if (w.does === "gone" || (w.does === "come" && w.wait > 0)) continue;
      add(w.y + 4, () => {
        // Up the steps it goes into the light.
        ctx.globalAlpha = w.does === "in" && w.y < 18 ? Math.max(0, (w.y - 4) / 14) : 1;
        this.shadow(w.x, w.y + 5, 9);
        const isStill = w.does === "ask";
        const frame = isStill ? 0 : Math.floor(w.step);
        draw(ctx, COURIERS[w.n % COURIERS.length][w.face][frame], w.x - 6, w.y - 7 - (frame % 2), { flip: w.face === "side" && w.flip });
        ctx.globalAlpha = 1;
      });
    }
    for (const box of this.crates) {
      add(box.y + 7, () => {
        this.shadow(box.x, box.y + 7, 16);
        draw(ctx, SPRITES.crate, box.x - 8, box.y - 8);
      });
    }
    this.tiles.forEach((row, y) => row.forEach((c, x) => {
      if (c !== "g") return;
      // The bars go down into the floor.
      const sunk = Math.round(this.gate * 13);
      add(y * 16 + 13, () => draw(ctx, SPRITES.gate.slice(0, SPRITES.gate.length - sunk), x * 16, y * 16 + sunk));
    }));
    for (const bell of this.bells) {
      add(bell.y + 7, () => {
        const tilt = bell.rings > 0 ? Math.round(Math.sin(bell.rings * 40) * 1.5) : 0;
        this.shadow(bell.x, bell.y + 7, 12);
        draw(ctx, SPRITES.bell, bell.x - 6 + tilt, bell.y - 6);
        ctx.fillStyle = C.k;
        ctx.fillRect(bell.x - 2 + tilt, bell.y - 2, 4, 1);
        if (bell.by > 0) ctx.fillRect(bell.x - 1 + tilt, bell.y - 3, 2, 3);
      });
    }
    for (const m of this.mice) {
      add(m.y + 4, () => {
        const isDown = m.stun > 0;
        const hop = Math.floor(m.step) % 2;
        this.shadow(m.x, m.y + 4, 12);
        const rows = hop ? SPRITES.mouse2 : SPRITES.mouse;
        draw(ctx, isDown ? [...rows].reverse() : rows, m.x - 8, m.y - 4 - (isDown ? 0 : hop), { flip: m.flip });
        if (m.crystal) this.item(m.crystal, m.x - (m.flip ? -2 : 2), m.y - 4 - hop);
      });
    }
    // The best run so far, as a fox that isn't there.
    const past = this.rival && this.mode !== "arrive" ? this.rival[Math.min(this.rival.length - 1, Math.floor(this.clock * 10))] : null;
    if (past) add(past[1] + 3, () => {
      const next = this.rival[Math.min(this.rival.length - 1, Math.floor(this.clock * 10) + 1)];
      const t = (this.clock * 10) % 1;
      ctx.globalAlpha = 0.38;
      draw(ctx, FOX.down[Math.floor(this.time * 8) % 4], past[0] + (next[0] - past[0]) * t - 6, past[1] + (next[1] - past[1]) * t - 8, { flat: C.c });
      ctx.globalAlpha = 1;
    });
    for (const g of this.ghosts) add(g.y - 1, () => {
      ctx.globalAlpha = g.left * 2;
      const rows = FOX[g.face][0];
      draw(ctx, rows, g.x - (g.face === "side" ? (g.flip ? 6 : 10) : 6), g.y - 8, { flip: g.face === "side" && g.flip, flat: C.o });
      ctx.globalAlpha = 1;
    });
    add(fox.y + 4, () => this.paintFox());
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

  paintFox() {
    const { ctx, fox } = this;
    if (this.mode === "fall") {
      // It lands on its back, and stays there for a moment.
      const t = Math.min(1, (1.1 - this.wait) * 3);
      this.shadow(fox.x, fox.y + 5, 10);
      draw(ctx, t < 0.5 ? FOX.down[0] : [...FOX.down[0]].reverse(), fox.x - 6, fox.y - 7 - Math.sin(t * Math.PI) * 14);
      if (t >= 1) for (const n of [0, 2, 4]) draw(ctx, SPRITES.coin2, fox.x - 3 + Math.cos(this.time * 5 + n * 1.05) * 8, fox.y - 12 + Math.sin(this.time * 5 + n * 1.05) * 3, { flat: C.y });
      return;
    }
    if (fox.safe > 0 && fox.dash === 0 && this.time * 14 % 2 < 1 && this.hearts < HEARTS) return;
    ctx.globalAlpha = this.mode === "leave" && fox.y < 16 ? Math.max(0, (fox.y - 2) / 14) : 1;
    this.shadow(fox.x, fox.y + 5, 10);
    const isSide = fox.face === "side";
    const frame = Math.floor(fox.step);
    const hop = frame % 2;
    // At rest it breathes, and blinks now and then.
    const rest = fox.still > 0.25 ? (fox.still % 3.1 > 2.95 ? 2 : fox.still * 1.4 % 2 < 1 ? 1 : 0) : 0;
    const rows = fox.still > 0 ? FOX_IDLE[fox.face][rest] : FOX[fox.face][frame];
    const spot = fox.wet ? arc(fox.wet, fox, fox.wet.t, 16) : fox;
    const [x, y] = [Math.round(spot.x), Math.round(spot.y)];
    const sway = fox.still > 0 ? Math.round(Math.sin(this.time * 3)) : hop ? (frame === 1 ? 1 : -1) : 0;
    if (fox.face === "down" && fox.swing === 0) draw(ctx, TAIL_UP, x + 3 + sway, y - 4 - hop);
    draw(ctx, rows, x - (isSide ? (fox.flip ? 6 : 10) : 6), y - 8 - hop, { flip: isSide && fox.flip });
    if (fox.face === "up" && fox.swing === 0) draw(ctx, TAIL, x - 3 + sway, y - hop);
    if (fox.hold) {
      const at = arc(fox.hold.at, { x: fox.x, y: fox.y - 11 - hop }, fox.hold.moved, 8);
      this.item(fox.hold, fox.hold.moved >= 1 ? x : at.x, fox.hold.moved >= 1 ? y - 11 - hop : at.y);
    }
    if (fox.swing > 0) this.tail();
    ctx.globalAlpha = 1;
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
    light(128, 34, 50 + this.door * 24, 1);
    light(this.golem.x, 34, 40, 0.8);
    for (const w of this.walkers) if (w.does !== "gone" && !(w.does === "come" && w.wait > 0)) light(w.x, w.y, 24, 0.9);
    for (const c of this.crystals) if (!c.isLoose || c.isHere) light(c.x, c.y - 4, 27, 0.9);
    for (const m of this.mice) light(m.x, m.y - 4, m.crystal ? 22 : 12, 0.9);
    for (const b of this.bells) light(b.x, b.y, 18, 0.8);
    for (const b of this.crates) light(b.x, b.y, 14, 0.7);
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
      if (c.at) continue;
      if (c.isLoose) {
        plate(ctx, c.value.replaceAll(" ", ""), c.x, c.y - 21, C.w, reach === c ? C.y : C.K);
        continue;
      }
      if (c.isTablet) plate(ctx, String(c.n + 1), c.x, c.y - 26, C.w, reach === c ? C.y : C.K);
      else plate(ctx, c.value.replaceAll(" ", ""), c.x, c.y - 27, C.w, reach === c ? C.y : C.K);
    }
    for (const m of this.mice) if (m.crystal) plate(ctx, m.crystal.value.replaceAll(" ", ""), m.x, m.y - 26, C.w, C.K);
    if (fox.hold && (!fox.hold.isTablet || fox.hold.list) && this.mode !== "arrive") plate(ctx, fox.hold.value.replaceAll(" ", ""), fox.x, fox.y - 32, C.y, C.Y);
    for (const w of this.walkers) {
      const isThere = w.does === "ask" || (w.does === "come" && w.wait <= 0);
      if (isThere) plate(ctx, w.text.replaceAll(" ", "").replace("=", " = "), w.x, w.y - 21, C.w, w.does === "ask" ? C.y : C.K);
      else if ((w.does === "in" && w.y > 20) || w.does === "out") draw(ctx, w.passes ? SPRITES.yes : SPRITES.no, w.x - 5, w.y - 19);
    }
    // What flies back to its stand, and the coins on their way up.
    for (const c of this.crystals) {
      if (!c.at) continue;
      const at = arc(c.at, { x: c.x, y: c.y - 5 }, c.moved, 18);
      this.item(c, at.x, at.y);
    }
    this.coins.forEach((coin, i) => {
      if (coin.isHere || !(coin.moved < 1)) return;
      const t = coin.moved ** 2;
      draw(ctx, SPRITES.coin, coin.x - 3 + (WIDTH - 11 - i * 8 - coin.x + 3) * t, coin.y - 4 - Math.sin(coin.moved * 3.1) * 8 + (4 - coin.y + 4) * t);
    });
    if (this.showsTime) {
      const text = `${this.before ? `RUN ${clockText(this.before + this.clock)}  ROOM ` : ""}${clockText(this.clock)}`;
      plate(ctx, text, WIDTH - 5 - widthOf(text) / 2, 15, C.w, C.K);
    }
    if (this.mode === "wave" && !this.hurry) plate(ctx, this.isTouch ? "A: FASTER" : "SPACE: FASTER", 222, FLOOR - 13, C.W, C.K);
    if (reach) plate(ctx, this.isTouch ? "A" : reach.tx ? "PUSH" : "SPACE", reach.table ? fox.x : reach.x, reach.table ? fox.y + 11 : reach.y + 12, C.y, C.Y);
    for (const f of this.floats) plate(ctx, f.text, f.x, f.y, f.color, f.color);
    if (this.isOpen && this.mode === "walk" && this.door === 1) {
      const y = 22 + Math.round(Math.sin(this.time * 5) * 1.5);
      for (const [color, by] of [[C.k, 1], [C.y, 0]]) {
        ctx.fillStyle = color;
        for (const i of [0, 1, 2, 3]) ctx.fillRect(127 - i, y + i + by, 2 + i * 2, 1);
        ctx.fillRect(126, y + 4 + by, 4, 3);
      }
    }
    if (this.mode === "stamp" && this.stamp > 0) {
      // It comes down large, and stays.
      const size = this.stamp < 0.05 && !calm?.matches ? 5 : this.stamp < 0.1 && !calm?.matches ? 4 : 3;
      const width = widthOf("PROVED") * size;
      const [x, y] = [Math.round(128 - width / 2), 110 - Math.round(size * 2.5)];
      const box = (color, by) => { ctx.fillStyle = color; ctx.fillRect(x - by, y - by, width + by * 2, size * 5 + by * 2); };
      box(C.k, 11);
      box(C.e, 9);
      box(C.k, 7);
      box("#123a2b", 6);
      write(ctx, "PROVED", x + 1, y + 1, C.k, size);
      write(ctx, "PROVED", x, y, C.e, size);
    }
    ctx.fillStyle = "rgba(20,18,31,.72)";
    ctx.fillRect(2, 2, HEARTS * 9 + 2, 11);
    if (this.coins.length) ctx.fillRect(WIDTH - 5 - this.coins.length * 8, 2, this.coins.length * 8 + 3, 10);
    for (let i = 0; i < HEARTS; i += 1) draw(ctx, i < this.hearts ? SPRITES.heart : SPRITES.heartOff, 4 + i * 9, 4);
    this.coins.forEach((coin, i) => draw(ctx, SPRITES.coin, WIDTH - 11 - i * 8, 4, { flat: coin.isHere || coin.moved < 1 ? C.K : undefined }));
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
    this.golem.paint(ctx, { x: 20, y: FLOOR + 6, isStill: true, isTalking: words && words.shown < words.all && this.mode !== "edit" });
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

  titleFox() {
    return 64 + Math.sin(this.time * 0.6) * 14;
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
    const fox = { x: this.titleFox(), y: 172 };
    this.shadow(128, 169, 28);
    this.golem.paint(ctx, { x: 128, y: 141 });
    const isLeft = Math.cos(this.time * 0.6) < 0;
    this.shadow(fox.x, fox.y + 5, 10);
    draw(ctx, FOX.side[Math.floor(this.time * 5) % 4], fox.x - (isLeft ? 6 : 10), fox.y - 8, { flip: isLeft });
    draw(ctx, SPRITES.gem1, fox.x - 5, fox.y - 21);
    if (this.time % 1.4 < 1) big(this.isTouch ? "TAP TO PLAY" : "PRESS SPACE", 192, C.y, 1);
  }

  paintEnd() {
    const { ctx } = this;
    this.sky();
    const line = (text, y, color, size = 1) => write(ctx, text, Math.round((WIDTH - widthOf(text) * size) / 2), y, color, size);
    line("VERBATIM KEEPS THE DOOR.", 40, C.w);
    if (this.time > 1.6) line("IT STILL TAKES EVERY WORD LITERALLY.", 54, C.W);
    if (this.time > 3.4) line("SO SOMEBODY HAS TO READ THEM.", 68, C.y);
    // A small fire, and two friends.
    this.shadow(154, 168, 28);
    this.golem.paint(ctx, { x: 154, y: 140 });
    this.shadow(100, 175, 10);
    draw(ctx, FOX_IDLE.side[this.time * 1.4 % 2 < 1 ? 1 : 0], 90, 162);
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
