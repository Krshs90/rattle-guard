// The places of the game: their colors, their floors and walls, the door behind the golem and the air.
import { COLORS as C } from "./art.js";
import { HIGH, WIDE } from "./rooms.js";

export const WIDTH = WIDE * 16;
export const FLOOR = HIGH * 16;

// Each place has its own light and colors: floor, floor's lines, wall, wall's top, wall's lines, and the dark.
export const THEMES = {
  garden: { floor: "#2f5d50", dot: "#3b7461", line: "#27503f", wall: "#24413c", top: "#4f8f74", edge: "#16292b", night: "8,20,32", water: ["#1f5a78", "#3b8db0"] },
  archive: { floor: "#6a4636", dot: "#7b5440", line: "#573729", wall: "#3a2529", top: "#8d5b3f", edge: "#201519", night: "20,10,18", water: ["#30304f", "#4d4d78"] },
  foundry: { floor: "#4a3b45", dot: "#574753", line: "#3b2f39", wall: "#2c2230", top: "#8a4a3a", edge: "#171019", night: "24,6,8", water: ["#c0451f", "#ffab40"] },
  vault: { floor: "#36476e", dot: "#445884", line: "#2c3a5c", wall: "#222c4c", top: "#7f95c4", edge: "#121831", night: "6,8,28", water: ["#1f5a78", "#3b8db0"] },
};

export const noise = (x, y, n = 0) => {
  const v = Math.sin(x * 127.1 + y * 311.7 + n * 74.7) * 43758.5453;
  return v - Math.floor(v);
};
export function layer(width, height) {
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  return canvas;
}

export function paintRoom(room) {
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
          // A flower: four petals, and a leaf.
          const petal = noise(x, y, 41) > 0.5 ? "#e8b7d0" : "#c9e3f2";
          for (const [dx, dy] of [[1, 0], [0, 1], [2, 1], [1, 2]]) box(petal, px + 6 + dx, py + 5 + dy, 1, 1);
          box(C.y, px + 7, py + 6, 1, 1);
          box(C.E, px + 7, py + 8, 1, 2);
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
  const way = wayIn(room);
  if (way) {
    // The door that the fox comes through, and everybody else.
    const [px, py] = [way * 16, (HIGH - 1) * 16];
    box(C.k, px - 4, py, 24, 16);
    box(theme.top, px - 4, py, 24, 2);
    box(theme.top, px - 3, py + 2, 3, 14);
    box(theme.top, px + 16, py + 2, 3, 14);
    box(theme.floor, px, py, 16, 5);
    box(theme.line, px, py + 5, 16, 5);
    box(theme.edge, px, py + 10, 16, 6);
    box(theme.edge, px, py + 5, 16, 1);
    box(C.k, px, py + 10, 16, 1);
  }
  return canvas;
}

// The column of the door below, or null if the fox doesn't start in front of the wall.
export function wayIn(room) {
  const x = room.map[HIGH - 2].indexOf("@");
  return x > 0 ? x : null;
}

const LEAVES = {
  garden: ["#7a5441", "#8f6549", "#4b3230", "#53d68a"],
  archive: ["#6e3b2e", "#8a4d3a", "#43211c", "#ffd34d"],
  foundry: ["#4c4a5c", "#65627a", "#2d2b3a", "#ff9d4d"],
  vault: ["#53628f", "#6d7eb0", "#33406a", "#ffd34d"],
};
// The door behind the golem, `open` from 0 to 1. Its two halves slide into the wall.
export function paintDoor(ctx, place, open, time) {
  const theme = THEMES[place];
  const [wood, light, dark, shine] = LEAVES[place];
  const box = (color, x, y, w, h) => { ctx.fillStyle = color; ctx.fillRect(x, y, w, h); };
  box(C.k, 109, 0, 38, 18);
  if (open > 0) {
    box("#d9962b", 115, 4, 26, 13);
    box("#ffd34d", 117, 6, 22, 11);
    box("#fff3c4", 121, 8 + (Math.sin(time * 3) > 0 ? 0 : 1), 14, 9);
    // Steps that lead up into the light.
    box("#d9962b", 115, 15, 26, 1);
    box("#e8ae45", 117, 12, 22, 1);
  }
  const slide = Math.round(open * 13);
  if (slide < 13) {
    ctx.save();
    ctx.beginPath();
    ctx.rect(115, 4, 26, 13);
    ctx.clip();
    for (const side of [-1, 1]) {
      const x = side < 0 ? 115 - slide : 128 + slide;
      box(wood, x, 4, 13, 13);
      for (const n of [0, 4, 8]) {
        box(light, x + n + 1, 4, 1, 13);
        box(dark, x + n + 4, 4, 1, 13);
      }
      box(C.k, side < 0 ? x + 12 : x, 4, 1, 13);
      for (const y of [6, 13]) {
        box(dark, x, y, 13, 2);
        box(C.g, x, y, 13, 1);
        for (const n of [2, 9]) box(C.W, x + n, y, 1, 1);
      }
      box(shine, side < 0 ? x + 9 : x + 2, 10, 2, 2);
    }
    ctx.restore();
  }
  // The arch, in blocks of stone, with a light that shows whether it's open.
  for (const x of [110, 142]) {
    for (let y = 1; y < 17; y += 4) {
      box(theme.top, x, y, 4, 3);
      box(theme.wall, x + 3, y, 1, 3);
    }
  }
  for (let x = 114; x < 142; x += 7) box(theme.top, x, 0, 6, 3);
  box(C.k, 124, 0, 8, 5);
  box(open > 0.5 ? C.e : C.R, 126, 1, 4, 3);
  box(open > 0.5 ? "#c9ffe0" : C.r, 126, 1, 2, 1);
}

// The light that falls out of the open door.
export function paintGlow(ctx, open) {
  if (open <= 0) return;
  const wide = Math.round(open * 13);
  ctx.fillStyle = "rgba(255,220,130,.09)";
  for (let n = 0; n < 3; n += 1) for (let y = 17; y < 46 + n * 10; y += 2) ctx.fillRect(128 - wide - Math.floor((y - 17) / 5) - n, y, (wide + Math.floor((y - 17) / 5) + n) * 2, 2);
}

const AIR = { garden: ["#d8ff8a", 9], archive: ["#e8c9a0", 12], foundry: ["#ff9d4d", 14], vault: ["#cfe0ff", 11] };
// What is in the air: fireflies, dust, sparks, or cold light.
export function paintAir(ctx, place, time) {
  const [color, count] = AIR[place];
  ctx.fillStyle = color;
  for (let i = 0; i < count; i += 1) {
    const life = (time * (0.12 + noise(i, 1) * 0.1) + noise(i, 2)) % 1;
    const rise = place === "foundry" ? life * 90 : place === "archive" ? -life * 26 : Math.sin(time * 0.7 + i * 2) * 9;
    const x = 20 + noise(i, 3) * 216 + Math.sin(time * (0.5 + noise(i, 4)) + i) * 9;
    const y = 30 + noise(i, 5) * 124 - rise;
    ctx.globalAlpha = Math.sin(life * Math.PI) * (place === "archive" ? 0.35 : 0.75);
    if (y > 18 && y < FLOOR - 4) ctx.fillRect(Math.round(x), Math.round(y), 1, 1);
  }
  ctx.globalAlpha = 1;
}
