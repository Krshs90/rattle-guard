// Puts the game on its page: the picture, what stands beside it, and the keys.
// Everything runs here, and nothing is sent.
import { Game } from "./game.js";
import { callText } from "./judge.js";
import { LEVELS } from "./levels.js";
import { maker } from "./maker.js";
import { unpack } from "./own.js";
import { plain } from "./plain.js";
import { music, play, sound } from "./sound.js";
import { el, save, state } from "./state.js";

const mount = document.getElementById("play");
const page = mount.closest(".play");
const canvas = el("canvas", { className: "game-canvas", tabIndex: 0, role: "img", "aria-label": "The game. The text version below has the same levels for a screen reader." });
const brief = el("div", { className: "game-side game-brief" });
const side = el("div", { className: "game-side game-rest" });
const says = el("p", { className: "play-says", role: "status", "aria-live": "polite" });
const after = el("div", { className: "play-after" });
let index = 0;
let isLeaving = false;
// A room that somebody made and sent as a link, or null in the game itself.
let own = null;
let closeMaker = null;
const levelNow = () => own?.level ?? LEVELS[index];

const starsOf = (i) => state.stars.get(i) ?? 0;
const count = (bits) => (bits & 1) + ((bits >> 1) & 1) + ((bits >> 2) & 1);
const firstOpen = () => {
  const at = LEVELS.findIndex((_, i) => !state.done.has(i));
  return at === -1 ? 0 : at;
};

function tell(news) {
  if (news.room !== undefined) {
    index = news.room;
    own = news.own ?? null;
    isLeaving = false;
    showRoom();
  }
  if (news.says !== undefined) {
    says.dataset.state = news.state;
    says.textContent = news.says;
  }
  if (news.tried && !own) {
    state.tries += 1;
    save();
  }
  if (news.coin !== undefined && news.isAll && news.isOpen && !own) {
    state.stars.set(index, starsOf(index) | 2);
    save();
    after.querySelector(".game-stars")?.replaceWith(starLine());
  }
  if (news.won !== undefined) (own ? wonOwn : won)(news);
  if (news.leave && !isLeaving) {
    isLeaving = true;
    next();
  }
  if (news.end) showEnd();
}
const game = new Game(canvas, tell);
export { game };

function next() {
  if (own) return showOwnEnd();
  if (index + 1 < LEVELS.length) game.start(index + 1);
  else game.finish();
  return undefined;
}

function starLine() {
  const got = starsOf(index);
  const what = [["Solved", 1], ["All coins", 2], ["No hint", 4]];
  return el("ul", { className: "game-stars" }, what.map(([name, bit]) => el("li", { className: got & bit ? "is-got" : "" }, [
    el("span", { "aria-hidden": "true", textContent: got & bit ? "★" : "☆" }), ` ${name}`, el("span", { className: "visually-hidden", textContent: got & bit ? ": yes" : ": not yet" }),
  ])));
}

function won({ coins, hinted }) {
  state.done.add(index);
  state.stars.set(index, starsOf(index) | 1 | (coins ? 2 : 0) | (hinted ? 0 : 4));
  save();
  const level = LEVELS[index];
  const more = level.rule ? [" ", el("a", { href: `../rules/${level.rule}/`, textContent: "How rattle-guard finds it" }), "."] : [];
  side.querySelector(".game-own")?.remove();
  brief.querySelector(".play-ask")?.remove();
  after.replaceChildren(
    el("p", { className: "play-lesson" }, [level.lesson, ...more]),
    starLine(),
    el("button", { type: "button", className: "btn-primary", textContent: index + 1 < LEVELS.length ? "Go through the door" : "Go through the last door", onClick: next }),
  );
  side.querySelector(".game-rooms")?.replaceWith(rooms());
}

function rooms() {
  const last = LEVELS.findIndex((_, i) => !state.done.has(i));
  return el("details", { className: "game-rooms" }, [
    el("summary", { textContent: `Rooms: ${state.done.size} of ${LEVELS.length} open` }),
    el("ol", { className: "play-steps" }, LEVELS.map((level, i) => el("li", {}, [el("button", {
      type: "button",
      className: `play-step${state.done.has(i) ? " is-done" : ""}${i === index ? " is-now" : ""}`,
      disabled: !state.done.has(i) && i !== last,
      "aria-label": `Room ${i + 1}: ${level.title}, ${count(starsOf(i))} of 3 stars`,
      title: level.title,
      onClick: () => {
        game.start(i);
        canvas.focus({ preventScroll: true });
      },
    }, [String(i + 1), el("small", { "aria-hidden": "true", textContent: "★".repeat(count(starsOf(i))) || "·" })])]))),
  ]);
}

function hint() {
  return el("button", { type: "button", className: "btn-secondary", textContent: "Hint", onClick: () => {
    game.hinted = true;
    says.dataset.state = "idle";
    says.textContent = LEVELS[index].hint;
  } });
}

function showRoom() {
  const level = levelNow();
  const isFool = level.kind === "fool";
  const field = isFool
    ? el("input", { id: "game-own", type: "text", autocomplete: "off", autocapitalize: "off", spellcheck: false, className: "play-answer", placeholder: level.right.replace(/\d/g, "0") })
    : el("textarea", { id: "game-own", rows: 5, spellcheck: false, autocapitalize: "off", className: "play-editor", value: level.start });
  const form = el("form", { className: "game-own", noValidate: true }, [
    el("label", { for: "game-own", textContent: isFool ? "Or bring one of your own:" : "Or write one of your own:" }),
    field,
    el("button", { type: "submit", className: "btn-secondary", textContent: "Pick it up" }),
    ...(own ? [] : [hint()]),
  ]);
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    if (!field.value.trim()) return field.focus();
    if (!game.make(field.value.trim().slice(0, isFool ? 24 : 600))) return undefined;
    says.dataset.state = "idle";
    says.textContent = "It's in your paws. Bring it to Verbatim's table.";
    canvas.focus({ preventScroll: true });
    return undefined;
  });
  says.textContent = "";
  after.replaceChildren();
  const tablets = isFool ? [] : [el("ol", { className: "game-tablets" }, game.room.tablets.map((text) => el("li", {}, [el("code", { textContent: text })])))];
  brief.replaceChildren(
    el("p", { className: "tour-count", textContent: own ? "A room that a player made" : `Room ${index + 1} of ${LEVELS.length}` }),
    el("h2", { className: "play-title", textContent: level.title }),
    el("p", { className: "play-goal", textContent: level.goal }),
    el("pre", { className: "rule-code", tabIndex: 0 }, [el("code", { textContent: isFool ? level.contract : level.start.replace(/ensures \{[^]*\}/, "ensures { ? }") })]),
    ...(level.specs ? [el("details", { className: "play-specs" }, [
      el("summary", { textContent: "What the spec says" }),
      el("pre", { className: "rule-code", tabIndex: 0 }, [el("code", { textContent: level.specs.trim() })]),
    ])] : []),
    ...tablets,
    el("p", { className: "play-ask" }, isFool
      ? ["Bring Verbatim a ", el("strong", { textContent: "wrong" }), " answer for ", el("code", { textContent: callText(level) }), " that the contract still lets in."]
      : ["Bring Verbatim the contract that lets only the right answers in."]),
  );
  side.replaceChildren(says, after, form, ...(own ? [leaveOwn()] : [rooms()]));
}

// Rooms that players made.
const makeButton = (textContent = "Make a room") => el("button", { type: "button", className: "btn-secondary", textContent, onClick: showMaker });
const again = (room) => el("button", { type: "button", className: "btn-secondary", textContent: "Play it again", onClick: () => {
  game.start(room);
  canvas.focus({ preventScroll: true });
} });
const leaveOwn = () => el("div", { className: "tour-actions" }, [
  makeButton("Change it or make one"),
  el("button", { type: "button", className: "btn-secondary", textContent: "Play the game itself", onClick: toGame }),
]);

function toGame() {
  own = null;
  if (location.hash) history.replaceState(null, "", location.pathname + location.search);
  choose(false);
}

function wonOwn() {
  side.querySelector(".game-own")?.remove();
  brief.querySelector(".play-ask")?.remove();
  after.replaceChildren(
    ...(own.level.lesson ? [el("p", { className: "play-lesson", textContent: own.level.lesson })] : []),
    el("button", { type: "button", className: "btn-primary", textContent: "Go through the door", onClick: next }),
  );
}

function showOwnEnd() {
  const room = own;
  game.mode = "title";
  brief.replaceChildren();
  side.replaceChildren(
    el("h2", { className: "play-title", textContent: "You got in." }),
    el("p", { className: "play-goal", textContent: "The proof passed, and the answer was wrong. Now make a door that your friends have to think about." }),
    el("div", { className: "tour-actions" }, [
      el("button", { type: "button", className: "btn-primary", textContent: "Make a room", onClick: showMaker }),
      again(room),
      el("button", { type: "button", className: "btn-secondary", textContent: "Play the game itself", onClick: toGame }),
    ]),
  );
}

function showMaker() {
  music(false);
  game.keys.clear();
  own = null;
  const stage = canvas.parentElement;
  closeMaker = maker(game, { canvas, brief, side, stage, onPlay: (room) => {
    closeMaker = null;
    stage.classList.remove("is-maker");
    game.start(room);
    canvas.focus({ preventScroll: true });
  }, onClose: () => {
    closeMaker = null;
    toGame();
  } });
  brief.querySelector("h2").focus({ preventScroll: true });
}

// The room in the address, if there is one: null for none, and false for one that can't be read.
function sent() {
  const found = /^#room=(.*)$/s.exec(location.hash);
  return found ? unpack(found[1]) ?? false : null;
}

function showEnd() {
  const stars = LEVELS.reduce((n, _, i) => n + count(starsOf(i)), 0);
  const text = `I fooled a proof ${LEVELS.filter((l) => l.kind === "fool").length} times, then fixed it: ${stars} of ${LEVELS.length * 3} stars in "Fool the proof". https://krshs90.github.io/rattle-guard/play/`;
  const share = el("button", { type: "button", className: "btn-secondary", textContent: "Copy my result", onClick: async () => {
    try {
      await navigator.clipboard.writeText(text);
      share.textContent = "Copied";
    } catch (_) {
      share.textContent = "Your browser didn't allow it";
    }
    setTimeout(() => { share.textContent = "Copy my result"; }, 1800);
  } });
  brief.replaceChildren();
  side.replaceChildren(
    el("h2", { className: "play-title", tabIndex: -1, textContent: "Every door is open." }),
    el("p", { className: "play-goal", textContent: `${stars} of ${LEVELS.length * 3} stars, in ${state.tries} tries. Ten times a proof passed, and the answer was wrong.` }),
    el("p", { className: "play-goal", textContent: "The engine that decided each of them is the one that reads real projects. Rattle takes a contract as literally as Verbatim does. So somebody has to read what it says." }),
    el("div", { className: "tour-actions" }, [
      el("a", { className: "btn-primary", href: "../?tab=auditor", textContent: "Check a repository" }),
      el("a", { className: "btn-secondary", href: "../learn/", textContent: "Learn how to write them" }),
      share,
      makeButton(),
    ]),
    rooms(),
  );
}

// The keys. What is typed into a field stays there.
const KEYS = { ArrowLeft: "left", a: "left", ArrowRight: "right", d: "right", ArrowUp: "up", w: "up", ArrowDown: "down", s: "down" };
const isTyping = () => /^(INPUT|TEXTAREA|SELECT)$/.test(document.activeElement?.tagName ?? "");
const isControl = () => /^(BUTTON|A|SUMMARY)$/.test(document.activeElement?.tagName ?? "");
const keyOf = (event) => (event.key.length === 1 ? event.key.toLowerCase() : event.key);

function begin() {
  if (game.mode !== "title") return;
  const room = sent();
  if (room) {
    game.start(room);
    canvas.focus({ preventScroll: true });
    return;
  }
  music(state.music);
  game.start(firstOpen());
  canvas.focus({ preventScroll: true });
}

function press(event) {
  if (event.ctrlKey || event.metaKey || event.altKey || isTyping() || !mount.contains(canvas)) return;
  const key = keyOf(event);
  const isAct = key === " " || key === "Enter" || key === "e";
  if (isAct && isControl()) return;
  if (game.mode === "title") {
    if (!isAct) return;
    event.preventDefault();
    begin();
    return;
  }
  if (game.mode === "end" || game.mode === "edit") return;
  if (KEYS[key]) game.keys.add(KEYS[key]);
  else if (isAct) { if (!event.repeat) game.use(); } else if (key === "Shift" || key === "x") { if (!event.repeat) game.dash(); } else return;
  event.preventDefault();
}

// Under the picture on a phone: a pad to walk with, and two buttons.
function pad() {
  const way = el("div", { className: "game-way", "aria-hidden": "true" }, [el("i")]);
  const steer = (event) => {
    const box = way.getBoundingClientRect();
    const [dx, dy] = [event.clientX - box.left - box.width / 2, event.clientY - box.top - box.height / 2];
    for (const key of ["left", "right", "up", "down"]) game.keys.delete(key);
    const far = Math.hypot(dx, dy);
    const most = box.width * 0.3;
    way.firstChild.style.transform = `translate(${dx * Math.min(1, most / (far || 1))}px, ${dy * Math.min(1, most / (far || 1))}px)`;
    if (far < 9) return;
    if (Math.abs(dx) > Math.abs(dy) * 0.45) game.keys.add(dx < 0 ? "left" : "right");
    if (Math.abs(dy) > Math.abs(dx) * 0.45) game.keys.add(dy < 0 ? "up" : "down");
  };
  const stop = () => {
    for (const key of ["left", "right", "up", "down"]) game.keys.delete(key);
    way.firstChild.style.transform = "";
  };
  way.addEventListener("pointerdown", (event) => {
    way.setPointerCapture(event.pointerId);
    begin();
    steer(event);
  });
  way.addEventListener("pointermove", (event) => { if (way.hasPointerCapture(event.pointerId)) steer(event); });
  for (const name of ["pointerup", "pointercancel", "lostpointercapture"]) way.addEventListener(name, stop);
  const button = (name, label, act) => {
    const made = el("button", { type: "button", className: "game-button", "aria-label": label, textContent: name });
    made.addEventListener("pointerdown", (event) => {
      event.preventDefault();
      if (game.mode === "title") begin();
      else act();
    });
    return made;
  };
  return el("div", { className: "game-pad" }, [way, el("div", { className: "game-buttons" }, [button("B", "Dash", () => game.dash()), button("A", "Pick up, give or swing", () => game.use())])]);
}

function bar() {
  const toggle = (name, key, change) => {
    const button = el("button", { type: "button", className: "btn-secondary", "aria-pressed": String(state[key]), textContent: `${name}: ${state[key] ? "on" : "off"}` });
    button.addEventListener("click", () => {
      state[key] = !state[key];
      change(state[key]);
      button.setAttribute("aria-pressed", String(state[key]));
      button.textContent = `${name}: ${state[key] ? "on" : "off"}`;
      save();
      canvas.focus({ preventScroll: true });
    });
    return button;
  };
  return el("div", { className: "game-bar" }, [
    toggle("Sound", "sound", (on) => { sound(on); if (on) play("pick"); }),
    toggle("Music", "music", music),
    el("button", { type: "button", className: "btn-secondary", textContent: "Text version", onClick: () => choose(true) }),
  ]);
}

const back = el("button", { type: "button", className: "btn-secondary", textContent: "Back to the pictures", onClick: () => choose(false) });
const keys = el("p", { className: "game-keys" }, [
  el("kbd", { textContent: "Arrows" }), " or ", el("kbd", { textContent: "WASD" }), " walk · ", el("kbd", { textContent: "Space" }), " picks up, gives, and swings your tail · ", el("kbd", { textContent: "Shift" }), " dashes. Or click where you want to go.",
]);

function intro() {
  brief.replaceChildren();
  const room = sent();
  if (room) {
    side.replaceChildren(
      el("p", { className: "tour-count", textContent: "Somebody made a room for you" }),
      el("h2", { className: "play-title", textContent: room.level.title }),
      el("p", { className: "play-goal", textContent: "Behind the door, a stone golem lets in whatever is proved. Its contract looks fine. Find the wrong answer that it lets in." }),
      el("button", { type: "button", className: "btn-primary", textContent: "Play this room", onClick: begin }),
      leaveOwn(),
      el("p", { className: "game-note", textContent: "A player wrote this room, and nobody checked its words. All of it is in the link, and it runs in your browser." }),
    );
    return;
  }
  const lost = room === false ? [el("p", { className: "play-says", role: "status", textContent: "This link holds no room that can be played. It may have been cut off on its way." })] : [];
  side.replaceChildren(
    ...lost,
    el("p", { className: "play-goal", textContent: "Verbatim is made of stone, guards thirteen doors, and lets in whatever is proved. It takes every contract at its word." }),
    el("p", { className: "play-goal", textContent: "You are a fox. You noticed that the words aren't always very good." }),
    el("button", { type: "button", className: "btn-primary", textContent: state.done.size && state.done.size < LEVELS.length ? `Go on in room ${firstOpen() + 1}` : "Play", onClick: begin }),
    makeButton(),
    ...(state.done.size ? [rooms()] : []),
    el("p", { className: "game-note", textContent: "About 15 minutes. You need no Rattle to start. It runs in your browser and sends nothing." }),
  );
}

let last = 0;
let owed = 0;
const STEP = 1 / 60;
function frame(now) {
  if (!mount.contains(canvas)) return;
  requestAnimationFrame(frame);
  owed = Math.min(0.1, owed + (now - last) / 1000);
  last = now;
  while (owed >= STEP) {
    game.update(STEP);
    owed -= STEP;
  }
  game.paint();
}

function choose(isPlain) {
  closeMaker?.();
  closeMaker = null;
  state.isPlain = isPlain;
  save();
  music(false);
  page.classList.toggle("is-plain", isPlain);
  if (isPlain) {
    const into = el("div");
    mount.replaceChildren(back, into);
    plain(into, sent() || null);
    return;
  }
  game.mode = "title";
  mount.replaceChildren(el("div", { className: "game" }, [brief, el("div", { className: "game-stage" }, [canvas, pad(), bar(), keys]), side]));
  intro();
  last = performance.now();
  requestAnimationFrame(frame);
}

const isTouch = globalThis.matchMedia?.("(pointer: coarse)").matches ?? false;
game.isTouch = isTouch;
page.classList.toggle("is-touch", isTouch);
sound(state.sound);
document.addEventListener("keydown", press);
document.addEventListener("keyup", (event) => { const way = KEYS[keyOf(event)]; if (way) game.keys.delete(way); });
globalThis.addEventListener("blur", () => game.keys.clear());
canvas.addEventListener("pointerdown", (event) => {
  if (game.mode === "edit") return;
  if (game.mode === "title") {
    begin();
    return;
  }
  const box = canvas.getBoundingClientRect();
  game.tap((event.clientX - box.left) / box.width * canvas.width, (event.clientY - box.top) / box.height * canvas.height);
});
globalThis.addEventListener("hashchange", () => choose(state.isPlain));
choose(state.isPlain);
