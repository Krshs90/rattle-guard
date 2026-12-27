// Verbatim, the golem: how it stands, walks, looks and talks. It only draws and
// moves. What it decides is up to the game.
import { COLORS as C, STONE, draw } from "./art.js";

const LOOK = { calm: C.c, sad: C.b, busy: C.y, no: C.r, happy: "#a8ffd0" };
// Its eyes, three wide and two high, or a line, or an arch.
const EYES = {
  open: ["###", "###"],
  half: ["...", "###"],
  shut: ["...", "...", "###"],
  happy: [".#.", "#.#"],
  no: ["#..", "###"],
};

export class Golem {
  constructor(mood = "calm") {
    this.x = 128;
    this.y = 15;
    this.home = mood;
    this.mood = mood;
    this.step = 0;
    this.isWalking = false;
    this.time = 0;
    // Where it looks, and the pixel that this gives. The pixel waits for a clear change, so an eye never trembles.
    this.gaze = { x: 0, y: 0.6 };
    this.eye = { x: 0, y: 1 };
    this.lid = 0;
    this.blinkIn = 2;
    this.no = 0;
    this.still = 0;
  }

  // One step of the clock. `to` is where it should stand, and `looks` what it looks at.
  update(dt, { to = 128, looks, mood = this.home, isIdle = false, fast = 1 }) {
    this.time += dt;
    this.mood = this.no > 0 ? "no" : mood;
    this.no = Math.max(0, this.no - dt);
    const way = to - this.x;
    this.isWalking = Math.abs(way) > 0.01;
    let landed = false;
    if (this.isWalking) {
      const far = Math.min(Math.abs(way), 44 * fast * dt);
      const before = Math.floor(this.step);
      this.x += Math.sign(way) * far;
      this.step = (this.step + far / 8) % 4;
      landed = Math.floor(this.step) !== before && Math.floor(this.step) % 2 === 0;
    } else this.step = 0;

    this.still = isIdle ? this.still + dt : 0;
    const wanted = this.mood === "busy"
      ? { x: Math.sin(this.time * 6) * 2, y: 1 }
      : { x: Math.max(-2, Math.min(2, (looks.x - this.x) / 26)), y: looks.y > this.y + 24 ? 1 : 0 };
    const ease = 1 - Math.exp(-dt * (this.mood === "busy" ? 16 : 8));
    for (const axis of ["x", "y"]) {
      this.gaze[axis] += (wanted[axis] - this.gaze[axis]) * ease;
      if (Math.abs(this.gaze[axis] - this.eye[axis]) > 0.62) this.eye[axis] = Math.round(this.gaze[axis]);
    }
    this.blinkIn -= dt;
    if (this.blinkIn <= -0.16) this.blinkIn = 2.4 + ((this.time * 7.3) % 2.8);
    return landed;
  }

  get isAsleep() {
    return this.still > 20;
  }

  eyes() {
    if (this.isAsleep) return EYES.shut;
    if (this.blinkIn < 0) return this.blinkIn < -0.04 && this.blinkIn > -0.12 ? EYES.shut : EYES.half;
    if (this.mood === "happy") return EYES.happy;
    if (this.mood === "sad") return EYES.half;
    if (this.mood === "no") return EYES.no;
    return EYES.open;
  }

  // Draws it at a place, or where it stands. `isTalking` moves its mouth.
  paint(ctx, { x = this.x, y = this.y, isTalking = false, isStill = false } = {}) {
    const [left, top] = [Math.round(x), Math.round(y)];
    const frame = isStill ? 0 : Math.floor(this.step);
    const isUp = !isStill && this.isWalking && frame % 2 === 1;
    const breath = isUp ? -1 : !this.isWalking && Math.sin(this.time * 2) > 0.2 ? 1 : 0;
    const lift = (n) => (!isStill && this.isWalking && frame === n ? -3 : 0);
    draw(ctx, STONE.footLeft, left - 9, top + 24 + lift(1));
    draw(ctx, STONE.footRight, left, top + 24 + lift(3));
    draw(ctx, STONE.body, left - 9, top + 12 + breath);
    const swing = isStill || !this.isWalking ? 0 : frame === 1 ? 1 : frame === 3 ? -1 : 0;
    draw(ctx, STONE.armLeft, left - 16, top + 12 + breath + Math.max(0, swing));
    draw(ctx, STONE.armRight, left + 9, top + 12 + breath + Math.max(0, -swing));
    const turn = this.no > 0 ? Math.round(Math.sin(this.time * 20) * 1.4) : 0;
    const drop = this.isAsleep ? 1 : 0;
    const [hx, hy] = [left + turn, top + breath + drop];
    draw(ctx, STONE.head, hx - 12, hy);
    const rows = this.eyes();
    const isShut = rows === EYES.shut;
    const eyeY = isShut ? 7 : 7 + this.eye.y;
    for (const side of [-7, 4]) {
      rows.forEach((row, r) => [...row].forEach((dot, i) => {
        if (dot !== "#") return;
        // A frown leans to the middle.
        const at = rows === EYES.no && side === 4 ? 2 - i : i;
        ctx.fillStyle = isShut ? C.h : r === 0 && at === 0 && rows === EYES.open ? C.w : LOOK[this.mood];
        ctx.fillRect(hx + side + this.eye.x + at, hy + eyeY + r, 1, 1);
      }));
    }
    if (isTalking && Math.floor(this.time * 11) % 3 !== 0) {
      ctx.fillStyle = C.k;
      ctx.fillRect(hx - 2, hy + 11, 4, 2);
    }
  }
}
