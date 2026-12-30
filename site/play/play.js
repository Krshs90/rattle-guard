// Puts the game on its page: the picture, what stands beside it, and the keys.
// Everything runs here, and nothing is sent.
import { Game, HEIGHT, WIDTH, clockText } from "./game.js";
import { callText } from "./judge.js";
import { LEVELS } from "./levels.js";
import { maker } from "./maker.js";
import { unpack } from "./own.js";
import { plain } from "./plain.js";
import { ROOMS } from "./rooms.js";
import { music, play, sound } from "./sound.js";
import { SPRITES } from "./art.js";
import { el, icon, inPlain, save, signs, state, trails } from "./state.js";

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
// A speedrun: the time of each room so far, or null.
let run = null;
const sum = (times) => times.reduce((all, time) => all + time, 0);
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
    timing();
    showRoom();
  }
  if (news.says !== undefined) {
    says.dataset.state = news.state;
    says.textContent = news.says;
  }
  if (news.held !== undefined) step(news.held ? 1 : 0);
  if (news.tried && !own) {
    state.tries += 1;
    save();
  }
  if (news.coin !== undefined && news.isAll && news.isOpen && !own) {
    state.stars.set(index, starsOf(index) | 2);
    save();
    after.querySelector(".game-stars")?.replaceWith(starLine());
  }
  if (news.won !== undefined) {
    (own ? wonOwn : won)(news);
    step(2);
  }
  if (news.time !== undefined) timed(news);
  if (news.leave && !isLeaving) {
    isLeaving = true;
    next();
  }
  if (news.end) showEnd();
}
const game = new Game(canvas, tell);
export { game };

// What a room needs to know about the clock: whether to show it, and whom to race.
function timing() {
  const isOn = !own && (Boolean(run) || state.isTimed);
  Object.assign(game, { isFast: isOn, showsTime: isOn, before: run ? sum(run) : 0, rival: isOn ? trails.get(index) : null });
}

// The fox is through the door. A typed answer is quicker than any walk, so it has no time.
function timed({ time, trail, isTyped }) {
  if (own || isTyped || !game.isFast) return;
  const exact = Math.round(time * 100) / 100;
  if (run) run.push(exact);
  if (!(state.best.get(index) <= exact)) {
    state.best.set(index, exact);
    trails.set(index, trail);
  }
  save();
}

function startRun() {
  run = [];
  music(state.music);
  begin0(0);
}
function begin0(room) {
  // The clock has to know before the room starts.
  own = null;
  index = room;
  timing();
  game.start(room);
  canvas.focus({ preventScroll: true });
}
// The room from its start. In a speedrun the clock goes on.
function restart() {
  if (["title", "end", "edit", "leave"].includes(game.mode)) return;
  const { clock } = game;
  game.start(own ?? index);
  if (run) game.clock = clock;
  canvas.focus({ preventScroll: true });
}

function next() {
  if (own) return showOwnEnd();
  if (run && index + 1 >= LEVELS.length) return showRunEnd();
  if (index + 1 < LEVELS.length) game.start(index + 1);
  else game.finish();
  return undefined;
}

// Which of the three things to do comes now.
function step(n) {
  for (const [i, li] of [...brief.querySelectorAll(".game-steps li")].entries()) {
    li.classList.toggle("is-now", i === n);
    li.classList.toggle("is-past", i < n);
    if (i === n) li.setAttribute("aria-current", "step");
    else li.removeAttribute("aria-current");
  }
}

// How long it took, and how long it could take.
function timeLine() {
  const { gold } = ROOMS[index];
  const best = state.best.get(index);
  const got = Math.round(game.clock * 10) / 10;
  if (game.isTyped) return el("p", { className: "game-time", textContent: "No time for this one, since you wrote the answer yourself." });
  return el("p", { className: "game-time" }, [`${clockText(got)} s so far. `, best ? `Your best is ${clockText(best)} s` : "The clock stops at the door", `, and gold is under ${gold} s${best && best < gold ? ". You have it" : ""}.`]);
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
  side.querySelector(".game-help")?.remove();
  after.replaceChildren(
    el("p", { className: "play-lesson" }, [level.lesson, ...more]),
    starLine(),
    ...(game.showsTime ? [timeLine()] : []),
    // In a speedrun, the fox has to walk.
    ...(run ? [] : [el("button", { type: "button", className: "btn-primary", textContent: index + 1 < LEVELS.length ? "Go through the door" : "Go through the last door", onClick: next })]),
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
      "aria-label": `Room ${i + 1}: ${level.title}, ${count(starsOf(i))} of 3 stars${state.best.has(i) ? `, best time ${clockText(state.best.get(i))} seconds` : ""}`,
      title: `${level.title}${state.best.has(i) ? `, ${clockText(state.best.get(i))} s` : ""}`,
      onClick: () => {
        run = null;
        begin0(i);
      },
    }, [String(i + 1), el("small", { "aria-hidden": "true", textContent: "★".repeat(count(starsOf(i))) || "·" })])]))),
  ]);
}

function hint() {
  return el("button", { type: "button", className: "btn-secondary", textContent: "Give me a hint", onClick: () => {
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
    el("label", { for: "game-own", textContent: isFool ? `What should ${callText(level)} give back?` : "Change what stands in ensures:" }),
    field,
    el("button", { type: "submit", className: "btn-secondary", textContent: "Pick it up" }),
  ]);
  const help = el("div", { className: "game-help" }, [
    ...(own ? [] : [hint()]),
    el("details", { className: "game-more" }, [el("summary", { textContent: isFool ? "Write an answer of your own" : "Write a contract of your own" }), form]),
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
  const code = isFool ? level.contract : level.start.replace(/ensures \{[^]*\}/, "ensures { ? }");
  const todo = isFool
    ? [game.room.how ?? "Pick up an answer that is wrong, and still fits the contract.", "Carry it to Verbatim's table.", "Go through the door."]
    : ["Pick up the contract that lets only the right answer in.", "Put it on the table, and watch who gets in.", "Go through the door."];
  brief.replaceChildren(
    el("div", { className: "game-top" }, [
      el("p", { className: "tour-count", textContent: own ? "A room that a player made" : `Room ${index + 1} of ${LEVELS.length}` }),
      ...(own ? [] : [el("progress", { className: "game-progress", max: LEVELS.length, value: state.done.size, "aria-label": "Rooms that are open" })]),
    ]),
    el("h2", { className: "play-title", textContent: level.title }),
    el("p", { className: "play-goal", textContent: level.goal }),
    el("h3", { className: "game-label", textContent: isFool ? "The contract at this door" : "The contract that you finish" }),
    el("pre", { className: "rule-code", tabIndex: 0 }, [el("code", { textContent: code })]),
    ...inPlain(level),
    ...(isFool ? [] : [el("ol", { className: "game-tablets" }, game.room.tablets.map((text) => el("li", {}, [el("code", { textContent: text })])))]),
    ...signs(isFool ? level.contract : game.room.tablets.join(" ")),
    ...(level.specs ? [el("details", { className: "play-specs" }, [
      el("summary", { textContent: "Definitions that it uses" }),
      el("pre", { className: "rule-code", tabIndex: 0 }, [el("code", { textContent: level.specs.trim() })]),
    ])] : []),
    el("div", { className: "game-task" }, [
      el("h3", { className: "game-label", textContent: "What to do" }),
      ...(isFool ? [el("p", { className: "game-call" }, [el("code", { textContent: callText(level) }), " should be ", el("code", { textContent: level.right }), ". Which wrong answer gets in too?"])] : []),
      el("ol", { className: "game-steps" }, todo.map((text) => el("li", { textContent: text }))),
    ]),
  );
  step(0);
  if (run) side.replaceChildren(says, after, runPanel());
  else side.replaceChildren(says, after, help, ...(own ? [leaveOwn()] : [rooms()]));
}

// Beside a speedrun: how the rooms went, against the best run.
function splits(times) {
  const old = state.run;
  let [all, before] = [0, 0];
  return el("table", { className: "game-splits" }, [
    el("thead", {}, [el("tr", {}, ["Room", "Time", "All", ...(old ? ["To your best"] : [])].map((text) => el("th", { textContent: text })))]),
    el("tbody", {}, times.map((time, i) => {
      all += time;
      before += old?.[i] ?? 0;
      const gap = all - before;
      return el("tr", {}, [
        el("td", { textContent: `${i + 1}. ${LEVELS[i].title}` }), el("td", { textContent: clockText(time) }), el("td", { textContent: clockText(all) }),
        ...(old ? [el("td", { className: gap <= 0 ? "is-ahead" : "", textContent: `${gap <= 0 ? "−" : "+"}${clockText(Math.abs(gap))}` })] : []),
      ]);
    })),
  ]);
}
const stopRun = () => {
  run = null;
  toGame();
};
function runPanel() {
  return el("div", { className: "game-run" }, [
    el("p", { className: "play-goal", textContent: run.length ? "The blue fox is your best time in this room." : "All 13 rooms on one clock. It runs while you can move, and a fall doesn't stop it." }),
    ...(run.length ? [splits(run)] : []),
    el("div", { className: "tour-actions" }, [
      el("button", { type: "button", className: "btn-secondary", textContent: "Start the run again", onClick: startRun }),
      el("button", { type: "button", className: "btn-secondary", textContent: "Stop the run", onClick: stopRun }),
    ]),
  ]);
}
function showRunEnd() {
  const times = run;
  run = null;
  // A room with an answer that was typed has no time, and then the run has none.
  const isWhole = times.length === LEVELS.length;
  const all = sum(times);
  const old = state.run ? sum(state.run) : null;
  const isBest = isWhole && (old === null || all < old);
  const table = splits(times);
  if (isBest) state.run = times;
  save();
  const gold = sum(ROOMS.map((room) => room.gold));
  const share = copier("Copy my time", `I fooled the proof in ${clockText(all)}, all ${LEVELS.length} rooms (${times.map((t) => clockText(t)).join(" · ")}). Beat it: https://proofgap.github.io/rattle-guard/play/`);
  game.mode = "end";
  game.time = 0;
  brief.replaceChildren();
  side.replaceChildren(
    el("p", { className: "tour-count", textContent: isBest ? "Your best run so far" : `Your best run is ${clockText(old ?? all)}` }),
    el("h2", { className: "play-title", tabIndex: -1, textContent: `${clockText(all)} for all ${LEVELS.length} rooms` }),
    el("p", { className: "play-goal", textContent: all < gold ? "That's gold." : `Gold is under ${clockText(gold)}. Dashes cross water, and the clock doesn't wait for coins.` }),
    table,
    el("div", { className: "game-start" }, [
      el("button", { type: "button", className: "btn-primary", textContent: "Run it again", onClick: startRun }),
      share,
      el("button", { type: "button", className: "btn-secondary", textContent: "Back to the start", onClick: toGame }),
    ]),
  );
}

// Rooms that players made.
const makeButton = (textContent = "Make your own room") => el("button", { type: "button", className: "btn-secondary", textContent, onClick: showMaker });
const again = (room) => el("button", { type: "button", className: "btn-secondary", textContent: "Play it again", onClick: () => {
  game.start(room);
  canvas.focus({ preventScroll: true });
} });
const leaveOwn = () => el("div", { className: "tour-actions" }, [
  makeButton("Open the room maker"),
  el("button", { type: "button", className: "btn-secondary", textContent: "Play the game itself", onClick: toGame }),
]);

function toGame() {
  own = null;
  if (location.hash) history.replaceState(null, "", location.pathname + location.search);
  choose(false);
}

function wonOwn() {
  side.querySelector(".game-help")?.remove();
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
      el("button", { type: "button", className: "btn-primary", textContent: "Make your own room", onClick: showMaker }),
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

function copier(name, text) {
  const button = el("button", { type: "button", className: "btn-secondary", textContent: name, onClick: async () => {
    try {
      await navigator.clipboard.writeText(text);
      button.textContent = "Copied";
    } catch (_) {
      button.textContent = "Your browser didn't allow it";
    }
    setTimeout(() => { button.textContent = name; }, 1800);
  } });
  return button;
}

function showEnd() {
  const stars = LEVELS.reduce((n, _, i) => n + count(starsOf(i)), 0);
  const text = `I fooled a proof ${LEVELS.filter((l) => l.kind === "fool").length} times, then fixed it: ${stars} of ${LEVELS.length * 3} stars in "Fool the proof". https://proofgap.github.io/rattle-guard/play/`;
  const share = copier("Copy my result", text);
  brief.replaceChildren();
  side.replaceChildren(
    el("h2", { className: "play-title", tabIndex: -1, textContent: "Every door is open." }),
    el("p", { className: "play-goal", textContent: `${stars} of ${LEVELS.length * 3} stars, in ${state.tries} tries. Ten times a proof passed, and the answer was wrong.` }),
    el("p", { className: "play-goal", textContent: "The engine that decided each of them is the one that reads real projects. Rattle takes a contract as literally as Verbatim does. So somebody has to read what it says." }),
    el("div", { className: "tour-actions" }, [
      el("a", { className: "btn-primary", href: "../?tab=auditor", textContent: "Check a repository" }),
      el("a", { className: "btn-secondary", href: "../learn/", textContent: "Learn how to write them" }),
      runButton(),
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
  begin0(firstOpen());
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
  else if (isAct) { if (!event.repeat) game.use(); } else if (key === "Shift" || key === "x") { if (!event.repeat) game.dash(); } else if (key === "r") { if (!event.repeat) restart(); } else return;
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
  return el("div", { className: "game-pad" }, [way, el("div", { className: "game-buttons" }, [el("div", {}, [button("B", "Dash", () => game.dash()), el("span", { "aria-hidden": "true", textContent: "dash" })]), el("div", {}, [button("A", "Pick up, give or swing", () => game.use()), el("span", { "aria-hidden": "true", textContent: "pick up" })])])]);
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
  return el("div", { className: "game-bar", role: "group", "aria-label": "Settings" }, [
    toggle("Sound", "sound", (on) => { sound(on); if (on) play("pick"); }),
    toggle("Music", "music", music),
    toggle("Timer", "isTimed", () => timing()),
    el("button", { type: "button", className: "btn-secondary", textContent: "Restart the room", onClick: restart }),
    el("button", { type: "button", className: "btn-secondary", textContent: "Text version", onClick: () => choose(true) }),
  ]);
}

const back = el("button", { type: "button", className: "btn-secondary", textContent: "Back to the pictures", onClick: () => choose(false) });
const key = (names, does) => el("li", {}, [...names.map((name) => el("kbd", { textContent: name })), el("span", { textContent: does })]);
const keys = el("ul", { className: "game-keys", "aria-label": "Keys" }, [
  key(["←↑↓→", "WASD"], "walk"), key(["Space"], "pick up, give, swing your tail"), key(["Shift"], "dash, also over water"), key(["R"], "restart the room"), key(["Click"], "go there"),
]);

const runButton = () => el("button", { type: "button", className: "btn-secondary", textContent: state.run ? `Speedrun (${clockText(sum(state.run))})` : "Speedrun", onClick: startRun });

// The game in three pictures.
function how() {
  const line = (picture, title, text) => el("li", {}, [icon(picture, 18), el("div", {}, [el("strong", { textContent: title }), el("span", { textContent: text })])]);
  return el("ol", { className: "game-how" }, [
    line(SPRITES.tablet, "Read the contract.", "It's a promise about some code. A stone golem lets in whatever fits it, word for word."),
    line(SPRITES.gem2, "Find a wrong answer that fits.", "Ask for “at least 3 apples”, and a thousand apples fit too. That is the gap you look for."),
    line(SPRITES.yes, "Get it to the golem.", "Past mice, crates, bells and lava. If it fits, the door opens, and you know what the contract forgot."),
  ]);
}

function intro() {
  brief.replaceChildren();
  const room = sent();
  if (room) {
    side.replaceChildren(
      el("p", { className: "tour-count", textContent: "Somebody made a room for you" }),
      el("h2", { className: "play-title", textContent: room.level.title }),
      how(),
      el("div", { className: "game-start" }, [el("button", { type: "button", className: "btn-primary", textContent: "Play this room", onClick: begin })]),
      leaveOwn(),
      el("p", { className: "game-note", textContent: "A player wrote this room, and nobody checked its words. All of it is in the link, and it runs in your browser." }),
    );
    return;
  }
  const lost = room === false ? [el("p", { className: "play-says", role: "status", textContent: "This link holds no room that can be played. It may have been cut off on its way." })] : [];
  side.replaceChildren(
    ...lost,
    el("h2", { className: "play-title", textContent: "How it works" }),
    how(),
    el("div", { className: "game-start" }, [
      el("button", { type: "button", className: "btn-primary", textContent: state.done.size && state.done.size < LEVELS.length ? `Go on in room ${firstOpen() + 1}` : "Play", onClick: begin }),
      el("div", { className: "game-pair" }, [runButton(), makeButton("Make your own room")]),
    ]),
    ...(state.done.size ? [rooms()] : []),
    el("p", { className: "game-note", textContent: "13 rooms. You don't need to know Rattle. It runs in your browser and sends nothing." }),
  );
}

let last = 0;
function frame(now) {
  if (!mount.contains(canvas)) return;
  requestAnimationFrame(frame);
  // As far as the clock went, in steps that are never long. So it runs as smoothly on any screen.
  const gone = Math.min(0.1, (now - last) / 1000);
  last = now;
  const steps = Math.max(1, Math.ceil(gone * 60 - 0.2));
  for (let i = 0; i < steps && gone > 0; i += 1) game.update(gone / steps);
  game.paint();
}
// As many whole pixels for each pixel of the game as the screen has room for.
new ResizeObserver(() => game.size(Math.max(1, Math.min(8, Math.ceil(canvas.clientWidth * (globalThis.devicePixelRatio || 1) / WIDTH))))).observe(canvas);

function choose(isPlain) {
  closeMaker?.();
  closeMaker = null;
  run = null;
  own = null;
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
  mount.replaceChildren(el("div", { className: "game" }, [brief, el("div", { className: "game-stage" }, [canvas, pad(), keys, bar()]), side]));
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
  game.tap((event.clientX - box.left) / box.width * WIDTH, (event.clientY - box.top) / box.height * HEIGHT);
});
globalThis.addEventListener("hashchange", () => choose(state.isPlain));
choose(state.isPlain);
