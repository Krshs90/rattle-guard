//! `rattle-guard strength`: how much of what is wrong each contract refuses. It
//! puts a number on what `passes` finds. `site/passes.js` works out the same one.

use std::fmt::Write;

use crate::output::json::escape_json;
use crate::output::text::visible;
use crate::passes::{Entry, Passes, Verdict};

/// How many contracts to list without `--all`.
const SHOWN: usize = 20;

/// What a contract is worth, weakest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Level {
    /// It refuses none of the answers tried.
    Nothing,
    /// It has a way out: `None` or an `Err` that is always right.
    WayOut,
    /// It refuses some wrong answers, but not all.
    Some,
    /// One answer is left for each call.
    Exact,
}

/// The level, and the wrong answers of 100 that it refuses, if that was counted.
fn rate(e: &Entry) -> Option<(Level, Option<u32>)> {
    Some(match &e.verdict {
        Verdict::Several { strength: 0, .. } => (Level::Nothing, Some(0)),
        Verdict::Several { strength, .. } => (Level::Some, Some(*strength)),
        Verdict::Always { .. } | Verdict::Open { .. } => (Level::WayOut, None),
        Verdict::One { .. } | Verdict::Pinned { .. } => (Level::Exact, Some(100)),
        // Of one that can't be met, no answer is wrong or right.
        Verdict::Nothing { .. } | Verdict::Unknown => return None,
    })
}

pub struct Strengths<'a> {
    /// Weakest first, with those that have a way out before the numbers.
    rated: Vec<(&'a Entry, Level, Option<u32>)>,
    undecided: usize,
}

pub fn of(found: &Passes) -> Strengths<'_> {
    let mut rated: Vec<_> = found
        .entries
        .iter()
        .filter_map(|e| rate(e).map(|(level, strength)| (e, level, strength)))
        .collect();
    rated.sort_by_key(|(_, level, strength)| (*level, *strength));
    Strengths {
        undecided: found.entries.len() - rated.len(),
        rated,
    }
}

impl Strengths<'_> {
    fn count(&self, level: Level) -> usize {
        self.rated.iter().filter(|(_, l, _)| *l == level).count()
    }

    /// The contracts that refuse less than this. One with a way out isn't
    /// counted, since whether that is wrong is a question of what it's for.
    pub fn below(&self, least: u32) -> usize {
        let numbers = self.rated.iter().filter_map(|(_, _, strength)| *strength);
        numbers.filter(|s| *s < least).count()
    }

    /// Each contract that could be counted, with its number.
    pub fn numbers(&self) -> impl Iterator<Item = (&Entry, u32)> {
        self.rated.iter().filter_map(|(e, _, n)| Some((*e, (*n)?)))
    }

    pub fn text(&self, target: &str, all: bool) -> String {
        let mut out = format!(
            "How much of what is wrong the contracts in {} refuse\n\n",
            visible(target)
        );
        let open: Vec<_> = self
            .rated
            .iter()
            .filter(|(_, level, _)| *level < Level::Exact)
            .collect();
        let shown = if all { open.len() } else { SHOWN };
        for (e, _, strength) in open.iter().take(shown) {
            let number = strength.map_or("   –".to_string(), |s| format!("{s:>3}%"));
            let _ = writeln!(
                out,
                "  {number}  {}  {}:{}",
                visible(&e.name),
                visible(&e.file),
                e.line
            );
            if let Some(line) = e.sentence() {
                let _ = writeln!(out, "        {}", visible(&line));
            }
        }
        if open.len() > shown {
            let _ = writeln!(
                out,
                "\n  {} more. Use --all to see them.",
                open.len() - shown
            );
        }
        if !open.is_empty() {
            out.push('\n');
        }
        for (level, says) in [
            (Level::Exact, "with one answer for each call: 100%"),
            (Level::Some, "with some wrong answers left"),
            (Level::WayOut, "with a way out, None or an Err: –"),
            (Level::Nothing, "that refuse no answer tried: 0%"),
        ] {
            if self.count(level) > 0 {
                let _ = writeln!(out, "{:>5} {says}", self.count(level));
            }
        }
        if self.undecided > 0 {
            let _ = writeln!(
                out,
                "{:>5} not rated, since this can't work them out",
                self.undecided
            );
        }
        if self.rated.is_empty() && self.undecided == 0 {
            out.push_str("  No public function here has an ensures.\n");
        }
        out.push('\n');
        out.push_str(
            "70% means that of 100 wrong answers tried, the contract refuses 70. It tries small inputs, and\n\
             answers near those that the contract names, so compare a contract with itself and not with another.\n\
             A low number can be fine, as for a function that may pick any match.\n",
        );
        out
    }

    pub fn json(&self) -> String {
        let list: Vec<String> = self
            .rated
            .iter()
            .map(|(e, level, strength)| {
                format!(
                    "{{\"name\":\"{}\",\"file\":\"{}\",\"line\":{},\"level\":\"{}\",\"strength\":{},\"example\":{}}}",
                    escape_json(&e.name),
                    escape_json(&e.file),
                    e.line,
                    match level {
                        Level::Nothing => "none",
                        Level::WayOut => "way_out",
                        Level::Some => "some",
                        Level::Exact => "exact",
                    },
                    strength.map_or("null".to_string(), |s| s.to_string()),
                    match e.sentence() {
                        Some(line) if *level < Level::Exact => format!("\"{}\"", escape_json(&line)),
                        _ => "null".to_string(),
                    }
                )
            })
            .collect();
        format!(
            "{{\"contracts\":[{}],\"not_rated\":{}}}\n",
            list.join(","),
            self.undecided
        )
    }
}
