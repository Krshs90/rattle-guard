// The levels of the game. Each has a contract that looks right. In a "fool"
// level, one wrong answer that it accepts is enough. In a "fix" level, the
// contract has to leave one answer. `scripts/check_levels.mjs` plays them all.

const SORTED = `pub Sorted : List ℕ → Type 0
Sorted [] = ⊤
Sorted (x ∷ []) = ⊤
Sorted (x ∷ y ∷ rest) = (x ≤ y) × Sorted (y ∷ rest)
`;
const ITEMS = `pub In : ℕ → List ℕ → Type 0
In n [] = ⊥
In n (x ∷ rest) = (n ≡ x) ⊎ In n rest

pub AllIn : List ℕ → List ℕ → Type 0
AllIn [] all = ⊤
AllIn (x ∷ rest) all = In x all × AllIn rest all

${SORTED}`;
const BELOW = `pub AllBelow : ℕ → List ℕ → Type 0
AllBelow n [] = ⊤
AllBelow n (x ∷ rest) = (x ≤ n) × AllBelow n rest
`;

export const LEVELS = [
  {
    kind: "fool",
    title: "The larger one",
    goal: "This function returns the larger of two numbers.",
    contract: "pub fn larger(x: u8, y: u8) -> u8\n    ensures { (x ≤ result) × (y ≤ result) }",
    plain: "The result is at least x, and at least y.",
    call: ["1", "2"],
    right: "2",
    solution: "200",
    hint: "The result has to be at least 2. Is there a most?",
    lesson: "The contract has a lower limit and no upper one. Say what the result is: result ≡ max x y.",
  },
  {
    kind: "fool",
    title: "Is it a digit?",
    goal: "This function says whether a byte is a digit, from 48 to 57.",
    contract: "pub fn is_digit(byte: u8) -> bool\n    ensures { result ≡ true → (48 ≤ byte) × (byte < 58) }",
    plain: "If the result is true, then the byte is from 48 to 57.",
    call: ["50"],
    right: "true",
    solution: "false",
    hint: "The clause only speaks when the result is true.",
    lesson: "An arrow promises one direction. A function that always says false meets it. Use ↔ for both.",
  },
  {
    kind: "fool",
    title: "Find it",
    goal: "This function finds the place of 5 in the list, counting from 0.",
    contract: "pub fn find(items: &[u8], wanted: u8) -> Option<usize>\n    ensures { elim result [ Some i ↦ i < length items.now | None ↦ ⊤ ] }",
    plain: "If the result is Some(i), then i is a place in the list. If it is None, nothing more is asked.",
    call: ["[3, 5]", "5"],
    right: "Some(1)",
    solution: "None",
    hint: "What does ⊤ ask for?",
    lesson: "⊤ is always true, so None is always fine, even if the item is there. Say when None is allowed.",
    rule: "rg001",
  },
  {
    kind: "fool",
    title: "The middle",
    goal: "This function returns the average of two numbers, rounded down.",
    contract: "pub fn average(low: u8, high: u8) -> u8\n    requires { low ≤ high }\n    ensures { (low ≤ result) × (result ≤ high) }",
    plain: "The result isn't below low, and it isn't above high.",
    call: ["10", "20"],
    right: "15",
    solution: "10",
    hint: "The answer has to lie between 10 and 20.",
    lesson: "A range is no answer. result ≡ (low + high) / 2 leaves only one.",
  },
  {
    kind: "fool",
    title: "The limit",
    goal: "The crate has const LIMIT: u8 = 100, and this function returns it.",
    contract: "pub fn limit(used: u8) -> Option<u8>\n    ensures { elim result [ Some LIMIT ↦ ⊤ | None ↦ ⊥ ] }",
    // What it means, since the engine reports such a name and doesn't guess.
    means: "pub fn limit(used: u8) -> Option<u8>\n    ensures { elim result [ Some other ↦ ⊤ | None ↦ ⊥ ] }",
    plain: "It seems to say: the result is Some(LIMIT), and never None.",
    call: ["7"],
    right: "Some(100)",
    solution: "Some(3)",
    hint: "In a pattern, a name is a new variable. It isn't the constant.",
    lesson: "Some LIMIT matches any Some. Rattle's own threat model warns of this one. Write result ≡ Some types.LIMIT.",
    rule: "rg021",
  },
  {
    kind: "fool",
    title: "Sort it",
    goal: "This function sorts a list.",
    contract: "pub fn sort(items: &[u8]) -> Vec<u8>\n    ensures { specs.Sorted result }",
    specs: SORTED,
    plain: "The result is in order, from low to high.",
    call: ["[3, 1, 2]"],
    right: "[1, 2, 3]",
    solution: "[]",
    hint: "The contract asks that the result is sorted. Whose items does it hold?",
    lesson: "An empty list is sorted. This is the best-known hole in proved code: the contract never mentions the input.",
    rule: "rg031",
  },
  {
    kind: "fool",
    title: "Sort it again",
    goal: "Somebody fixed the last one: the result has to be as long as the input.",
    contract: "pub fn sort(items: &[u8]) -> Vec<u8>\n    ensures { specs.Sorted result × (length result ≡ length items.now) }",
    specs: SORTED,
    plain: "The result is in order, and as long as the list that came in.",
    call: ["[3, 1, 2]"],
    right: "[1, 2, 3]",
    solution: "[0, 0, 0]",
    hint: "Three numbers in order. Any three.",
    lesson: "Same length isn't same items. A contract for a sort needs a definition of sorting to compare with.",
    rule: "rg031",
  },
  {
    kind: "fool",
    title: "Sort it, last try",
    goal: "Now each item of the result has to be one of the input's, too.",
    contract: "pub fn sort(items: &[u8]) -> Vec<u8>\n    ensures { specs.Sorted result × (length result ≡ length items.now) }\n    ensures { specs.AllIn result items.now }",
    specs: ITEMS,
    plain: "The result is in order, as long as the list, and each item of it is somewhere in the list.",
    call: ["[2, 1, 1]"],
    right: "[1, 1, 2]",
    solution: "[1, 2, 2]",
    hint: "How often is each number in the input? Does the contract count?",
    lesson: "One 1 is gone, and a 2 came twice. A sort has to keep each item as often as it was there.",
    rule: "rg055",
  },
  {
    kind: "fool",
    title: "The change",
    goal: "This function returns the change: what was paid, less the price.",
    contract: "pub fn change(paid: u8, price: u8) -> u8\n    requires { price ≤ paid }\n    ensures { price + result - paid ≡ 0 }",
    plain: "The price plus the result, minus what was paid, is 0.",
    call: ["20", "15"],
    right: "5",
    solution: "0",
    hint: "In a contract, numbers never go below 0. What is 15 - 20 there?",
    lesson: "In ℕ, 15 - 20 is 0. So the clause only says that you don't get too much. Write result ≡ paid - price.",
  },
  {
    kind: "fool",
    title: "The highest score",
    goal: "This function returns the highest score in a list.",
    contract: "pub fn highest(scores: &[u8]) -> u8\n    ensures { specs.AllBelow result scores.now }",
    specs: BELOW,
    plain: "No score in the list is above the result.",
    call: ["[40, 90, 60]"],
    right: "90",
    solution: "255",
    hint: "No score may be above the result. Does the result have to be a score?",
    lesson: "The contract has to say two things: nothing is higher, and the result is in the list.",
  },
  {
    kind: "fix",
    title: "Your turn: the larger one",
    goal: "Now you write the contract. Change it so that only the larger number fits.",
    start: "pub fn larger(x: u8, y: u8) -> u8\n    ensures { x ≤ result }",
    solution: "pub fn larger(x: u8, y: u8) -> u8\n    ensures { result ≡ max x y }",
    hint: "The names max and min are there for you.",
    lesson: "One answer for each call. Now a proof means that the function works.",
  },
  {
    kind: "fix",
    title: "Your turn: is it a digit?",
    goal: "Change it so that the answer is true for 48 to 57, and false for the rest.",
    start: "pub fn is_digit(byte: u8) -> bool\n    ensures { result ≡ true → (48 ≤ byte) × (byte < 58) }",
    solution: "pub fn is_digit(byte: u8) -> bool\n    ensures { result ≡ true ↔ (48 ≤ byte) × (byte < 58) }",
    hint: "One arrow points one way.",
    lesson: "↔ says it in both directions, so a lazy false doesn't pass.",
  },
  {
    kind: "fix",
    title: "Your turn: keep it in range",
    goal: "The function returns value, or the nearer end if value is outside of low to high.",
    start: "pub fn clamp(value: u8, low: u8, high: u8) -> u8\n    requires { low ≤ high }\n    ensures { (low ≤ result) × (result ≤ high) }",
    solution: "pub fn clamp(value: u8, low: u8, high: u8) -> u8\n    requires { low ≤ high }\n    ensures { result ≡ min high (max low value) }",
    hint: "First the larger of low and value. Then the smaller of that and high.",
    lesson: "That's all of them. Reading a contract for what it leaves out is the part that no proof does for you.",
  },
];
