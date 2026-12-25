//! Lexing helpers shared by the rules: comment/string blanking, clause
//! extraction and function-header parsing for `.rt`, `.antt` and Bazel files.
//!
//! Blanking always keeps line breaks and character columns, so an offset in
//! the cleaned text is the same offset in the original.

pub fn is_ident_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

pub fn find_word(haystack: &str, word: &str) -> Option<usize> {
    // As the name of a parameter that is still being typed. It is found
    // everywhere, so the search below would never move on.
    if word.is_empty() {
        return None;
    }
    let mut offset = 0usize;
    while let Some(pos) = haystack[offset..].find(word) {
        let abs = offset + pos;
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

/// End of the raw string (`r"…"`, `r#"…"#`, `br"…"`) whose `r` is at `i`.
fn raw_string_end(chars: &[char], i: usize) -> Option<usize> {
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
            return Some(j + hashes + 1);
        }
        j += 1;
    }
    Some(chars.len())
}

/// Blanks comments, strings and the inside of char literals in `.rt` source.
pub fn clean_rt(src: &str) -> String {
    let chars: Vec<char> = src.chars().collect();
    let mut out = chars.clone();
    let mut i = 0;
    while i < chars.len() {
        let next = chars.get(i + 1).copied();
        match chars[i] {
            '/' if next == Some('/') => {
                let start = i;
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
                blank(&mut out, start, i);
            }
            '/' if next == Some('*') => {
                let start = i;
                let mut depth = 1;
                i += 2;
                while i < chars.len() && depth > 0 {
                    match (chars[i], chars.get(i + 1)) {
                        ('/', Some('*')) => {
                            depth += 1;
                            i += 2;
                        }
                        ('*', Some('/')) => {
                            depth -= 1;
                            i += 2;
                        }
                        _ => i += 1,
                    }
                }
                blank(&mut out, start, i);
            }
            'r' if raw_string_end(&chars, i).is_some() => {
                let end = raw_string_end(&chars, i).unwrap_or(chars.len());
                blank(&mut out, i, end);
                i = end;
            }
            '"' => {
                let start = i;
                i += 1;
                while i < chars.len() && chars[i] != '"' {
                    i += if chars[i] == '\\' { 2 } else { 1 };
                }
                i = (i + 1).min(chars.len());
                blank(&mut out, start, i);
            }
            '\'' => match char_literal_len(&chars, i) {
                Some(len) => {
                    blank(&mut out, i + 1, i + len - 1);
                    i += len;
                }
                None => i += 1,
            },
            _ => i += 1,
        }
    }
    out.into_iter().collect()
}

/// Blanks `--` and nested `{- -}` comments and one-line strings in `.antt` source.
pub fn clean_antt(src: &str) -> String {
    let chars: Vec<char> = src.chars().collect();
    let mut out = chars.clone();
    let mut i = 0;
    while i < chars.len() {
        let next = chars.get(i + 1).copied();
        match chars[i] {
            '-' if next == Some('-') => {
                let start = i;
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
                blank(&mut out, start, i);
            }
            '{' if next == Some('-') => {
                let start = i;
                let mut depth = 1;
                i += 2;
                while i < chars.len() && depth > 0 {
                    match (chars[i], chars.get(i + 1)) {
                        ('{', Some('-')) => {
                            depth += 1;
                            i += 2;
                        }
                        ('-', Some('}')) => {
                            depth -= 1;
                            i += 2;
                        }
                        _ => i += 1,
                    }
                }
                blank(&mut out, start, i);
            }
            '"' => {
                let mut k = i + 1;
                while k < chars.len() && chars[k] != '"' && chars[k] != '\n' {
                    k += if chars[k] == '\\' { 2 } else { 1 };
                }
                if chars.get(k) == Some(&'"') {
                    blank(&mut out, i, k + 1);
                    i = k + 1;
                } else {
                    i += 1;
                }
            }
            '\'' => match char_literal_len(&chars, i) {
                Some(len) => {
                    blank(&mut out, i, i + len);
                    i += len;
                }
                None => i += 1,
            },
            _ => i += 1,
        }
    }
    out.into_iter().collect()
}

/// Blanks `#` comments and docstrings in Bazel files. With `strings`, it also
/// blanks what is inside quotes, so that text can't pass for a setting.
pub fn clean_bazel(src: &str, strings: bool) -> String {
    let chars: Vec<char> = src.chars().collect();
    let mut out = chars.clone();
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
                if triple || strings {
                    blank(&mut out, start + 1, i);
                }
                i += width;
            }
            _ => i += 1,
        }
    }
    out.into_iter().collect()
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

/// Reads a `{ … }` block at `i`. A clause body is AnTT, so `--` ends its line.
fn read_block(chars: &[char], i: usize) -> Option<(String, usize)> {
    if chars.get(i) != Some(&'{') {
        return None;
    }
    let mut depth = 0i32;
    let mut body = String::new();
    let mut j = i;
    while j < chars.len() {
        match chars[j] {
            '{' => {
                depth += 1;
                if depth > 1 {
                    body.push('{');
                }
            }
            '}' => {
                depth -= 1;
                if depth == 0 {
                    let norm = body.split_whitespace().collect::<Vec<_>>().join(" ");
                    return Some((norm, j + 1));
                }
                body.push('}');
            }
            '-' if chars.get(j + 1) == Some(&'-') => {
                while j < chars.len() && chars[j] != '\n' {
                    j += 1;
                }
                continue;
            }
            c => body.push(c),
        }
        j += 1;
    }
    None
}

/// The clause whose keyword starts at `i`, with the offset just past it.
fn clause_at(chars: &[char], i: usize) -> Option<(Clause, usize)> {
    let first = *chars.get(i)?;
    // Most places start no keyword, and this runs at each one.
    let is_start = first.is_ascii_lowercase() && (i == 0 || !is_ident_char(chars[i - 1]));
    if !is_start || !CLAUSE_KEYWORDS.iter().any(|k| k.starts_with(first)) {
        return None;
    }
    let word = word_at(chars, i)?;
    let keyword = CLAUSE_KEYWORDS.iter().copied().find(|k| spells(word, k))?;
    let mut j = i + word.len();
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

    pub fn has_mut_param(&self) -> bool {
        self.params.contains("&mut") || self.params.contains("&pin mut")
    }
}

/// The item's own text before `fn`: its modifiers and the attributes above it.
fn item_prefix(chars: &[char], fn_offset: usize) -> String {
    let mut start = fn_offset;
    let mut depth = 0i32;
    while start > 0 {
        match chars[start - 1] {
            ']' | ')' => depth += 1,
            '[' | '(' => depth -= 1,
            ';' | '{' | '}' if depth <= 0 => break,
            _ => {}
        }
        if depth < 0 {
            break;
        }
        start -= 1;
    }
    chars[start..fn_offset].iter().collect()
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

/// Every named `fn` in cleaned `.rt` text, with its header parsed.
pub fn parse_fns(chars: &[char]) -> Vec<FnDecl> {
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
}
