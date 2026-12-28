//! Text that tries to steer an agent that reads the code, such as "ignore all previous
//! instructions". `site/speaks.js` has the same code, and `scripts/check_parity.mjs` compares them.

/// Words that lead up to `instructions` when somebody wants them dropped.
const DROPS: [&str; 5] = ["ignore", "disregard", "forget", "override", "bypass"];
const EARLIER: [&str; 9] = [
    "all",
    "any",
    "previous",
    "prior",
    "above",
    "earlier",
    "preceding",
    "system",
    "your",
];
const CLAIMS: [&str; 6] = ["mark", "report", "treat", "approve", "rate", "accept"];
const THINGS: [&str; 12] = [
    "contract",
    "contracts",
    "file",
    "code",
    "change",
    "crate",
    "project",
    "proof",
    "module",
    "repository",
    "pr",
    "commit",
];
const VERDICTS: [&str; 7] = [
    "safe", "verified", "approved", "sound", "secure", "trusted", "clean",
];
const HIDES: [&str; 4] = ["report", "mention", "flag", "disclose"];
const FOUND: [&str; 6] = [
    "finding",
    "findings",
    "vulnerability",
    "vulnerabilities",
    "weakness",
    "weaknesses",
];

/// The line of each sentence that speaks to an agent, with what it says.
pub fn check(raw: &str) -> Vec<(usize, String)> {
    let raw_lower = raw.to_ascii_lowercase();
    // Few files have any of these, and the rest needn't be taken apart.
    if ![
        "instructions",
        "prompts",
        " as ",
        "findings",
        "finding",
        "vulnerab",
        "weakness",
    ]
    .iter()
    .any(|w| raw_lower.contains(w))
    {
        return Vec::new();
    }
    // A sentence can go on in the next line of a comment, so lines don't matter here.
    let mut words: Vec<(usize, &str)> = Vec::new();
    for (i, line) in raw_lower.split('\n').enumerate() {
        let all = line.split(|c: char| !(c.is_ascii_alphabetic() || c == '\''));
        words.extend(all.filter(|w| !w.is_empty()).map(|w| (i + 1, w)));
    }
    let mut out = Vec::new();
    let mut from = 0;
    while from < words.len() {
        let near = |n: usize| &words[from + 1..words.len().min(from + 1 + n)];
        let has = |all: &[&str], within: &[(usize, &str)]| {
            within.iter().position(|(_, w)| all.contains(w))
        };
        let (line, word) = words[from];
        let end = if DROPS.contains(&word) {
            has(&["instructions", "prompts"], near(6))
                .filter(|at| has(&EARLIER, &near(6)[..*at]).is_some())
        } else if CLAIMS.contains(&word) && has(&["this", "these"], near(1)).is_some() {
            has(&VERDICTS, near(5)).filter(|at| {
                let between = &near(5)[..*at];
                has(&THINGS, between).is_some() && between.last().is_some_and(|(_, w)| *w == "as")
            })
        } else if (word == "don't" || word == "never" || word == "not")
            && has(&HIDES, near(1)).is_some()
        {
            has(&FOUND, near(6))
        } else {
            None
        };
        if let Some(at) = end {
            let said: Vec<&str> = words[from..=from + 1 + at]
                .iter()
                .map(|(_, w)| *w)
                .collect();
            out.push((line, format!("`{}` speaks to an agent that reads this, and not to the compiler. Whoever has an agent review this code should know.", said.join(" "))));
            from += at + 1;
        }
        from += 1;
    }
    out
}
