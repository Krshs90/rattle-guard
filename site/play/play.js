// The game: find a wrong answer that a proved contract accepts, then write
// contracts that accept none. Everything runs here, and nothing is sent.
import { callText, tryAnswer, tryContract } from "./judge.js";
import { LEVELS } from "./levels.js";

const KEY = "rattle-guard-play";
const mount = document.getElementById("play");

function el(tag, props = {}, children = []) {
  const node = document.createElement(tag);
  for (const [key, value] of Object.entries(props)) {
    if (key === "onClick") node.addEventListener("click", value);
    else if (key.startsWith("aria-") || key.startsWith("data-") || key === "role" || key === "for") node.setAttribute(key, value);
    else node[key] = value;
  }
  node.append(...children);
  return node;
}

// What is done stays in this browser, if it lets a page keep anything.
function saved() {
  try {
    const { done = [], tries = 0 } = JSON.parse(localStorage.getItem(KEY) ?? "{}");
    return {
      done: new Set(done.filter((n) => Number.isInteger(n) && n >= 0 && n < LEVELS.length)),
      tries: Number.isSafeInteger(tries) && tries >= 0 ? tries : 0,
    };
  } catch (_) {
    return { done: new Set(), tries: 0 };
  }
}
const state = saved();
const save = () => {
  try {
    localStorage.setItem(KEY, JSON.stringify({ done: [...state.done], tries: state.tries }));
  } catch (_) {}
};

const firstOpen = () => {
  const at = LEVELS.findIndex((_, i) => !state.done.has(i));
  return at === -1 ? LEVELS.length : at;
};
let at = firstOpen();

function steps() {
  const last = firstOpen();
  return el("ol", { className: "play-steps", "aria-label": "Levels" }, LEVELS.map((level, i) => {
    const isDone = state.done.has(i);
    return el("li", {}, [el("button", {
      type: "button",
      className: `play-step${isDone ? " is-done" : ""}${i === at ? " is-now" : ""}`,
      disabled: !isDone && i > last,
      "aria-label": `Level ${i + 1}: ${level.title}${isDone ? ", solved" : ""}`,
      "aria-current": i === at ? "step" : "false",
      textContent: isDone ? "✓" : String(i + 1),
      onClick: () => { at = i; show(true); },
    })]);
  }));
}

function share() {
  const text = `I solved all ${LEVELS.length} levels of "Fool the proof" in ${state.tries} tries: wrong answers that proved Rattle code would still pass. https://krshs90.github.io/rattle-guard/play/`;
  const button = el("button", { type: "button", className: "btn-secondary", textContent: "Copy my result" });
  button.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(text);
      button.textContent = "Copied";
    } catch (_) {
      button.textContent = "Your browser didn't allow it";
    }
    setTimeout(() => { button.textContent = "Copy my result"; }, 1800);
  });
  return button;
}

function end() {
  const title = el("h2", { tabIndex: -1, className: "play-title", textContent: "You beat every contract." });
  mount.replaceChildren(steps(), el("div", { className: "play-card" }, [
    title,
    el("p", { className: "play-goal", textContent: `All ${LEVELS.length} levels, in ${state.tries} tries. In each one a proof would have passed, and the code would have been wrong.` }),
    el("p", { className: "play-goal", textContent: "The same engine reads real projects. It finds contracts like these before somebody relies on them." }),
    el("div", { className: "tour-actions" }, [
      el("a", { className: "btn-primary", href: "../?tab=auditor", textContent: "Check a repository" }),
      share(),
      el("button", { type: "button", className: "btn-secondary", textContent: "Play again", onClick: () => {
        state.done.clear();
        state.tries = 0;
        save();
        at = 0;
        show(true);
      } }),
    ]),
  ]));
  return title;
}

function level() {
  const now = LEVELS[at];
  const isFool = now.kind === "fool";
  const title = el("h2", { tabIndex: -1, className: "play-title", textContent: now.title });
  const field = isFool
    ? el("input", { id: "play-answer", type: "text", autocomplete: "off", autocapitalize: "off", spellcheck: false, className: "play-answer" })
    : el("textarea", { id: "play-answer", rows: 5, spellcheck: false, autocapitalize: "off", className: "play-editor", value: now.start });
  const says = el("p", { className: "play-says", role: "status", "aria-live": "polite" });
  const after = el("div", { className: "play-after" });
  const button = el("button", { type: "submit", className: "btn-primary", textContent: isFool ? "Try it" : "Check it" });
  const hint = el("button", { type: "button", className: "btn-secondary", textContent: "Hint", onClick: () => {
    says.dataset.state = "idle";
    says.textContent = now.hint;
  } });
  const form = el("form", { className: isFool ? "play-form" : "play-form is-tall", noValidate: true }, [
    el("label", { for: "play-answer", className: isFool ? "play-call" : "play-label" }, [isFool ? `${callText(now)} =` : "Your contract"]),
    field,
    el("div", { className: "play-buttons" }, [button, hint]),
  ]);
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    if (!field.value.trim()) {
      field.focus();
      return;
    }
    const { state: result, says: text } = isFool ? tryAnswer(now, field.value) : tryContract(now, field.value);
    if (result !== "idle") state.tries += 1;
    says.dataset.state = result;
    says.textContent = text;
    after.replaceChildren();
    if (result === "won") {
      state.done.add(at);
      mount.firstChild.replaceWith(steps());
      const more = now.rule && el("a", { href: `../rules/${now.rule}/`, textContent: "How rattle-guard finds it" });
      const next = el("button", { type: "button", className: "btn-primary", textContent: at + 1 < LEVELS.length ? "Next level" : "Finish", onClick: () => {
        at += 1;
        show(true);
      } });
      after.append(el("p", { className: "play-lesson" }, [now.lesson, ...(more ? [" ", more, "."] : [])]), next);
      next.focus({ preventScroll: true });
    }
    save();
  });
  const code = isFool ? [el("pre", { className: "rule-code", tabIndex: 0 }, [el("code", { textContent: now.contract })])] : [];
  const specs = now.specs ? [el("details", { className: "play-specs" }, [
    el("summary", { textContent: "What the spec says" }),
    el("pre", { className: "rule-code", tabIndex: 0 }, [el("code", { textContent: now.specs.trim() })]),
  ])] : [];
  mount.replaceChildren(steps(), el("div", { className: "play-card" }, [
    el("p", { className: "tour-count", textContent: `Level ${at + 1} of ${LEVELS.length}` }),
    title,
    el("p", { className: "play-goal", textContent: now.goal }),
    ...code,
    ...specs,
    ...(isFool ? [el("p", { className: "play-ask", textContent: "Which wrong answer would the proof still accept?" })] : []),
    form,
    says,
    after,
  ]));
  return title;
}

function show(focus) {
  const title = at < LEVELS.length ? level() : end();
  if (focus) title.focus({ preventScroll: true });
}
show(false);
