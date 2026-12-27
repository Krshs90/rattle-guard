//! What a crate's `specs/` define, so that a contract that cites a definition
//! can be read as if it were written out. `site/specs.js` has the same code.
//!
//! This doesn't resolve names as AnTT does. It takes only definitions of a
//! simple form, from files that leave the usual names and operators alone.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use crate::eval::{
    is_own_name, is_plain_name, parse_patterns, parse_words, words, Expr, Op, Pattern, Rules,
    Value, FUNCTIONS,
};
use crate::lexer::{clean_antt, clean_rt, find_clauses, find_word};
use crate::scanner::{file_is_total, in_parallel, trivial_definitions};

/// The largest claim to build from definitions, in operations and names.
const MAX_SIZE: usize = 400;

/// Where a chain of definitions stops. One can cite itself.
const MAX_DEPTH: usize = 24;

/// Modules whose operators and functions mean what `eval` takes them to mean.
const USUAL: [&str; 12] = [
    "Prim.Native.Nat",
    "RattleGenerated.Prelude",
    "RattleSpecs.ThisTarget",
    "native.Bool",
    "native.List",
    "native.Nat",
    "std.Bool",
    "std.List",
    "std.Logic",
    "std.Nat",
    "std.Option",
    "std.Path",
];

/// What can stand before the name of a definition.
const MODIFIERS: [&str; 4] = ["pub", "abbrev", "unfoldable", "opaque"];

/// About how much of a definition's text to keep, in characters.
const MAX_TEXT: usize = 400;

#[derive(Debug, Clone, Default)]
struct Definition {
    /// Each equation's patterns and body. `None` for one of another form.
    equations: Vec<Option<(Vec<Pattern>, Expr)>>,
    /// Whether its type is over ℕ, Bool and claims alone.
    is_simple: bool,
}

/// One file of `specs/`.
#[derive(Debug, Clone, Default)]
struct Module {
    definitions: HashMap<String, Definition>,
    /// Names from other files of these specs, as `name -> (module, name)`.
    imports: HashMap<String, (String, String)>,
    /// Each definition as it is written, with its first line, even in a file
    /// whose claims aren't read.
    texts: HashMap<String, Text>,
}

/// A definition as it is written, without what stands before its name.
#[derive(Debug, Clone, Default)]
struct Text {
    line: usize,
    /// Its equations, or before the first one, its type.
    text: String,
    is_equations: bool,
}

/// The definitions of one crate, by module: `` for `Lib`, or `Traits.Cmp`.
#[derive(Debug, Clone, Default)]
pub struct Specs {
    modules: HashMap<String, Module>,
    constants: HashMap<String, u128>,
    /// Definitions that are always true, and that others only take as a value.
    passed: Arc<HashSet<String>>,
    /// The definitions that are always true, and that a clause names.
    in_clauses: Arc<HashSet<String>>,
    /// Whether its root says `#![total]`, and `#![never_panics]`, for all of it.
    pub is_total: bool,
    pub never_panics: bool,
}

/// The folder of the crate that a file belongs to, such as `lib/json/`.
fn split_at<'a>(path: &'a str, folder: &str) -> Option<(&'a str, &'a str)> {
    let start = if path.starts_with(folder) {
        Some(0)
    } else {
        None
    };
    let inner = path.rfind(&format!("/{folder}")).map(|at| at + 1);
    let at = inner.or(start)?;
    Some((&path[..at], &path[at + folder.len()..]))
}

pub fn crate_of(path: &str) -> &str {
    if path.ends_with(".rt") {
        split_at(path, "src/").map_or("", |(home, _)| home)
    } else {
        split_at(path, "specs/").map_or("", |(home, _)| home)
    }
}

/// The definitions of each crate in these files, by the crate's folder.
pub fn read_all<'a>(files: impl Iterator<Item = (&'a str, &'a str)>) -> BTreeMap<String, Specs> {
    let files: Vec<(&str, &str)> = files.collect();
    let (passed, in_clauses) = trivial_uses(&files);
    let (passed, in_clauses) = (Arc::new(passed), Arc::new(in_clauses));
    let mut out: BTreeMap<String, Specs> = BTreeMap::new();
    let mut roots: BTreeMap<String, usize> = BTreeMap::new();
    let mut modules = Vec::new();
    for (path, raw) in files.iter().copied() {
        if let Some(name) = path.strip_suffix(".antt") {
            if let Some((home, module)) = split_at(name, "specs/") {
                let module = match module.replace('/', ".") {
                    name if name == "Lib" => String::new(),
                    name => name,
                };
                modules.push((home, module, raw));
            }
        } else if let Some((home, "lib.rt" | "main.rt")) = split_at(path, "src/") {
            let nth = roots.entry(home.to_string()).or_default();
            *nth += 1;
            let specs = out.entry(home.to_string()).or_default();
            specs.constants = read_constants(raw);
            // With two roots, a file could be part of either.
            let clean = clean_rt(raw);
            let is_total = file_is_total(&clean);
            let never_panics = is_total
                || clean
                    .lines()
                    .any(|l| l.trim().starts_with("#![never_panics]"));
            specs.is_total = is_total && (*nth == 1 || specs.is_total);
            specs.never_panics = never_panics && (*nth == 1 || specs.never_panics);
        }
    }
    let read = in_parallel(&modules, |(_, name, raw)| read_module(raw, name));
    for ((home, name, _), module) in modules.into_iter().zip(read) {
        let specs = out.entry(home.to_string()).or_default();
        specs.modules.insert(name, module);
    }
    // With both a `lib.rt` and a `main.rt`, `types` could be either's.
    for (home, count) in roots {
        if count > 1 {
            out.entry(home).or_default().constants.clear();
        }
    }
    for specs in out.values_mut() {
        specs.passed = Arc::clone(&passed);
        specs.in_clauses = Arc::clone(&in_clauses);
    }
    out
}

/// The definitions that are always true, that no clause cites, and that specs only
/// hand to another definition, as `default` in `Reads run default`. In a clause,
/// even one that is handed on can empty it, as in `Own anything io.log`. The second
/// has those that a clause names.
fn trivial_uses(files: &[(&str, &str)]) -> (HashSet<String>, HashSet<String>) {
    let is_spec = |path: &str| path.ends_with(".antt") && split_at(path, "specs/").is_some();
    let names: HashSet<String> = in_parallel(files, |(path, raw)| {
        let may_have = is_spec(path) && (raw.contains('⊤') || raw.contains("Unit"));
        if !may_have {
            return Vec::new();
        }
        trivial_definitions(&clean_antt(raw))
    })
    .into_iter()
    .flatten()
    .map(|(_, name)| name)
    .collect();
    if names.is_empty() {
        return (names, HashSet::new());
    }
    let found = in_parallel(files, |(path, raw)| {
        let (mut claimed, mut passed) = (Vec::new(), Vec::new());
        let is_code = path.ends_with(".rt");
        if (is_code || is_spec(path)) && names.iter().any(|n| raw.contains(n.as_str())) {
            for text in claim_texts(raw, is_code) {
                places(&text, &names, is_code, &mut claimed, &mut passed);
            }
        }
        (is_code, claimed, passed)
    });
    let mut in_clauses = HashSet::new();
    let (mut claimed, mut passed) = (HashSet::new(), HashSet::new());
    for (is_code, claims, uses) in found {
        if is_code {
            in_clauses.extend(claims.iter().cloned());
        }
        claimed.extend(claims);
        passed.extend(uses);
    }
    passed.retain(|name| !claimed.contains(name));
    (passed, in_clauses)
}

/// The clauses of a Rattle file, or the types and bodies of a spec's definitions.
fn claim_texts(raw: &str, is_code: bool) -> Vec<String> {
    if is_code {
        let chars: Vec<char> = clean_rt(raw).chars().collect();
        return find_clauses(&chars).into_iter().map(|c| c.body).collect();
    }
    let mut blocks: Vec<String> = Vec::new();
    for line in clean_antt(raw).lines() {
        match blocks.last_mut() {
            Some(block) if line.starts_with(char::is_whitespace) => {
                block.push(' ');
                block.push_str(line);
            }
            _ => blocks.push(line.to_string()),
        }
    }
    blocks
        .iter()
        .map(|block| {
            let start = [" : ", " = "].iter().filter_map(|s| block.find(s)).min();
            start.map_or(String::new(), |at| block[at + 3..].to_string())
        })
        .collect()
}

/// Sorts each use of these names into a claim or a value for another definition.
fn places(
    text: &str,
    names: &HashSet<String>,
    is_clause: bool,
    claimed: &mut Vec<String>,
    passed: &mut Vec<String>,
) {
    let mut spaced = String::with_capacity(text.len());
    for c in text.chars() {
        if "(){}[],;".contains(c) {
            spaced.extend([' ', c, ' ']);
        } else {
            spaced.push(c);
        }
    }
    let words: Vec<&str> = spaced.split_whitespace().collect();
    for (i, word) in words.iter().enumerate() {
        let name = word.rsplit(['.', '-']).next().unwrap_or(word);
        let Some(name) = names.get(*word).or_else(|| names.get(name)) else {
            continue;
        };
        let before = words[..i].iter().rev().find(|w| **w != "(");
        let is_claim = before.is_none_or(|w| {
            let marks = "×⊎→↔↦∧∨¬=:,;{[|";
            w.ends_with('.') || *w == "in" || w.chars().all(|c| marks.contains(c))
        });
        if is_clause || is_claim {
            claimed.push(name.clone());
        } else {
            passed.push(name.clone());
        }
    }
}

/// The whole numbers that a crate's root names, as in `const LIMIT: u8 = 10;`.
fn read_constants(raw: &str) -> HashMap<String, u128> {
    let clean = clean_rt(raw);
    let mut out: HashMap<String, Option<u128>> = HashMap::new();
    let mut depth = 0i32;
    for part in clean.split_inclusive([';', '{', '}']) {
        if let Some(at) = find_word(part, "const") {
            let words: Vec<&str> = part[at + 5..].split_whitespace().collect();
            let text = words.join(" ");
            if let Some((name, rest)) = text.split_once(':') {
                let value = rest.split_once('=').and_then(|(ty, value)| {
                    let is_number =
                        matches!(ty.trim(), "u8" | "u16" | "u32" | "u64" | "u128" | "usize");
                    let value = value.trim().strip_suffix(';')?.trim().replace('_', "");
                    let is_plain = !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit());
                    (depth == 0 && is_number && is_plain)
                        .then(|| value.parse().ok())
                        .flatten()
                });
                // A second one of that name, wherever it is, leaves it unclear.
                out.entry(name.trim().to_string())
                    .and_modify(|v| *v = None)
                    .or_insert(value);
            }
        }
        depth += match part.chars().last() {
            Some('{') => 1,
            Some('}') => -1,
            _ => 0,
        };
    }
    out.into_iter()
        .filter_map(|(name, value)| Some((name, value?)))
        .collect()
}

/// Names that a file may well use for something of its own. Then only what cites
/// them there is left alone.
const COMMON: [&str; 6] = ["Some", "length", "take", "drop", "none", "some"];

fn is_usual(name: &str) -> bool {
    let is_function = FUNCTIONS.iter().any(|(f, _)| *f == name);
    (is_function && !COMMON.contains(&name)) || name.contains('◌')
}

/// Reads one file, or gives an empty module if it might change what a usual name
/// or operator means.
fn read_module(raw: &str, module: &str) -> Module {
    let clean = clean_antt(raw);
    let mut blocks: Vec<Vec<String>> = Vec::new();
    let mut lines: Vec<(usize, String)> = Vec::new();
    for (i, line) in clean.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        if !line.starts_with(char::is_whitespace) || blocks.is_empty() {
            blocks.push(Vec::new());
            lines.push((i + 1, String::new()));
        }
        if let (Some(block), Some((_, text))) = (blocks.last_mut(), lines.last_mut()) {
            block.extend(words(line));
            for word in line.split_whitespace() {
                if text.ends_with('…') || (text.is_empty() && MODIFIERS.contains(&word)) {
                    continue;
                }
                text.push_str(if text.is_empty() { "" } else { " " });
                text.push_str(if text.chars().count() < MAX_TEXT {
                    word
                } else {
                    "…"
                });
            }
        }
    }
    let mut texts: HashMap<String, Text> = HashMap::new();
    for (line, text) in lines {
        let mut words = text.split(' ').filter(|w| !matches!(*w, "data" | "record"));
        let name = words.next().unwrap_or_default().to_string();
        let is_equation = words
            .take_while(|w| *w != ":" || text.contains("= "))
            .any(|w| w == "=");
        let known = texts.entry(name).or_default();
        if known.text.is_empty() || (is_equation && !known.is_equations) {
            *known = Text {
                line,
                text,
                is_equations: is_equation,
            };
        } else if is_equation && known.text.chars().count() < MAX_TEXT {
            known.text = format!("{}; {text}", known.text);
        } else if is_equation && !known.text.ends_with('…') {
            known.text.push_str("; …");
        }
    }
    Module {
        texts,
        ..read_blocks(blocks, module)
    }
}

fn read_blocks(blocks: Vec<Vec<String>>, module: &str) -> Module {
    let mut out = Module::default();
    for mut block in blocks {
        let start = block
            .iter()
            .position(|w| !MODIFIERS.contains(&w.as_str()))
            .unwrap_or(block.len());
        block.drain(..start);
        let Some(first) = block.first().cloned() else {
            continue;
        };
        match first.as_str() {
            "from" => {
                if !read_import(&block, module, &mut out) {
                    return Module::default();
                }
                continue;
            }
            "infix" | "infixl" | "infixr" | "open" | "module" | "instance" => {
                return Module::default()
            }
            "mod" | "use" | "data" | "record" | "axiom" | "deriving" => continue,
            // The rest of a file that starts a line like that can't be trusted.
            ":" | "=" => return Module::default(),
            name if is_usual(name) => return Module::default(),
            _ => {}
        }
        let mut depth = 0;
        let sign = block.iter().position(|w| {
            depth += match w.as_str() {
                "(" => 1,
                ")" => -1,
                _ => 0,
            };
            depth == 0 && matches!(w.as_str(), ":" | "=")
        });
        let definition = out.definitions.entry(first).or_default();
        match sign {
            Some(at) if block[at] == ":" => {
                definition.is_simple = is_simple_type(&block[1..at], &block[at + 1..]);
            }
            Some(at) => {
                let patterns = parse_patterns(&block[1..at]);
                let body = parse_words(block[at + 1..].to_vec());
                definition.equations.push(patterns.zip(body));
            }
            None => definition.equations.push(None),
        }
    }
    out
}

/// `from M use a, b`. False if it brings in another meaning for a usual name.
fn read_import(block: &[String], here: &str, out: &mut Module) -> bool {
    let (Some(from), Some("use")) = (block.get(1), block.get(2).map(String::as_str)) else {
        return false;
    };
    let list = block[3..].join(" ");
    let names: Vec<&str> = list
        .split(',')
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .collect();
    if USUAL.contains(&from.as_str()) {
        // Renamed, a usual name could stand for another.
        return !names.iter().any(|n| {
            n.split_once(" as ")
                .is_some_and(|(_, new)| is_usual(new.trim()))
        });
    }
    if names
        .iter()
        .any(|n| *n == "*" || n.split(' ').any(is_usual))
    {
        return false;
    }
    // `Rattle.json.specs.Text` is `Text` of these specs, if it is there. A short
    // name is a child of this file, and `find` sees if there is one.
    let module = match from.split_once(".specs") {
        Some((home, rest)) if home.starts_with("Rattle.") && home.matches('.').count() == 1 => {
            match rest.strip_prefix('.') {
                Some(rest) => Some(rest.to_string()),
                None => rest.is_empty().then(String::new),
            }
        }
        _ if here.is_empty() => Some(from.clone()),
        _ => Some(format!("{here}.{from}")),
    };
    if let Some(module) = module {
        for name in names {
            let (old, new) = name.split_once(" as ").unwrap_or((name, name));
            out.imports.insert(
                new.trim().to_string(),
                (module.clone(), old.trim().to_string()),
            );
        }
    }
    true
}

/// Whether a signature has only ℕ, Bool and claims, as `(x y : ℕ) → Bool → Type 0`.
fn is_simple_type(params: &[String], ty: &[String]) -> bool {
    let mut in_names = false;
    for word in params.iter().chain(ty) {
        match word.as_str() {
            "(" => in_names = true,
            ":" => in_names = false,
            ")" | "→" | "ℕ" | "Bool" | "Option" | "List" | "Type" | "0" => {
                if in_names {
                    // `(ℕ → ℕ) → ..`: a function as an argument.
                    return false;
                }
            }
            name if in_names && (is_plain_name(name) || name == "_") => {}
            _ => return false,
        }
    }
    true
}

/// The file of a module, in the folder of its crate.
fn file_of(module: &str) -> String {
    match module {
        "" => "specs/Lib.antt".to_string(),
        module => format!("specs/{}.antt", module.replace('.', "/")),
    }
}

impl Specs {
    /// Finds a name that is written in `module`, or in a contract if that is `None`.
    fn find(&self, name: &str, module: Option<&str>) -> Option<(&str, &Definition)> {
        let (mut home, mut name) = match module {
            None => {
                let path = name.strip_prefix("specs.")?;
                path.rsplit_once('.').unwrap_or(("", path))
            }
            Some(home) => (home, name),
        };
        for _ in 0..MAX_DEPTH {
            let (key, here) = self.modules.get_key_value(home)?;
            if let Some(found) = here.definitions.get(name) {
                return Some((key, found));
            }
            let (from, old) = here.imports.get(name)?;
            (home, name) = (from, old);
        }
        None
    }

    /// Whether a file of the specs gives a usual name a meaning of its own.
    fn has_own(&self, module: &str, name: &str) -> bool {
        self.modules
            .get(module)
            .is_some_and(|m| m.definitions.contains_key(name) || m.imports.contains_key(name))
    }

    /// The text of a definition that a contract cites, such as `specs.larger`,
    /// with its file in the crate and its line.
    pub fn text(&self, name: &str) -> Option<(String, usize, &str)> {
        let path = name.strip_prefix("specs.")?;
        let (mut home, mut name) = path.rsplit_once('.').unwrap_or(("", path));
        for _ in 0..MAX_DEPTH {
            let here = self.modules.get(home)?;
            if let Some(Text { line, text, .. }) = here.texts.get(name) {
                return Some((file_of(home), *line, text));
            }
            let (from, old) = here.imports.get(name)?;
            (home, name) = (from, old);
        }
        None
    }

    /// Whether a contract names this definition, which is always true.
    pub fn is_in_a_clause(&self, name: &str) -> bool {
        self.in_clauses.contains(name)
    }

    /// Whether a definition that is always true is only a value for others.
    pub fn is_only_passed(&self, name: &str) -> bool {
        self.passed.contains(name)
    }

    /// The value of a constant of the crate's root, such as `types.LIMIT`.
    pub fn constant(&self, name: &str) -> Option<u128> {
        self.constants.get(name.strip_prefix("types.")?).copied()
    }

    /// Writes out the definitions and constants that a claim cites. `None` if it
    /// cites one that isn't simple, or gets too long.
    pub fn expand(&self, expr: &Expr) -> Option<Expr> {
        let mut left = MAX_SIZE;
        self.write_out(expr, None, &HashMap::new(), &mut left, 0)
    }

    fn write_out(
        &self,
        expr: &Expr,
        module: Option<&str>,
        known: &HashMap<&str, Expr>,
        left: &mut usize,
        depth: usize,
    ) -> Option<Expr> {
        *left = left.checked_sub(1)?;
        let mut all = |list: &[Expr]| -> Option<Vec<Expr>> {
            list.iter()
                .map(|e| self.write_out(e, module, known, left, depth))
                .collect()
        };
        match expr {
            Expr::Is(value) => Some(Expr::Is(*value)),
            Expr::Call(name, _) if module.is_some_and(|m| self.has_own(m, name)) => None,
            Expr::Call(name, args) => Some(Expr::Call(name, all(args)?)),
            Expr::Bin(op, a, b) => {
                let mut both = all(&[(**a).clone(), (**b).clone()])?;
                let b = both.pop()?;
                Some(Expr::Bin(*op, Box::new(both.pop()?), Box::new(b)))
            }
            Expr::Elim(of, cases) => {
                let of = Box::new(self.write_out(of, module, known, left, depth)?);
                let mut out = Vec::new();
                for (pattern, body) in cases {
                    // What the case names hides what had that name. A value that
                    // is written out could then mean another thing.
                    let mut known = known.clone();
                    known.retain(|name, _| !pattern.binds(name));
                    if module.is_some() && known.values().any(|e| mentions(e, pattern)) {
                        return None;
                    }
                    let body = self.write_case(body, module, &known, pattern, left, depth)?;
                    out.push((pattern.clone(), body));
                }
                Some(Expr::Elim(of, out))
            }
            Expr::Cases(..) | Expr::Again(..) => None,
            Expr::Name(name) if known.contains_key(name.as_str()) => {
                let value = known[name.as_str()].clone();
                *left = left.checked_sub(value.size())?;
                Some(value)
            }
            // A contract's plain names are its parameters.
            Expr::Name(name) if module.is_none() => Some(Expr::Name(name.clone())),
            Expr::Name(_) | Expr::Own(..) => {
                let (name, args) = match expr {
                    Expr::Own(name, args) => (name, args.as_slice()),
                    Expr::Name(name) => (name, &[][..]),
                    _ => return None,
                };
                if known.contains_key(name.as_str()) || depth == MAX_DEPTH {
                    return None;
                }
                if let (None, Some(constant)) = (module, name.strip_prefix("types.")) {
                    let value = self.constants.get(constant)?;
                    return args.is_empty().then_some(Expr::Is(Value::Num(*value)));
                }
                if module.is_some() && name == "zero" && args.is_empty() {
                    return Some(Expr::Is(Value::Num(0)));
                }
                let args = all(args)?;
                let (home, definition) = self.find(name, module)?;
                if !definition.is_simple {
                    return None;
                }
                let names = |params: &[Pattern]| -> Option<Vec<String>> {
                    let name = |p: &Pattern| match p {
                        Pattern::Name(name) => Some(name.clone()),
                        Pattern::Any => Some("_".to_string()),
                        _ => None,
                    };
                    params.iter().map(name).collect()
                };
                let plain = match definition.equations.as_slice() {
                    [Some((params, body))] if params.len() == args.len() => {
                        names(params).map(|params| (params, body))
                    }
                    _ => None,
                };
                let Some((params, body)) = plain else {
                    let mut rules = Compiler {
                        specs: self,
                        places: HashMap::new(),
                        all: Vec::new(),
                    };
                    let at = rules.add(home, name, definition, args.len())?;
                    let all = rules.all.into_iter().collect::<Option<Vec<_>>>()?;
                    return Some(Expr::Cases(name.clone(), Arc::new(Rules { all }), at, args));
                };
                let known = params.iter().map(String::as_str).zip(args).collect();
                self.write_out(body, Some(home), &known, left, depth + 1)
            }
        }
    }

    /// The body of one case, where the names that its pattern gives stay names.
    fn write_case(
        &self,
        body: &Expr,
        module: Option<&str>,
        known: &HashMap<&str, Expr>,
        pattern: &Pattern,
        left: &mut usize,
        depth: usize,
    ) -> Option<Expr> {
        let mut names = Vec::new();
        bound_by(pattern, &mut names);
        let mut known = known.clone();
        for name in names {
            known.insert(name, Expr::Name(name.to_string()));
        }
        self.write_out(body, module, &known, left, depth)
    }

    /// The definition that makes a clause always true, such as `specs.IsSafe`
    /// where `IsSafe _ = ⊤`.
    pub fn always_true(&self, clause: &str) -> Option<String> {
        let expr = parse_words(words(clause))?;
        let mut because = None;
        (self.is_true(&expr, None, &mut because, 0)).then_some(())?;
        because
    }

    fn is_true(
        &self,
        expr: &Expr,
        module: Option<&str>,
        because: &mut Option<String>,
        depth: usize,
    ) -> bool {
        match expr {
            Expr::Is(value) => *value == Value::Prop(true),
            Expr::Bin(Op::And, a, b) => {
                self.is_true(a, module, because, depth) && self.is_true(b, module, because, depth)
            }
            Expr::Bin(Op::Or, a, b) => {
                self.is_true(a, module, because, depth) || self.is_true(b, module, because, depth)
            }
            Expr::Bin(Op::To, _, b) => self.is_true(b, module, because, depth),
            Expr::Name(name) if module.is_some() && name == "Unit" => true,
            Expr::Name(name) | Expr::Own(name, _) => {
                if depth == MAX_DEPTH {
                    return false;
                }
                let Some((home, definition)) = self.find(name, module) else {
                    return false;
                };
                let holds = !definition.equations.is_empty()
                    && definition.equations.iter().all(|equation| {
                        equation.as_ref().is_some_and(|(params, body)| {
                            // A parameter hides a definition of its name.
                            !matches!(body, Expr::Name(n) if params.iter().any(|p| p.binds(n)))
                                && self.is_true(body, Some(home), because, depth + 1)
                        })
                    });
                if holds && module.is_none() && because.is_none() {
                    *because = Some(name.clone());
                }
                holds
            }
            _ => false,
        }
    }
}

fn bound_by<'a>(pattern: &'a Pattern, out: &mut Vec<&'a str>) {
    match pattern {
        Pattern::Name(name) => out.push(name),
        Pattern::Suc(inner) | Pattern::Some(inner) => bound_by(inner, out),
        Pattern::Cons(first, rest) => {
            bound_by(first, out);
            bound_by(rest, out);
        }
        Pattern::Any | Pattern::Is(_) => {}
    }
}

/// Whether a claim uses a name that a pattern gives.
fn mentions(expr: &Expr, pattern: &Pattern) -> bool {
    match expr {
        Expr::Is(_) => false,
        Expr::Name(name) => pattern.binds(name),
        Expr::Own(_, args)
        | Expr::Call(_, args)
        | Expr::Cases(_, _, _, args)
        | Expr::Again(_, args) => args.iter().any(|a| mentions(a, pattern)),
        Expr::Bin(_, a, b) => mentions(a, pattern) || mentions(b, pattern),
        Expr::Elim(of, cases) => {
            mentions(of, pattern) || cases.iter().any(|(_, e)| mentions(e, pattern))
        }
    }
}

/// An equation's patterns, and what it says.
type Equation = (Vec<Pattern>, Expr);

/// The most definitions that one claim can need.
const MAX_RULES: usize = 32;

/// Collects the definitions that one with cases needs, so that they can call
/// each other.
struct Compiler<'a> {
    specs: &'a Specs,
    places: HashMap<(String, String), usize>,
    all: Vec<Option<Vec<Equation>>>,
}

impl Compiler<'_> {
    /// The place of a definition that takes this many arguments.
    fn add(&mut self, home: &str, name: &str, of: &Definition, arity: usize) -> Option<usize> {
        let is_whole = of
            .equations
            .iter()
            .all(|e| e.as_ref().is_some_and(|(p, _)| p.len() == arity));
        if !of.is_simple || of.equations.is_empty() || !is_whole {
            return None;
        }
        let name = name.rsplit('.').next().unwrap_or(name);
        let key = (home.to_string(), name.to_string());
        if let Some(at) = self.places.get(&key) {
            return Some(*at);
        }
        let at = self.all.len();
        if at == MAX_RULES {
            return None;
        }
        self.places.insert(key, at);
        self.all.push(None);
        let mut equations = Vec::new();
        for (patterns, body) in of.equations.iter().flatten() {
            let mut names = Vec::new();
            for pattern in patterns {
                bound_by(pattern, &mut names);
            }
            equations.push((patterns.clone(), self.body(body, home, &names)?));
        }
        self.all[at] = Some(equations);
        Some(at)
    }

    fn body(&mut self, expr: &Expr, home: &str, names: &[&str]) -> Option<Expr> {
        let specs = self.specs;
        let mut all = |list: &[Expr]| -> Option<Vec<Expr>> {
            list.iter().map(|e| self.body(e, home, names)).collect()
        };
        match expr {
            Expr::Is(value) => Some(Expr::Is(*value)),
            Expr::Call(name, _) if specs.has_own(home, name) => None,
            Expr::Call(name, args) => Some(Expr::Call(name, all(args)?)),
            Expr::Bin(op, a, b) => {
                let a = Box::new(self.body(a, home, names)?);
                Some(Expr::Bin(*op, a, Box::new(self.body(b, home, names)?)))
            }
            Expr::Elim(of, cases) => {
                let of = Box::new(self.body(of, home, names)?);
                let mut out = Vec::new();
                for (pattern, body) in cases {
                    let mut names = names.to_vec();
                    bound_by(pattern, &mut names);
                    out.push((pattern.clone(), self.body(body, home, &names)?));
                }
                Some(Expr::Elim(of, out))
            }
            Expr::Name(name) if names.contains(&name.as_str()) => Some(Expr::Name(name.clone())),
            Expr::Name(name) if name == "zero" => Some(Expr::Is(Value::Num(0))),
            Expr::Name(name) | Expr::Own(name, _) => {
                let args = match expr {
                    Expr::Own(_, args) => all(args)?,
                    _ => Vec::new(),
                };
                if names.contains(&name.as_str()) {
                    return None;
                }
                let (home, definition) = specs.find(name, Some(home))?;
                let at = self.add(home, name, definition, args.len())?;
                Some(Expr::Again(at, args))
            }
            Expr::Cases(..) | Expr::Again(..) => None,
        }
    }
}

/// Whether a clause cites one of the crate's own definitions or constants.
pub fn cites_own(expr: &Expr) -> bool {
    match expr {
        Expr::Own(name, _) => is_own_name(name),
        Expr::Call(_, args) => args.iter().any(cites_own),
        Expr::Bin(_, a, b) => cites_own(a) || cites_own(b),
        Expr::Elim(of, cases) => cites_own(of) || cases.iter().any(|(_, e)| cites_own(e)),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::{eval, parse};

    fn specs(files: &[(&str, &str)]) -> Specs {
        read_all(files.iter().copied())
            .remove("")
            .unwrap_or_default()
    }

    fn value(specs: &Specs, claim: &str) -> Option<Value> {
        eval(&specs.expand(&parse(claim)?)?, &[("x", Value::Num(3))])
    }

    const LIB: &str = "\
from Prim.Native.Nat use ℕ, ◌+◌, ◌<◌
pub from Rattle.json.specs.Text use twice as doubled
-- A comment.
abbrev pub larger : (x y : ℕ) → ℕ
larger x y =
    cond (ltb x y) y x
IsSmall : ℕ → Type 0
IsSmall n = n < LIMIT
LIMIT : ℕ
LIMIT = 10
loop : ℕ → ℕ
loop n = loop (n + 1)
of_list : List ℕ → ℕ
of_list xs = 1
two : ℕ → ℕ
two 0 = 1
two n = 2
grow : ℕ → ℕ
grow n = n + n + n + n
";

    #[test]
    fn writes_definitions_out() {
        let all = specs(&[
            ("specs/Lib.antt", LIB),
            ("specs/Text/Deep.antt", "one : ℕ\none = 1\n"),
            (
                "specs/Text.antt",
                "from Deep use one\ntwice : ℕ → ℕ\ntwice larger = larger * suc one\n",
            ),
            (
                "src/lib.rt",
                "pub const MOST: u8 = 2_00;\nmod a { const IN: u8 = 1; }",
            ),
        ]);
        for (claim, wanted) in [
            ("specs.larger x 7", 7),
            ("specs.larger (x + 1) 2 + types.MOST", 204),
            ("specs.doubled x", 6),
            ("specs.Text.twice x", 6),
            ("specs.LIMIT", 10),
        ] {
            assert_eq!(value(&all, claim), Some(Value::Num(wanted)), "{claim}");
        }
        assert_eq!(value(&all, "specs.two x"), Some(Value::Num(2)));
        assert_eq!(value(&all, "specs.of_list x"), Some(Value::Num(1)));
        assert_eq!(value(&all, "specs.IsSmall 9"), Some(Value::Prop(true)));
        for claim in [
            "specs.loop x",
            "specs.missing x",
            "specs.larger x",
            "types.IN",
            "larger x 7",
            "specs.grow (specs.grow (specs.grow (specs.grow (specs.grow x))))",
        ] {
            assert_eq!(value(&all, claim), None, "{claim}");
        }
    }

    #[test]
    fn leaves_files_alone_that_change_usual_names() {
        for line in [
            "infixl 6 ◌+◌",
            "min : ℕ → ℕ → ℕ",
            "from native.Rat use ◌+◌",
            "from Rattle.json.specs.Odd use *",
            "from std.Bool use true as min",
            "open thing",
        ] {
            let text = format!("{line}\nf : ℕ → ℕ\nf n = n + 1\n");
            assert_eq!(
                value(&specs(&[("specs/Lib.antt", &text)]), "specs.f x"),
                None,
                "{line}"
            );
        }
    }

    #[test]
    fn finds_claims_that_are_true_through_a_definition() {
        let all = specs(&[(
            "specs/Lib.antt",
            "IsOk : List ℕ → Type 0\nIsOk _ = ⊤\nIsFine : List ℕ → Type 0\nIsFine xs = IsOk xs × Unit\n\
             IsBig : ℕ → Type 0\nIsBig IsOk = IsOk\nTwo : ℕ → Type 0\nTwo 0 = ⊤\nTwo n = ⊥\n",
        )]);
        for (clause, name) in [
            ("specs.IsOk result", Some("specs.IsOk")),
            ("x ≡ 1 → specs.IsFine result.now", Some("specs.IsFine")),
            ("specs.IsOk result × result ≡ x", None),
            ("specs.IsBig result", None),
            ("specs.Two result", None),
            ("⊤", None),
        ] {
            assert_eq!(all.always_true(clause).as_deref(), name, "{clause}");
        }
    }
}
