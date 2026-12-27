//! Compares what an `extern "C"` block says of a function with what the project's
//! own C files declare. Neither compiler sees both, so a length of 4 bytes on one
//! side and 8 on the other links without a word, and the proof assumes the wrong one.
//! `site/cdecl.js` has the same code.

use std::collections::BTreeMap;

use crate::lexer::{clean_rt, is_ident_char, parse_fns, LineIndex};
use crate::scanner::{foreign_blocks, split_top_level_commas};

/// How a value is passed on x86-64 Linux.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Nothing,
    /// A whole number or a boolean of this many bytes.
    Number(u8),
    Float(u8),
    Pointer,
    /// A type that this doesn't know.
    Other,
}

impl Kind {
    fn text(self) -> String {
        match self {
            Kind::Nothing => "nothing".to_string(),
            Kind::Number(1) => "a number of 1 byte".to_string(),
            Kind::Number(n) => format!("a number of {n} bytes"),
            Kind::Float(n) => format!("a float of {n} bytes"),
            Kind::Pointer => "a pointer".to_string(),
            Kind::Other => "something else".to_string(),
        }
    }
}

/// What a function takes and gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shape {
    pub takes: Vec<Kind>,
    pub gives: Kind,
}

/// `[T]`, and not `[T; 4]`.
fn is_slice(ty: &str) -> bool {
    let mut depth = 0i32;
    ty.starts_with('[')
        && !ty.chars().any(|c| {
            depth += i32::from(c == '[') - i32::from(c == ']');
            c == ';' && depth == 1
        })
}

/// Rattle's type. A slice is a pointer and a length.
fn kinds_of(ty: &str) -> Vec<Kind> {
    let ty = ty.trim();
    if let Some(rest) = ty.strip_prefix('&') {
        let rest = rest.trim_start();
        let rest = match rest.strip_prefix('\'') {
            Some(life) => life.trim_start_matches(is_ident_char).trim_start(),
            None => rest,
        };
        let rest = rest.strip_prefix("mut ").unwrap_or(rest).trim();
        if rest == "str" || is_slice(rest) {
            return vec![Kind::Pointer, Kind::Number(8)];
        }
        return vec![if rest.starts_with("dyn ") {
            Kind::Other
        } else {
            Kind::Pointer
        }];
    }
    if ty.starts_with("*const ") || ty.starts_with("*mut ") {
        let is_thin = !ty.contains("dyn ") && !ty.contains('[') && !ty.ends_with(" str");
        return vec![if is_thin { Kind::Pointer } else { Kind::Other }];
    }
    let name = ty.rsplit("::").next().unwrap_or(ty);
    vec![match name {
        "()" | "" => Kind::Nothing,
        "u8" | "i8" | "bool" | "c_char" | "c_schar" | "c_uchar" => Kind::Number(1),
        "u16" | "i16" | "c_short" | "c_ushort" => Kind::Number(2),
        "u32" | "i32" | "c_int" | "c_uint" => Kind::Number(4),
        "u64" | "i64" | "usize" | "isize" | "c_long" | "c_ulong" | "c_longlong" | "c_ulonglong" => {
            Kind::Number(8)
        }
        "f32" | "c_float" => Kind::Float(4),
        "f64" | "c_double" => Kind::Float(8),
        _ => Kind::Other,
    }]
}

/// Words that say nothing of how a value is passed.
const PLAIN: [&str; 9] = [
    "const",
    "volatile",
    "restrict",
    "__restrict",
    "extern",
    "inline",
    "register",
    "signed",
    "unsigned",
];

/// C's type, from a declaration with or without a name, as in `const char *path`.
fn c_kind(text: &str, is_result: bool) -> Kind {
    if text.contains('*') || text.contains('[') {
        return Kind::Pointer;
    }
    let all: Vec<&str> = text.split_whitespace().collect();
    let words: Vec<&str> = all.iter().copied().filter(|w| !PLAIN.contains(w)).collect();
    let has_sign = all.iter().any(|w| ["signed", "unsigned"].contains(w));
    let count = |word: &str| words.iter().filter(|w| **w == word).count();
    let kind = match words.first() {
        Some(&"void") => Kind::Nothing,
        Some(&("char" | "int8_t" | "uint8_t" | "bool" | "_Bool")) => Kind::Number(1),
        Some(&("short" | "int16_t" | "uint16_t")) => Kind::Number(2),
        Some(&("int" | "int32_t" | "uint32_t")) => Kind::Number(4),
        Some(
            &("int64_t" | "uint64_t" | "size_t" | "ssize_t" | "ptrdiff_t" | "intptr_t"
            | "uintptr_t"),
        ) => Kind::Number(8),
        Some(&"long") if count("double") == 0 => Kind::Number(8),
        Some(&"float") => Kind::Float(4),
        Some(&"double") => Kind::Float(8),
        // `unsigned x`
        _ if has_sign => Kind::Number(4),
        _ => Kind::Other,
    };
    // A result has no name, so a second word may be a macro that changes it.
    let named = ["int", "long", "short", "char"];
    let rest = words.iter().skip(1).filter(|w| !named.contains(w)).count();
    if rest > usize::from(!is_result) {
        return Kind::Other;
    }
    kind
}

/// C without comments, strings and lines for the preprocessor.
fn clean_c(raw: &str) -> String {
    let chars: Vec<char> = raw.chars().collect();
    let mut out = String::with_capacity(raw.len());
    let mut i = 0;
    let mut is_start = true;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        let mut to = i;
        if c == '/' && next == Some('/') {
            while to < chars.len() && chars[to] != '\n' {
                to += 1;
            }
        } else if c == '/' && next == Some('*') {
            to += 2;
            while to < chars.len() && !(chars[to] == '*' && chars.get(to + 1) == Some(&'/')) {
                to += 1;
            }
            to = (to + 2).min(chars.len());
        } else if c == '"' || c == '\'' {
            to += 1;
            while to < chars.len() && chars[to] != c && chars[to] != '\n' {
                to += if chars[to] == '\\' { 2 } else { 1 };
            }
            to = (to + 1).min(chars.len());
        } else if c == '#' && is_start {
            while to < chars.len() && (chars[to] != '\n' || chars[to - 1] == '\\') {
                to += 1;
            }
        }
        if to > i {
            // The lines stay where they are.
            out.extend(
                chars[i..to]
                    .iter()
                    .map(|c| if *c == '\n' { '\n' } else { ' ' }),
            );
            i = to;
            continue;
        }
        if c == '\n' {
            is_start = true;
        } else if !c.is_whitespace() {
            is_start = false;
        }
        out.push(c);
        i += 1;
    }
    out
}

/// Where each of these functions is declared in a C file, with its line.
fn declared(raw: &str, names: &[&str]) -> Vec<(String, usize, Shape)> {
    let clean = clean_c(raw);
    let chars: Vec<char> = clean.chars().collect();
    let lines = LineIndex::new(&chars);
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut from = 0;
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '{' => {
                // `extern "C" {`, whose string is blank by now.
                let before: String = chars[from..i].iter().collect();
                if depth > 0 || before.trim() != "extern" {
                    depth += 1;
                }
                from = i + 1;
            }
            '}' => {
                depth = depth.saturating_sub(1);
                from = i + 1;
            }
            ';' => from = i + 1,
            '(' if depth == 0 => {
                let mut end = i;
                while end > from && chars[end - 1].is_whitespace() {
                    end -= 1;
                }
                let mut start = end;
                while start > from && is_ident_char(chars[start - 1]) {
                    start -= 1;
                }
                let name: String = chars[start..end].iter().collect();
                let mut open = 0;
                let mut to = i;
                while to < chars.len() {
                    open += i32::from(chars[to] == '(') - i32::from(chars[to] == ')');
                    if open == 0 {
                        break;
                    }
                    to += 1;
                }
                if names.contains(&name.as_str()) && to < chars.len() {
                    let given: String = chars[i + 1..to].iter().collect();
                    let before: String = chars[from..start].iter().collect();
                    let is_own = before
                        .split_whitespace()
                        .any(|w| w == "static" || w == "typedef")
                        || before.trim().is_empty()
                        || before.contains(['=', ',']);
                    // `int f()` says nothing of what it takes, and `...` takes anything.
                    let is_clear = !given.contains(['(', '.']) && !given.trim().is_empty();
                    if !is_own && is_clear {
                        let takes: Vec<Kind> = given.split(',').map(|p| c_kind(p, false)).collect();
                        let takes = if takes == [Kind::Nothing] {
                            Vec::new()
                        } else {
                            takes
                        };
                        let gives = c_kind(&before, true);
                        out.push((name, lines.locate(start).0, Shape { takes, gives }));
                    }
                }
                i = to;
            }
            _ => {}
        }
        i += 1;
    }
    out
}

/// How the two differ, if they surely do.
fn differ(rt: &Shape, c: &Shape) -> Option<String> {
    let is_known = |s: &Shape| !s.takes.contains(&Kind::Other);
    if rt.takes.len() != c.takes.len() {
        // A type that isn't known could be passed as two.
        return (is_known(rt) && is_known(c)).then(|| {
            format!(
                "takes {} value(s) there, and {} here",
                c.takes.len(),
                rt.takes.len()
            )
        });
    }
    let apart = |a: Kind, b: Kind| a != b && a != Kind::Other && b != Kind::Other;
    for (i, (a, b)) in rt.takes.iter().zip(&c.takes).enumerate() {
        if apart(*a, *b) {
            return Some(format!(
                "takes {} there as value {}, and {} here",
                b.text(),
                i + 1,
                a.text()
            ));
        }
    }
    apart(rt.gives, c.gives).then(|| {
        format!(
            "gives {} there, and {} here",
            c.gives.text(),
            rt.gives.text()
        )
    })
}

/// One foreign function that a C file of the project declares in another way.
pub struct Mismatch {
    pub file: String,
    pub line: usize,
    pub message: String,
}

/// The functions that the `extern "C"` blocks of a file declare, by the name that is
/// linked, with their line.
fn imports(raw: &str) -> Vec<(String, String, usize, Shape)> {
    let clean = clean_rt(raw);
    if !clean.contains("extern") {
        return Vec::new();
    }
    let chars: Vec<char> = clean.chars().collect();
    let raw_chars: Vec<char> = raw.chars().collect();
    let mut blocks = foreign_blocks(&chars, raw);
    // The others don't lead to C.
    blocks.retain(|(start, _)| {
        let before: String = raw_chars[start.saturating_sub(30)..*start].iter().collect();
        let before = before.trim_end();
        before.ends_with("\"C\"") || before.ends_with("extern")
    });
    let lines = LineIndex::new(&chars);
    let raw_lines: Vec<&str> = raw.lines().collect();
    let mut out = Vec::new();
    for decl in parse_fns(&chars) {
        let is_foreign = blocks
            .iter()
            .any(|(a, b)| *a < decl.offset && decl.offset < *b);
        if !is_foreign {
            continue;
        }
        let line = lines.locate(decl.offset).0;
        // `#[link_name = "real"]` stands on a line above it.
        let linked = raw_lines[..line - 1]
            .iter()
            .rev()
            .map(|l| l.trim())
            .take_while(|l| l.starts_with("#[") || l.starts_with("//"))
            .find_map(|l| l.strip_prefix("#[link_name")?.split('"').nth(1));
        let mut takes = Vec::new();
        for param in split_top_level_commas(&decl.params) {
            if let Some((_, ty)) = param.split_once(':') {
                takes.extend(kinds_of(ty));
            }
        }
        let gives = match kinds_of(decl.return_type.as_deref().unwrap_or("()")).as_slice() {
            [one] => *one,
            _ => Kind::Other,
        };
        let name = linked.unwrap_or(&decl.name).to_string();
        out.push((name, decl.name.clone(), line, Shape { takes, gives }));
    }
    out
}

/// Compares every import with the C files. One of several declarations is enough.
pub fn check<'a>(
    rattle: impl Iterator<Item = (&'a str, &'a str)>,
    c: &BTreeMap<String, String>,
) -> Vec<Mismatch> {
    let all: Vec<(&str, _)> = rattle
        .flat_map(|(file, raw)| imports(raw).into_iter().map(move |i| (file, i)))
        .collect();
    let names: Vec<&str> = all.iter().map(|(_, (name, ..))| name.as_str()).collect();
    if names.is_empty() {
        return Vec::new();
    }
    let mut known: BTreeMap<String, Vec<(&str, usize, Shape)>> = BTreeMap::new();
    for (file, raw) in c {
        for (name, line, shape) in declared(raw, &names) {
            known.entry(name).or_default().push((file, line, shape));
        }
    }
    let mut out = Vec::new();
    for (file, (linked, name, line, shape)) in &all {
        let found = known.get(linked).map_or(&[][..], Vec::as_slice);
        let apart: Vec<_> = found
            .iter()
            .filter_map(|(at, n, s)| Some((at, n, differ(shape, s)?)))
            .collect();
        if apart.len() == found.len() {
            if let Some((at, n, why)) = apart.into_iter().next() {
                out.push(Mismatch {
                    file: (*file).to_string(),
                    line: *line,
                    message: format!("Foreign function `{name}` {why}, going by its declaration at {at}:{n}. It links all the same, and the proof assumes what this block says."),
                });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(rt: &str, c: &str) -> Vec<String> {
        let c = BTreeMap::from([("api.h".to_string(), c.to_string())]);
        check([("a.rt", rt)].into_iter(), &c)
            .into_iter()
            .map(|m| m.message)
            .collect()
    }

    #[test]
    fn compares_with_c() {
        let rt = |s: &str| format!("unsafe extern \"C\" {{\n    fn send({s};\n}}\n");
        let bad = of(
            &rt("data: &[u8]) -> i32"),
            "#include <x.h>\nint send(const uint8_t *data, uint32_t n);\n",
        );
        assert!(
            bad.len() == 1
                && bad[0]
                    .contains("a number of 4 bytes there as value 2, and a number of 8 bytes here")
                && bad[0].contains("api.h:2"),
            "{bad:?}"
        );
        for (r, c) in [
            (
                "data: &[u8]) -> i32",
                "extern int send(const unsigned char *data, size_t n);",
            ),
            (
                "a: c_int, b: *mut T)",
                "extern \"C\" {\nvoid send(int a, struct t *b);\n}",
            ),
            (
                "a: u64) -> bool",
                "bool send(unsigned long a) { return 1; }",
            ),
            ("a: Handle) -> Handle", "HANDLE send(DWORD x);"),
            ("a: u32)", "void send(unsigned a);"),
            (
                "a: &[[u16; 4]], b: &[u8; 4])",
                "void send(void *a, size_t n, void *b);",
            ),
            // What can't be told apart from a match, or isn't the same function.
            ("a: u64)", "int send();"),
            ("a: u64)", "int send(const char *f, ...);"),
            ("a: u64)", "static void send(int a) {}"),
            (
                "a: u64)",
                "// void send(int a);\n#define X \\\n void send(int a);\n",
            ),
            ("a: u64)", "int g(void) { send(1); }"),
            ("a: u64)", "void send(int a);\nvoid send(long a);"),
            ("a: u64)", "void send(my_size a);"),
        ] {
            assert!(of(&rt(r), c).is_empty(), "{r} | {c}: {:?}", of(&rt(r), c));
        }
        for (r, c, says) in [
            (
                "a: u64)",
                "void send(void);",
                "takes 0 value(s) there, and 1 here",
            ),
            (
                "a: u64)",
                "int send(long a);",
                "gives a number of 4 bytes there, and nothing here",
            ),
            ("a: u64)", "void send(double a);", "a float of 8 bytes"),
            ("a: u64)", "void send(char *a);", "a pointer there"),
        ] {
            let found = of(&rt(r), c);
            assert!(
                found.len() == 1 && found[0].contains(says),
                "{c}: {found:?}"
            );
        }
        let other = "unsafe extern \"Rust\" {\n    fn send(a: u8);\n}\n";
        assert!(of(other, "void send(int a);").is_empty());
        let linked = "unsafe extern \"C\" {\n    #[link_name = \"real\"]\n    fn mine(a: u8);\n}\n";
        assert_eq!(of(linked, "void real(int a);").len(), 1);
    }
}
