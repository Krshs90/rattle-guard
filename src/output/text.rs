//! Makes text from a scanned repository safe to print. File names, code and
//! names in messages all come from someone else.

use std::fmt::Write;

/// Whether a terminal or a page would act on this character, or show nothing for it.
pub fn acts(ch: char) -> bool {
    ch.is_control()
        || matches!(ch, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{200B}'..='\u{200F}'
            | '\u{FFFE}' | '\u{FFFF}' | '\u{2028}' | '\u{2029}' | '\u{2060}' | '\u{061C}' | '\u{FEFF}' | '\u{E0000}'..='\u{E007F}')
}

/// Shows control and text-direction characters instead of letting a terminal
/// act on them.
pub fn visible(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        if ch == '\t' {
            out.push(' ');
        } else if acts(ch) {
            let _ = write!(out, "\\u{{{:x}}}", ch as u32);
        } else {
            out.push(ch);
        }
    }
    out
}

/// Markdown in which nothing from `s` is markup, but `code` spans still are.
///
/// GitHub makes links and mentions after it has read `&#64;` as `@`, and only leaves out
/// what is in code. So what could start one goes into code by itself.
pub fn markdown(s: &str) -> String {
    let shown = visible(s);
    let mut out = String::with_capacity(shown.len() * 2);
    let mut in_code = false;
    let mut before = ' ';
    for (at, ch) in shown.char_indices() {
        let rest = &shown[at..];
        match ch {
            '`' => {
                out.push_str(if in_code { "</code>" } else { "<code>" });
                in_code = !in_code;
            }
            // `@name`, `#12`, `GH-12` and `a://b`.
            '@' | '#' if !in_code => {
                let _ = write!(out, "<code>&#{};</code>", ch as u32);
            }
            ':' if !in_code && rest.starts_with("://") => out.push_str("<code>&#58;</code>"),
            '-' if !in_code && matches!(before, 'h' | 'H') => out.push_str("<code>-</code>"),
            // `www.a.b`, which is a link in code too.
            '.' if matches!(before, 'w' | 'W') => out.push_str("&#46;"),
            c if c.is_ascii_punctuation() && !matches!(c, '.' | ',' | ';' | '\'' | '-' | '/') => {
                let _ = write!(out, "&#{};", c as u32);
            }
            c => out.push(c),
        }
        before = ch;
    }
    if in_code {
        out.push_str("</code>");
    }
    out
}

/// `s` as one Markdown code span.
pub fn markdown_code(s: &str) -> String {
    markdown(&format!("`{}`", s.replace('`', "'")))
}

/// The data of a GitHub workflow command.
pub fn workflow_data(s: &str) -> String {
    visible(s).replace('%', "%25")
}

/// A property of a GitHub workflow command.
pub fn workflow_property(s: &str) -> String {
    workflow_data(s).replace(':', "%3A").replace(',', "%2C")
}

/// A relative path as a URI reference.
pub fn uri_path(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'/' | b'.' | b'_' | b'-' | b'~') {
            out.push(b as char);
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

/// Breaks a sentence at its spaces, so that no line is over `width` characters
/// unless one word is. Each later line starts with `indent`.
pub fn wrap(text: &str, width: usize, indent: &str) -> String {
    let mut out = String::new();
    let mut used = 0;
    for word in text.split(' ') {
        let len = word.chars().count();
        if used > 0 && used + 1 + len > width {
            out.push('\n');
            out.push_str(indent);
            used = 0;
        } else if used > 0 {
            out.push(' ');
            used += 1;
        }
        out.push_str(word);
        used += len;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_at_spaces() {
        assert_eq!(wrap("aa bb cc", 5, "  "), "aa bb\n  cc");
        assert_eq!(wrap("≡≡ longword a", 5, ""), "≡≡\nlongword\na");
        assert_eq!(wrap("", 5, ""), "");
    }

    #[test]
    fn nothing_scanned_can_act() {
        assert_eq!(
            visible("a\x1b[2J\u{202E}b\r\n"),
            "a\\u{1b}[2J\\u{202e}b\\u{d}\\u{a}"
        );
        let md = markdown("x `a|b` <img src=x> [l](http://e) ` | end");
        for bad in ["|", "<img", "[l]", "(http:", "`"] {
            assert!(!md.contains(bad), "{md}");
        }
        assert!(md.contains("<code>a&#124;b</code>") && md.ends_with("</code>"));
        let md = markdown("a @b #1 GH-2 www.a.b http://c.d `@e www.f.g`");
        for bad in [
            " @", " &#64;", " #", " &#35;", "GH-", "www.", "p://", "p&#58;/",
        ] {
            assert!(!md.contains(bad), "{md}");
        }
        assert_eq!(markdown("a-b, c.d"), "a-b, c.d");
        assert_eq!(workflow_property("a,b:c%\n"), "a%2Cb%3Ac%25\\u{a}");
        assert_eq!(uri_path("a b/é#.rt"), "a%20b/%C3%A9%23.rt");
    }
}
