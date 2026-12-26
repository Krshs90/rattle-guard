// The pictures of the game, drawn for it as text. One letter is one pixel.
export const COLORS = {
  k: "#14121f", K: "#2a2740", w: "#f4f1e8", W: "#c9c4d4", g: "#8e8aa6", G: "#5d5a78", h: "#6f6b8c",
  b: "#38bdf8", B: "#1d7fc4", n: "#155a93", f: "#ffd9b0", F: "#e0a679", y: "#ffd34d", Y: "#d9962b",
  r: "#f0566a", R: "#a92c4c", e: "#53d68a", E: "#23925d", d: "#166347", p: "#b884f5", P: "#7a48c2", o: "#ff9d4d", O: "#c85d25",
  c: "#8ff0ff", s: "#3b3856", S: "#4a4668", m: "#6b4a3a", M: "#4b3230",
};

const FOX_DOWN = [
  ".kk......kk.",
  "kOok....koOk",
  "kOookkkkooOk",
  "kooooooooook",
  "kooooooooook",
  "kookooookook",
  "kwwkwoowkwwk",
  ".kwwwkkwwwk.",
  "..kkwwwwkk..",
  "..krrrrrrk..",
  ".kooowwoook.",
  ".kkowwwwokk.",
];
const FOX_UP = [
  ".kk......kk.",
  "kook....kook",
  "kooOkkkkOook",
  "kooooooooook",
  "kooooooooook",
  "koooooooOook",
  "kOooooooooOk",
  ".kOOooooOOk.",
  "..kkOOOOkk..",
  "..krrrrrrk..",
  ".koookkoook.",
  ".kkokwwkokk.",
];
const FOX_SIDE = [
  ".......kk.kk....",
  "......kOokoOk...",
  "......kooooook..",
  ".....koooooooook",
  ".....kooooookook",
  ".kk..koooowwwwkk",
  "kook..kwwwwwwk..",
  "koook..kkkkkk...",
  "kwoook.krrrrk...",
  "kwwoookoooowk...",
  ".kkwooooooowk...",
  "...kkkooooowk...",
];
const FRONT = [["..kOkkkkOk..", "..kkk..kkk.."], ["..kOkkkkkk..", "..kkk......."], ["..kkkkkkOk..", ".......kkk.."]];
const SIDE = [[".....kOkkkOk....", ".....kkk.kkk...."], ["....kOkk.kOk....", "....kkk...kkk..."], ["......kOkOk.....", "......kkkkk....."]];

const GOLEM = [
  "................................",
  "......kkkkkkkkkkkkkkkkkkkk......",
  ".....kWWeeEWWWWWWWWWWgWWWWk.....",
  "....kWgEeEggggggggggggkgggWk....",
  "....kWEggggGggggggggGgGkggWk....",
  "....kWggGGGGGGggggGGGGGGkgWk....",
  "....kgGkkkkkkkggggkkkkkkkGgk....",
  "....kgkKKKKKKKkggkKKKKKKKkgk....",
  "....kgkKKKKKKKkggkKKKKKKKkgk....",
  "....kgGkkkkkkkgGGgkkkkkkkGgk....",
  "....kGggggggggGGGGggggggggGk....",
  "....kkGGGgggggkkkkgggggGGGkk....",
  "..kkkkkGGGGGGGGGGGGGGGGGGkkkkk..",
  ".kWWWWkkkkkkkkkkkkkkkkkkkkWWWWk.",
  "kWeeEgGkWWWWWWWWWWWWWWWWkGggggWk",
  "kEeggGGkWwwwwwwwwwwwwwwWkGGgggWk",
  "kggEgGGkWwkkkkkwwkkkkkwWkGGgkggk",
  "kgggGGGkWwwwwwwwwwwwwwwWkGGGgkgk",
  "kGgGGGkgkwkkkwkkkkwkkkwkgkGGkgGk",
  "kGGGGk.gkwwwwwwwwwwwwwwkg.kGGGGk",
  ".kkkkk.gkwkkkkkwwkkkkkwkg.kkkkk.",
  ".kWggk.gkwwwwwwwwwwwwwwkg.kggWk.",
  "kWgggGkgkkkkkkkkkkkkkkkkgkGgggWk",
  "kWggGGkgGGGGGGGGGGGGGGGGgkGGggWk",
  "kgggGGkkkkkkkkkkkkkkkkkkkkGGgggk",
  "kggGGGk.kWgggGGkkGGgggWk.kGGGggk",
  "kGGGGGk.kWggGGGkkGGGgkWk.kGGGGGk",
  ".kkkkk..kgggGGGkkGGGggkk..kkkkk.",
  ".......kWggggGGkkGGggggWk.......",
  ".......kkkkkkkkkkkkkkkkkk.......",
];
const BEETLE = [
  ".kk......kk.",
  "...kk..kk...",
  "..kkrrrrkk..",
  ".krrwkkwrrk.",
  "krRrrkkrrRrk",
  "krrrrkkrrrrk",
  "krRrrkkrrRrk",
  ".krrrkkrrrk.",
  "..kRRkkRRk..",
  "k..kkkkkk..k",
];
const BEETLE_2 = [
  "..kk....kk..",
  "...kk..kk...",
  "..kkrrrrkk..",
  "kkrrwkkwrrkk",
  ".rRrrkkrrRr.",
  "krrrrkkrrrrk",
  ".rRrrkkrrRr.",
  "kkrrrkkrrrkk",
  "..kRRkkRRk..",
  "...kkkkkk...",
];
const MOTH = [
  "kkk......kkk",
  "kWWkk..kkWWk",
  "kWywWkkWwyWk",
  ".kWwWmmWwWk.",
  "..kWWmmWWk..",
  ".kWwWmmWwWk.",
  "..kkkMMkkk..",
  ".....kk.....",
];
const MOTH_2 = [
  "....k..k....",
  "..kk.kk.kk..",
  "..kWkmmkWk..",
  "..kWWmmWWk..",
  "..kywmmwyk..",
  "..kWWmmWWk..",
  "...kkMMkk...",
  ".....kk.....",
];
const EYE = [
  "...kkkkkk...",
  ".kkGGGGGGkk.",
  ".kGkkkkkkGk.",
  "kGkwwwwwwkGk",
  "kGkwwrrwwkGk",
  "kGkwrkkrwkGk",
  "kGkwrkkrwkGk",
  "kGkwwrrwwkGk",
  ".kGkkkkkkGk.",
  ".kkGGGGGGkk.",
  "..kgggggGk..",
  "..kkkkkkkk..",
];
const CRYSTAL = [
  "....kk....",
  "...k12k...",
  "..k1122k..",
  ".k111223k.",
  ".k112223k.",
  ".k112233k.",
  ".k122233k.",
  "..k2233k..",
  "...k33k...",
  "....kk....",
];
const COIN = [
  [".kkkk.", "kywyYk", "kwyyYk", "kyyyYk", "kyyYYk", ".kkkk."],
  ["..kk..", ".kwYk.", ".kyYk.", ".kyYk.", ".kyYk.", "..kk.."],
];
const HEART = [".kk.kk.", "krrkrrk", "krwrrrk", "krrrrrk", ".krrrk.", "..krk..", "...k..."];
const HEART_OFF = HEART.map((row) => row.replace(/[rw]/g, "K"));
const STAR = ["...k...", "..kyk..", "kkkykkk", "kyyyyyk", ".kyyyk.", "kyykyyk", "kkk.kkk"];
const STAR_OFF = STAR.map((row) => row.replace(/y/g, "K"));
const COURIER = [
  "...kkkk...",
  "..kwwwwk..",
  ".kwkwwkwk.",
  ".kwkwwkwk.",
  "..kwwwwk..",
  ".kkbbbbkk.",
  "kwkbbbbkwk",
  ".kkbbbbkk.",
  "..kBkkBk..",
  "..kk..kk..",
];
const TABLET = [
  ".kkkkkkkkkk.",
  "kwwwwwwwwwWk",
  "kwkkkkkwwwWk",
  "kwwwwwwwwwWk",
  "kwkkkwkkwwWk",
  "kwwwwwwwwwWk",
  "kwkkkkkkwwWk",
  "kWWWWWWWWWWk",
  ".kkkkkkkkkk.",
];
const TREE = [
  "....kkkkkk....",
  "..kkeeeeeekk..",
  ".keeeEeeeeeek.",
  ".keEeeeeEeeek.",
  "keeeeeEeeeeEEk",
  "keeEeeeeeEeeEk",
  "kEeeeEeeeeeEEk",
  "kEEeeeeEeeEEEk",
  ".kEEEeeeEEEEk.",
  "..kdEEEEEEdk..",
  "...kkddddkk...",
  ".....kmMk.....",
  ".....kmMk.....",
  "....kmmMMk....",
  "....kkkkkk....",
];
const PILLAR = [
  ".kkkkkkkkkkkk.",
  "kWWWWWWWWWWWGk",
  "kgggggggggggGk",
  ".kkkkkkkkkkkk.",
  "..kWgggGGGGk..",
  "..kWgggGgGGk..",
  "..kWggGGgGGk..",
  "..kWgggGGGGk..",
  "..kWggGGgGGk..",
  "..kWgggGgGGk..",
  "..kWgggGGGGk..",
  ".kkkkkkkkkkkk.",
  "kWgggggggGGGGk",
  "kGGGGGGGGGGGGk",
  ".kkkkkkkkkkkk.",
];
const BOOKS = [
  "..kkkkkkkkk...",
  ".krrrrrrrrwk..",
  ".kRRRRRRRRWk..",
  "..kkkkkkkkkkk.",
  "..kbbbbbbbbwk.",
  "..kBBBBBBBBWk.",
  ".kkkkkkkkkkk..",
  "kyyyyyyyyyywk.",
  "kYYYYYYYYYYWk.",
  ".kkkkkkkkkkkk.",
  ".keeeeeeeeeewk",
  ".kEEEEEEEEEEWk",
  "..kkkkkkkkkkk.",
];
const ANVIL = [
  "..............",
  "kkkkkkkkkkkkk.",
  "kWWWWWWWWWWWWk",
  "kgggggggggggk.",
  ".kkggggggkkk..",
  "...kgGGGk.....",
  "...kgGGGk.....",
  "..kkgGGGkk....",
  ".kWgggGGGGk...",
  ".kGGGGGGGGk...",
  ".kkkkkkkkkk...",
];
const PAPER = [".kkkkkk.", "kwwwwwwk", "kwkkkwwk", "kwwwwwwk", "kwkkkkwk", "kwwwwwwk", ".kkkkkk."];

export const FOX = {
  down: [0, 1, 0, 2].map((i) => [...FOX_DOWN, ...FRONT[i]]),
  up: [0, 1, 0, 2].map((i) => [...FOX_UP, ...FRONT[i]]),
  side: [0, 1, 0, 2].map((i) => [...FOX_SIDE, ...SIDE[i]]),
};
export const SPRITES = {
  golem: GOLEM, beetle: BEETLE, beetle2: BEETLE_2, moth: MOTH, moth2: MOTH_2, eye: EYE, coin: COIN[0], coin2: COIN[1],
  heart: HEART, heartOff: HEART_OFF, star: STAR, starOff: STAR_OFF, courier: COURIER, tablet: TABLET, paper: PAPER,
  garden: TREE, archive: BOOKS, foundry: ANVIL, vault: PILLAR,
};
// The four colors that a value can have. They say nothing about whether it is right.
const GEMS = [["c", "b", "n"], ["w", "p", "P"], ["w", "o", "O"], ["w", "e", "E"]];
GEMS.forEach(([one, two, three], i) => {
  SPRITES[`gem${i}`] = CRYSTAL.map((row) => row.replace(/1/g, one).replace(/2/g, two).replace(/3/g, three));
});

const made = new Map();
// A sprite as a small canvas, so that it's painted only once. `flat` makes it one color.
function picture(rows, flat) {
  const key = flat ?? "";
  let kinds = made.get(rows);
  if (!kinds) made.set(rows, (kinds = new Map()));
  if (!kinds.has(key)) {
    const canvas = document.createElement("canvas");
    canvas.width = Math.max(...rows.map((row) => row.length));
    canvas.height = rows.length;
    const ctx = canvas.getContext("2d");
    rows.forEach((row, y) => [...row].forEach((c, x) => {
      if (c === ".") return;
      ctx.fillStyle = flat ?? COLORS[c];
      ctx.fillRect(x, y, 1, 1);
    }));
    kinds.set(key, canvas);
  }
  return kinds.get(key);
}
export function draw(ctx, rows, x, y, { flip = false, flat } = {}) {
  const image = picture(rows, flat);
  if (!flip) return ctx.drawImage(image, Math.round(x), Math.round(y));
  ctx.save();
  ctx.translate(Math.round(x) + image.width, Math.round(y));
  ctx.scale(-1, 1);
  ctx.drawImage(image, 0, 0);
  ctx.restore();
}

// Letters of 5 rows and up to 5 columns. Small ones look like capitals.
const FONT = {
  A: ".##.,#..#,####,#..#,#..#", B: "###.,#..#,###.,#..#,###.", C: ".###,#...,#...,#...,.###", D: "###.,#..#,#..#,#..#,###.",
  E: "####,#...,###.,#...,####", F: "####,#...,###.,#...,#...", G: ".###,#...,#.##,#..#,.###", H: "#..#,#..#,####,#..#,#..#",
  I: "###,.#.,.#.,.#.,###", J: "..##,...#,...#,#..#,.##.", K: "#..#,#.#.,##..,#.#.,#..#", L: "#...,#...,#...,#...,####",
  M: "#...#,##.##,#.#.#,#...#,#...#", N: "#..#,##.#,#.##,#..#,#..#", O: ".##.,#..#,#..#,#..#,.##.", P: "###.,#..#,###.,#...,#...",
  Q: ".##.,#..#,#..#,#.#.,.#.#", R: "###.,#..#,###.,#.#.,#..#", S: ".###,#...,.##.,...#,###.", T: "###,.#.,.#.,.#.,.#.",
  U: "#..#,#..#,#..#,#..#,.##.", V: "#.#,#.#,#.#,#.#,.#.", W: "#...#,#...#,#.#.#,##.##,#...#", X: "#.#,#.#,.#.,#.#,#.#",
  Y: "#.#,#.#,.#.,.#.,.#.", Z: "####,...#,.##.,#...,####",
  0: ".##.,#.##,##.#,#..#,.##.", 1: ".#.,##.,.#.,.#.,###", 2: "###.,...#,.##.,#...,####", 3: "###.,...#,.##.,...#,###.",
  4: "#..#,#..#,####,...#,...#", 5: "####,#...,###.,...#,###.", 6: ".##.,#...,###.,#..#,.##.", 7: "####,...#,..#.,.#..,.#..",
  8: ".##.,#..#,.##.,#..#,.##.", 9: ".##.,#..#,.###,...#,.##.",
  "[": "##,#.,#.,#.,##", "]": "##,.#,.#,.#,##", "(": ".#,#.,#.,#.,.#", ")": "#.,.#,.#,.#,#.", ",": "..,..,..,.#,#.", ".": ".,.,.,.,#",
  "!": "#,#,#,.,#", "?": "##.,..#,.#.,...,.#.", ":": ".,#,.,#,.", "-": "...,...,###,...,...", "=": "...,###,...,###,...", "'": "#,#,.,.,.",
  "/": "..#,..#,.#.,#..,#..", "+": "...,.#.,###,.#.,...", "≤": "..#,.#.,#..,.#.,###", ">": "#..,.#.,..#,.#.,#..", " ": "..,..,..,..,..",
};
const glyphs = Object.fromEntries(Object.entries(FONT).map(([c, rows]) => [c, rows.split(",")]));
const glyph = (c) => glyphs[c.toUpperCase()] ?? glyphs["?"];
export const widthOf = (text) => [...text].reduce((n, c) => n + glyph(c)[0].length + 1, -1);
export function write(ctx, text, x, y, color = COLORS.w, size = 1) {
  ctx.fillStyle = color;
  let at = Math.round(x);
  const top = Math.round(y);
  for (const c of text) {
    const rows = glyph(c);
    rows.forEach((row, r) => [...row].forEach((dot, i) => {
      if (dot === "#") ctx.fillRect(at + i * size, top + r * size, size, size);
    }));
    at += (rows[0].length + 1) * size;
  }
}
// Text in the middle of x, on a dark plate.
export function plate(ctx, text, x, y, color = COLORS.w, edge = COLORS.K) {
  const width = widthOf(text) + 6;
  const left = Math.max(2, Math.min(254 - width, Math.round(x - width / 2)));
  ctx.fillStyle = edge;
  ctx.fillRect(left, Math.round(y), width, 11);
  ctx.fillStyle = COLORS.k;
  ctx.fillRect(left + 1, Math.round(y) + 1, width - 2, 9);
  write(ctx, text, left + 3, y + 3, color);
}
