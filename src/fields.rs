//! The fields of a `&mut` that a contract is silent about. `ensures {
//! cart.new.count ≡ 0 }` says nothing of `cart.new.owner`, so a function that
//! meets it can change the owner too.

use std::collections::HashMap;

use crate::lexer::{find_word, is_ident_char, FnDecl};
use crate::scanner::split_top_level_commas;

/// What each struct of a file holds, and which `impl` a place is in.
#[derive(Default)]
pub struct Fields {
    structs: HashMap<String, Vec<String>>,
    impls: Vec<(usize, usize, String)>,
}

pub fn close(chars: &[char], open: usize) -> Option<usize> {
    let mut depth = 0i32;
    for (i, c) in chars.iter().enumerate().skip(open) {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

/// Where the first word of each line is, after its `pub`.
pub fn heads(chars: &[char]) -> Vec<usize> {
    // This runs on each line of each file, so it copies none of them.
    let blanks = |mut at: usize| {
        while chars
            .get(at)
            .is_some_and(|c| *c != '\n' && c.is_whitespace())
        {
            at += 1;
        }
        at
    };
    let mut out = Vec::new();
    let mut from = 0;
    loop {
        let mut at = blanks(from);
        let end = chars[at..].iter().position(|c| *c == '\n').map(|n| at + n);
        if chars[at..].starts_with(&['p', 'u', 'b']) {
            at = blanks(at + 3);
            if chars.get(at) == Some(&'(') {
                let line = &chars[at..end.unwrap_or(chars.len())];
                let close = line.iter().position(|c| *c == ')');
                at = blanks(close.map_or(at + 1, |n| at + n + 1));
            }
        }
        if chars.get(at).is_some_and(|c| *c != '\n') {
            out.push(at);
        }
        let Some(end) = end else { return out };
        from = end + 1;
    }
}

/// Where the keyword starts a line, after its `pub`, with the offset behind it.
pub fn starts(chars: &[char], heads: &[usize], word: &str) -> Vec<usize> {
    let word: Vec<char> = word.chars().collect();
    heads
        .iter()
        .filter(|at| chars[**at..].starts_with(&word))
        .map(|at| at + word.len())
        .filter(|end| !chars.get(*end).is_some_and(|c| is_ident_char(*c)))
        .collect()
}

pub fn first_name(text: &str) -> String {
    text.trim_start()
        .chars()
        .take_while(|c| is_ident_char(*c))
        .collect()
}

/// `impl<T: Copy> Trait for Name<T> where ..` is about `Name`.
pub fn subject(header: &str) -> String {
    let mut text = header.trim_start();
    if text.starts_with('<') {
        let mut depth = 0i32;
        let end = text.char_indices().find(|(_, c)| {
            depth += i32::from(*c == '<') - i32::from(*c == '>');
            depth == 0
        });
        text = end.map_or("", |(i, _)| &text[i + 1..]);
    }
    let text = find_word(text, "for").map_or(text, |at| &text[at + 3..]);
    first_name(text)
}

impl Fields {
    pub fn read(chars: &[char]) -> Fields {
        let mut out = Fields::default();
        let heads = heads(chars);
        for at in starts(chars, &heads, "struct") {
            let Some(len) = chars[at..]
                .iter()
                .position(|c| matches!(c, '{' | ';' | '('))
            else {
                continue;
            };
            let open = at + len;
            let Some(end) = (chars[open] == '{').then(|| close(chars, open)).flatten() else {
                continue;
            };
            let name = first_name(&chars[at..open].iter().collect::<String>());
            let body: String = chars[open + 1..end].iter().collect();
            let fields = split_top_level_commas(&body)
                .into_iter()
                .filter_map(|field| {
                    // After the attributes, `pub(crate) name: Type`.
                    let field = field.rsplit(']').next().unwrap_or(field);
                    let (before, _) = field.split_once(':')?;
                    let mut words = before.split_whitespace().rev();
                    let name = words.next()?;
                    // Nothing runs with a ghost.
                    let is_ghost = words.any(|w| w == "ghost");
                    (!is_ghost && name.chars().all(is_ident_char)).then(|| name.to_string())
                })
                .collect();
            out.structs.insert(name, fields);
        }
        for at in starts(chars, &heads, "impl") {
            let Some(len) = chars[at..].iter().position(|c| matches!(c, '{' | ';')) else {
                continue;
            };
            let Some(end) = close(chars, at + len) else {
                continue;
            };
            let name = subject(&chars[at..at + len].iter().collect::<String>());
            out.impls.push((at, end, name));
        }
        out
    }

    fn type_of(&self, decl: &FnDecl, param: &str) -> Option<String> {
        if param == "self" {
            let within = self
                .impls
                .iter()
                .filter(|(a, b, _)| *a < decl.offset && decl.offset < *b);
            return within
                .max_by_key(|(a, ..)| *a)
                .map(|(_, _, name)| name.clone());
        }
        split_top_level_commas(&decl.params)
            .into_iter()
            .find_map(|p| {
                let (name, ty) = p.split_once(':')?;
                let name = name.trim().trim_start_matches("mut ").trim();
                let at = find_word(ty, "mut")?;
                (name == param).then(|| first_name(&ty[at + 3..]))
            })
    }

    /// The fields of `param.new` that no clause names, if the clauses name others
    /// and never the whole.
    pub fn open(&self, decl: &FnDecl, param: &str) -> Vec<String> {
        let Some(fields) = self.type_of(decl, param).and_then(|t| self.structs.get(&t)) else {
            return Vec::new();
        };
        let mut named: Vec<String> = Vec::new();
        for clause in decl.bodies("ensures") {
            let body = &clause.body;
            let mut from = 0;
            while let Some(at) = find_word(&body[from..], param) {
                let start = from + at;
                from = start + param.len();
                if body[..start].ends_with('.') || body[from..].starts_with(".old") {
                    continue;
                }
                // `x`, `x.new` or `x.new` in a predicate stand for all of it.
                let Some(rest) = body[from..].strip_prefix(".new.") else {
                    return Vec::new();
                };
                named.push(first_name(rest));
            }
        }
        if !named.iter().any(|n| fields.contains(n)) {
            return Vec::new();
        }
        fields
            .iter()
            .filter(|f| !named.contains(f))
            .cloned()
            .collect()
    }
}
