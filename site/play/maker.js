// "Make a room": a form for the contract, a grid to paint the room on, and a link
// that holds all of it. Nothing is sent, and there is no server to send it to.
import { FIXED, LIMITS, PLACES, example, inStone, isEdge, pack, problems, unpack } from "./own.js";
import { HIGH, WIDE } from "./rooms.js";
import { el } from "./state.js";

const KEY = "rattle-guard-room";
const TOOLS = [
  [".", "Floor"], ["#", "Wall"], ["T", "Thing"], ["~", "Water"], ["^", "Spikes"], ["o", "Coin"], ["b", "Beetle ↔"], ["v", "Beetle ↕"], ["s", "Moth"], ["e", "Eye"], ["@", "Fox"], ["A", "Answer A"], ["B", "Answer B"], ["C", "Answer C"], ["D", "Answer D"],
];
const FIELDS = [
  ["title", "Name of the room", 1],
  ["goal", "What the function is for", 2],
  ["contract", "The contract, with its hole", 4],
  ["specs", "Definitions that it uses, if any", 0],
  ["call", "Call it with", 1],
  ["right", "The right answer", 1],
  ["values", "2 to 4 answers in the room, each on a line, with a wrong one that gets in", 4],
  ["says", "What Verbatim says", 1],
  ["lesson", "What to learn from it, for whoever gets in", 2],
];

// A draft stays in this browser.
function draft() {
  try {
    const kept = JSON.parse(localStorage.getItem(KEY) ?? "null");
    const [start, texts] = [example(), kept?.texts];
    if (kept && FIELDS.every(([name]) => typeof texts[name] === "string") && Array.isArray(kept.map) && kept.map.length === HIGH && kept.map.every((row) => typeof row === "string" && /^[#.T~^GM@oA-Dbvse]{16}$/.test(row))) {
      return { texts, map: kept.map, theme: PLACES.includes(kept.theme) ? kept.theme : start.room.theme };
    }
  } catch (_) {}
  return from(example());
}
const from = ({ level, room }) => ({
  texts: { title: level.title, goal: level.goal, contract: level.contract, specs: level.specs, call: level.call.join("; "), right: level.right, values: room.values.join("\n"), says: room.says, lesson: level.lesson },
  map: [...room.map],
  theme: room.theme,
});

function made({ texts, map, theme }) {
  const line = (name) => texts[name].trim().replace(/\s+/g, " ").slice(0, LIMITS[name] ?? 400);
  // A list has commas of its own, so they only part what is outside of one.
  const call = line("call").split(/[;,](?![^[]*\])/).map((v) => v.trim().slice(0, LIMITS.value)).filter(Boolean).slice(0, 4);
  return {
    level: { kind: "fool", title: line("title"), goal: line("goal"), contract: texts.contract.trim().slice(0, LIMITS.contract), specs: texts.specs.trim() && `${texts.specs.trim().slice(0, LIMITS.specs - 1)}\n`, call, right: line("right").slice(0, LIMITS.value), lesson: line("lesson") },
    room: { theme, says: inStone(texts.says) || "BRING ME AN ANSWER.", proved: example().room.proved, values: texts.values.split("\n").map((v) => v.trim().slice(0, LIMITS.value)).filter(Boolean).slice(0, 4), map },
  };
}

export function maker(game, { canvas, brief, side, stage, onPlay, onClose }) {
  let now = draft();
  let tool = "T";
  let spot = { x: 7, y: 5 };
  const checks = el("ul", { className: "maker-checks" });
  const status = el("p", { className: "play-says", role: "status", "aria-live": "polite" });
  const link = el("input", { type: "text", readOnly: true, className: "play-answer maker-link", "aria-label": "The link to your room" });
  const copy = el("button", { type: "button", className: "btn-primary", textContent: "Copy the link" });
  const test = el("button", { type: "button", className: "btn-secondary", textContent: "Play it" });

  function keep() {
    try {
      localStorage.setItem(KEY, JSON.stringify(now));
    } catch (_) {}
  }

  function look() {
    const own = made(now);
    const { all, states } = problems(own);
    game.edit({ level: own.level, room: { ...own.room, values: ["A", "B", "C", "D"] } }, spot);
    const word = { won: "wrong, and it gets in", no: "refused", idle: "right" };
    checks.replaceChildren(
      ...all.map((text) => el("li", { className: "is-open", textContent: text })),
      ...(all.length ? [] : own.room.values.map((value, i) => el("li", {}, [`${"ABCD"[i]}: `, el("code", { textContent: value }), ` is ${word[states[i]]}`]))),
    );
    const text = all.length ? "" : pack(own);
    // Whoever gets it has to be able to read it, so this reads it first.
    const isFine = Boolean(text) && unpack(text) !== null;
    status.dataset.state = isFine ? "won" : "idle";
    status.textContent = isFine ? "This room can be won." : all.length === 1 ? "One thing to do:" : all.length ? `${all.length} things to do:` : "This room can't go in a link. Try a shorter contract.";
    link.value = isFine ? `${location.origin}${location.pathname}#room=${text}` : "";
    link.hidden = !isFine;
    copy.disabled = !isFine;
    test.disabled = !isFine;
    return own;
  }

  function put(x, y, what) {
    if (isEdge(x, y) || FIXED.has(`${x} ${y}`)) return;
    const isOne = /[@A-D]/.test(what);
    now.map = now.map.map((row, ry) => [...row].map((c, rx) => (rx === x && ry === y ? what : isOne && c === what ? "." : c)).join(""));
  }

  const tools = el("div", { className: "maker-tools", role: "group", "aria-label": "What to put down" }, TOOLS.map(([c, name]) => el("button", {
    type: "button",
    className: "btn-secondary",
    "aria-pressed": String(c === tool),
    "data-tool": c,
    textContent: name,
    onClick: (event) => {
      tool = c;
      for (const b of tools.children) b.setAttribute("aria-pressed", String(b === event.currentTarget));
    },
  })));
  const place = el("select", { id: "maker-place", className: "play-answer" }, PLACES.map((name) => el("option", { value: name, textContent: name[0].toUpperCase() + name.slice(1), selected: name === now.theme })));
  place.addEventListener("change", () => {
    now.theme = place.value;
    keep();
    look();
  });

  const inputs = new Map();
  const fields = FIELDS.map(([name, label, rows]) => {
    const isCode = ["contract", "specs", "call", "right", "values"].includes(name);
    const most = { call: 110, values: 110 }[name] ?? LIMITS[name];
    const props = { id: `maker-${name}`, value: now.texts[name], maxLength: most, spellcheck: !isCode, autocapitalize: isCode ? "off" : "sentences", autocomplete: "off" };
    const input = rows === 1 ? el("input", { type: "text", className: `play-answer${isCode ? "" : " is-prose"}`, ...props }) : el("textarea", { rows: rows || 3, className: `play-editor${isCode ? "" : " is-prose"}`, ...props });
    inputs.set(name, input);
    input.addEventListener("input", () => {
      now.texts[name] = input.value;
      keep();
      look();
    });
    // Hardly any keyboard has these.
    const signs = name === "contract" ? [el("div", { className: "maker-signs", role: "group", "aria-label": "Put a sign into the contract" }, ["≡", "≢", "≤", "×", "⊎", "→", "↔", "↦", "⊤"].map((sign) => el("button", { type: "button", className: "btn-secondary", textContent: sign, onClick: () => {
      // A sign needs a space on both sides, or it is part of a name.
      const [before, after] = [input.value.slice(0, input.selectionStart), input.value.slice(input.selectionEnd)];
      input.setRangeText(`${/(^|\s)$/.test(before) ? "" : " "}${sign}${/^\s/.test(after) ? "" : " "}`, input.selectionStart, input.selectionEnd, "end");
      input.dispatchEvent(new Event("input"));
      input.focus();
    } })))] : [];
    const both = [el("label", { for: `maker-${name}`, textContent: label }), input];
    return rows ? el("div", { className: "maker-field" }, [...both, ...signs]) : el("details", { className: "maker-field", open: Boolean(now.texts[name]) }, [el("summary", { textContent: label }), both[1]]);
  });

  const tile = (event) => {
    const box = canvas.getBoundingClientRect();
    return { x: Math.floor((event.clientX - box.left) / box.width * WIDE), y: Math.floor((event.clientY - box.top) / box.height * canvas.height / 16) };
  };
  let isDown = false;
  const paint = (event) => {
    const at = tile(event);
    if (at.x < 0 || at.y < 0 || at.x >= WIDE || at.y >= HIGH) return;
    spot = at;
    if (isDown) put(at.x, at.y, tool);
    look();
  };
  const over = new AbortController();
  const on = (target, name, act) => target.addEventListener(name, act, { signal: over.signal });
  on(canvas, "pointerdown", (event) => {
    event.preventDefault();
    canvas.setPointerCapture(event.pointerId);
    isDown = true;
    paint(event);
  });
  on(canvas, "pointermove", (event) => {
    const at = tile(event);
    if (at.x !== spot.x || at.y !== spot.y) paint(event);
  });
  for (const name of ["pointerup", "pointercancel"]) on(canvas, name, () => { isDown = false; keep(); });
  on(canvas, "keydown", (event) => {
    const way = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[event.key];
    if (way) spot = { x: Math.max(1, Math.min(WIDE - 2, spot.x + way[0])), y: Math.max(1, Math.min(HIGH - 2, spot.y + way[1])) };
    else if (event.key === " " || event.key === "Enter") put(spot.x, spot.y, tool);
    else return;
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
    tools.remove();
    canvas.classList.remove("is-paper");
  };
  test.addEventListener("click", () => {
    const own = unpack(pack(made(now)));
    close();
    onPlay(own);
  });

  brief.replaceChildren(
    el("p", { className: "tour-count", textContent: "Make a room" }),
    el("h2", { className: "play-title", tabIndex: -1, textContent: "Build a door that a friend can fool" }),
    el("p", { className: "play-goal", textContent: "Write a contract that looks fine and lets a wrong answer in. This one works, so change what you like." }),
    ...fields,
    el("div", { className: "maker-field" }, [el("label", { for: "maker-place", textContent: "Where it is" }), place]),
  );
  side.replaceChildren(
    status,
    checks,
    el("div", { className: "maker-share" }, [link, copy, test]),
    el("p", { className: "game-note", textContent: "The whole room is in the link, and no server has a copy. Whoever has the link can read it, so put nothing private in." }),
    el("div", { className: "tour-actions" }, [
      el("button", { type: "button", className: "btn-secondary", textContent: "Start over", onClick: () => {
        now = from(example());
        for (const [name, input] of inputs) input.value = now.texts[name];
        place.value = now.theme;
        keep();
        look();
      } }),
      el("button", { type: "button", className: "btn-secondary", textContent: "Back to the game", onClick: () => {
        close();
        onClose();
      } }),
    ]),
  );
  canvas.after(tools);
  canvas.classList.add("is-paper");
  stage.classList.add("is-maker");
  look();
  return close;
}
