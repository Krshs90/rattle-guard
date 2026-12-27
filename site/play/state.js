// What is done, and what both versions of the game make their pages with.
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
  const isLevel = (n) => Number.isInteger(n) && n >= 0 && n < LEVELS.length;
  try {
    const { done = [], stars = [], tries = 0, sound = true, music = false, isPlain = false } = JSON.parse(localStorage.getItem(KEY) ?? "{}");
    return {
      done: new Set(done.filter(isLevel)),
      stars: new Map(stars.filter(([n, got]) => isLevel(n) && Number.isInteger(got) && got >= 0 && got < 8)),
      tries: Number.isSafeInteger(tries) && tries >= 0 ? tries : 0,
      sound: sound !== false,
      music: music === true,
      isPlain: isPlain === true,
    };
  } catch (_) {
    return { done: new Set(), stars: new Map(), tries: 0, sound: true, music: false, isPlain: false };
  }
}
export const state = saved();
export const save = () => {
  try {
    localStorage.setItem(KEY, JSON.stringify({ ...state, done: [...state.done], stars: [...state.stars] }));
  } catch (_) {}
};
