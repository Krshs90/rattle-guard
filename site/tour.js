// The guided tour: a contract that looks right, the wrong code that it accepts,
// and the contract that refuses it. Every answer here comes from the engine.
import { cheats } from "./cheat.js";
import { passes } from "./passes.js";

const HEAD = "pub fn sort(items: &[u32]) -> Vec<u32>\n";
const LOOSE = `${HEAD}    ensures { specs.Sorted result }`;
const FULL = `${HEAD}    ensures { result ≡ specs.sorted items.now }`;
const SPECS = `pub Sorted : List ℕ → Type 0
Sorted [] = ⊤
Sorted (x ∷ []) = ⊤
Sorted (x ∷ y ∷ rest) = (x ≤ y) × Sorted (y ∷ rest)

insert : ℕ → List ℕ → List ℕ
insert x [] = x ∷ []
insert x (y ∷ ys) = cond (leb x y) (x ∷ y ∷ ys) (y ∷ insert x ys)

pub sorted : List ℕ → List ℕ
sorted [] = []
sorted (x ∷ xs) = insert x (sorted xs)
`;
const filesOf = (contract) => ({ "src/lib.rt": `${contract}\n{ todo() }\n`, "specs/Lib.antt": SPECS });

function steps() {
  const [cheat] = cheats(filesOf(LOOSE));
  const [loose] = passes(filesOf(LOOSE)).functions;
  const [full] = passes(filesOf(FULL)).functions;
  const isRefused = cheats(filesOf(FULL)).length === 0;
  return [
    {
      title: "This contract looks right.",
      code: LOOSE,
      state: "good",
      says: "Your sort is proved: its result is always sorted.",
      note: "A proof shows that the code does what the contract says. It can't tell you that the contract says enough.",
      next: "What could go wrong?",
    },
    {
      title: "This code passes the same proof.",
      code: cheat.code.replace(" { ", "\n{\n    ").replace(/ \}$/, "\n}"),
      state: "bad",
      says: `${cheat.call} gives ${cheat.returns}. Every item is gone.`,
      note: "An empty list is sorted, so the contract accepts it. rattle-guard cheat writes code like this for your own contracts.",
      next: "What did the contract miss?",
    },
    {
      title: "It accepts more than one answer.",
      code: LOOSE,
      state: "bad",
      says: `${loose.call} may return ${loose.answers}.`,
      note: "Only one of these is a sorted copy of the input. The contract never says that the items stay the same.",
      next: "Fix the contract",
    },
    {
      title: "Say what the answer is.",
      code: FULL,
      state: "good",
      says: `One answer fits each of the ${full.inputs_tried} inputs tried${isRefused ? ", and the empty list isn't it" : ""}.`,
      note: "specs.sorted is a short definition that you can read. Now a proof means that the sort works.",
      next: "Try your own contract",
    },
  ];
}

export function startTour(el, { onDone }) {
  const mount = document.getElementById("tour");
  const opener = document.getElementById("tour-open");
  let all = null;
  let at = 0;

  function close() {
    mount.hidden = true;
    opener.setAttribute("aria-expanded", "false");
    opener.focus();
  }

  function show(focus) {
    const step = all[at];
    const title = el("h2", { className: "tour-title", tabIndex: -1, textContent: step.title });
    const next = el("button", {
      type: "button",
      className: "btn-primary",
      textContent: step.next,
      onClick: () => {
        if (at + 1 < all.length) {
          at += 1;
          show(true);
          return;
        }
        mount.hidden = true;
        opener.setAttribute("aria-expanded", "false");
        onDone();
      },
    });
    const back = el("button", {
      type: "button",
      className: "btn-secondary",
      textContent: "Back",
      onClick: () => {
        at -= 1;
        show(true);
      },
    });
    mount.replaceChildren(el("div", { className: "tour-card" }, [
      el("div", { className: "tour-top" }, [
        el("span", { className: "tour-count", textContent: `${at + 1} of ${all.length}` }),
        el("button", { type: "button", className: "tour-close", "aria-label": "Close the tour", textContent: "×", onClick: close }),
      ]),
      title,
      el("pre", { className: "tour-code" }, [el("code", { textContent: step.code })]),
      el("p", { className: `tour-says is-${step.state}`, textContent: step.says }),
      el("p", { className: "tour-note", textContent: step.note }),
      el("div", { className: "tour-actions" }, at > 0 ? [next, back] : [next]),
    ]));
    if (focus) title.focus({ preventScroll: true });
  }

  function open() {
    all ??= steps();
    at = 0;
    mount.hidden = false;
    opener.setAttribute("aria-expanded", "true");
    show(true);
    mount.scrollIntoView({ behavior: "smooth", block: "nearest" });
  }
  opener.addEventListener("click", () => (mount.hidden ? open() : close()));
  mount.addEventListener("keydown", (e) => {
    if (e.key === "Escape") close();
  });
  return { open };
}
