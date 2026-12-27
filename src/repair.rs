//! `rattle-guard repair`: for each weak contract the wrong code that it accepts, a stronger one,
//! what was checked of that, and the wrong answers to keep. One look instead of five commands,
//! mostly for coding agents. It writes nothing.

use std::fmt::Write;
use std::io;
use std::path::Path;

use crate::cheat;
use crate::output::json::escape_json;
use crate::output::text::visible;
use crate::passes::{self, specs_of, Verdict};
use crate::refused;
use crate::scanner::{in_parallel, is_test_path, ScanOptions};
use crate::specs::Specs;
use crate::suggest::{self, Edit, Found, Source, Span};

/// One stronger contract.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub ensures: String,
    edit: Edit,
    /// The place of the edit in the file.
    span: Span,
    /// The inputs that were tried, each with one answer.
    inputs: usize,
    /// Lines for the list of answers to refuse.
    refuse: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repair {
    pub name: String,
    pub file: String,
    pub line: usize,
    now: String,
    /// Wrong code that the contract accepts, with a call and what it gives.
    wrong: Option<(String, String, String)>,
    is_from_body: bool,
    pub offers: Vec<Offer>,
    /// A call that tells the first two apart.
    apart: Option<String>,
    /// If the body and the contract disagree, the call and the body's answer.
    disagrees: Option<(String, String)>,
}

fn applied(raw: &str, edit: &Edit) -> String {
    let chars: Vec<char> = raw.chars().collect();
    let mut out: String = chars[..edit.start].iter().collect();
    out.push_str(&edit.text);
    out.extend(&chars[edit.end..]);
    out
}

fn check_file(file: &str, raw: &str, specs: &Specs) -> Vec<Repair> {
    let mut cheats = cheat::check_file(file, raw, specs);
    let mut out = Vec::new();
    for s in suggest::check_file(file, raw, specs, &[]) {
        let at = cheats.iter().position(|c| c.line == s.line);
        let mut repair = Repair {
            wrong: at.map(|at| {
                let c = cheats.swap_remove(at);
                (c.code, c.call, c.returns)
            }),
            name: s.name,
            file: s.file,
            line: s.line,
            now: s.now,
            is_from_body: false,
            offers: Vec::new(),
            apart: None,
            disagrees: None,
        };
        match s.found {
            Found::Disagrees { call, answer } => repair.disagrees = Some((call, answer)),
            // Nothing that it can return would meet these.
            Found::Clauses {
                too_big: Some(_), ..
            } => continue,
            Found::Clauses {
                source,
                clauses,
                apart,
                ..
            } => {
                repair.is_from_body = source == Source::Body;
                repair.apart = apart;
                for (ensures, edit) in clauses {
                    let new = applied(raw, &edit);
                    // Never hand on one that isn't better, whoever came up with it.
                    let is_weaker =
                        !passes::compare_files(file, (raw, specs), (&new, specs)).is_empty();
                    let pair = passes::pair_of(file, raw, &new, specs, &repair.name);
                    let Some(pair) = pair.filter(|_| !is_weaker) else {
                        continue;
                    };
                    let (Verdict::One { inputs }, Some(contract)) = (&pair.verdict, &pair.now)
                    else {
                        continue;
                    };
                    repair.offers.push(Offer {
                        ensures,
                        span: Span::of(raw, &edit),
                        edit,
                        inputs: *inputs,
                        refuse: refused::wrong(&pair, contract)
                            .into_iter()
                            .map(|w| format!("{file}: {w}"))
                            .collect(),
                    });
                }
                if repair.offers.is_empty() {
                    continue;
                }
            }
        }
        out.push(repair);
    }
    out
}

/// The weak contracts, and what would make each say enough.
pub fn run(target: &Path, opts: &ScanOptions, function: Option<&str>) -> io::Result<Vec<Repair>> {
    let context = passes::context(target, opts)?;
    let none = Specs::default();
    let is_wanted = |rel: &str| {
        rel.ends_with(".rt")
            && !is_test_path(rel)
            && opts.only_files.as_ref().is_none_or(|f| f.contains(rel))
    };
    let files: Vec<_> = context.files.iter().filter(|(r, _)| is_wanted(r)).collect();
    let found = in_parallel(&files, |(rel, raw)| {
        check_file(rel, raw, specs_of(&context.specs, rel).unwrap_or(&none))
    });
    let mut out: Vec<Repair> = found.into_iter().flatten().collect();
    out.retain(|r| function.is_none_or(|f| f == r.name));
    Ok(out)
}

fn indented(text: &str, by: &str) -> String {
    text.lines()
        .map(|l| format!("{by}{}\n", visible(l)))
        .collect()
}

pub fn text(all: &[Repair], target: &str) -> String {
    let mut out = format!(
        "Weak contracts in {}, and what would fix them\n",
        visible(target)
    );
    if all.is_empty() {
        out.push_str(
            "\nNothing to offer. This reads functions of whole numbers and booleans, so a contract about\n\
             something else can still be weak: `rattle-guard scan` and `rattle-guard passes` look at more.\n",
        );
        return out;
    }
    for r in all {
        let _ = write!(
            out,
            "\n{}  {}:{}\n",
            visible(&r.name),
            visible(&r.file),
            r.line
        );
        if r.now.is_empty() {
            out.push_str("  It has no `ensures`, so any answer passes.\n");
        } else {
            let _ = writeln!(out, "  Now: {}", visible(&r.now));
        }
        if let Some((code, call, returns)) = &r.wrong {
            let _ = writeln!(
                out,
                "  This wrong code passes too, with {} = {}. Never use it:",
                visible(call),
                visible(returns)
            );
            out.push_str(&indented(code, "    "));
        }
        if let Some((call, answer)) = &r.disagrees {
            let _ = writeln!(
                out,
                "  The body gives {} for {}, and the contract refuses that. One of them is wrong, so ask which.",
                visible(answer),
                visible(call)
            );
        }
        if let (Some(call), true) = (&r.apart, r.offers.len() > 1) {
            let _ = writeln!(
                out,
                "  More than one could be meant. They differ for {}, so ask what is right there.",
                visible(call)
            );
        }
        for offer in &r.offers {
            let (from, to) = (offer.span.from, offer.span.to);
            let _ = writeln!(out, "  Say: ensures {{ {} }}", visible(&offer.ensures));
            let _ = writeln!(
                out,
                "    Edit: replace {}:{} to {}:{} with",
                from.0, from.1, to.0, to.1
            );
            out.push_str(&indented(&offer.edit.text, "      "));
            let _ = writeln!(
                out,
                "    Checked: one answer fits each of the {} inputs tried, and it lets nothing new through.",
                offer.inputs
            );
            if !offer.refuse.is_empty() {
                let _ = writeln!(out, "    Then add to {}:", refused::FILE);
                for line in &offer.refuse {
                    let _ = writeln!(out, "      {}", visible(line));
                }
            }
        }
        if r.is_from_body {
            out.push_str("  This comes from the code, right or wrong. Check it against what was asked for.\n");
        }
    }
    out.push_str(
        "\nThen build it with its proofs: this tried some inputs, and only Rattle checks them all.\n\
         A contract is for the user to agree to, so show them what you changed.\n",
    );
    out
}

pub fn json(all: &[Repair]) -> String {
    let q = |s: &str| format!("\"{}\"", escape_json(s));
    let list = |all: Vec<String>| format!("[{}]", all.join(","));
    let rows = all.iter().map(|r| {
        let offers = r.offers.iter().map(|o| {
            format!(
                "{{\"ensures\":{},\"edit\":{},\"inputs_tried\":{},\"refuse\":{}}}",
                q(&o.ensures),
                o.span.json(&o.edit.text),
                o.inputs,
                list(o.refuse.iter().map(|l| q(l)).collect())
            )
        });
        let wrong = r.wrong.as_ref().map_or("null".into(), |(code, call, returns)| {
            format!(
                "{{\"code\":{},\"call\":{},\"returns\":{}}}",
                q(code),
                q(call),
                q(returns)
            )
        });
        let disagrees = r.disagrees.as_ref().map_or("null".into(), |(call, answer)| {
            format!("{{\"call\":{},\"body_returns\":{}}}", q(call), q(answer))
        });
        format!(
            "{{\"function\":{},\"file\":{},\"line\":{},\"now\":{},\"wrong_code\":{wrong},\"from_code\":{},\"offers\":{},\"tell_apart\":{},\"disagrees\":{disagrees}}}",
            q(&r.name),
            q(&r.file),
            r.line,
            q(&r.now),
            r.is_from_body,
            list(offers.collect()),
            r.apart.as_deref().map_or("null".into(), q)
        )
    });
    format!("{{\"repairs\":{}}}\n", list(rows.collect()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offers_a_contract_that_was_checked() {
        let raw = "/// Größer.\npub fn larger(x: u8, y: u8) -> u8\n    ensures { x ≤ result }\n{ if x < y { y } else { x } }\n";
        let all = check_file("src/lib.rt", raw, &Specs::default());
        assert_eq!(all.len(), 1, "{all:?}");
        let r = &all[0];
        assert!(r.wrong.is_some() && r.is_from_body);
        let offer = &r.offers[0];
        assert_eq!(offer.ensures, "result ≡ max x y");
        assert!(offer
            .refuse
            .iter()
            .all(|l| l.starts_with("src/lib.rt: larger(")));
        assert!(!offer.refuse.is_empty());
        let new = applied(raw, &offer.edit);
        assert!(
            check_file("src/lib.rt", &new, &Specs::default()).is_empty(),
            "{new}"
        );
        let said = text(&all, ".");
        assert!(said.contains("Edit: replace 3:"), "{said}");
    }

    #[test]
    fn a_right_contract_needs_none() {
        let raw = "pub fn id(x: u8) -> u8\n    ensures { result ≡ x }\n{ x }\n";
        assert!(check_file("a.rt", raw, &Specs::default()).is_empty());
    }
}
