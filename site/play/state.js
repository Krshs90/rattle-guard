// What is done, and what both versions of the game make their pages with.
import { draw } from "./art.js";
import { LEVELS } from "./levels.js";

const KEY = "rattle-guard-play";

export function el(tag, props = {}, children = []) {
  const node = document.createElement(tag);
  for (const [key, value] of Object.entries(props)) {
    if (key === "onClick") node.addEventListener("click", value);
    else if (key.startsWith("aria-") || key.startsWith("data-") || key === "role" || key === "for") node.setAttribute(key, value);
    else node[key] = value;
  }
  node.append(...children);
  return node;
}

// It stays in this browser, if it lets a page keep anything.
function saved() {
  const isTime = (n) => typeof n === "number" && n > 0 && n < 36000;
  const isLevel = (n) => Number.isInteger(n) && n >= 0 && n < LEVELS.length;
  try {
    const { done = [], stars = [], tries = 0, best = [], run = null, sound = true, music = false, isPlain = false, isTimed = false } = JSON.parse(localStorage.getItem(KEY) ?? "{}");
    return {
      done: new Set(done.filter(isLevel)),
      stars: new Map(stars.filter(([n, got]) => isLevel(n) && Number.isInteger(got) && got >= 0 && got < 8)),
      tries: Number.isSafeInteger(tries) && tries >= 0 ? tries : 0,
      // The best time in each room, in seconds, and the best whole run with the time of each room.
      best: new Map(best.filter(([n, time]) => isLevel(n) && isTime(time))),
      run: Array.isArray(run) && run.length === LEVELS.length && run.every(isTime) ? run : null,
      isTimed: isTimed === true,
      sound: sound !== false,
      music: music === true,
      isPlain: isPlain === true,
    };
  } catch (_) {
    return { done: new Set(), stars: new Map(), tries: 0, best: new Map(), run: null, isTimed: false, sound: true, music: false, isPlain: false };
  }
}
export const state = saved();
export const save = () => {
  try {
    localStorage.setItem(KEY, JSON.stringify({ ...state, done: [...state.done], stars: [...state.stars], best: [...state.best] }));
  } catch (_) {}
};

// Where the fox was in the best run of a room, ten times a second: "x,y;x,y".
export const trails = {
  get(index) {
    try {
      const text = localStorage.getItem(`${KEY}-trail-${index}`) ?? "";
      return /^\d+,\d+(;\d+,\d+)*$/.test(text) ? text.split(";").map((spot) => spot.split(",").map(Number)) : null;
    } catch (_) {
      return null;
    }
  },
  set(index, trail) {
    try {
      localStorage.setItem(`${KEY}-trail-${index}`, trail.map((spot) => spot.join(",")).join(";"));
    } catch (_) {}
  },
};

// A picture of the game as a small icon, twice its size.
export function icon(rows, size = 16) {
  const canvas = el("canvas", { className: "game-icon", width: size, height: size, "aria-hidden": "true" });
  draw(canvas.getContext("2d"), rows, (size - rows[0].length) / 2, (size - rows.length) / 2);
  return canvas;
}

const SIGNS = [["×", "and"], ["⊎", "or"], ["→", "if … then"], ["↔", "exactly when"], ["≡", "equals"], ["⊤", "always true"], ["⊥", "never true"], ["↦", "in that case"]];
// What the signs in a contract mean, for those that are in it.
export function signs(text) {
  const found = SIGNS.filter(([sign]) => text.replaceAll("->", "").includes(sign));
  return found.length ? [el("p", { className: "play-signs" }, found.map(([sign, means]) => el("span", {}, [el("code", { textContent: sign }), ` ${means}`])))] : [];
}
export const inPlain = (level) => (level.plain ? [el("p", { className: "play-plain" }, [el("strong", { textContent: "In plain words: " }), level.plain])] : []);
