// The contract lab: which answers a contract lets a function return.
import { cheats } from "./cheat.js";
import { explore } from "./passes.js";
import { linesOf, says as readContracts } from "./says.js";
import { suggestions } from "./suggest.js";

const PRESETS = {
  bound: "pub fn larger(x: u8, y: u8) -> u8\n    ensures { x ≤ result }",
  full: "pub fn larger(x: u8, y: u8) -> u8\n    ensures { result ≡ max x y }",
  either: "pub fn larger(x: u8, y: u8) -> u8\n    ensures { result ≡ x ⊎ result ≡ y }",
  clamp: "pub fn clamp(value: u8, low: u8, high: u8) -> u8\n    requires { low ≤ high }\n    ensures { (low ≤ result) × (result ≤ high) }",
  digit: "pub fn is_digit(byte: u8) -> bool\n    ensures { result ≡ true → (48 ≤ byte) × (byte < 58) }",
};

// A link holds the contract after `#lab=`, so it is never sent to a server.
const encode = (text) => btoa(String.fromCharCode(...new TextEncoder().encode(text))).replaceAll("+", "-").replaceAll("/", "_").replace(/=+$/, "");
function decode(code) {
  try {
    const bytes = Uint8Array.from(atob(code.replaceAll("-", "+").replaceAll("_", "/")), (c) => c.charCodeAt(0));
    return new TextDecoder("utf-8", { fatal: true }).decode(bytes).slice(0, 4000);
  } catch (_) {
    return null;
  }
}

export const linkedContract = () => (location.hash.startsWith("#lab=") ? decode(location.hash.slice(5)) : null);

export function startLab(el) {
  const editor = document.getElementById("lab-editor");
  const inputs = document.getElementById("lab-inputs");
  const view = document.getElementById("lab-view");
  const says = document.getElementById("lab-says");
  const detail = document.getElementById("lab-detail");
  const copy = document.getElementById("lab-copy");
  const words = document.getElementById("lab-words");
  const stronger = document.getElementById("lab-try");
  const clause = document.getElementById("lab-clause");
  let found = null;
  let values = [];

  // The 256 cells stay, and only their classes change, so a slider is smooth.
  const cells = Array.from({ length: 256 }, (_, i) => el("i", { title: String(i) }));
  const grid = el("div", { className: "lab-grid", role: "img" }, cells);

  function show() {
    const answers = found.answersFor(values);
    const call = `${found.name}(${values.join(", ")})`;
    if (!answers) {
      says.textContent = `${call} breaks the requires clause.`;
      says.dataset.state = "idle";
      detail.textContent = "The contract says nothing about this call. Move a slider.";
      cells.forEach((cell) => { cell.className = "is-idle"; });
      if (found.result !== "u8") view.replaceChildren();
      return;
    }
    const fits = answers.filter((a) => a.fits);
    const some = found.result === "wide" ? " of the answers tried" : "";
    says.dataset.state = fits.length === 1 ? "one" : "loose";
    if (fits.length === 1) says.textContent = some ? `${call} may return ${fits[0].value}, and nothing else tried fits.` : `${call} has to return ${fits[0].value}.`;
    else if (!fits.length) says.textContent = `No answer${some} fits ${call}.`;
    else if (fits.length > 4) says.textContent = `${call} may return any of ${fits.length}${some || " answers"}.`;
    else says.textContent = `${call} may return ${fits.slice(0, -1).map((a) => a.value).join(", ")} or ${fits.at(-1).value}${some && ","}${some}.`;
    detail.textContent = {
      several: `Wrong code could meet this contract, unless every one of these answers is right. Over all calls tried, it refuses ${found.verdict.strength} of 100 wrong answers.`,
      one: `One answer fits each of the ${found.verdict.inputs_tried} inputs tried.`,
      nothing: `No answer fits ${found.verdict.call}, so the function can't return there.`,
      unknown: "Some of the numbers get too big to check here.",
    }[found.verdict.verdict];
    if (found.verdict.verdict === "several" && fits.length === 1) {
      detail.textContent = `Not for every call: ${found.verdict.call} may return ${found.verdict.answers}.`;
    }

    if (found.result === "u8") {
      answers.forEach((a, i) => { cells[i].className = a.fits ? "is-fit" : ""; });
      grid.setAttribute("aria-label", `${fits.length} of 256 answers fit`);
      if (view.firstChild !== grid) view.replaceChildren(grid);
    } else {
      view.replaceChildren(
        el("div", { className: "lab-answers" }, answers.map((a) => el("span", { className: a.fits ? "is-fit" : "", textContent: a.value }))),
      );
    }
  }

  const cheat = document.getElementById("lab-cheat");
  const cheatCode = document.getElementById("lab-cheat-code");
  const cheatSays = document.getElementById("lab-cheat-says");

  // What the contract says in words, wrong code that it accepts, and one that would leave a single answer.
  let edit = null;
  function explain() {
    const files = { "lab.rt": editor.value };
    const [contract] = readContracts(files).contracts;
    words.replaceChildren(...(contract ? linesOf(contract).slice(0, 8) : []).map((text) => el("li", { textContent: text })));
    const found = suggestions(files).find((s) => s.clauses.length === 1)?.clauses[0];
    edit = found?.edit ?? null;
    const [wrong] = cheats(files);
    cheat.hidden = !wrong;
    if (wrong) {
      cheatCode.textContent = wrong.code;
      cheatSays.textContent = `${wrong.call} gives ${wrong.returns}.`;
    }
    stronger.hidden = !found;
    clause.textContent = found?.clause ?? "";
  }
  document.getElementById("lab-use").addEventListener("click", () => {
    if (!edit) return;
    const chars = Array.from(editor.value);
    chars.splice(edit.start, edit.end - edit.start, edit.text);
    load(chars.join(""));
    editor.focus();
  });

  function read() {
    explain();
    found = explore(editor.value);
    copy.hidden = !editor.value.trim();
    if (!found.params) {
      inputs.replaceChildren();
      view.replaceChildren();
      says.dataset.state = "idle";
      if (found.pinned) {
        says.dataset.state = "one";
        says.textContent = "One answer fits.";
        detail.textContent = `It has to equal ${found.pinned}, whatever that is. Read its definition too.`;
      } else {
        says.textContent = found.any ? "This one can't be decided here." : "Write a contract that starts with pub fn.";
        detail.textContent = "The lab reads whole numbers and booleans, with + - * / % ^ ≡ ≢ ≤ < × ⊎ → ↔, min, max, ltb, leb, eqb and cond.";
      }
      return;
    }
    const first = /\((.*)\)$/.exec(found.verdict.call ?? "")?.[1].split(", ").filter((a) => a !== "_") ?? [];
    values = found.params.map((p, i) => {
      if (p.isBool) return first[i] === "true";
      return Number(first[i] ?? i + 1);
    });
    inputs.replaceChildren(...found.params.map((p, i) => {
      const out = el("output", { textContent: String(values[i]) });
      const input = p.isBool
        ? el("input", { type: "checkbox", checked: values[i] })
        : el("input", { type: "range", min: "0", max: String(p.most < 255n ? p.most : 255n) });
      if (!p.isBool) {
        values[i] = Math.min(values[i], 255);
        input.value = String(values[i]);
      }
      input.addEventListener("input", () => {
        values[i] = p.isBool ? input.checked : Number(input.value);
        out.textContent = String(values[i]);
        show();
      });
      return el("label", { className: "lab-input" }, [el("span", { textContent: p.name }), input, out]);
    }));
    show();
  }

  function load(text) {
    editor.value = text;
    read();
  }
  editor.addEventListener("input", read);
  document.querySelectorAll("[data-lab]").forEach((btn) => btn.addEventListener("click", () => load(PRESETS[btn.dataset.lab])));
  copy.addEventListener("click", async () => {
    const url = `${location.origin}${location.pathname}#lab=${encode(editor.value)}`;
    try {
      await navigator.clipboard.writeText(url);
      copy.textContent = "Copied";
    } catch (_) {
      location.hash = `lab=${encode(editor.value)}`;
      copy.textContent = "Link is in the address bar";
    }
    setTimeout(() => { copy.textContent = "Copy link"; }, 1800);
  });
  load(linkedContract() ?? PRESETS.bound);
  return { load };
}
