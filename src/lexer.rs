//! Lexing helpers shared by the rules: comment/string blanking, clause
//! extraction and function-header parsing for `.rt`, `.antt` and Bazel files.
//!
//! Blanking always keeps line breaks and character columns, so an offset in
//! the cleaned text is the same offset in the original.

use std::collections::HashMap;
use std::hash::{BuildHasher, RandomState};
use std::sync::{Arc, LazyLock, Mutex};

pub fn is_ident_char(c: char) -> bool {
    // Most of any code is plain ASCII, where this needs no table.
    c.is_ascii_alphanumeric()
        || c == '_'
        || (!c.is_ascii() && (c.is_alphanumeric() || crate::marks::is_mark(c)))
}

pub fn find_word(haystack: &str, word: &str) -> Option<usize> {
    // As the name of a parameter that is still being typed. It is found
    // everywhere, so the search below would never move on.
    let first = *word.as_bytes().first()?;
    let bytes = haystack.as_bytes();
    let mut offset = 0usize;
    // `str::find` sets up a search that costs more than most of these lines.
    while let Some(pos) = bytes[offset..].iter().position(|b| *b == first) {
        let abs = offset + pos;
        if !bytes[abs..].starts_with(word.as_bytes()) {
            offset = abs + 1;
            continue;
        }
        let end = abs + word.len();
        let before_ok = !haystack[..abs]
            .chars()
            .next_back()
            .is_some_and(is_ident_char);
        let after_ok = !haystack[end..].chars().next().is_some_and(is_ident_char);
        if before_ok && after_ok {
            return Some(abs);
        }
        offset = end;
    }
    None
}

fn blank(out: &mut [char], from: usize, to: usize) {
    let to = to.min(out.len());
    for c in &mut out[from.min(to)..to] {
        if *c != '\n' && *c != '\r' {
            *c = ' ';
        }
    }
}

/// Length of the char literal that starts at `chars[i] == '\''`, or `None` for
/// a lifetime, a loop label or a prime at the end of an AnTT name.
fn char_literal_len(chars: &[char], i: usize) -> Option<usize> {
    if i > 0 && is_ident_char(chars[i - 1]) {
        let byte_prefix = chars[i - 1] == 'b' && (i < 2 || !is_ident_char(chars[i - 2]));
        if !byte_prefix {
            return None;
        }
    }
    match chars.get(i + 1)? {
        '\\' => (i + 3..(i + 14).min(chars.len()))
            .find(|&k| chars[k] == '\'')
            .map(|k| k - i + 1),
        '\'' | '\n' => None,
        _ if chars.get(i + 2) == Some(&'\'') => Some(3),
        _ => None,
    }
}

/// End of the raw string (`r"…"`, `r#"…"#`, `br"…"`) whose `r` is at `i`, and
/// whether it closes there.
fn raw_string_end(chars: &[char], i: usize) -> Option<(usize, bool)> {
    if i > 0 && is_ident_char(chars[i - 1]) {
        let byte_prefix = chars[i - 1] == 'b' && (i < 2 || !is_ident_char(chars[i - 2]));
        if !byte_prefix {
            return None;
        }
    }
    let mut j = i + 1;
    while chars.get(j) == Some(&'#') {
        j += 1;
    }
    let hashes = j - i - 1;
    if chars.get(j) != Some(&'"') {
        return None;
    }
    j += 1;
    while j < chars.len() {
        if chars[j] == '"' && (1..=hashes).all(|k| chars.get(j + k) == Some(&'#')) {
            return Some((j + hashes + 1, true));
        }
        j += 1;
    }
    Some((chars.len(), false))
}

/// Whether an AnTT word can start at `i`. A `--` further on is part of a name,
/// and so is one after a tab. These are the rules of Rattle's own parser, in
/// `rattle/compiler/syntax/src/antt_text.rt`.
const STARTS_PIECE: &str = " \n(){}⦃⦄.;,@\"»";

fn starts_piece(chars: &[char], i: usize) -> bool {
    i == 0 || STARTS_PIECE.contains(chars[i - 1])
}

fn line_end(chars: &[char], i: usize) -> usize {
    chars[i..]
        .iter()
        .position(|c| *c == '\n')
        .map_or(chars.len(), |n| i + n)
}

/// End of the nested comment that opens at `i`, and whether it closes there.
fn nested_end(chars: &[char], mut i: usize, open: [char; 2], close: [char; 2]) -> (usize, bool) {
    let mut depth = 1;
    i += 2;
    while i < chars.len() && depth > 0 {
        if chars[i..].starts_with(&open) {
            depth += 1;
            i += 2;
        } else if chars[i..].starts_with(&close) {
            depth -= 1;
            i += 2;
        } else {
            i += 1;
        }
    }
    (i.min(chars.len()), depth == 0)
}

/// The end of the AnTT comment, quoted name or string at `i`, whether to blank
/// it, and what it is if it never ends. The last two end with their line.
fn antt_piece(chars: &[char], i: usize) -> Option<(usize, bool, Option<&'static str>)> {
    let closing = |c: char| {
        let mut k = i + 1;
        while k < chars.len() && chars[k] != c && chars[k] != '\n' {
            let escapes = c == '"' && chars[k] == '\\' && chars.get(k + 1) != Some(&'\n');
            k += if escapes { 2 } else { 1 };
        }
        (k + usize::from(chars.get(k) == Some(&c))).min(chars.len())
    };
    match (chars[i], chars.get(i + 1)) {
        ('-', Some('-')) if starts_piece(chars, i) => Some((line_end(chars, i), true, None)),
        ('{', Some('-')) => {
            let (end, closes) = nested_end(chars, i, ['{', '-'], ['-', '}']);
            Some((end, true, (!closes).then_some("comment")))
        }
        ('"', _) => Some((closing('"'), true, None)),
        ('«', _) => Some((closing('»'), false, None)),
        _ => None,
    }
}

/// Blanks a piece, or only the brackets in a quoted name such as `«}»`.
fn hide(out: &mut [char], from: usize, to: usize, all: bool) {
    if all {
        return blank(out, from, to);
    }
    for c in &mut out[from..to] {
        if "(){}[]".contains(*c) {
            *c = '_';
        }
    }
}

/// The `{` of the block that the word at `i` puts before AnTT text.
fn antt_block(chars: &[char], i: usize) -> Option<usize> {
    let first = chars[i];
    let is_start = first.is_ascii_lowercase() && (i == 0 || !is_ident_char(chars[i - 1]));
    if !is_start || !(starts_keyword(first) || matches!(first, 'p' | 'g')) {
        return None;
    }
    let word = word_at(chars, i)?;
    let mut j = i + word.len();
    if spells(word, "prove") {
        j += usize::from(chars.get(j) == Some(&'!'));
        j = skip_ws(chars, j);
    } else if spells(word, "ghost") {
        j = skip_ws(chars, j);
        // `ghost law: { .. }`
        if let Some(name) = word_at(chars, j) {
            let colon = skip_ws(chars, j + name.len());
            if chars.get(colon) == Some(&':') {
                j = skip_ws(chars, colon + 1);
            }
        }
    } else if CLAUSE_KEYWORDS.iter().any(|k| spells(word, k)) {
        j = clause_block(chars, j).0;
    } else {
        return None;
    }
    (chars.get(j) == Some(&'{')).then_some(j)
}

/// Where the block of a clause starts, for one whose keyword ends at `j`, and
/// whether it is an `io` one.
fn clause_block(chars: &[char], mut j: usize) -> (usize, bool) {
    if chars.get(j) == Some(&'*') {
        j += 1;
    }
    j = skip_ws(chars, j);
    // An optional `io` and an optional clause name.
    let mut io = false;
    for _ in 0..2 {
        if let Some(label) = word_at(chars, j) {
            io |= spells(label, "io");
            j = skip_ws(chars, j + label.len());
        }
    }
    (j, io)
}

/// Where a comment or string starts that never ends, and what it is.
type Open = Option<(usize, &'static str)>;
/// The same for a bracket that is in too many others.
const TOO_DEEP: &str = "bracket";

/// Where reading a file goes wrong: a comment or string that never ends, or a
/// bracket with no partner. A place in the text, and what is wrong with it.
pub fn unread(open: Open, clean: &str) -> Option<(usize, String)> {
    if let Some((at, TOO_DEEP)) = open {
        let why =
            format!("This bracket is inside {DEEPEST} others, and nothing after it was read.");
        return Some((at, why));
    }
    if let Some((at, what)) = open {
        return Some((
            at,
            format!("This {what} never ends, so what comes after it wasn't read."),
        ));
    }
    // By bytes, as each bracket is one. The place of an answer is in characters.
    let bytes = clean.as_bytes();
    let place = |at: usize| clean[..at].chars().count();
    let mut stack: Vec<(usize, u8)> = Vec::new();
    for (at, c) in bytes.iter().copied().enumerate() {
        let opener = match c {
            b'(' | b'[' | b'{' => {
                stack.push((at, c));
                continue;
            }
            b')' => b'(',
            b']' => b'[',
            b'}' => b'{',
            _ => continue,
        };
        if stack.pop().is_none_or(|(_, last)| last != opener) {
            let c = c as char;
            return Some((place(at), format!("This `{c}` closes nothing that is open, so what is around it may have been read wrong.")));
        }
    }
    let (at, c) = *stack.first()?;
    let c = c as char;
    Some((
        place(at),
        format!("This `{c}` never closes, so what comes after it may have been read wrong."),
    ))
}

/// Blanks comments, strings and the inside of char literals in `.rt` source.
pub fn clean_rt(src: &str) -> String {
    lex_rt(src).0
}

/// Texts that were read, since each check of a file reads it again. The key is a
/// hash with a seed of this run, so nobody can make two texts share one.
struct Memo {
    known: HashMap<(usize, u64), Arc<(String, Open)>>,
    size: usize,
}

/// How much text to keep, in bytes.
const MOST_KEPT: usize = 64 << 20;

fn remember(
    memo: &LazyLock<Mutex<Memo>>,
    src: &str,
    read: fn(&str) -> (String, Open),
) -> (String, Open) {
    static SEED: LazyLock<RandomState> = LazyLock::new(RandomState::new);
    // A few lines are read faster than they are found.
    if src.len() < 200 || src.len() > MOST_KEPT / 4 {
        return read(src);
    }
    let key = (src.len(), SEED.hash_one(src));
    let known = memo.lock().ok().and_then(|m| m.known.get(&key).cloned());
    if let Some(known) = known {
        return (*known).clone();
    }
    let new = read(src);
    if let Ok(mut memo) = memo.lock() {
        if memo.size > MOST_KEPT {
            memo.known.clear();
            memo.size = 0;
        }
        memo.size += new.0.len();
        memo.known.insert(key, Arc::new(new.clone()));
    }
    new
}

fn empty() -> Mutex<Memo> {
    Mutex::new(Memo {
        known: HashMap::new(),
        size: 0,
    })
}

/// Words that mean something without the `r#` that makes a name of them.
const KEYWORDS: [&str; 60] = [
    "as",
    "async",
    "await",
    "become",
    "box",
    "break",
    "const",
    "continue",
    "crate",
    "default",
    "do",
    "dyn",
    "else",
    "enum",
    "extern",
    "final",
    "fn",
    "for",
    "gen",
    "if",
    "impl",
    "in",
    "let",
    "loop",
    "macro",
    "match",
    "mod",
    "move",
    "mut",
    "override",
    "prove",
    "pub",
    "ref",
    "return",
    "safe",
    "static",
    "struct",
    "super",
    "trait",
    "try",
    "type",
    "typeof",
    "union",
    "unsafe",
    "unsized",
    "use",
    "virtual",
    "where",
    "while",
    "yield",
    "ensures",
    "requires",
    "always",
    "spec",
    "ghost",
    "total",
    "logic",
    "limited_to",
    "panics_only_if",
    "total_if",
];

/// The name after `r#`, as in `r#max`, for one that starts at `i`.
fn raw_name(chars: &[char], i: usize) -> Option<&[char]> {
    let is_inside = i > 0 && (is_ident_char(chars[i - 1]) || chars[i - 1] == '\'');
    if is_inside || chars.get(i + 1) != Some(&'#') {
        return None;
    }
    // Not `word_at`, for which the `#` would do too.
    let name = word_at(chars, i + 2)?;
    (!name[0].is_ascii_digit()).then_some(name)
}

/// The same, and what never ends.
pub fn lex_rt(src: &str) -> (String, Open) {
    static KNOWN: LazyLock<Mutex<Memo>> = LazyLock::new(empty);
    remember(&KNOWN, src, read_rt)
}

/// The mark that some editors put at the start of a file, and the two marks for the direction of
/// text that Rust takes for white space. Read as a part of what is next to them, they hid it.
fn as_space(at: usize, c: char) -> char {
    match c {
        '\u{FEFF}' if at == 0 => ' ',
        '\u{200E}' | '\u{200F}' => ' ',
        c => c,
    }
}

fn read_rt(src: &str) -> (String, Open) {
    let chars: Vec<char> = src
        .chars()
        .enumerate()
        .map(|(i, c)| as_space(i, c))
        .collect();
    let mut out = chars.clone();
    let mut open = None;
    // The block that a clause or `prove!` starts next, and how many braces deep
    // this is in one. The text there is AnTT, with comments of its own.
    let mut block = None;
    let mut depth = 0usize;
    let mut i = 0;
    while i < chars.len() {
        let next = chars.get(i + 1).copied();
        if block == Some(i) {
            block = None;
            depth = 1;
            i += 1;
            continue;
        }
        if depth > 0 {
            if let Some((end, blanks, never)) = antt_piece(&chars, i) {
                if let Some(what) = never {
                    open = Some((i, what));
                }
                hide(&mut out, i, end, blanks);
                i = end;
                continue;
            }
        }
        match chars[i] {
            '/' if depth == 0 && next == Some('/') => {
                let end = line_end(&chars, i);
                blank(&mut out, i, end);
                i = end;
            }
            '/' if depth == 0 && next == Some('*') => {
                let (end, closes) = nested_end(&chars, i, ['/', '*'], ['*', '/']);
                if !closes {
                    open = Some((i, "comment"));
                }
                blank(&mut out, i, end);
                i = end;
            }
            '{' if depth > 0 => {
                depth += 1;
                i += 1;
            }
            '}' if depth > 0 => {
                depth -= 1;
                i += 1;
            }
            'r' if depth == 0 && raw_string_end(&chars, i).is_some() => {
                let (end, closes) = raw_string_end(&chars, i).unwrap_or((chars.len(), false));
                if !closes {
                    open = Some((i, "string"));
                }
                blank(&mut out, i, end);
                i = end;
            }
            // `r#max` is the name `max`. One that is a keyword without it stays a name.
            'r' if raw_name(&chars, i).is_some() => {
                let name = raw_name(&chars, i).unwrap_or_default();
                if KEYWORDS.iter().any(|k| spells(name, k)) {
                    out[i + 1] = '_';
                } else {
                    blank(&mut out, i, i + 2);
                }
                i += 2 + name.len();
            }
            '"' if depth == 0 => {
                let start = i;
                i += 1;
                while i < chars.len() && chars[i] != '"' {
                    i += if chars[i] == '\\' { 2 } else { 1 };
                }
                if i >= chars.len() {
                    open = Some((start, "string"));
                }
                i = (i + 1).min(chars.len());
                blank(&mut out, start, i);
            }
            // AnTT has only `b'x'`, and a `'` elsewhere is part of a name.
            '\'' if depth > 0 && !(i > 0 && chars[i - 1] == 'b' && starts_piece(&chars, i - 1)) => {
                i += 1;
            }
            '\'' => match char_literal_len(&chars, i) {
                Some(len) => {
                    blank(&mut out, i + 1, i + len - 1);
                    i += len;
                }
                // A lifetime. In `'r"a"`, the `r` is its name, and no raw string starts.
                None => {
                    i += 1;
                    while depth == 0 && chars.get(i).copied().is_some_and(is_ident_char) {
                        i += 1;
                    }
                }
            },
            _ => {
                if depth == 0 && block.is_none() {
                    block = antt_block(&chars, i);
                }
                i += 1;
            }
        }
    }
    let open = cut_deep(&mut out).or(open);
    (out.into_iter().collect(), open)
}

/// How many brackets may be inside one another. People write fewer than 100, and each more is
/// work for every check that looks for where one closes.
const DEEPEST: usize = 500;

/// Blanks what comes after too many open brackets, and says where they are.
fn cut_deep(out: &mut [char]) -> Open {
    let mut depth = 0usize;
    for i in 0..out.len() {
        match out[i] {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            _ => {}
        }
        if depth > DEEPEST {
            let end = out.len();
            blank(out, i, end);
            return Some((i, TOO_DEEP));
        }
    }
    None
}

/// Blanks `--` and nested `{- -}` comments and one-line strings in `.antt` source.
pub fn clean_antt(src: &str) -> String {
    lex_antt(src).0
}

/// The same, and what never ends.
pub fn lex_antt(src: &str) -> (String, Open) {
    static KNOWN: LazyLock<Mutex<Memo>> = LazyLock::new(empty);
    remember(&KNOWN, src, read_antt)
}

/// Over the bytes, since proofs are by far the most text there is. A test holds it
/// to what the same steps give for one character after another.
fn read_antt(src: &str) -> (String, Open) {
    if let Some(rest) = src.strip_prefix('\u{FEFF}') {
        let (text, open) = read_antt(rest);
        return (format!(" {text}"), open.map(|(at, what)| (at + 1, what)));
    }
    let bytes = src.as_bytes();
    let mut out = String::with_capacity(src.len());
    let mut open = None;
    let (mut i, mut copied) = (0, 0);
    let is_start = |c: &u8| matches!(c, b'-' | b'{' | b'"' | b'\'' | 0xC2);
    let line_end = |from: usize| {
        let rest = bytes[from..].iter().position(|c| *c == b'\n');
        rest.map_or(bytes.len(), |n| from + n)
    };
    let before = |at: usize| src[..at].chars().next_back();
    while let Some(n) = bytes[i..].iter().position(is_start) {
        i += n;
        let next = bytes.get(i + 1).copied();
        // Where the piece ends, and whether all of it goes.
        let (end, all) = match bytes[i] {
            b'-' if next == Some(b'-') && before(i).is_none_or(|c| STARTS_PIECE.contains(c)) => {
                (line_end(i), true)
            }
            b'{' if next == Some(b'-') => {
                let (mut k, mut depth) = (i + 2, 1);
                while k < bytes.len() && depth > 0 {
                    match (bytes[k], bytes.get(k + 1)) {
                        (b'{', Some(b'-')) => (k, depth) = (k + 2, depth + 1),
                        (b'-', Some(b'}')) => (k, depth) = (k + 2, depth - 1),
                        _ => k += 1,
                    }
                }
                if depth > 0 {
                    open = Some((i, "comment"));
                }
                (k, true)
            }
            b'"' => {
                let mut k = i + 1;
                while k < bytes.len() && bytes[k] != b'"' && bytes[k] != b'\n' {
                    let escapes = bytes[k] == b'\\' && bytes.get(k + 1) != Some(&b'\n');
                    // Past the character behind it, however long that is.
                    k += if escapes {
                        1 + src[k + 1..].chars().next().map_or(0, char::len_utf8)
                    } else {
                        1
                    };
                }
                (k + usize::from(bytes.get(k) == Some(&b'"')), true)
            }
            0xC2 if next == Some(0xAB) => {
                let line = line_end(i);
                (src[i..line].find('»').map_or(line, |n| i + n + 2), false)
            }
            b'\'' => match char_literal_end(src, i) {
                Some(end) => (end, true),
                None => {
                    i += 1;
                    continue;
                }
            },
            _ => {
                i += 1;
                continue;
            }
        };
        out.push_str(&src[copied..i]);
        out.extend(src[i..end].chars().map(|c| match c {
            '\n' | '\r' if all => c,
            _ if all => ' ',
            // Only the brackets in a quoted name such as `«}»`.
            '(' | ')' | '{' | '}' | '[' | ']' => '_',
            c => c,
        }));
        (i, copied) = (end, end);
    }
    out.push_str(&src[copied..]);
    (
        out,
        open.map(|(at, what)| (src[..at].chars().count(), what)),
    )
}

/// The same as `char_literal_len`, by bytes.
fn char_literal_end(src: &str, i: usize) -> Option<usize> {
    let mut back = src[..i].chars().rev();
    if let Some(last) = back.next().filter(|c| is_ident_char(*c)) {
        if last != 'b' || back.next().is_some_and(is_ident_char) {
            return None;
        }
    }
    let mut rest = src[i + 1..].char_indices();
    match rest.next()?.1 {
        '\\' => rest
            .skip(1)
            .take(11)
            .find(|(_, c)| *c == '\'')
            .map(|(k, _)| i + k + 2),
        '\'' | '\n' => None,
        _ => rest
            .next()
            .filter(|(_, c)| *c == '\'')
            .map(|(k, _)| i + k + 2),
    }
}

/// Blanks `#` comments and docstrings in Bazel files. With `strings`, it also
/// blanks what is inside quotes, so that text can't pass for a setting.
pub fn clean_bazel(src: &str, strings: bool) -> String {
    lex_bazel(src, strings).0
}

/// The same, and what never ends. A string in one quote ends with its line.
pub fn lex_bazel(src: &str, strings: bool) -> (String, Open) {
    let chars: Vec<char> = src
        .chars()
        .enumerate()
        .map(|(i, c)| as_space(i, c))
        .collect();
    let mut out = chars.clone();
    let mut open = None;
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '#' => {
                let start = i;
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
                blank(&mut out, start, i);
            }
            q @ ('"' | '\'') => {
                let start = i;
                let triple = chars[i..].starts_with(&[q, q, q]);
                let width = if triple { 3 } else { 1 };
                i += width;
                while i < chars.len() {
                    let closes = if triple {
                        chars[i..].starts_with(&[q, q, q])
                    } else {
                        chars[i] == q || chars[i] == '\n'
                    };
                    if closes {
                        break;
                    }
                    i += if chars[i] == '\\' { 2 } else { 1 };
                }
                if triple && i >= chars.len() {
                    open = Some((start, "string"));
                }
                if triple || strings {
                    blank(&mut out, start + 1, i);
                }
                i += width;
            }
            _ => i += 1,
        }
    }
    let open = cut_deep(&mut out).or(open);
    (out.into_iter().collect(), open)
}

const CLAUSE_KEYWORDS: &[&str] = &[
    "requires",
    "ensures",
    "panics_only_if",
    "total_if",
    "always",
    "canceled",
    "spec",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clause {
    pub keyword: &'static str,
    pub body: String,
    /// `ensures io { .. }` and the like.
    pub io: bool,
    /// Offset of the keyword, in characters.
    pub offset: usize,
}

fn skip_ws(chars: &[char], mut i: usize) -> usize {
    while i < chars.len() && chars[i].is_whitespace() {
        i += 1;
    }
    i
}

fn word_at(chars: &[char], i: usize) -> Option<&[char]> {
    let rest = chars.get(i..)?;
    let len = rest.iter().take_while(|c| is_ident_char(**c)).count();
    (len > 0 && (i == 0 || !is_ident_char(chars[i - 1]))).then_some(&rest[..len])
}

fn spells(word: &[char], text: &str) -> bool {
    word.iter().copied().eq(text.chars())
}

/// Reads a `{ … }` block at `i`, in text without comments.
fn read_block(chars: &[char], i: usize) -> Option<(String, usize)> {
    if chars.get(i) != Some(&'{') {
        return None;
    }
    let mut depth = 0i32;
    let limit = chars.len().min(i + MAX_BLOCK);
    let size = chars[i..limit].iter().position(|c| {
        match c {
            '{' => depth += 1,
            '}' => depth -= 1,
            _ => {}
        }
        depth == 0
    })?;
    let body: String = chars[i + 1..i + size].iter().collect();
    let body = body.split_whitespace().collect::<Vec<_>>().join(" ");
    Some((body, i + size + 1))
}

/// Whether the word at `i` is a variable, as in `for spec in all {` or `match spec {`.
/// A clause comes after a type or a list of parameters, and none ends like this.
fn is_variable(chars: &[char], i: usize) -> bool {
    let Some(end) = chars[..i].iter().rposition(|c| !c.is_whitespace()) else {
        return false;
    };
    let len = chars[..=end]
        .iter()
        .rev()
        .take_while(|c| is_ident_char(**c))
        .count();
    let word = &chars[end + 1 - len..=end];
    matches!(chars[end], '=' | '&' | '.' | '<')
        || ["for", "in", "match", "if", "while", "let", "return"]
            .iter()
            .any(|w| spells(word, w))
}

/// The clause whose keyword starts at `i`, with the offset just past it.
/// Whether a word for a clause starts with this small letter.
fn starts_keyword(first: char) -> bool {
    const FIRST: u32 = {
        let (mut all, mut i) = (0, 0);
        while i < CLAUSE_KEYWORDS.len() {
            all |= 1 << (CLAUSE_KEYWORDS[i].as_bytes()[0] - b'a');
            i += 1;
        }
        all
    };
    FIRST >> (first as u32 - 'a' as u32) & 1 == 1
}

fn clause_at(chars: &[char], i: usize) -> Option<(Clause, usize)> {
    let first = *chars.get(i)?;
    // Most places start no keyword, and this runs at each one.
    let is_start = first.is_ascii_lowercase() && (i == 0 || !is_ident_char(chars[i - 1]));
    if !is_start || !starts_keyword(first) {
        return None;
    }
    let word = word_at(chars, i)?;
    let keyword = CLAUSE_KEYWORDS.iter().copied().find(|k| spells(word, k))?;
    if is_variable(chars, i) {
        return None;
    }
    let (j, io) = clause_block(chars, i + word.len());
    let (body, end) = read_block(chars, j)?;
    Some((
        Clause {
            keyword,
            body,
            io,
            offset: i,
        },
        end,
    ))
}

pub fn find_clauses(chars: &[char]) -> Vec<Clause> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if let Some((clause, end)) = clause_at(chars, i) {
            out.push(clause);
            i = end;
        } else {
            i += 1;
        }
    }
    out
}

#[derive(Debug, Clone)]
pub struct FnDecl {
    pub name: String,
    /// Offset of the `fn` keyword, in characters.
    pub offset: usize,
    /// Offset where the header ends: its body or its `;`.
    pub header_end: usize,
    pub is_pub: bool,
    pub is_total: bool,
    /// The modifiers and attributes before `fn`.
    pub prefix: String,
    pub params: String,
    pub return_type: Option<String>,
    pub clauses: Vec<Clause>,
}

impl FnDecl {
    pub fn bodies(&self, keyword: &str) -> Vec<&Clause> {
        self.clauses
            .iter()
            .filter(|c| c.keyword == keyword)
            .collect()
    }

    pub fn has(&self, keyword: &str) -> bool {
        self.clauses.iter().any(|c| c.keyword == keyword)
    }

    /// `-> !`: `ensures { ⊥ }` is the right contract, since it never returns.
    pub fn never_returns(&self) -> bool {
        self.return_type.as_deref() == Some("!")
    }

    /// `pub(crate)` and the like: the rest of the crate relies on its contract.
    pub fn is_shared(&self) -> bool {
        self.is_pub || find_word(&self.prefix, "pub").is_some()
    }

    /// `#[partial]` cancels a crate's `#![total]`.
    pub fn is_partial(&self) -> bool {
        self.prefix.contains("#[partial")
    }

    /// Whether there is nothing for a contract to say: it returns nothing, and has
    /// nothing in hand that it could change. `main` still does IO.
    pub fn has_no_effect(&self) -> bool {
        const CHANGES: [&str; 11] = [
            "&mut", "&pin", "*mut", "*const", "Cell", "Lock", "Mutex", "Atomic", "dyn", "Fn",
            "File",
        ];
        matches!(self.return_type.as_deref(), None | Some("()"))
            && self.name != "main"
            && !self.prefix.contains("unconfined")
            && find_word(&self.prefix, "unsafe").is_none()
            && !self.clauses.iter().any(|c| c.io)
            && !CHANGES.iter().any(|word| self.params.contains(word))
    }

    pub fn has_mut_param(&self) -> bool {
        self.params.contains("&mut") || self.params.contains("&pin mut")
    }
}

/// The item's own text before `fn`: its modifiers and the attributes above it.
fn item_prefix(chars: &[char], fn_offset: usize) -> String {
    let mut start = fn_offset;
    let mut depth = 0i32;
    let (mut size, mut ends) = (0, 0);
    // A `]` too many would take this to the start of the file, for each function.
    while start > 0 && size < MAX_PREFIX && fn_offset - start < 25 * MAX_PREFIX {
        size += usize::from(!chars[start - 1].is_whitespace());
        match chars[start - 1] {
            ']' | ')' => depth += 1,
            '[' | '(' => depth -= 1,
            ';' | '{' | '}' if depth <= 0 => break,
            // An attribute can hold `[0; 4]`, and not many of them.
            ';' => ends += 1,
            _ => {}
        }
        if depth < 0 || ends > 4 {
            break;
        }
        start -= 1;
    }
    // A long comment was blanked, and nobody needs all that space.
    let mut out = String::new();
    for c in &chars[start..fn_offset] {
        if !c.is_whitespace() {
            out.push(*c);
        } else if !out.ends_with(' ') {
            out.push(' ');
        }
    }
    out
}

fn is_pub_prefix(prefix: &str) -> bool {
    for tok in prefix.split_whitespace().rev() {
        match tok {
            "unsafe" | "const" | "async" | "extern" | "default" => continue,
            _ => return tok == "pub",
        }
    }
    false
}

/// Every named `fn` in cleaned `.rt` text, with its header parsed. Names that the file takes
/// from the project's specs are in full, as in `specs.IsSafe`.
pub fn parse_fns(chars: &[char]) -> Vec<FnDecl> {
    let mut out = parse_fns_as_written(chars);
    let known = adopted(chars);
    if !known.is_empty() {
        for clause in out.iter_mut().flat_map(|d| &mut d.clauses) {
            clause.body = in_full(&clause.body, &known);
        }
    }
    out
}

/// The same with each clause as it stands in the file, for showing it to a person.
pub fn parse_fns_as_written(chars: &[char]) -> Vec<FnDecl> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] != 'f' || !word_at(chars, i).is_some_and(|w| spells(w, "fn")) {
            i += 1;
            continue;
        }
        match parse_fn(chars, i) {
            Some(decl) => {
                i = decl.header_end.max(i + 2);
                out.push(decl);
            }
            None => i += 2,
        }
    }
    out
}

/// The crates of Rattle's own library, whose specs aren't those of the project.
const LIBRARY: [&str; 7] = ["core", "alloc", "std", "os", "access", "heap", "global"];

/// What `ghost { from Rattle.pay.specs use IsSafe }` takes from the project's specs: each
/// name here, and the name that a contract has for it without that line.
fn adopted(chars: &[char]) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let mut i = 0;
    while let Some(len) = chars[i..]
        .windows(5)
        .position(|w| w == ['g', 'h', 'o', 's', 't'])
    {
        i += len + 5;
        let open = skip_ws(chars, i);
        if chars.get(open) != Some(&'{') || len > 0 && is_ident_char(chars[i - 6]) {
            continue;
        }
        let limit = chars.len().min(open + MAX_LIST);
        let Some(size) = chars[open..limit].iter().position(|c| *c == '}') else {
            continue;
        };
        let text: String = chars[open + 1..open + size].iter().collect();
        i = open + size;
        let text = text.replace([',', ';'], " ");
        let words: Vec<&str> = text.split_whitespace().collect();
        let mut home: Option<String> = None;
        let mut n = 0;
        while n < words.len() {
            if words[n] == "from" {
                let path = words.get(n + 1).copied().unwrap_or("");
                let mut parts = path.splitn(4, '.');
                let is_ours = parts.next() == Some("Rattle")
                    && parts.next().is_some_and(|c| !LIBRARY.contains(&c))
                    && parts.next() == Some("specs");
                home = is_ours.then(|| match parts.next() {
                    Some(module) => format!("specs.{module}."),
                    None => "specs.".to_string(),
                });
                n += 2;
                continue;
            }
            if let Some(home) = home
                .as_ref()
                .filter(|_| words[n] != "use" && words[n] != "pub")
            {
                let old = words[n];
                let mut name = old;
                if words.get(n + 1) == Some(&"as") {
                    name = words.get(n + 2).copied().unwrap_or(old);
                    n += 2;
                }
                if name.chars().chain(old.chars()).all(is_ident_char) {
                    out.insert(name.to_string(), format!("{home}{old}"));
                }
            }
            n += 1;
        }
    }
    out
}

/// A clause with those names in full. A name after a `.` or beside a `-` is another.
fn in_full(body: &str, known: &HashMap<String, String>) -> String {
    let mut out = String::with_capacity(body.len());
    let mut word = String::new();
    let mut before = ' ';
    let mut chars = body.chars().peekable();
    loop {
        let next = chars.next();
        if let Some(c) = next.filter(|c| is_ident_char(*c)) {
            word.push(c);
            continue;
        }
        let is_whole = !matches!(before, '.' | '-') && next != Some('-');
        match known.get(&word).filter(|_| is_whole) {
            Some(full) => out.push_str(full),
            None => out.push_str(&word),
        }
        word.clear();
        let Some(c) = next else { return out };
        out.push(c);
        before = c;
    }
}

/// The longest clause to read, in characters, for the same reason.
const MAX_BLOCK: usize = 20_000;

/// The most to read before a `fn`, in characters that aren't space.
const MAX_PREFIX: usize = 4_000;

/// The longest generics or parameters to read, in characters. Without it, a
/// file of unclosed brackets would take quadratic time.
const MAX_LIST: usize = 10_000;

fn parse_fn(chars: &[char], at: usize) -> Option<FnDecl> {
    let mut i = skip_ws(chars, at + 2);
    let name: String = word_at(chars, i)?.iter().collect();
    i = skip_ws(chars, i + name.chars().count());

    if chars.get(i) == Some(&'<') {
        let mut depth = 0i32;
        let limit = chars.len().min(i + MAX_LIST);
        while i < limit {
            match chars[i] {
                '<' => depth += 1,
                '>' if !matches!(chars[i - 1], '-' | '=') => depth -= 1,
                _ => {}
            }
            i += 1;
            if depth == 0 {
                break;
            }
        }
        i = skip_ws(chars, i);
    }
    if chars.get(i) != Some(&'(') {
        return None;
    }
    let params_start = i + 1;
    let mut depth = 0i32;
    let limit = chars.len().min(i + MAX_LIST);
    while i < limit {
        match chars[i] {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        i += 1;
        if depth == 0 {
            break;
        }
    }
    if depth != 0 {
        return None;
    }
    let params: String = chars[params_start..i - 1].iter().collect();

    i = skip_ws(chars, i);
    let mut return_type = None;
    if chars.get(i) == Some(&'-') && chars.get(i + 1) == Some(&'>') {
        let start = i + 2;
        i = start;
        let mut depth = 0i32;
        while i < chars.len() {
            match chars[i] {
                '(' | '[' => depth += 1,
                ')' | ']' => depth -= 1,
                '{' | ';' if depth <= 0 => break,
                _ => {}
            }
            if depth <= 0 {
                if let Some(w) = word_at(chars, i) {
                    let ends = ["where", "ghost", "logic"];
                    if CLAUSE_KEYWORDS.iter().chain(&ends).any(|k| spells(w, k)) {
                        break;
                    }
                }
            }
            i += 1;
        }
        let ty: String = chars[start..i].iter().collect();
        return_type = Some(ty.split_whitespace().collect::<Vec<_>>().join(" "));
    }

    let mut clauses = Vec::new();
    while i < chars.len() {
        if let Some((clause, end)) = clause_at(chars, i) {
            clauses.push(clause);
            i = end;
            continue;
        }
        if chars[i] == 'g' && word_at(chars, i).is_some_and(|w| spells(w, "ghost")) {
            // `ghost limit: { ℕ }`
            while i < chars.len() && !matches!(chars[i], '{' | ';') {
                i += 1;
            }
            if let Some((_, end)) = read_block(chars, i) {
                i = end;
                continue;
            }
        }
        if matches!(chars.get(i), None | Some('{' | ';')) {
            break;
        }
        i += 1;
    }

    let prefix = item_prefix(chars, at);
    let is_total = prefix.contains("#[total]") || clauses.iter().any(|c| c.keyword == "total_if");
    Some(FnDecl {
        name,
        offset: at,
        header_end: i,
        is_pub: is_pub_prefix(&prefix),
        is_total,
        prefix,
        params,
        return_type,
        clauses,
    })
}

/// What each function is in, as `mod a / impl B`, with the `cfg` it is under. Two of one name
/// are told apart by it, wherever they stand in the file.
pub fn scopes(chars: &[char], fns: &[FnDecl]) -> Vec<String> {
    let mut out = Vec::with_capacity(fns.len());
    // The blocks around this place. Only those that name something have a text.
    let mut around: Vec<Option<String>> = Vec::new();
    let mut from = 0;
    let mut next = fns.iter().peekable();
    for (i, c) in chars.iter().enumerate() {
        while next.peek().is_some_and(|f| f.offset <= i) {
            let Some(f) = next.next() else { break };
            let mut scope: Vec<String> = around.iter().rev().take(8).flatten().cloned().collect();
            scope.reverse();
            if let Some(at) = f.prefix.find("cfg") {
                let end = f.prefix[at..].find(']').map_or(f.prefix.len(), |e| at + e);
                scope.push(f.prefix[at..end].to_string());
            }
            out.push(scope.join(" / "));
        }
        match c {
            '{' => {
                let head = &chars[from.max(i.saturating_sub(500))..i];
                let text: String = head.iter().collect();
                let start = ["impl", "mod", "trait"]
                    .iter()
                    .filter_map(|w| find_word(&text, w))
                    .min();
                around.push(
                    start.map(|at| text[at..].split_whitespace().collect::<Vec<_>>().join(" ")),
                );
                from = i + 1;
            }
            '}' => {
                around.pop();
                from = i + 1;
            }
            ';' => from = i + 1,
            _ => {}
        }
    }
    out.resize(fns.len(), String::new());
    out
}

/// Maps a character offset to a 1-based line and column.
pub struct LineIndex {
    starts: Vec<usize>,
}

impl LineIndex {
    pub fn new(chars: &[char]) -> Self {
        let mut starts = vec![0];
        starts.extend(
            chars
                .iter()
                .enumerate()
                .filter(|(_, c)| **c == '\n')
                .map(|(i, _)| i + 1),
        );
        Self { starts }
    }

    pub fn locate(&self, offset: usize) -> (usize, usize) {
        let line = self.starts.partition_point(|s| *s <= offset);
        (line, offset - self.starts[line - 1] + 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fns(src: &str) -> Vec<FnDecl> {
        parse_fns(&clean_rt(src).chars().collect::<Vec<_>>())
    }

    #[test]
    fn quote_char_literals_do_not_open_a_string() {
        for lit in ["'\"'", "b'\"'", "'\\''", "'\\\"'", "'{'"] {
            let src = format!("let q = {lit}; unsafe {{}} // \"\n");
            let clean = clean_rt(&src);
            assert!(clean.contains("unsafe {}"), "{lit}: {clean}");
            assert_eq!(clean.chars().count(), src.chars().count());
        }
    }

    #[test]
    fn lifetimes_raw_strings_and_nested_comments() {
        let clean = clean_rt("fn f<'a>(x: &'a str) {} r#\"a \" unsafe\"# /* /* x */ unsafe */ end");
        assert!(clean.contains("fn f<'a>(x: &'a str) {}"));
        assert!(!clean.contains("unsafe"));
        assert!(clean.ends_with("end"));
    }

    #[test]
    fn bazel_text_is_not_a_setting() {
        let src = "\"\"\"Use proved = False.\"\"\"\n# proved = False\nfail(\"proved = False\")\nx(a = [\"b\"])";
        let clean = clean_bazel(src, true);
        assert!(!clean.contains("proved"), "{clean}");
        assert!(clean.contains("a = [\" \"]"), "{clean}");
        assert!(clean_bazel(src, false).contains("fail(\"proved = False\")"));
    }

    #[test]
    fn header_with_fn_bound_generics() {
        let f = &fns(
            "pub fn retain<F: FnMut(&K) -> bool>(&mut self, mut keep: F)\n  ensures value { self.new ≡ self.old }\n{ }",
        )[0];
        assert!(f.has_mut_param());
        assert_eq!(f.return_type, None);
        assert_eq!(f.bodies("ensures")[0].body, "self.new ≡ self.old");
    }

    #[test]
    fn header_clauses_marks_and_visibility() {
        let all = fns(
            "#[total]\n#[inline]\npub const unsafe fn a() -> !\n requires { ⊥ }\n{ }\npub(crate) fn b();\nfn main() -> u8 always io { x } { 0 }\n#[total] pub fn c() -> [u8; 4] ghost n: { ℕ } ensures io { ⊤ -- } no\n } { }",
        );
        assert_eq!(all.len(), 4);
        assert!(all[0].is_pub && all[0].is_total && all[0].never_returns());
        assert!(!all[1].is_pub && !all[1].is_total);
        assert!(all[2].has("always") && !all[2].is_total);
        assert!(all[3].is_pub && all[3].is_total);
        assert_eq!(all[3].return_type.as_deref(), Some("[u8; 4]"));
        assert_eq!(all[3].bodies("ensures")[0].body, "⊤");
    }

    /// The same steps for one character after another.
    fn one_by_one(src: &str) -> (String, Open) {
        let chars: Vec<char> = src.chars().collect();
        let mut out = chars.clone();
        let mut open = None;
        let mut i = 0;
        while i < chars.len() {
            // Most characters start nothing.
            let may_start = matches!(chars[i], '-' | '{' | '"' | '«');
            let piece = if may_start {
                antt_piece(&chars, i)
            } else {
                None
            };
            if let Some((end, blanks, never)) = piece {
                if let Some(what) = never {
                    open = Some((i, what));
                }
                hide(&mut out, i, end, blanks);
                i = end;
            } else {
                let len = if chars[i] == '\'' {
                    char_literal_len(&chars, i)
                } else {
                    None
                };
                blank(&mut out, i, i + len.unwrap_or(0));
                i += len.unwrap_or(1);
            }
        }
        (out.into_iter().collect(), open)
    }

    #[test]
    fn reads_proofs_the_same_by_bytes() {
        const PARTS: [&str; 20] = [
            "-", "--", "{-", "-}", "\"", "\\", "'", "b'", "«", "»", "\n", " ", "a", "λ", "}", "(",
            "\r", "'x'", "≡", "\t",
        ];
        let mut seed = 7u64;
        for _ in 0..60_000 {
            let mut text = String::new();
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            for n in 0..seed >> 60 {
                seed = seed
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407 + n);
                text.push_str(PARTS[(seed >> 40) as usize % PARTS.len()]);
            }
            assert_eq!(super::read_antt(&text), one_by_one(&text), "{text:?}");
        }
    }
}
