//! RG057: a contract that one fixed answer always meets, such as `false` for
//! `result ≡ true → P`. It goes by how the claim is built, whatever its parts mean,
//! so it holds for every input. `site/always.js` has the same code, and
//! `scripts/check_parity.mjs` compares them.

use crate::lexer::{find_word, FnDecl};

/// A real claim is never longer or deeper.
const MOST_LENGTH: usize = 6_000;
const MOST_DEPTH: usize = 40;

/// The answer that always fits, as code, if there is one.
pub fn answer(decl: &FnDecl) -> Option<&'static str> {
    let of = decl.return_type.as_deref()?.trim();
    let tried: &[&'static str] = match of {
        "bool" => &["false", "true"],
        "u8" | "u16" | "u32" | "u64" | "u128" | "usize" => &["0"],
        _ if of.starts_with("Option<") => &["None"],
        // Whatever the error is.
        _ if of.starts_with("Result<") => &["Err"],
        _ => return None,
    };
    // What it leaves in a `&mut`, does to the world or says in a `spec` counts too.
    let is_plain = decl.clauses.iter().all(|c| {
        !c.io
            && matches!(
                c.keyword,
                "ensures" | "requires" | "total_if" | "panics_only_if"
            )
    });
    if decl.has_mut_param() || !is_plain || !has_input(decl) {
        return None;
    }
    let claims: Vec<&str> = decl
        .clauses
        .iter()
        .filter(|c| c.keyword == "ensures")
        .map(|c| c.body.as_str())
        .collect();
    let is_about_it = claims.iter().any(|c| find_word(c, "result").is_some());
    let is_long = claims.iter().any(|c| c.len() > MOST_LENGTH);
    if !is_about_it || is_long {
        return None;
    }
    let found = tried
        .iter()
        .find(|v| claims.iter().all(|c| fits(c, v, 0)))?;
    // It asks for exactly that answer, as a check that never fails does.
    let is_asked = |claim: &&str| {
        split_all(unwrapped(claim), "×")
            .iter()
            .any(|c| matches!(compared(unwrapped(c)), Some(("≡", v)) if v == *found))
    };
    (!claims.iter().any(is_asked)).then_some(found)
}

/// The same contract with the other half too: `result ≡ true ↔ P` for `result ≡ true → P`.
/// Whether the code keeps that is for Rattle to say.
pub fn both_ways(decl: &FnDecl) -> Option<String> {
    if !matches!(answer(decl)?, "true" | "false") {
        return None;
    }
    let mut claims = decl.clauses.iter().filter(|c| c.keyword == "ensures");
    let (claim, None) = (unwrapped(&claims.next()?.body), claims.next()) else {
        return None;
    };
    let (left, right) = split_first(claim, "→")?;
    let (left, right) = (unwrapped(left), unwrapped(right));
    if !matches!(compared(left), Some(("≡", "true" | "false")))
        || find_word(right, "result").is_some()
    {
        return None;
    }
    let is_simple = right.chars().all(|c| !"→↔⊎×¬λ[|\n".contains(c));
    Some(if is_simple {
        format!("{left} ↔ {right}")
    } else {
        format!("{left} ↔ ({right})")
    })
}

/// Whether it takes anything that the answer could depend on.
fn has_input(decl: &FnDecl) -> bool {
    decl.params.split(',').any(|p| !p.trim().is_empty())
}

/// Whether a claim holds with this as the result, whatever else is in it.
fn fits(claim: &str, value: &str, depth: usize) -> bool {
    let claim = unwrapped(claim);
    if depth > MOST_DEPTH {
        return false;
    }
    if let Some(branch) = branch_of(claim, value) {
        return fits(branch, value, depth + 1);
    }
    // These reach to the end, so nothing after one stands alone.
    if has_top(claim, "↔") || starts_a_word(claim, &["λ", "let", "elim", "if", "case", "¬", "Σ"])
    {
        return false;
    }
    if let Some((left, right)) = split_first(claim, "→") {
        let left = unwrapped(left);
        return if is_binder(left) {
            fits(right, value, depth + 1)
        } else {
            refuses(left, value, depth + 1) || fits(right, value, depth + 1)
        };
    }
    let any = split_all(claim, "⊎");
    if any.len() > 1 {
        return any.iter().any(|c| fits(c, value, depth + 1));
    }
    let all = split_all(claim, "×");
    if all.len() > 1 {
        return all.iter().all(|c| {
            let c = unwrapped(c);
            is_number_binder(c) || fits(c, value, depth + 1)
        });
    }
    if claim == "⊤" {
        return true;
    }
    match compared(claim) {
        Some(("≡", other)) => other == value,
        Some(("≢", other)) => is_another(other, value),
        // Nothing is below 0.
        Some(("≤", _)) => value == "0",
        _ => false,
    }
}

/// Whether a claim fails with this as the result, whatever else is in it.
fn refuses(claim: &str, value: &str, depth: usize) -> bool {
    let claim = unwrapped(claim);
    if depth > MOST_DEPTH
        || has_top(claim, "→")
        || has_top(claim, "↔")
        || starts_a_word(claim, &["λ", "let", "elim", "if", "case", "¬", "Σ"])
    {
        return false;
    }
    let any = split_all(claim, "⊎");
    if any.len() > 1 {
        return any.iter().all(|c| refuses(c, value, depth + 1));
    }
    let all = split_all(claim, "×");
    if all.len() > 1 {
        return all.iter().any(|c| refuses(c, value, depth + 1));
    }
    match compared(claim) {
        Some(("≡", other)) => is_another(other, value),
        Some(("≢", other)) => other == value,
        Some((">", "0")) => value == "0",
        _ => false,
    }
}

/// What a claim says of the result, with the result on the left. `>` is only for `0 < result`.
fn compared(claim: &str) -> Option<(&'static str, &str)> {
    for sign in ["≡", "≢", "≤", "<"] {
        let parts = split_all(claim, sign);
        let [a, b] = parts[..] else { continue };
        let (a, b) = (unwrapped(a), unwrapped(b));
        return match (a == "result", b == "result") {
            (true, false) => Some((sign, b)),
            (false, true) if sign == "<" => Some((">", a)),
            (false, true) if sign != "≤" => Some((sign, a)),
            _ => None,
        };
    }
    None
}

/// Whether a value is surely not this one, by how it's written.
fn is_another(other: &str, value: &str) -> bool {
    match value {
        "false" => other == "true",
        "true" => other == "false",
        "Err" => other
            .strip_prefix("Ok")
            .is_some_and(|r| r.starts_with([' ', '('])),
        "None" => other
            .strip_prefix("Some")
            .is_some_and(|r| r.starts_with([' ', '('])),
        _ => other.bytes().all(|b| b.is_ascii_digit()) && other.bytes().any(|b| b != b'0'),
    }
}

/// The part of `elim result [ Some i ↦ P | None ↦ Q ]` for this value.
fn branch_of<'a>(claim: &'a str, value: &str) -> Option<&'a str> {
    let rest = claim.strip_prefix("elim")?.trim_start();
    let rest = rest.strip_prefix("result")?.trim_start();
    let inside = rest.strip_prefix('[')?.strip_suffix(']')?;
    split_all(inside, "|").into_iter().find_map(|case| {
        let (pattern, claim) = split_first(case, "↦")?;
        let pattern = pattern.trim();
        let is_it = pattern == value
            || value == "Err"
                && pattern
                    .strip_prefix("Err")
                    .is_some_and(|r| r.starts_with(' '));
        is_it.then_some(claim)
    })
}

/// `(n : ℕ)` or `(value : T)`, which only names something.
fn is_binder(text: &str) -> bool {
    has_top(text, ":") && !has_top(text, "≡")
}
fn is_number_binder(text: &str) -> bool {
    split_first(text, ":").is_some_and(|(_, of)| of.trim() == "ℕ")
}

fn starts_a_word(text: &str, words: &[&str]) -> bool {
    words.iter().any(|w| {
        text.strip_prefix(w).is_some_and(|r| {
            !w.is_ascii() || !r.starts_with(|c: char| c.is_alphanumeric() || c == '_')
        })
    })
}

/// The text without the brackets around all of it.
fn unwrapped(text: &str) -> &str {
    let mut text = text.trim();
    while let Some(inner) = text.strip_prefix('(').and_then(|t| t.strip_suffix(')')) {
        let mut depth = 0_i32;
        for c in inner.chars() {
            depth += i32::from("([{".contains(c)) - i32::from(")]}".contains(c));
            if depth < 0 {
                return text;
            }
        }
        text = inner.trim();
    }
    text
}

/// Where a sign stands outside of brackets.
fn tops(text: &str, sign: &str) -> Vec<usize> {
    let mut out = Vec::new();
    let mut depth = 0_i32;
    for (at, c) in text.char_indices() {
        if depth == 0 && text[at..].starts_with(sign) {
            out.push(at);
        }
        depth += i32::from("([{".contains(c)) - i32::from(")]}".contains(c));
    }
    out
}
fn has_top(text: &str, sign: &str) -> bool {
    !tops(text, sign).is_empty()
}
fn split_first<'a>(text: &'a str, sign: &str) -> Option<(&'a str, &'a str)> {
    let at = *tops(text, sign).first()?;
    Some((&text[..at], &text[at + sign.len()..]))
}
fn split_all<'a>(text: &'a str, sign: &str) -> Vec<&'a str> {
    let mut out = Vec::new();
    let mut from = 0;
    for at in tops(text, sign) {
        out.push(&text[from..at]);
        from = at + sign.len();
    }
    out.push(&text[from..]);
    out
}

#[cfg(test)]
mod tests {
    use super::fits;

    #[test]
    fn one_answer_can_meet_every_input() {
        for (claim, value) in [
            ("result ≡ true → x < 9", "false"),
            ("(result ≡ true) → ((a ≡ b) × (c ≡ false))", "false"),
            ("x < 9 → result ≡ true", "true"),
            ("result ≡ false → x ≡ 0", "true"),
            ("(i : ℕ) → result ≡ Some i → i < length xs.now", "None"),
            ("elim result [ Some i ↦ i < 3 | None ↦ ⊤ ]", "None"),
            ("(result ≡ true → a) × (b → result ≡ false)", "false"),
            ("(result ≡ false) ⊎ (x ≤ 3)", "false"),
            ("result ≤ x + 3", "0"),
            ("0 < result → x < result", "0"),
            ("done ≤ total → result ≤ total", "0"),
        ] {
            assert!(fits(claim, value, 0), "{claim} with {value}");
        }
        for (claim, value) in [
            ("result ≡ true ↔ x < 9", "false"),
            ("(result ≡ true → a) × (result ≡ false → b)", "false"),
            ("result ≡ true → a → result ≡ true", "true"),
            ("elim result [ Some i ↦ i < 3 | None ↦ x ≡ 0 ]", "None"),
            ("x ≤ result", "0"),
            ("result ≤ 3 × 1 ≤ result", "0"),
            ("done + result ≤ total", "0"),
            ("¬ (result ≡ true) → a", "false"),
            ("result ≡ x", "0"),
            ("let y = result in y ≡ true → a", "false"),
        ] {
            // The third is met, by `true` itself.
            let is_met = claim.ends_with("result ≡ true") && value == "true";
            assert_eq!(fits(claim, value, 0), is_met, "{claim} with {value}");
        }
    }
}
