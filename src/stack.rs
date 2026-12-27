//! Code that can use up the stack. Rattle's theorems let a program stop there, so
//! a proof holds, and the program can still be brought down by its input.

use crate::lexer::{find_word, is_ident_char, FnDecl};

/// The bytes from which one array is worth a word, and from which it doesn't fit
/// the 8 MiB that Linux gives a program.
const LARGE: u64 = 1 << 20;
const WHOLE: u64 = 8 << 20;

/// The end of the block that opens at `at`, or after it.
fn block_end(chars: &[char], at: usize) -> usize {
    let mut depth = 0i32;
    for (i, c) in chars.iter().enumerate().skip(at) {
        match c {
            '{' => depth += 1,
            '}' => depth -= 1,
            _ => {}
        }
        if depth <= 0 {
            return i;
        }
    }
    chars.len()
}

/// Words for a number that is there to stop a recursion.
const BOUNDS: [&str; 10] = [
    "depth", "level", "fuel", "limit", "height", "budget", "gas", "left", "tries", "retries",
];

/// Whether what is given is one smaller, and isn't a limit that counts down.
fn is_one_less(given: &str) -> bool {
    if given.ends_with("[1..]") {
        return true;
    }
    let Some(name) = given.trim_end_matches(')').strip_suffix("-1") else {
        return false;
    };
    let name = name.to_ascii_lowercase();
    !BOUNDS.iter().any(|b| name.contains(b))
}

/// Where a function calls itself, only once, for an input that is one smaller, so
/// that it needs a frame for each step: `f(n - 1)` or `f(&items[1..])`. One that
/// calls itself twice for each step is a tree, and those aren't deep.
pub fn deep_recursion(chars: &[char], decl: &FnDecl) -> Option<usize> {
    if chars.get(decl.header_end) != Some(&'{') {
        return None;
    }
    let end = block_end(chars, decl.header_end);
    let name: Vec<char> = decl.name.chars().collect();
    let mut at = decl.header_end + 1;
    let mut found = None;
    let mut calls = 0;
    while at + name.len() < end {
        let is_call = chars[at..end].starts_with(&name)
            && chars[at + name.len()] == '('
            // `x.f(..)`, `other::f(..)` and `call_f(..)` are others.
            && !is_ident_char(chars[at - 1])
            && !matches!(chars[at - 1], '.' | ':');
        if !is_call {
            at += 1;
            continue;
        }
        let from = at + name.len() + 1;
        let mut depth = 1i32;
        let mut to = from;
        while to < end && depth > 0 {
            depth += i32::from(chars[to] == '(') - i32::from(chars[to] == ')');
            to += 1;
        }
        let given: String = chars[from..to.max(from + 1) - 1]
            .iter()
            .filter(|c| !c.is_whitespace())
            .collect();
        calls += 1;
        if given.split(',').any(is_one_less) {
            found = Some(at);
        }
        at = from;
    }
    found.filter(|_| calls == 1)
}

/// The bytes of an array on this line that lives on the stack, if it is large.
pub fn large_array(line: &str) -> Option<(usize, u64)> {
    let start = find_word(line, "let")?;
    let mut from = start;
    while let Some(open) = line[from..].find('[') {
        let open = from + open;
        from = open + 1;
        // `vec![..]` is on the heap.
        // A pointer to an array is small.
        let before = line[..open].trim_end();
        let is_far = ["*const", "*mut", "&", "&mut"]
            .iter()
            .any(|p| before.ends_with(p));
        if is_far || line[..open].ends_with('!') {
            continue;
        }
        let rest = &line[from..];
        let Some((what, rest)) = rest.split_once(';') else {
            continue;
        };
        let Some((count, _)) = rest.split_once(']') else {
            continue;
        };
        let count: String = count.trim().chars().filter(|c| *c != '_').collect();
        let count = count.strip_suffix("usize").unwrap_or(&count);
        if count.is_empty() || count.len() > 15 || !count.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        // `[[1, 2]; 3]` has another array in it.
        if what.contains(']') {
            continue;
        }
        let what = what.trim();
        let size = [
            ("8", 1),
            ("16", 2),
            ("32", 4),
            ("64", 8),
            ("128", 16),
            ("size", 8),
        ]
        .iter()
        .find(|(end, _)| {
            what.strip_suffix(end)
                .is_some_and(|w| w.ends_with(['u', 'i', 'f']))
        })
        .map_or(1, |(_, size)| *size);
        let bytes = count.parse::<u64>().ok()?.saturating_mul(size);
        if bytes >= LARGE {
            return Some((open, bytes));
        }
    }
    None
}

/// Whether so many bytes can't fit on a usual stack.
pub fn is_too_large(bytes: u64) -> bool {
    bytes >= WHOLE
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::{clean_rt, parse_fns};

    #[test]
    fn finds_deep_recursion() {
        let is_deep = |body: &str| {
            let chars: Vec<char> = clean_rt(&format!("fn f(n: u64) -> u64 {{ {body} }}"))
                .chars()
                .collect();
            deep_recursion(&chars, &parse_fns(&chars)[0]).is_some()
        };
        for body in [
            "if n == 0 { 0 } else { 1 + f(n - 1) }",
            "f(&items[1..])",
            "f(x, (n - 1))",
        ] {
            assert!(is_deep(body), "{body}");
        }
        for body in [
            "f(n / 2)",
            "self.f(n - 1)",
            "g::f(n - 1)",
            "my_f(n - 1)",
            "g(n - 1)",
            "f(&items[..mid])",
            "f(left) + f(n)",
            "f(x, depth - 1)",
            "f(n - 1) + f(n - 1)",
        ] {
            assert!(!is_deep(body), "{body}");
        }
    }

    #[test]
    fn finds_large_arrays() {
        let of = |line: &str| large_array(line).map(|(_, bytes)| bytes);
        assert_eq!(
            of("let big: [u8; 100_000_000] = [0; 100_000_000];"),
            Some(100_000_000)
        );
        assert_eq!(of("let b = [0u64; 1048576usize];"), Some(8 << 20));
        assert_eq!(of("let b = vec![0u8; 64_000_000];"), None);
        assert_eq!(of("let p = start as *const [u64; 8_388_608];"), None);
        assert_eq!(of("let b = [0u8; 4096];"), None);
        assert_eq!(of("const B: [u8; 100000000] = X;"), None);
        assert_eq!(of("let b = [0u8; SIZE];"), None);
        assert!(is_too_large(8 << 20) && !is_too_large(LARGE));
    }
}
