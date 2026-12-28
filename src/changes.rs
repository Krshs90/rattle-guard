//! What a change does to a contract: whether it still says all that it did.

use std::collections::HashMap;

use crate::expr::{claims, eval_truth, Truth};
use crate::fields::close;
use crate::implies::{follows, read, Term};
use crate::lexer::{clean_rt, find_word, parse_fns, scopes, FnDecl, LineIndex};
use crate::model::Finding;
use crate::passes::Opened;
use crate::scanner::{
    file_is_total, push_finding, split_top_level_commas, unsigned_type_max, unsigned_vars,
};

/// A contract that others rely on.
pub struct Shared {
    decl: FnDecl,
    line: usize,
    is_total: bool,
    who: &'static str,
    /// What it is in, such as `impl Account`.
    scope: String,
    /// Its code, without the spaces and its own name.
    body: String,
}

/// One claim of a clause: its meaning, and how it is written.
struct Claim {
    term: Term,
    shown: String,
}

pub fn shared_contracts(raw: &str) -> Vec<Shared> {
    let clean = clean_rt(&crate::macros::text(raw));
    let chars: Vec<char> = clean.chars().collect();
    let lines = LineIndex::new(&chars);
    let all_total = file_is_total(&clean);
    let fns = parse_fns(&chars);
    let scopes = scopes(&chars, &fns);
    // A trait's method says what each type that has the trait has to do.
    let is_method = |scope: &str| scope.rsplit(" / ").any(|s| s.starts_with("trait "));
    fns.into_iter()
        .zip(scopes)
        .filter(|(decl, scope)| decl.is_shared() || is_method(scope))
        .map(|(decl, scope)| Shared {
            who: if decl.is_pub {
                "Public function"
            } else if is_method(&scope) {
                "Trait method"
            } else {
                "Function"
            },
            line: lines.locate(decl.offset).0,
            is_total: decl.is_total || (all_total && !decl.is_partial()),
            body: {
                let from = decl.header_end.min(chars.len());
                let end = if chars.get(from) == Some(&'{') {
                    close(&chars, from).unwrap_or(from)
                } else {
                    from
                };
                chars[from..end]
                    .iter()
                    .filter(|c| !c.is_whitespace())
                    .collect()
            },
            decl,
            scope,
        })
        .collect()
}

/// Each parameter's name and type.
fn parameters(decl: &FnDecl) -> Vec<(String, String)> {
    split_top_level_commas(&decl.params)
        .into_iter()
        .filter(|p| !p.trim().is_empty())
        .map(|p| {
            let (name, ty) = p.split_once(':').unwrap_or((p, ""));
            let name = name.trim();
            let name = name.strip_prefix("mut ").unwrap_or(name).trim();
            (
                name.to_string(),
                ty.split_whitespace().collect::<Vec<_>>().join(" "),
            )
        })
        .collect()
}

/// Names for the parameters that both versions share. A caller sees only the
/// places of its arguments, so another name for one changes nothing.
fn common_names(old: &FnDecl, new: &FnDecl) -> [Vec<(String, String)>; 2] {
    let (a, b) = (parameters(old), parameters(new));
    let plain = |p: &(String, String)| {
        p.0 != "result" && p.0.chars().all(|c| c.is_alphanumeric() || c == '_')
    };
    let is_same = a.len() == b.len()
        && a.iter().zip(&b).all(|(x, y)| x.1 == y.1)
        && a.iter().chain(&b).all(|p| p.1.is_empty() || plain(p));
    if !is_same {
        return [Vec::new(), Vec::new()];
    }
    let names = |params: Vec<(String, String)>| {
        params
            .into_iter()
            .enumerate()
            .filter(|(_, p)| !p.1.is_empty())
            .map(|(i, p)| (p.0, format!("@{i}")))
            .collect()
    };
    [names(a), names(b)]
}

/// What is true of every value of the types here.
fn facts(decl: &FnDecl, names: &[(String, String)]) -> Vec<Term> {
    let mut out = Vec::new();
    let mut add = |name: &str, ty: &str| {
        let text = match unsigned_type_max(ty) {
            Some(Some(most)) => format!("{name} ≤ {most}"),
            _ if ty == "bool" => format!("({name} ≡ true) ⊎ ({name} ≡ false)"),
            _ => return,
        };
        out.extend(read(&text, names));
    };
    for (name, ty) in parameters(decl) {
        add(&name, &ty);
    }
    if let Some(ty) = &decl.return_type {
        add("result", ty);
    }
    out
}

/// The claims of each clause of a kind.
fn claims_of(decl: &FnDecl, keyword: &str, names: &[(String, String)]) -> Vec<Claim> {
    let mut out = Vec::new();
    for clause in decl.bodies(keyword) {
        let parts = claims(&clause.body);
        // `P → A × B` promises both only under `P`, so it stays whole.
        let is_whole = parts.iter().any(|(key, _)| key.starts_with('…'));
        let whole = is_whole
            .then(|| read(&clause.body, names))
            .flatten()
            .map(|term| (term, clause.body.clone()));
        let found = match whole {
            Some(one) => vec![one],
            None => parts
                .into_iter()
                .map(|(key, shown)| {
                    let term = (!is_whole).then(|| read(&shown, names)).flatten();
                    let term = term.unwrap_or_else(|| Term::Word(renamed(&key, names)));
                    (term, shown)
                })
                .collect(),
        };
        out.extend(found.into_iter().map(|(term, shown)| Claim {
            // A claim about IO isn't one about the result.
            term: if clause.io {
                Term::If(Term::Word("io".into()).into(), term.into())
            } else {
                term
            },
            shown,
        }));
    }
    out
}

fn renamed(text: &str, names: &[(String, String)]) -> String {
    let word = |w: &str| {
        // `x.now`, and `x-model`, which Rattle makes for a parameter `x`.
        let (head, rest) = w.split_at(w.find(['.', '-']).unwrap_or(w.len()));
        match names.iter().find(|(name, _)| name == head) {
            Some((_, to)) => format!("{to}{rest}"),
            None => w.to_string(),
        }
    };
    text.split_whitespace()
        .map(word)
        .collect::<Vec<_>>()
        .join(" ")
}

fn terms(claims: &[Claim]) -> Vec<Term> {
    claims.iter().map(|c| c.term.clone()).collect()
}

fn together(parts: &[&[Term]]) -> Vec<Term> {
    parts.concat()
}

fn listed(claims: &[&Claim]) -> String {
    let shown: Vec<&str> = claims.iter().map(|c| c.shown.as_str()).collect();
    format!("`{}`", shown.join("`, `"))
}

fn pins_result(conjunct: &str) -> bool {
    find_word(conjunct, "result").is_some()
        && (conjunct.contains('≡') || conjunct.contains("==") || conjunct.contains("elim result"))
}

/// Whether a claim says something of `result` in words of the project's own,
/// so that how much it says isn't known here.
fn is_own_word(conjunct: &str) -> bool {
    find_word(conjunct, "result").is_some()
        && (conjunct.contains("specs.") || conjunct.contains("spec.") || {
            let first = conjunct.trim_start_matches('(').split_whitespace().next();
            first.is_some_and(|w| w.starts_with(|c: char| c.is_ascii_uppercase()))
        })
}

/// Pairs the contracts of two versions of a file. A file may have several
/// `new`s, one for each impl, so those are paired by what they are in, and then in order. The
/// last two are the places of those that have no partner.
pub fn pair(old: &[Shared], new: &[Shared]) -> (Vec<(usize, usize)>, Vec<usize>, Vec<usize>) {
    let mut partners: Vec<Option<usize>> = vec![None; old.len()];
    let mut is_taken = vec![false; new.len()];
    for is_exact in [true, false] {
        // The ones that are still free, by what they have to share. The last is the next in line.
        let key = |f: &Shared| {
            let scope = if is_exact {
                f.scope.clone()
            } else {
                String::new()
            };
            (f.decl.name.clone(), scope)
        };
        let mut free: HashMap<_, Vec<usize>> = HashMap::new();
        for (j, f) in new.iter().enumerate().rev().filter(|(j, _)| !is_taken[*j]) {
            free.entry(key(f)).or_default().push(j);
        }
        for (i, f) in old.iter().enumerate() {
            if partners[i].is_some() {
                continue;
            }
            if let Some(j) = free.get_mut(&key(f)).and_then(Vec::pop) {
                partners[i] = Some(j);
                is_taken[j] = true;
            }
        }
    }
    let of = |i: &usize| partners[*i].map(|j| (*i, j));
    let pairs = (0..old.len()).filter_map(|i| of(&i)).collect();
    let gone = (0..old.len()).filter(|i| partners[*i].is_none()).collect();
    let came = (0..new.len()).filter(|j| !is_taken[*j]).collect();
    (pairs, gone, came)
}

impl Shared {
    pub fn name(&self) -> &str {
        &self.decl.name
    }

    /// The same name and types, so that it can be the same function elsewhere.
    pub fn looks_like(&self, other: &Shared) -> bool {
        let types = |s: &Shared| {
            parameters(&s.decl)
                .into_iter()
                .map(|p| p.1)
                .collect::<Vec<_>>()
        };
        self.decl.name == other.decl.name
            && types(self) == types(other)
            && self.decl.return_type == other.decl.return_type
    }

    pub fn body(&self) -> &str {
        &self.body
    }

    /// Whether this is another function with the same code under a new name.
    pub fn is_renamed(&self, other: &Shared) -> bool {
        let shape = |s: &Shared| (s.decl.return_type.clone(), parameters(&s.decl).len());
        self.decl.name != other.decl.name
            && self.body.len() > 2
            && self.body == other.body
            && shape(self) == shape(other)
    }

    pub fn has_contract(&self) -> bool {
        !self.decl.clauses.is_empty()
    }
}

pub fn check(
    file: &str,
    (old, new): (&Shared, &Shared),
    new_lines: &[&str],
    opened: &[Opened],
    findings: &mut Vec<Finding>,
) {
    let (name, who) = (&old.decl.name, old.who);
    let snippet = new_lines.get(new.line - 1).copied().unwrap_or("");
    let mut report = |rule: &'static str, message: String| {
        push_finding(findings, rule, file, new.line, 1, snippet, message);
    };
    if old.is_total && !new.is_total {
        report(
            "RG015",
            format!("{who} `{name}` removed `#[total]` compared to diff base."),
        );
    }

    let [old_names, new_names] = common_names(&old.decl, &new.decl);
    let facts = facts(&new.decl, &new_names);
    let of = |keyword: &str| {
        (
            claims_of(&old.decl, keyword, &old_names),
            claims_of(&new.decl, keyword, &new_names),
        )
    };
    let (old_requires, new_requires) = of("requires");
    let (old_ensures, new_ensures) = of("ensures");
    // Callers that met the old contract can count on what it asked for.
    let asked = terms(&old_requires);
    let (had, has) = (terms(&old_ensures), terms(&new_ensures));
    let now = together(&[&has, &facts, &asked]);
    let vars = unsigned_vars(&old.decl);
    let lost: Vec<&Claim> = old_ensures
        .iter()
        // Nothing is lost with one that said nothing, if another is there.
        .filter(|c| new_ensures.is_empty() || eval_truth(&c.shown, &vars) != Truth::AlwaysTrue)
        .filter(|c| !follows(&now, &c.term))
        .collect();
    if !lost.is_empty() {
        let example = opened
            .iter()
            .find(|o| o.file == file && o.line == new.line && o.before != o.after);
        let shown = example.map_or(String::new(), |o| format!(" For example, {}", o.sentence()));
        let list = listed(&lost);
        // One that always holds adds nothing.
        let is_new = |c: &&Claim| !had.contains(&c.term) && !follows(&facts, &c.term);
        let added: Vec<&Claim> = new_ensures.iter().filter(is_new).collect();
        // One that follows from what is gone, and says something, says less.
        let less = added.iter().find(|c| {
            !follows(&facts, &c.term)
                && lost
                    .iter()
                    .any(|l| follows(&together(&[std::slice::from_ref(&l.term), &facts]), &c.term))
        });
        if new_ensures.is_empty() {
            report(
                "RG015",
                format!(
                    "{who} `{name}` removed its `ensures` postcondition compared to diff base."
                ),
            );
        } else if added.is_empty() {
            report(
                "RG015",
                format!("{who} `{name}` dropped `ensures` conjunct(s) compared to diff base: {list}.{shown}"),
            );
        } else if lost.iter().any(|c| pins_result(&c.shown))
            && !new_ensures
                .iter()
                .any(|c| pins_result(&c.shown) || is_own_word(&c.shown))
        {
            report(
                "RG015",
                format!(
                    "{who} `{name}` no longer says what `result` equals. Removed: {list}.{shown}"
                ),
            );
        } else if example.is_some() {
            report(
                "RG015",
                format!("{who} `{name}` may return answers that it couldn't before. Removed: {list}.{shown}"),
            );
        } else if let Some(less) = less {
            report(
                "RG015",
                format!(
                    "{who} `{name}` promises less than before. It said {list}, and now says only `{}`.",
                    less.shown
                ),
            );
        } else {
            report(
                "RG022",
                format!("{who} `{name}` rewrote part of its `ensures`: {list}. Check that the new clause isn't weaker."),
            );
        }
    }

    let met = together(&[&asked, &facts]);
    let more: Vec<&Claim> = new_requires
        .iter()
        .filter(|c| !follows(&met, &c.term))
        .collect();
    if !more.is_empty() {
        let after = together(&[&terms(&new_requires), &facts]);
        // If it still asks for all that it did, then it only asks for more.
        let asks_more = asked.iter().all(|t| follows(&after, t));
        let list = listed(&more);
        if asks_more {
            report(
                "RG015",
                format!("{who} `{name}` strengthened precondition (`requires`) compared to diff base: {list}."),
            );
        } else {
            report(
                "RG022",
                format!("{who} `{name}` rewrote its `requires`, and now asks for {list}. Check that this isn't more than before."),
            );
        }
    }

    // The rest of what a caller can count on.
    for keyword in ["always", "limited_to"] {
        let (before, after) = of(keyword);
        let now = together(&[&terms(&after), &has, &facts, &asked]);
        let lost: Vec<&Claim> = before.iter().filter(|c| !follows(&now, &c.term)).collect();
        if lost.is_empty() {
            continue;
        }
        let list = listed(&lost);
        if after.is_empty() {
            report(
                "RG015",
                format!("{who} `{name}` removed its `{keyword}` compared to diff base: {list}."),
            );
        } else {
            report(
                "RG022",
                format!("{who} `{name}` rewrote part of its `{keyword}`: {list}. Check that the new clause isn't weaker."),
            );
        }
    }
    let marked = |s: &Shared| s.decl.prefix.contains("#[never_panics]");
    let is_marked_total = |s: &Shared| s.decl.prefix.contains("#[total]");
    if is_marked_total(new) {
        return;
    }
    let (before, after) = of("panics_only_if");
    if after.is_empty() && !marked(new) && !new.is_total && (marked(old) || !before.is_empty()) {
        let what = if marked(old) {
            "#[never_panics]"
        } else {
            "panics_only_if"
        };
        report(
            "RG015",
            format!("{who} `{name}` removed `{what}` compared to diff base, so nothing says when it may panic."),
        );
    } else if !after.is_empty() && !before.is_empty() {
        // It says when a panic is allowed, so one that follows from the old allows no more.
        let now = together(&[&terms(&after), &asked, &facts]);
        if before.iter().any(|c| !follows(&now, &c.term)) {
            report(
                "RG022",
                format!(
                    "{who} `{name}` rewrote its `panics_only_if`, and may now panic if {}. Check that this isn't more often than before.",
                    listed(&after.iter().collect::<Vec<_>>())
                ),
            );
        }
    }
    let (before, after) = of("total_if");
    if !before.is_empty() && !after.is_empty() {
        let then = together(&[&terms(&before), &asked, &facts]);
        if after.iter().any(|c| !follows(&then, &c.term)) {
            report(
                "RG022",
                format!(
                    "{who} `{name}` rewrote its `total_if`, and now ends only if {}. Check that this isn't less often than before.",
                    listed(&after.iter().collect::<Vec<_>>())
                ),
            );
        }
    }
}

/// Whether `now` still lacks something that `was` promised.
pub fn is_still_less(was: &Shared, now: &Shared) -> bool {
    let mut findings = Vec::new();
    check("", (was, now), &[], &[], &mut findings);
    !findings.is_empty()
}
