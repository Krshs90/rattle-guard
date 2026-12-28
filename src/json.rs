//! Reads JSON, for the messages of the MCP server and the language server.

use crate::output::json::escape_json;

#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    /// A number as it is written, since an id has to come back unchanged.
    Number(String),
    String(String),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

/// Deeper nesting is refused. The parser recurses.
const MAX_DEPTH: usize = 64;

impl Json {
    pub fn parse(text: &str) -> Option<Json> {
        let mut parser = Parser {
            text: text.as_bytes(),
            at: 0,
        };
        let value = parser.value(0)?;
        parser.space();
        (parser.at == text.len()).then_some(value)
    }

    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(items) => items.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    /// The same value as text again.
    pub fn render(&self) -> String {
        let quoted = |s: &str| format!("\"{}\"", escape_json(s));
        match self {
            Json::Null => "null".to_string(),
            Json::Bool(b) => b.to_string(),
            Json::Number(n) => n.clone(),
            Json::String(s) => quoted(s),
            Json::Array(all) => {
                let all: Vec<String> = all.iter().map(Json::render).collect();
                format!("[{}]", all.join(","))
            }
            Json::Object(all) => {
                let all: Vec<String> = all
                    .iter()
                    .map(|(k, v)| format!("{}:{}", quoted(k), v.render()))
                    .collect();
                format!("{{{}}}", all.join(","))
            }
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::String(s) => Some(s),
            _ => None,
        }
    }
}

struct Parser<'a> {
    text: &'a [u8],
    at: usize,
}

impl Parser<'_> {
    fn space(&mut self) {
        while matches!(self.text.get(self.at), Some(b' ' | b'\t' | b'\r' | b'\n')) {
            self.at += 1;
        }
    }

    fn eat(&mut self, what: &str) -> Option<()> {
        let found = self.text[self.at..].starts_with(what.as_bytes());
        self.at += what.len();
        found.then_some(())
    }

    fn value(&mut self, depth: usize) -> Option<Json> {
        if depth > MAX_DEPTH {
            return None;
        }
        self.space();
        Some(match self.text.get(self.at)? {
            b'n' => self.eat("null").map(|()| Json::Null)?,
            b't' => self.eat("true").map(|()| Json::Bool(true))?,
            b'f' => self.eat("false").map(|()| Json::Bool(false))?,
            b'"' => Json::String(self.string()?),
            b'[' => {
                let mut items = Vec::new();
                self.list(b']', |p| {
                    items.push(p.value(depth + 1)?);
                    Some(())
                })?;
                Json::Array(items)
            }
            b'{' => {
                let mut seen = std::collections::HashSet::new();
                let mut items: Vec<(String, Json)> = Vec::new();
                self.list(b'}', |p| {
                    p.space();
                    let key = p.string()?;
                    p.space();
                    p.eat(":")?;
                    let value = p.value(depth + 1)?;
                    // Two readers could disagree on which of two equal keys counts.
                    if !seen.insert(key.clone()) {
                        return None;
                    }
                    items.push((key, value));
                    Some(())
                })?;
                Json::Object(items)
            }
            _ => self.number()?,
        })
    }

    fn list(&mut self, close: u8, mut item: impl FnMut(&mut Self) -> Option<()>) -> Option<()> {
        self.at += 1;
        self.space();
        if self.text.get(self.at) == Some(&close) {
            self.at += 1;
            return Some(());
        }
        loop {
            item(self)?;
            self.space();
            let next = *self.text.get(self.at)?;
            self.at += 1;
            match next {
                b',' => {}
                c if c == close => return Some(()),
                _ => return None,
            }
        }
    }

    fn number(&mut self) -> Option<Json> {
        let start = self.at;
        while matches!(
            self.text.get(self.at),
            Some(b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E')
        ) {
            self.at += 1;
        }
        let text = std::str::from_utf8(&self.text[start..self.at]).ok()?;
        let digits = text.strip_prefix('-').unwrap_or(text);
        let starts_well = digits.starts_with(|c: char| c.is_ascii_digit())
            && !(digits.len() > 1
                && digits.starts_with('0')
                && !digits[1..].starts_with(['.', 'e', 'E']));
        let is_valid = starts_well
            && !text.ends_with('.')
            && !text.contains(".e")
            && !text.contains(".E")
            && text.len() <= 64
            && text.parse::<f64>().is_ok();
        is_valid.then(|| Json::Number(text.to_string()))
    }

    fn string(&mut self) -> Option<String> {
        self.eat("\"")?;
        let mut out = String::new();
        loop {
            let start = self.at;
            while !matches!(self.text.get(self.at)?, b'"' | b'\\' | 0..=0x1f) {
                self.at += 1;
            }
            // The whole text is UTF-8, and this stops only at ASCII.
            out.push_str(std::str::from_utf8(&self.text[start..self.at]).ok()?);
            let stop = self.text[self.at];
            self.at += 1;
            match stop {
                b'"' => return Some(out),
                b'\\' => out.push(self.escape()?),
                _ => return None,
            }
        }
    }

    fn escape(&mut self) -> Option<char> {
        let c = *self.text.get(self.at)?;
        self.at += 1;
        Some(match c {
            b'"' | b'\\' | b'/' => char::from(c),
            b'b' => '\u{8}',
            b'f' => '\u{c}',
            b'n' => '\n',
            b'r' => '\r',
            b't' => '\t',
            b'u' => {
                let high = self.hex4()?;
                if !(0xD800..0xDC00).contains(&high) {
                    return Some(char::from_u32(high).unwrap_or(char::REPLACEMENT_CHARACTER));
                }
                let after = self.at;
                if self.eat("\\u").is_some() {
                    let low = self.hex4()?;
                    if (0xDC00..0xE000).contains(&low) {
                        return char::from_u32(0x10000 + ((high - 0xD800) << 10) + (low - 0xDC00));
                    }
                }
                self.at = after;
                char::REPLACEMENT_CHARACTER
            }
            _ => return None,
        })
    }

    fn hex4(&mut self) -> Option<u32> {
        let digits = self.text.get(self.at..self.at + 4)?;
        self.at += 4;
        digits
            .iter()
            .try_fold(0, |n, b| Some(n * 16 + char::from(*b).to_digit(16)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_every_kind_of_value() {
        let text = r#" {"a": [1, -2.5e3, true, null, "x\n\u00e9\ud83d\ude00\ud800 é"], "b": {}} "#;
        let json = Json::parse(text).unwrap();
        let Some(Json::Array(items)) = json.get("a") else {
            panic!("{json:?}")
        };
        assert_eq!(items[0], Json::Number("1".into()));
        assert_eq!(items[1], Json::Number("-2.5e3".into()));
        assert_eq!(items[4].as_str(), Some("x\né😀\u{FFFD} é"));
        assert_eq!(json.get("b"), Some(&Json::Object(Vec::new())));
    }

    #[test]
    fn refuses_what_is_not_json() {
        for text in [
            "",
            "{",
            "[1,]",
            "{\"a\":1,}",
            "{\"a\" 1}",
            "01",
            "1.",
            "+1",
            "--1",
            "1e",
            "nul",
            "\"\\x\"",
            "\"a\nb\"",
            "\"\\u12\"",
            "1 2",
            "{\"a\":1,\"a\":2}",
            "'a'",
            "NaN",
            ".5",
            "tru",
            "\"\\u",
        ] {
            assert_eq!(Json::parse(text), None, "{text}");
        }
        assert_eq!(Json::parse(&"[".repeat(100_000)), None);
        assert!(Json::parse(&format!("{}{}", "[".repeat(60), "]".repeat(60))).is_some());
    }
}
