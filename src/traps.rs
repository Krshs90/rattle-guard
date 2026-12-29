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

/// Whether the body of a macro stops the program in some way that a reader can see.
fn stops(name: &str, lines: &[&str]) -> bool {
    let mut depth = 0i32;
    for (i, line) in lines.iter().enumerate() {
        let line = if i == 0 {
            line.split_once(name).map_or(*line, |(_, rest)| rest)
        } else {
            line
        };
        let says = ["panic", "assert", "abort", "unreachable", "exit("];
        if says.iter().any(|w| line.contains(w)) {
            return true;
        }
        for c in line.chars() {
            depth += i32::from("{([".contains(c)) - i32::from("})]".contains(c));
        }
        if (i > 0 || line.contains('}')) && depth <= 0 {
            return false;
        }
    }
    false
}

/// What is wrong with a line of code without comments: the byte, and what
/// to say.
pub fn trap(line: &str, below: &[&str]) -> Option<(usize, String)> {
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
    for of in ["str", "Path"] {
        let path = format!("<&{of}>::");
        // After a name or `::` it's an argument, as in `Vec::<&str>::new()`.
        let is_path = |at: &usize| {
            let before = line[..*at].trim_end();
            !before.ends_with(|c: char| is_ident_char(c) || c == ':')
        };
        if let Some(at) = line.find(&path).filter(is_path) {
            return Some((at, format!("`{path}` runs the method that `{of}` has, in place of the one that a trait gives the reference. Name the trait, as in `<&{of} as Trait>::name`.")));
        }
    }
    let marked = line
        .trim_start()
        .strip_prefix("impl dyn ")
        .and_then(|l| l.split_once('{'));
    let marked = marked.and_then(|(of, _)| of.split_once(" + "));
    if let Some((of, "Send" | "Sync" | "Send + Sync")) = marked.map(|(of, with)| (of, with.trim()))
    {
        if !of.contains(" for ") {
            return Some((start, format!("Rattle takes `dyn {of}` with and without `Send` or `Sync` for one type, so a method here can run on one that has neither.")));
        }
    }
    let at = line.find("macro_rules!")?;
    let name = line[at + "macro_rules!".len()..].trim_start();
    let name = name.split(|c| !is_ident_char(c)).next().unwrap_or("");
    if !CHECKS.contains(&name) || stops(name, below) {
        return None;
    }
    Some({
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
            ("    let n = <&str>::len(&s);", "in place of"),
            ("impl dyn Shape + Send {", "one type"),
            ("macro_rules! assert_eq {", "another `assert_eq!`"),
        ] {
            assert!(
                trap(line, &[line]).is_some_and(|t| t.1.contains(says)),
                "{line}"
            );
        }
        for line in [
            "use std::fmt::Debug as Show;",
            "use std::clone::Clone as Clone;",
            "let x = Clone as Debug;",
            "fn __test_send_and_sync() {}",
            "macro_rules! debug_assert {",
            "let x = Vec::<&str>::new();",
            "let x = <&str as Into<String>>::into(s);",
            "impl dyn Shape {",
            "impl Shape for dyn Other + Send {",
            "macro_rules! assert_send {",
            "fn f<T: DerefMove>(x: T) {}",
        ] {
            assert!(trap(line, &[line]).is_none(), "{line}");
        }
        // One that stops too does what a reader thinks.
        let own = [
            "macro_rules! panic {",
            "    ($($t:tt)*) => { $crate::go_panic($($t)*) };",
            "}",
        ];
        assert!(trap(own[0], &own).is_none());
        let idle = [
            "macro_rules! assert {",
            "    ($($t:tt)*) => {};",
            "}",
            "fn f() { panic!() }",
        ];
        assert!(trap(idle[0], &idle).is_some());
        let short = [
            "macro_rules! assert { ($($t:tt)*) => {} }",
            "fn f() { panic!() }",
        ];
        assert!(trap(short[0], &short).is_some());
    }
}
