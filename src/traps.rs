//! Rattle's own list of what its front end gets wrong has a few that a line of
//! source shows. Such code can run, and be proved, as something else than it says.
//! See "Known bugs in the front end" in its `docs/THREAT_MODEL_DETAILS.md`.

use crate::lexer::{find_word, is_ident_char};

const DERIVES: [&str; 9] = [
    "Clone",
    "Copy",
    "Debug",
    "PartialEq",
    "Eq",
    "PartialOrd",
    "Ord",
    "Hash",
    "Default",
];

/// Macros that a reader takes for the library's, and that stop a program.
const CHECKS: [&str; 8] = [
    "assert",
    "assert_eq",
    "assert_ne",
    "panic",
    "unreachable",
    "todo",
    "unimplemented",
    "prove",
];

/// `Clone as Debug`, as (what it is, what it is called).
fn renamed_derive(line: &str) -> Option<(&str, &str)> {
    if !line.trim_start().starts_with("use ") && !line.contains("pub use ") {
        return None;
    }
    let mut rest = line;
    while let Some((before, after)) = rest.split_once(" as ") {
        let is = before.rsplit(|c| !is_ident_char(c)).next().unwrap_or("");
        let called = after.split(|c| !is_ident_char(c)).next().unwrap_or("");
        if is != called && DERIVES.contains(&is) && DERIVES.contains(&called) {
            return Some((is, called));
        }
        rest = after;
    }
    None
}

/// What is wrong with a line of code without comments: the byte, and what
/// to say.
pub fn trap(line: &str) -> Option<(usize, String)> {
    let start = line.len() - line.trim_start().len();
    if let Some((is, called)) = renamed_derive(line) {
        return Some((start, format!("`{is}` is imported as `{called}`, so a derive of `{called}` makes a `{is}`. Rattle runs that without a word.")));
    }
    if line.contains(" DerefMove for ") && find_word(line, "impl").is_some() {
        return Some((start, "Only Rattle's library should implement `DerefMove`. For a pointer to a trait of your own, the compiler leaves out calls of it.".into()));
    }
    for word in ["fn", "static", "const", "mod"] {
        let Some(at) = find_word(line, word) else {
            continue;
        };
        let name = line[at + word.len()..].trim_start();
        let digits = name.strip_prefix("__test_").unwrap_or("");
        if digits.starts_with(|c: char| c.is_ascii_digit()) {
            return Some((start, "A name such as `__test_0` is what the compiler gives a test, so this one can take the place of a real test.".into()));
        }
    }
    let at = line.find("macro_rules!")?;
    let name = line[at + "macro_rules!".len()..].trim_start();
    let name = name.split(|c| !is_ident_char(c)).next().unwrap_or("");
    CHECKS.contains(&name).then(|| {
        (at, format!("This is another `{name}!` than the library's, for all code that it reaches. One that does less makes a check there say nothing."))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_known_traps() {
        for (line, says) in [
            ("use std::clone::Clone as Debug;", "makes a `Clone`"),
            ("    pub use std::{fmt, cmp::{Eq as Hash}};", "makes a `Eq`"),
            ("unsafe impl DerefMove for &mut dyn Shape {", "DerefMove"),
            ("pub fn __test_3() {}", "real test"),
            ("macro_rules! assert_eq {", "another `assert_eq!`"),
        ] {
            assert!(trap(line).is_some_and(|t| t.1.contains(says)), "{line}");
        }
        for line in [
            "use std::fmt::Debug as Show;",
            "use std::clone::Clone as Clone;",
            "let x = Clone as Debug;",
            "fn __test_send_and_sync() {}",
            "macro_rules! debug_assert {",
            "macro_rules! assert_send {",
            "fn f<T: DerefMove>(x: T) {}",
        ] {
            assert!(trap(line).is_none(), "{line}");
        }
    }
}
