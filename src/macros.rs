//! Code that a macro of the same file writes. A contract in `macro_rules!` has
//! names like `$limit` in it, and says nothing until the macro is used. This puts
//! what each use writes in its place, on the same lines, so that everything else
//! reads it as if someone had typed it. `site/macros.js` has the same code.
//!
//! A macro that this can't follow is left as it is.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use crate::lexer::is_ident_char;

/// The most tokens that the macros of one file may write.
const MOST: usize = 200_000;
/// How deep a macro may use another one.
const DEEPEST: u32 = 8;
/// How deep `$( .. )` may nest in one, and how much work the uses in one file may be.
const NESTED: u32 = 32;
const WORK: usize = 5_000_000;
/// A macro that writes no contract is of no use here.
const CLAUSES: [&str; 6] = [
    "ensures",
    "requires",
    "spec",
    "always",
    "limited_to",
    "total",
];

#[derive(Debug, Clone)]
struct Token {
    text: Rc<str>,
    /// Whether there was a space or a comment before it.
    gap: bool,
    line: usize,
    /// Its place in the file, in characters.
    start: usize,
    end: usize,
}

impl Token {
    fn is(&self, text: &str) -> bool {
        &*self.text == text
    }

    fn starts_name(&self) -> bool {
        let first = self.text.chars().next();
        first.is_some_and(|c| is_ident_char(c) && !c.is_ascii_digit())
    }

    fn is_literal(&self) -> bool {
        let mut chars = self.text.chars();
        let first = chars.next().unwrap_or(' ');
        first.is_ascii_digit()
            || first == '"'
            || self.is("true")
            || self.is("false")
            || (first == '\'' && self.text.len() > 1 && self.text.ends_with('\''))
            || (matches!(first, 'r' | 'b' | 'c') && self.text.ends_with(['"', '#', '\'']))
    }
}

/// The end of a string or character that starts here, or nothing.
fn end_of_text(chars: &[char], at: usize) -> Option<usize> {
    let mut i = at;
    while matches!(chars.get(i), Some('b' | 'r' | 'c')) && i < at + 2 {
        i += 1;
    }
    let is_raw = chars[at..i].contains(&'r');
    let hashes = if is_raw {
        chars[i..].iter().take_while(|c| **c == '#').count()
    } else {
        0
    };
    match chars.get(i + hashes) {
        Some('"') => {
            i += hashes + 1;
            while i < chars.len() {
                if !is_raw && chars[i] == '\\' {
                    i += 2;
                    continue;
                }
                if chars[i] == '"'
                    && chars[i + 1..]
                        .iter()
                        .take(hashes)
                        .filter(|c| **c == '#')
                        .count()
                        == hashes
                {
                    return Some(i + 1 + hashes);
                }
                i += 1;
            }
            None
        }
        Some('\'') if hashes == 0 && !is_raw => {
            if chars.get(i + 1) == Some(&'\\') {
                let rest = chars.get(i + 3..)?;
                return Some(i + 4 + rest.iter().take(12).position(|c| *c == '\'')?);
            }
            (chars.get(i + 2) == Some(&'\'')).then_some(i + 3)
        }
        _ => None,
    }
}

fn tokens(chars: &[char]) -> Vec<Token> {
    let mut out: Vec<Token> = Vec::new();
    let (mut i, mut line, mut gap) = (0, 1, false);
    let mut push = |start: usize, end: usize, line: usize, gap: bool, text: Option<&str>| {
        let own: String = chars[start..end].iter().collect();
        out.push(Token {
            text: text.map_or_else(|| own.into(), Rc::from),
            gap,
            line,
            start,
            end,
        });
    };
    let next_is = |i: usize, c: char| chars.get(i + 1) == Some(&c);
    while i < chars.len() {
        let c = chars[i];
        let start = i;
        let to_line_end = |i: usize| {
            chars[i..]
                .iter()
                .position(|c| *c == '\n')
                .map_or(chars.len(), |n| i + n)
        };
        if c.is_whitespace() {
            line += usize::from(c == '\n');
            i += 1;
            gap = true;
            continue;
        }
        // `--` starts a comment in a clause, and is nothing in code.
        let is_note =
            c == '-' && next_is(i, '-') && chars.get(i + 2).is_none_or(|c| c.is_whitespace());
        if is_note || (c == '/' && next_is(i, '/')) {
            i = to_line_end(i);
            let is_doc = chars.get(start + 2) == Some(&'/') && chars.get(start + 3) != Some(&'/');
            if is_doc && !is_note {
                // What a macro sees of it.
                for text in ["#", "[", "doc", "=", "\"\"", "]"] {
                    push(start, i, line, gap, Some(text));
                }
            }
            gap = true;
            continue;
        }
        if c == '/' && next_is(i, '*') {
            let mut depth = 0;
            while i < chars.len() {
                if chars[i] == '/' && next_is(i, '*') {
                    depth += 1;
                    i += 2;
                } else if chars[i] == '*' && next_is(i, '/') {
                    depth -= 1;
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    line += usize::from(chars[i] == '\n');
                    i += 1;
                }
            }
            gap = true;
            continue;
        }
        let end = end_of_text(chars, i).unwrap_or_else(|| {
            let is_life = c == '\'' && chars.get(i + 1).is_some_and(|c| is_ident_char(*c));
            if is_ident_char(c) || is_life {
                let rest = chars[i + 1..].iter();
                i + 1 + rest.take_while(|c| is_ident_char(**c)).count()
            } else {
                i + 1
            }
        });
        push(start, end, line, gap, None);
        line += chars[start..end].iter().filter(|c| **c == '\n').count();
        i = end;
        gap = false;
    }
    out
}

fn closing(open: &str) -> Option<&'static str> {
    match open {
        "(" => Some(")"),
        "[" => Some("]"),
        "{" => Some("}"),
        _ => None,
    }
}

/// Whether each bracket has its pair. Without that, nobody knows where a macro ends.
fn is_balanced(all: &[Token]) -> bool {
    let mut open = Vec::new();
    for t in all {
        if let Some(close) = closing(&t.text) {
            open.push(close);
        } else if matches!(&*t.text, ")" | "]" | "}") && open.pop() != Some(&*t.text) {
            return false;
        }
    }
    open.is_empty()
}

/// The place behind the group that starts here, or behind the one token.
fn past(all: &[Token], at: usize) -> Option<usize> {
    let mut open = Vec::new();
    for (i, t) in all.iter().enumerate().skip(at) {
        if let Some(close) = closing(&t.text) {
            open.push(close);
        } else if matches!(&*t.text, ")" | "]" | "}") && open.pop() != Some(&*t.text) {
            return None;
        }
        if open.is_empty() {
            return Some(i + 1);
        }
    }
    None
}

/// A piece of a macro's pattern or of what it writes.
#[derive(Debug)]
enum Piece {
    Token(Token),
    /// `$name:kind`, or `$name` in what it writes.
    Name(String, String, Token),
    /// `$( .. ) , *`
    Many(Vec<Piece>, Option<Token>, char),
}

fn pieces(all: &[Token], is_pattern: bool, depth: u32) -> Option<Vec<Piece>> {
    if depth > NESTED {
        return None;
    }
    let mut out = Vec::new();
    let mut i = 0;
    while i < all.len() {
        let t = &all[i];
        let next = all.get(i + 1);
        if !t.is("$") || next.is_none() {
            out.push(Piece::Token(t.clone()));
            i += 1;
            continue;
        }
        let next = next?;
        if next.is("(") {
            let end = past(all, i + 1)?;
            let inner = pieces(&all[i + 2..end - 1], is_pattern, depth + 1)?;
            let is_count = |t: &Token| matches!(&*t.text, "*" | "+" | "?");
            let after = all.get(end)?;
            let (sep, count) = if is_count(after) {
                (None, after)
            } else {
                (
                    Some(after.clone()),
                    all.get(end + 1).filter(|t| is_count(t))?,
                )
            };
            out.push(Piece::Many(inner, sep.clone(), count.text.chars().next()?));
            i = end + 1 + usize::from(sep.is_some());
        } else if next.is("crate") || !next.starts_name() {
            out.push(Piece::Token(Token {
                gap: t.gap,
                ..next.clone()
            }));
            i += 2;
        } else {
            let mut kind = String::new();
            let name = next.text.to_string();
            i += 2;
            if is_pattern {
                if !all.get(i)?.is(":") {
                    return None;
                }
                kind = all.get(i + 1)?.text.to_string();
                i += 2;
            }
            out.push(Piece::Name(name, kind, t.clone()));
        }
    }
    Some(out)
}

#[derive(Debug, Clone)]
enum Bound {
    One(Rc<[Token]>),
    Many(Vec<BTreeMap<String, Bound>>),
}
type Bounds = BTreeMap<String, Bound>;

/// Where a type or an expression at this place ends.
fn end_of(all: &[Token], at: usize, kind: &str) -> Option<usize> {
    let (mut i, mut angles) = (at, 0i32);
    while let Some(t) = all.get(i) {
        let before = i.checked_sub(1).filter(|b| *b >= at).map(|b| &*all[b].text);
        let is_next = |text: &str| all.get(i + 1).is_some_and(|n| n.is(text) && !n.gap);
        let is_start = matches!(
            before,
            None | Some("&" | "*" | "mut" | "dyn" | "impl" | ">")
        );
        let ends = match &*t.text {
            ")" | "]" | "}" => true,
            "," | ";" => angles <= 0,
            "=" if is_next(">") => true,
            _ if kind == "expr" => false,
            "=" | "|" | "{" => angles <= 0,
            "as" | "where" | "if" | "in" => true,
            "[" => angles <= 0 && !is_start && kind != "pat",
            ":" => !is_next(":") && before != Some(":"),
            "<" => {
                angles += 1;
                false
            }
            ">" if before != Some("-") => {
                angles -= 1;
                angles < 0
            }
            _ => false,
        };
        if ends {
            break;
        }
        i = past(all, i)?;
    }
    (i > at).then_some(i)
}

/// The place behind what fits `$x:kind` here.
fn fragment(all: &[Token], at: usize, kind: &str) -> Option<usize> {
    let t = all.get(at);
    match kind {
        "vis" => {
            if !t.is_some_and(|t| t.is("pub")) {
                return Some(at);
            }
            match all.get(at + 1) {
                Some(n) if n.is("(") => past(all, at + 1),
                _ => Some(at + 1),
            }
        }
        "ident" => (t?.starts_name() && !t?.is("_") && !t?.is_literal()).then_some(at + 1),
        "lifetime" => (t?.text.starts_with('\'') && !t?.is_literal()).then_some(at + 1),
        "literal" => {
            let at = at + usize::from(t?.is("-"));
            all.get(at)?.is_literal().then_some(at + 1)
        }
        "tt" => past(all, at),
        "block" => t?.is("{").then(|| past(all, at))?,
        "meta" => {
            let mut i = at;
            while all
                .get(i)
                .is_some_and(|t| !matches!(&*t.text, "," | ")" | "]" | "}"))
            {
                i = past(all, i)?;
            }
            (i > at).then_some(i)
        }
        "ty" | "path" | "expr" | "pat" | "pat_param" => {
            end_of(all, at, if kind == "pat_param" { "pat" } else { kind })
        }
        _ => None,
    }
}

/// Fits the pieces from `at` on, and gives the place behind them.
fn fits(
    pieces: &[Piece],
    all: &[Token],
    mut at: usize,
    found: &mut Bounds,
    work: &mut usize,
) -> Option<usize> {
    for (n, piece) in pieces.iter().enumerate() {
        *work = work.checked_sub(1)?;
        match piece {
            Piece::Token(t) => {
                if !all.get(at)?.is(&t.text) {
                    return None;
                }
                at += 1;
            }
            Piece::Name(name, kind, _) => {
                let end = fragment(all, at, kind)?;
                *work = work.checked_sub(end - at)?;
                found.insert(name.clone(), Bound::One(all[at..end].into()));
                at = end;
            }
            Piece::Many(inner, sep, count) => {
                let mut rounds = Vec::new();
                // What comes next can look like one more round.
                let is_next = |at: usize| match pieces.get(n + 1) {
                    Some(Piece::Token(t)) => all.get(at).is_some_and(|a| a.is(&t.text)),
                    _ => false,
                };
                loop {
                    *work = work.checked_sub(1)?;
                    let mut from = at;
                    if let (Some(sep), false) = (sep, rounds.is_empty()) {
                        if !all.get(from).is_some_and(|t| t.is(&sep.text)) {
                            break;
                        }
                        from += 1;
                    }
                    let mut round = Bounds::new();
                    let end = if from >= all.len()
                        || (rounds.is_empty() && is_next(from) && !starts_with_token(inner))
                    {
                        None
                    } else {
                        fits(inner, all, from, &mut round, work)
                    };
                    match end.filter(|end| *end > at) {
                        Some(end) => at = end,
                        None => break,
                    }
                    rounds.push(round);
                    if *count == '?' {
                        break;
                    }
                }
                if *count == '+' && rounds.is_empty() {
                    return None;
                }
                for name in names(inner) {
                    let of = |round: &Bounds| {
                        round
                            .get(&name)
                            .map(|b| Bounds::from([(name.clone(), b.clone())]))
                    };
                    let all: Option<Vec<Bounds>> = rounds.iter().map(of).collect();
                    found.insert(name, Bound::Many(all?));
                }
            }
        }
    }
    Some(at)
}

fn starts_with_token(pieces: &[Piece]) -> bool {
    matches!(pieces.first(), Some(Piece::Token(_)))
}

fn names(pieces: &[Piece]) -> Vec<String> {
    let mut out = Vec::new();
    for piece in pieces {
        match piece {
            Piece::Name(name, ..) => out.push(name.clone()),
            Piece::Many(inner, ..) => out.extend(names(inner)),
            Piece::Token(_) => {}
        }
    }
    out
}

fn first_line(bound: &Bound) -> Option<usize> {
    match bound {
        Bound::One(all) => all.first().map(|t| t.line),
        Bound::Many(rounds) => rounds
            .iter()
            .flat_map(BTreeMap::values)
            .filter_map(first_line)
            .min(),
    }
}

/// Writes the pieces out. `line` is where the use of the macro is, or this round of it.
fn write(pieces: &[Piece], bounds: &Bounds, line: usize, out: &mut Vec<Token>) -> Option<()> {
    for piece in pieces {
        if out.len() > MOST {
            return None;
        }
        match piece {
            Piece::Token(t) => out.push(Token { line, ..t.clone() }),
            Piece::Name(name, _, at) => match bounds.get(name) {
                Some(Bound::One(all)) => {
                    for (i, t) in all.iter().enumerate() {
                        let gap = if i == 0 { at.gap } else { t.gap };
                        out.push(Token {
                            gap,
                            line,
                            ..t.clone()
                        });
                    }
                }
                Some(Bound::Many(_)) => return None,
                // `$x` of a macro that this one writes.
                None => return None,
            },
            Piece::Many(inner, sep, _) => {
                let used: Vec<String> = names(inner);
                let mut rounds: Option<usize> = None;
                for name in &used {
                    if let Some(Bound::Many(all)) = bounds.get(name) {
                        if rounds.is_some_and(|n| n != all.len()) {
                            return None;
                        }
                        rounds = Some(all.len());
                    }
                }
                // Of the others, only one that doesn't repeat can be in here.
                let others = bounds.iter().filter(|(_, b)| matches!(b, Bound::One(_)));
                let others: Bounds = others.map(|(n, b)| (n.clone(), b.clone())).collect();
                for i in 0..rounds? {
                    let mut own = others.clone();
                    for name in &used {
                        if let Some(Bound::Many(all)) = bounds.get(name) {
                            own.insert(name.clone(), all[i].get(name)?.clone());
                        }
                    }
                    let here = used
                        .iter()
                        .filter(|n| matches!(bounds.get(*n), Some(Bound::Many(_))))
                        .filter_map(|n| first_line(&own[n]))
                        .min();
                    if let (Some(sep), true) = (sep, i > 0) {
                        out.push(Token {
                            line,
                            ..sep.clone()
                        });
                    }
                    write(inner, &own, here.unwrap_or(line).max(line), out)?;
                }
            }
        }
    }
    Some(())
}

struct Macro {
    rules: Vec<(Vec<Piece>, Vec<Piece>)>,
    /// Whether it writes a function with a contract.
    is_wanted: bool,
}

impl Macro {
    /// From the tokens between its outer braces.
    fn read(all: &[Token]) -> Option<Macro> {
        let mut rules = Vec::new();
        let mut i = 0;
        while i < all.len() {
            let end = past(all, i).filter(|end| *end > i + 1)?;
            if !all.get(end)?.is("=") || !all.get(end + 1)?.is(">") {
                return None;
            }
            let last = past(all, end + 2).filter(|last| *last > end + 3)?;
            rules.push((
                pieces(&all[i + 1..end - 1], true, 0)?,
                pieces(&all[end + 3..last - 1], false, 0)?,
            ));
            i = last + usize::from(all.get(last).is_some_and(|t| t.is(";")));
        }
        let has = |word: &str| all.iter().any(|t| t.is(word));
        Some(Macro {
            rules,
            is_wanted: has("fn") && CLAUSES.iter().any(|c| has(c)),
        })
    }
}

/// What is left for the macros of one file: tokens to write, and steps to take.
struct Room {
    left: usize,
    work: usize,
}

type Macros = BTreeMap<String, Rc<Macro>>;

/// Whether a use of a macro starts here: its name, and the place behind it.
fn used(all: &[Token], at: usize) -> Option<(&str, usize)> {
    let is_use = all.get(at + 1)?.is("!") && closing(&all.get(at + 2)?.text).is_some();
    let is_part = at > 0 && (all[at - 1].is("$") || all[at - 1].is(":"));
    if !is_use || is_part {
        return None;
    }
    Some((&all[at].text, past(all, at + 2)?))
}

/// What one use writes, with what the macros in there write.
fn expand_use(
    all: &[Token],
    at: usize,
    end: usize,
    macros: &Macros,
    depth: u32,
    room: &mut Room,
) -> Option<Vec<Token>> {
    let of = macros.get(&*all[at].text)?;
    let given = &all[at + 3..end - 1];
    let mut out = Vec::new();
    of.rules
        .iter()
        .find_map(|(pattern, body)| {
            let mut found = Bounds::new();
            (fits(pattern, given, 0, &mut found, &mut room.work)? == given.len())
                .then_some((body, found))
        })
        .and_then(|(body, found)| write(body, &found, all[at].line, &mut out))?;
    room.left = room.left.checked_sub(out.len())?;
    let mut done = Vec::new();
    let mut i = 0;
    while i < out.len() {
        let inner =
            used(&out, i).filter(|(name, _)| macros.get(*name).is_some_and(|m| m.is_wanted));
        if let Some((_, end)) = inner {
            if depth == DEEPEST {
                return None;
            }
            done.extend(expand_use(&out, i, end, macros, depth + 1, room)?);
            i = end + usize::from(out.get(end).is_some_and(|t| t.is(";")));
        } else {
            done.push(out[i].clone());
            i += 1;
        }
    }
    Some(done)
}

/// The code of a file, with what its macros write.
pub fn text(raw: &str) -> Cow<'_, str> {
    // Each check of a file asks for it.
    thread_local!(static LAST: RefCell<(String, Option<String>)> = RefCell::default());
    if !raw.contains("macro_rules!") {
        return Cow::Borrowed(raw);
    }
    LAST.with_borrow_mut(|last| {
        if last.0 != raw {
            *last = (raw.to_string(), expanded(raw));
        }
        last.1.clone().map_or(Cow::Borrowed(raw), Cow::Owned)
    })
}

/// The file with what its macros write in place of each use, on as many lines as
/// before, or nothing if there is no such macro.
pub fn expanded(raw: &str) -> Option<String> {
    if !raw.contains("macro_rules!") || !CLAUSES.iter().any(|c| raw.contains(c)) {
        return None;
    }
    let chars: Vec<char> = raw.chars().collect();
    let all = tokens(&chars);
    if !is_balanced(&all) {
        return None;
    }
    let mut macros = Macros::new();
    // Each definition that writes contracts: its tokens, and whether each use worked.
    let mut homes: BTreeMap<String, (usize, usize, bool, bool)> = BTreeMap::new();
    let mut edits: Vec<(usize, usize, String)> = Vec::new();
    let mut room = Room {
        left: MOST,
        work: WORK,
    };
    let mut i = 0;
    while i < all.len() {
        let is_def = all[i].is("macro_rules")
            && all.get(i + 1).is_some_and(|t| t.is("!"))
            && all.get(i + 3).is_some_and(|t| closing(&t.text).is_some());
        if is_def {
            let end = past(&all, i + 3)?;
            let name = all[i + 2].text.to_string();
            match Macro::read(&all[i + 4..end - 1]) {
                Some(mut read) => {
                    // Or it uses one that does.
                    let inner = &all[i + 4..end - 1];
                    read.is_wanted |= inner.windows(2).any(|t| {
                        t[1].is("!") && macros.get(&*t[0].text).is_some_and(|m| m.is_wanted)
                    });
                    if read.is_wanted {
                        homes.insert(name.clone(), (i + 4, end - 1, false, true));
                    }
                    macros.insert(name, Rc::new(read));
                }
                None => {
                    macros.remove(&name);
                }
            }
            i = end;
            continue;
        }
        let known =
            used(&all, i).filter(|(name, _)| macros.get(*name).is_some_and(|m| m.is_wanted));
        let Some((name, end)) = known else {
            i += 1;
            continue;
        };
        let written = expand_use(&all, i, end, &macros, 0, &mut room);
        if let Some(home) = homes.get_mut(name) {
            home.2 = true;
            home.3 &= written.is_some();
        }
        if let Some(written) = written {
            let first = all[i].line;
            let last = all[end - 1].line + all[end - 1].text.matches('\n').count();
            let mut text = String::new();
            let mut line = first;
            for t in written {
                while line < t.line.min(last) {
                    text.push('\n');
                    line += 1;
                }
                if t.gap {
                    text.push(' ');
                }
                text.push_str(&t.text.replace('\n', " "));
            }
            // The `;` or the brace behind it can be on the same line.
            text.push(' ');
            text.push_str(&"\n".repeat(last - line));
            let stop = all
                .get(end)
                .filter(|t| t.is(";"))
                .map_or(all[end - 1].end, |t| t.end);
            let more = chars[all[end - 1].end..stop].iter().filter(|c| **c == '\n');
            text.push_str(&"\n".repeat(more.count()));
            edits.push((all[i].start, stop, text));
        }
        i = end;
    }
    if edits.is_empty() {
        return None;
    }
    // Its own text would count a second time.
    for (from, to, is_used, is_whole) in homes.into_values() {
        if is_used && is_whole && from < to {
            let (start, end) = (all[from].start, all[to].start);
            let blank = chars[start..end].iter();
            let blank = blank.map(|c| if *c == '\n' { '\n' } else { ' ' });
            edits.push((start, end, blank.collect()));
        }
    }
    edits.sort_by_key(|e| e.0);
    let mut out = String::with_capacity(raw.len());
    let mut from = 0;
    for (start, end, text) in edits {
        out.extend(&chars[from..start]);
        out.push_str(&text);
        from = end;
    }
    out.extend(&chars[from..]);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::expanded;

    fn plain(raw: &str) -> String {
        let out = expanded(raw).unwrap_or_else(|| "nothing".into());
        assert!(
            out == "nothing" || out.lines().count() == raw.lines().count(),
            "{out}"
        );
        out.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn writes_what_a_macro_writes() {
        for (raw, wants) in [
            (
                "macro_rules! cap {\n    ($($name:ident: $limit:literal;)*) => {$(\n        pub fn $name(x: u8) -> u8\n            ensures { result ≤ $limit }\n        { 0 }\n    )*};\n}\ncap! {\n    ten: 10;\n    // the most\n    all: 255;\n}\n",
                "macro_rules! cap { } pub fn ten(x: u8) -> u8 ensures { result ≤ 10 } { 0 } pub fn all(x: u8) -> u8 ensures { result ≤ 255 } { 0 }",
            ),
            (
                "macro_rules! m { ($v:vis $n:ident, $t:ty, $e:expr) => { $v fn $n(x: &$t) -> $t ensures { result ≤ $e } { x } } }\nm!(pub(crate) a, Vec<[u8; 4]>, 2 + 2);\nm!(b, &'a mut [u8], f(1, 2))\n",
                "macro_rules! m { } pub(crate) fn a(x: &Vec<[u8; 4]>) -> Vec<[u8; 4]> ensures { result ≤ 2 + 2 } { x } fn b(x: &&'a mut [u8]) -> &'a mut [u8] ensures { result ≤ f(1, 2) } { x }",
            ),
            (
                "macro_rules! m { ($(#[$d:meta])* $n:ident $(, $t:ident)?) => { $(#[$d])* fn $n(x: u8 $(, y: $t)?) ensures { ⊤ } {} } }\nm!(/// it\n#[total] a, u8);\nm!(b);",
                "macro_rules! m { } #[doc=\"\"] #[total] fn a(x: u8, y: u8) ensures { ⊤ } {} fn b(x: u8) ensures { ⊤ } {}",
            ),
            // One that uses another, and one with a rule for each case.
            (
                "macro_rules! one { (a) => { fn a() ensures { ⊤ } {} }; ($n:ident) => { fn $n() ensures { 1 ≡ 1 } {} } }\nmacro_rules! two { ($($n:ident),+ $(,)?) => { $(one!($n);)+ mod m { fn z() ensures { ⊥ } {} } } }\ntwo![a, b,];",
                "macro_rules! one { (a) => { fn a() ensures { ⊤ } {} }; ($n:ident) => { fn $n() ensures { 1 ≡ 1 } {} } } macro_rules! two { } fn a() ensures { ⊤ } {} fn b() ensures { 1 ≡ 1 } {} mod m { fn z() ensures { ⊥ } {} }",
            ),
        ] {
            assert_eq!(plain(raw), wants);
        }
    }

    #[test]
    fn leaves_alone_what_it_cannot_follow() {
        for raw in [
            "fn a() ensures { ⊤ } {}",
            "macro_rules! m { ($x:item) => { fn a() ensures { ⊤ } {} } }\nm!(struct A;);",
            "macro_rules! m { ($x:ident) => { fn $x() ensures { ⊤ } {} } }\nm!(1);",
            "macro_rules! m { ($x:ident) => { fn $x() {} } }\nm!(a);",
            "macro_rules! m { ($x:ident) => { fn $y() ensures { ⊤ } {} } }\nm!(a);",
            "macro_rules! m { ($x:ident) => { fn $x() ensures { ⊤ } {} }\nm!(a);",
            "macro_rules! m { () => { fn a() ensures { ⊤ } {} m!(); } }\nm!();",
            "macro_rules! m { ($($x:tt)*) => { fn a() ensures { ⊤ } {} m!($($x)* $($x)*); } }\nm!(a b c);",
        ] {
            assert_eq!(expanded(raw), None, "{raw}");
        }
    }

    #[test]
    fn puts_each_function_on_the_line_of_its_entry() {
        let raw = "macro_rules! m { ($($n:ident;)*) => { impl A { $( fn $n() ensures { ⊤ } {} )* } } }\nm! {\n    a;\n    b;\n}\nfn c() {}\n";
        let out = expanded(raw).unwrap();
        for (line, name) in [(3, "fn a"), (4, "fn b"), (6, "fn c")] {
            assert!(out.lines().nth(line - 1).unwrap().contains(name), "{out}");
        }
    }
}
