// "Make your own room", in three steps: the trick, the room, and the link that holds
// all of it. Nothing is sent, and there is no server to send it to.
import { SPRITES, STANDS, FOX } from "./art.js";
import { HEIGHT } from "./game.js";
import { FIXED, IDEAS, LIMITS, PLACES, anyRoom, example, inStone, isEdge, pack, placeAnswers, problems, unpack } from "./own.js";
import { HIGH, WIDE } from "./rooms.js";
import { el, icon } from "./state.js";

const KEY = "rattle-guard-room";
const LETTERS = "ABCD";
const STEPS = ["The trick", "The room", "Share it"];
const SPIKES = ["............", "..kk....kk..", "..kk....kk..", ".kwWk..kwWk.", ".kwWk..kwWk.", ".kwWk..kwWk.", ".kkkk..kkkk."];
const block = (color, line) => ["kkkkkkkkkkkk", ...Array.from({ length: 10 }, (_, i) => `k${(i % 4 === 3 ? line : color).repeat(10)}k`), "kkkkkkkkkkkk"];
// What to paint with. The answers and the fox only move: there is one of each.
const TOOLS = [
  ["Ground", [["#", "Wall", block("G", "s")], ["~", "Water", block("B", "b")], ["^", "Spikes", SPIKES], ["T", "Tree or shelf", SPRITES.garden]]],
  ["In the way", [["b", "Beetle ↔", SPRITES.beetle], ["v", "Beetle ↕", SPRITES.beetle], ["s", "Moth", SPRITES.moth], ["e", "Eye", SPRITES.eye]]],
  ["Move", [["@", "Fox", FOX.down[0]], ...[...LETTERS].map((c) => [c, `Answer ${c}`, STANDS.garden])]],
  ["Also", [["o", "Coin", SPRITES.coin], [".", "Erase", SPRITES.no]]],
];
const SIGNS = [["≡", "equals"], ["≢", "is not"], ["≤", "at most"], ["×", "and"], ["⊎", "or"], ["→", "if … then"], ["↔", "exactly when"], ["↦", "in that case"], ["⊤", "always true"]];
const TEXTS = ["title", "goal", "contract", "specs", "call", "right", "says", "lesson"];

const from = ({ level, room }) => ({
  texts: { title: level.title, goal: level.goal, contract: level.contract, specs: level.specs, call: level.call.join("; "), right: level.right, says: room.says, lesson: level.lesson },
  values: [...room.values],
  map: [...room.map],
  theme: room.theme,
});

// A draft stays in this browser.
function draft() {
  try {
    const kept = JSON.parse(localStorage.getItem(KEY) ?? "null");
    const values = kept?.values ?? kept?.texts?.values?.split("\n").filter(Boolean).slice(0, 4);
    if (kept && TEXTS.every((name) => typeof kept.texts[name] === "string") && Array.isArray(values) && values.length >= 2 && values.length <= 4 && values.every((v) => typeof v === "string")
      && Array.isArray(kept.map) && kept.map.length === HIGH && kept.map.every((row) => typeof row === "string" && /^[#.T~^GM@oA-Dbvse]{16}$/.test(row))) {
      return { texts: Object.fromEntries(TEXTS.map((name) => [name, kept.texts[name]])), values, map: kept.map, theme: PLACES.includes(kept.theme) ? kept.theme : "garden" };
    }
  } catch (_) {}
  return from(example());
}

function made({ texts, values, map, theme }) {
  const line = (name) => texts[name].trim().replace(/\s+/g, " ").slice(0, LIMITS[name] ?? 400);
  // A list has commas of its own, so they only part what is outside of one.
  const call = line("call").split(/[;,](?![^[]*\])/).map((v) => v.trim().slice(0, LIMITS.value)).filter(Boolean).slice(0, 4);
  return {
    level: { kind: "fool", title: line("title"), goal: line("goal"), contract: texts.contract.trim().slice(0, LIMITS.contract), specs: texts.specs.trim() && `${texts.specs.trim().slice(0, LIMITS.specs - 1)}\n`, call, right: line("right").slice(0, LIMITS.value), lesson: line("lesson") },
    room: { theme, says: inStone(texts.says) || "BRING ME AN ANSWER.", proved: example().room.proved, values: values.map((v) => v.trim().slice(0, LIMITS.value)), map },
  };
}

// The step where a problem can be solved.
const stepOf = (text) => (/needs a name/.test(text) ? 2 : /place|reach|wall|fox|moved|map|twice/.test(text) && !/^Answer . doesn't/.test(text) ? 1 : 0);

export function maker(game, { canvas, brief, side, stage, onPlay, onClose }) {
  let now = draft();
  let at = 0;
  let tool = "T";
  let spot = { x: 7, y: 5 };
  // What it looked like before, for "Undo".
  const past = [];
  const copyOf = () => structuredClone(now);
  const remember = () => {
    past.push(copyOf());
    if (past.length > 60) past.shift();
    undo.disabled = false;
  };

  const heading = el("h2", { className: "play-title", tabIndex: -1, textContent: "Build a door that a friend can fool" });
  const checks = el("ul", { className: "maker-checks" });
  const status = el("p", { className: "play-says", role: "status", "aria-live": "polite" });
  const link = el("input", { type: "text", readOnly: true, className: "play-answer maker-link", "aria-label": "The link to your room" });
  const copy = el("button", { type: "button", className: "btn-primary", textContent: "Copy the link" });
  const test = el("button", { type: "button", className: "btn-secondary", textContent: "Try it yourself" });
  const undo = el("button", { type: "button", className: "btn-secondary", textContent: "Undo", disabled: true, onClick: () => {
    if (!past.length) return;
    now = past.pop();
    undo.disabled = !past.length;
    fill();
  } });

  function keep() {
    try {
      localStorage.setItem(KEY, JSON.stringify(now));
    } catch (_) {}
  }

  // Shows everything as it is now: the picture, each answer's fate, and what is left to do.
  function look() {
    const own = made(now);
    const { all, states } = problems(own);
    game.edit({ level: own.level, room: { ...own.room, values: own.room.values.map((v) => v.slice(0, 12) || "?") } }, spot, at === 1);
    const isRight = (v) => v.replace(/\s/g, "") === own.level.right.replace(/\s/g, "");
    const word = { won: "wrong, and it gets in", no: "refused", idle: "can't read it" };
    [...rows.children].forEach((row, i) => {
      const fate = row.querySelector(".maker-fate");
      const state = states[i] ?? null;
      const kind = state === "idle" && isRight(own.room.values[i]) ? "right" : state ?? "none";
      fate.dataset.state = kind;
      fate.textContent = kind === "right" ? "the right answer" : kind === "none" ? "waits for the contract" : word[kind];
    });
    const text = all.length ? "" : pack(own);
    // Whoever gets it has to be able to read it, so this reads it first.
    const isFine = Boolean(text) && unpack(text) !== null;
    const open = [0, 1, 2].map((n) => all.filter((why) => stepOf(why) === n));
    tabs.forEach((tab, n) => {
      tab.classList.toggle("is-done", !open[n].length);
      tab.querySelector("i").textContent = open[n].length ? "!" : String(n + 1);
      tab.setAttribute("aria-label", `Step ${n + 1}: ${STEPS[n]}${open[n].length ? `, ${open[n].length} to do` : ", done"}`);
    });
    checks.replaceChildren(...all.map((why) => el("li", {}, [why, ...(stepOf(why) === at ? [] : [" ", el("button", { type: "button", className: "maker-go", textContent: `Go to step ${stepOf(why) + 1}`, onClick: () => go(stepOf(why)) })])])));
    status.dataset.state = isFine ? "won" : "idle";
    status.textContent = isFine ? "This room can be won. It's ready to share." : all.length === 1 ? "One thing to do:" : all.length ? `${all.length} things to do:` : "This room can't go in a link. Try a shorter contract.";
    link.value = isFine ? `${location.origin}${location.pathname}#room=${text}` : "";
    link.hidden = !isFine;
    copy.disabled = !isFine;
    test.disabled = !isFine;
  }

  function put(x, y, what) {
    if (isEdge(x, y) || FIXED.has(`${x} ${y}`) || now.map[y][x] === what) return;
    // There's one fox and one place for each answer, so those can move and not go.
    if (/[@A-D]/.test(now.map[y][x])) return;
    const isOne = /[@A-D]/.test(what);
    now.map = now.map.map((row, ry) => [...row].map((c, rx) => (rx === x && ry === y ? what : isOne && c === what ? "." : c)).join(""));
  }

  // Step 1.
  const inputs = new Map();
  let typing = null;
  const typed = (change) => {
    // One "Undo" for a word, and not for each letter.
    if (!typing) remember();
    clearTimeout(typing);
    typing = setTimeout(() => { typing = null; }, 900);
    change();
    keep();
    look();
  };
  function field(name, label, { rows: high = 1, note = "", isCode = false, extra = [] } = {}) {
    const props = { id: `maker-${name}`, value: now.texts[name], maxLength: LIMITS[name] ?? (name === "call" ? 110 : LIMITS.value), spellcheck: !isCode, autocapitalize: isCode ? "off" : "sentences", autocomplete: "off" };
    const input = high === 1 ? el("input", { type: "text", className: `play-answer${isCode ? "" : " is-prose"}`, ...props }) : el("textarea", { rows: high, className: `play-editor${isCode ? "" : " is-prose"}`, ...props });
    inputs.set(name, input);
    input.addEventListener("input", () => typed(() => { now.texts[name] = input.value; }));
    return el("div", { className: "maker-field" }, [el("label", { for: `maker-${name}`, textContent: label }), ...(note ? [el("p", { className: "maker-note", textContent: note })] : []), input, ...extra]);
  }
  const signs = el("div", { className: "maker-signs", role: "group", "aria-label": "Put a sign into the contract" }, SIGNS.map(([sign, means]) => el("button", { type: "button", className: "btn-secondary", title: means, "aria-label": `${sign}, ${means}`, onClick: () => {
    // A sign needs a space on both sides, or it is part of a name.
    const input = inputs.get("contract");
    const [before, after] = [input.value.slice(0, input.selectionStart), input.value.slice(input.selectionEnd)];
    input.setRangeText(`${/(^|\s)$/.test(before) ? "" : " "}${sign}${/^\s/.test(after) ? "" : " "}`, input.selectionStart, input.selectionEnd, "end");
    input.dispatchEvent(new Event("input"));
    input.focus();
  } }, [el("b", { textContent: sign }), el("small", { textContent: means })])));

  const rows = el("ul", { className: "maker-answers" });
  const add = el("button", { type: "button", className: "btn-secondary", textContent: "Add an answer", onClick: () => {
    remember();
    now.values.push("");
    now.map = placeAnswers(now.map, now.values.length);
    keep();
    showAnswers();
    look();
    rows.lastChild.querySelector("input").focus();
  } });
  function showAnswers() {
    rows.replaceChildren(...now.values.map((value, i) => {
      const input = el("input", { id: `maker-value-${i}`, type: "text", className: "play-answer", value, maxLength: LIMITS.value, spellcheck: false, autocapitalize: "off", autocomplete: "off", "aria-label": `Answer ${LETTERS[i]}` });
      input.addEventListener("input", () => typed(() => { now.values[i] = input.value; }));
      const drop = el("button", { type: "button", className: "maker-drop", "aria-label": `Take answer ${LETTERS[i]} away`, title: "Take it away", disabled: now.values.length <= 2, textContent: "×", onClick: () => {
        remember();
        now.values.splice(i, 1);
        // The places move up with the answers.
        now.map = now.map.map((row) => row.replace(/[A-D]/g, (c) => (LETTERS.indexOf(c) === i ? "." : LETTERS.indexOf(c) > i ? LETTERS[LETTERS.indexOf(c) - 1] : c)));
        keep();
        showAnswers();
        look();
      } });
      return el("li", {}, [el("span", { className: "maker-letter", "aria-hidden": "true", textContent: LETTERS[i] }), input, drop, el("span", { className: "maker-fate" })]);
    }));
    add.hidden = now.values.length >= 4;
  }

  const ideas = el("div", { className: "maker-ideas", role: "group", "aria-label": "Start from an idea" }, IDEAS.map((idea) => el("button", { type: "button", className: "maker-idea", onClick: () => {
    remember();
    const { name: _, values, call, ...texts } = idea;
    now = { ...now, texts: { ...now.texts, ...texts, call: call.join("; ") }, values: [...values], map: placeAnswers(now.map, values.length) };
    fill();
  } }, [el("strong", { textContent: idea.name }), el("small", { textContent: idea.title })])));
  const trick = el("div", { className: "maker-step" }, [
    el("p", { className: "play-goal", textContent: "You need a contract that forgets something, and a wrong answer that slips through. Start from one of these, then change what you like." }),
    ideas,
    field("goal", "What is the function for?", { rows: 2 }),
    field("contract", "The contract", { rows: 4, isCode: true, note: "The first line names the function. After ensures stands what it promises.", extra: [signs] }),
    el("div", { className: "maker-pair" }, [
      field("call", "Call it with", { isCode: true, note: "More than one? Put ; between." }),
      field("right", "The right answer", { isCode: true, note: "What it should give back." }),
    ]),
    el("div", { className: "maker-field" }, [
      el("h3", { textContent: "The answers that lie in the room" }),
      el("p", { className: "maker-note", textContent: "At least one has to be wrong and get in. That is the way through the door." }),
      rows, add,
    ]),
    el("details", { className: "maker-field", open: Boolean(now.texts.specs) }, [el("summary", { textContent: "My contract uses definitions" }), field("specs", "Definitions, in AnTT", { rows: 4, isCode: true })]),
  ]);

  // Step 2.
  const places = el("div", { className: "maker-places", role: "group", "aria-label": "Where it is" }, PLACES.map((name) => el("button", { type: "button", className: "btn-secondary", "data-place": name, textContent: name[0].toUpperCase() + name.slice(1), onClick: () => {
    remember();
    now.theme = name;
    fill();
  } })));
  const room = el("div", { className: "maker-step" }, [
    el("p", { className: "play-goal", textContent: "Choose something under the picture. Then click or drag on the picture to put it there." }),
    el("div", { className: "maker-field" }, [el("h3", { textContent: "Where is it?" }), places]),
    el("div", { className: "maker-field" }, [
      el("h3", { textContent: "No idea?" }),
      el("button", { type: "button", className: "btn-secondary", textContent: "Shuffle the room", onClick: () => {
        remember();
        now.map = anyRoom(now.values.length);
        fill();
      } }),
    ]),
    el("p", { className: "maker-note", textContent: "Verbatim, its table and the outer wall stay where they are. With the keyboard: arrows move the frame, and Space puts it down." }),
  ]);

  // Step 3.
  const share = el("div", { className: "maker-step" }, [
    field("title", "Name of the room"),
    field("says", "What Verbatim says when somebody comes in", { rows: 2 }),
    field("lesson", "What to learn from it, once the door is open", { rows: 3 }),
    el("div", { className: "maker-share" }, [link, copy, test]),
    el("p", { className: "maker-note", textContent: "The whole room is in the link, and no server has a copy. Whoever has the link can read it, so put nothing private in." }),
  ]);

  const panels = [trick, room, share];
  const tabs = STEPS.map((name, n) => el("button", { type: "button", className: "maker-tab", "data-step": String(n + 1), onClick: () => go(n) }, [el("i", { "aria-hidden": "true" }), name]));
  const onward = el("button", { type: "button", className: "btn-primary", onClick: () => go(at + 1) });

  const toolButtons = [];
  const tools = el("div", { className: "maker-tools" }, TOOLS.map(([group, list]) => el("div", { role: "group", "aria-label": group }, [el("h3", { textContent: group }), ...list.map(([c, name, picture]) => {
    const button = el("button", { type: "button", className: "maker-tool", "aria-pressed": String(c === tool), "data-tool": c, onClick: () => {
      tool = c;
      for (const b of toolButtons) b.setAttribute("aria-pressed", String(b === button));
    } }, [icon(picture, 18), name]);
    toolButtons.push(button);
    return button;
  })])));

  function go(n) {
    at = n;
    panels.forEach((panel, i) => { panel.hidden = i !== n; });
    tabs.forEach((tab, i) => (i === n ? tab.setAttribute("aria-current", "step") : tab.removeAttribute("aria-current")));
    tools.hidden = n !== 1;
    canvas.classList.toggle("is-paper", n === 1);
    onward.hidden = n === 2;
    onward.textContent = n === 0 ? "Next: the room" : "Next: share it";
    look();
  }

  // Everything again from the draft, after more than one letter has changed.
  function fill() {
    for (const [name, input] of inputs) input.value = now.texts[name];
    showAnswers();
    for (const b of places.children) b.setAttribute("aria-pressed", String(b.dataset.place === now.theme));
    for (const b of toolButtons) if (/[A-D]/.test(b.dataset.tool)) b.hidden = LETTERS.indexOf(b.dataset.tool) >= now.values.length;
    keep();
    look();
  }

  const tile = (event) => {
    const box = canvas.getBoundingClientRect();
    return { x: Math.floor((event.clientX - box.left) / box.width * WIDE), y: Math.floor((event.clientY - box.top) / box.height * HEIGHT / 16) };
  };
  let down = null;
  const paint = (event) => {
    const here = tile(event);
    if (here.x < 0 || here.y < 0 || here.x >= WIDE || here.y >= HIGH) return;
    spot = here;
    if (down) put(here.x, here.y, down);
    look();
  };
  const over = new AbortController();
  const on = (target, name, act) => target.addEventListener(name, act, { signal: over.signal });
  on(canvas, "contextmenu", (event) => event.preventDefault());
  on(canvas, "pointerdown", (event) => {
    if (at !== 1) return go(1);
    event.preventDefault();
    canvas.setPointerCapture(event.pointerId);
    remember();
    down = event.button === 2 ? "." : tool;
    return paint(event);
  });
  on(canvas, "pointermove", (event) => {
    if (at !== 1) return;
    const here = tile(event);
    if (here.x !== spot.x || here.y !== spot.y) paint(event);
  });
  for (const name of ["pointerup", "pointercancel"]) on(canvas, name, () => { down = null; keep(); });
  on(canvas, "keydown", (event) => {
    if (at !== 1) return;
    const way = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[event.key];
    if (way) spot = { x: Math.max(1, Math.min(WIDE - 2, spot.x + way[0])), y: Math.max(1, Math.min(HIGH - 2, spot.y + way[1])) };
    else if (event.key === " " || event.key === "Enter") {
      remember();
      put(spot.x, spot.y, tool);
    } else return;
    event.preventDefault();
    keep();
    look();
  });

  copy.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(link.value);
      copy.textContent = "Copied";
    } catch (_) {
      link.focus();
      link.select();
      copy.textContent = "Copy it from the box";
    }
    setTimeout(() => { copy.textContent = "Copy the link"; }, 1800);
  });
  const close = () => {
    over.abort();
    clearTimeout(typing);
    tools.remove();
    canvas.classList.remove("is-paper");
    stage.classList.remove("is-maker");
  };
  test.addEventListener("click", () => {
    const own = unpack(pack(made(now)));
    close();
    onPlay(own);
  });

  brief.replaceChildren(
    el("p", { className: "tour-count", textContent: "Make your own room" }),
    heading,
    el("nav", { className: "maker-tabs", "aria-label": "Steps" }, tabs),
    ...panels,
    onward,
  );
  side.replaceChildren(
    el("div", { className: "maker-state" }, [status, checks]),
    el("div", { className: "tour-actions" }, [
      undo,
      el("button", { type: "button", className: "btn-secondary", textContent: "Start over", onClick: () => {
        remember();
        now = from(example());
        fill();
        go(0);
      } }),
      el("button", { type: "button", className: "btn-secondary", textContent: "Back to the game", onClick: () => {
        close();
        onClose();
      } }),
    ]),
  );
  canvas.after(tools);
  stage.classList.add("is-maker");
  now.map = placeAnswers(now.map, now.values.length);
  fill();
  go(0);
  return close;
}
