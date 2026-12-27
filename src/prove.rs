//! `rattle-guard prove`: turns contracts into claims about every input, and has
//! AnTT prove them. `passes` tries small inputs, so it can only show an answer
//! that is wrong. This can show that there is none.

use std::collections::BTreeSet;
use std::env;
use std::fmt::Write;
use std::fs;
use std::io;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::eval::{Expr, Op, Value};
use crate::lexer::{clean_rt, LineIndex};
use crate::output::json::escape_json;
use crate::output::text::{visible, wrap};
use crate::passes::{self, Contract, Pair, Type, Verdict};
use crate::scanner::{plain, ScanOptions};
use crate::specs::Specs;

/// What AnTT may spend on one proof, and on one file of them.
const STEPS: &str = "5000000";
const PER_FILE: usize = 150;
const MOST_TIME: Duration = Duration::from_secs(300);

/// Every name and operator that a claim can have, and nothing from the project.
const HEADER: &str = "\
from Prim.Native.Nat use bit_and, bit_or, bit_xor, max, min, suc, ℕ, ◌%◌, ◌*◌, ◌+◌, ◌-◌, ◌/◌, ◌<◌, ◌^◌, ◌≤◌
from native.Bool use eqb, leb, ltb
from std.Bool use Bool, cond, false, not, true, ◌&&◌, ◌||◌
from std.Logic use Empty, ◌↔◌, ◌≢◌, ◌⊎◌
from std.Path use ◌≡◌

abbrev ⊥ : Type 0
⊥ = Empty
abbrev ⊤ : Type 0
⊤ = 0 ≤ 0
";

fn sign(op: Op) -> &'static str {
    match op {
        Op::To => "→",
        Op::Iff => "↔",
        Op::Or => "⊎",
        Op::And => "×",
        Op::Same => "≡",
        Op::Differs => "≢",
        Op::BoolOr => "||",
        Op::BoolAnd => "&&",
        Op::Le => "≤",
        Op::Lt => "<",
        Op::Add => "+",
        Op::Sub => "-",
        Op::Mul => "*",
        Op::Div => "/",
        Op::Rem => "%",
        Op::Pow => "^",
        Op::Append => "++",
        Op::Cons => "∷",
    }
}

/// Writes a claim with every bracket, and with names of its own. `None` if it
/// has a name that isn't one of `names`, so nothing from a contract's text is
/// ever copied into the file that AnTT reads.
fn write(expr: &Expr, names: &[(&str, String)]) -> Option<String> {
    Some(match expr {
        Expr::Is(Value::Num(n)) => n.to_string(),
        Expr::Is(Value::Bool(b)) => b.to_string(),
        Expr::Is(Value::Prop(true)) => "⊤".to_string(),
        Expr::Is(Value::Prop(false)) => "⊥".to_string(),
        Expr::Name(name) => names.iter().find(|(n, _)| n == name)?.1.clone(),
        // These need types and definitions that the file doesn't have.
        Expr::Is(_) | Expr::Own(..) | Expr::Elim(..) | Expr::Cases(..) | Expr::Again(..) => {
            return None
        }
        Expr::Call("Some" | "length" | "take" | "drop", _) => return None,
        Expr::Bin(Op::Append | Op::Cons, ..) => return None,
        Expr::Call("¬", args) => format!("({} → ⊥)", write(args.first()?, names)?),
        Expr::Call(name, args) => {
            let mut out = format!("({name}");
            for arg in args {
                let _ = write!(out, " {}", write(arg, names)?);
            }
            out + ")"
        }
        Expr::Bin(op, a, b) => format!("({} {} {})", write(a, names)?, sign(*op), write(b, names)?),
    })
}

/// A contract as claims about parameters `p0`, `p1`.. and a result.
struct Claims {
    /// `(p0 : ℕ) → `, for each parameter.
    params: String,
    /// `p0 ≤ 255 → `, for each number.
    bounds: String,
    requires: String,
}

fn kind(ty: Type) -> &'static str {
    match ty {
        Type::Bool => "Bool",
        _ => "ℕ",
    }
}

fn bound(name: &str, ty: Type) -> String {
    ty.most()
        .map_or(String::new(), |most| format!("{name} ≤ {most} → "))
}

fn names<'a>(contract: &'a Contract, result: &str) -> Vec<(&'a str, String)> {
    let mut out: Vec<(&str, String)> = Vec::new();
    // The last of two parameters with one name is the one in scope.
    for (i, (name, _)) in contract.params.iter().enumerate().rev() {
        out.push((name, format!("p{i}")));
    }
    out.push(("result", result.to_string()));
    out
}

fn all(clauses: &[Expr], names: &[(&str, String)]) -> Option<String> {
    let clauses = clauses
        .iter()
        .map(|c| write(c, names))
        .collect::<Option<Vec<_>>>()?;
    // `A × (B × C)`, and a claim that holds if there is none.
    let mut clauses = clauses.into_iter().rev();
    let last = clauses.next().unwrap_or_else(|| "⊤".to_string());
    Some(clauses.fold(last, |rest, c| format!("({c} × {rest})")))
}

fn claims(c: &Contract) -> Option<Claims> {
    let mut types = c.params.iter().map(|(_, t)| *t).chain([c.result]);
    if types.any(|t| !t.is_plain()) {
        return None;
    }
    let mut out = Claims {
        params: String::new(),
        bounds: String::new(),
        requires: format!("{} → ", all(&c.requires, &names(c, "r"))?),
    };
    for (i, (_, ty)) in c.params.iter().enumerate() {
        let _ = write!(out.params, "(p{i} : {}) → ", kind(*ty));
        out.bounds += &bound(&format!("p{i}"), *ty);
    }
    Some(out)
}

/// The claim that an answer meets a contract for every input, if both can be
/// written for AnTT.
pub fn meets(contract: &Contract, answer: &Expr) -> Option<String> {
    let c = claims(contract)?;
    let value = write(answer, &names(contract, "r"))?;
    let ensures = all(&contract.ensures, &names(contract, &value))?;
    Some(format!("{}{}{}{ensures}", c.params, c.bounds, c.requires))
}

/// What a proof would say about one contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Question {
    /// `requires` accepts no call.
    NoCall,
    /// No answer fits, so the function can't return.
    NoAnswer,
    /// Every answer of its type fits.
    AnyAnswer,
    /// No two answers fit the same call.
    OneAnswer,
    /// Every call that the old contract accepts, the new one does too.
    KeepsCalls,
    /// Every answer that the new contract allows, the old one did too.
    KeepsAnswers,
    /// And the other way around, so the two say the same.
    AddsNothing,
}

fn questions(pair: &Pair, is_diff: bool) -> Vec<(Question, String)> {
    let mut out = Vec::new();
    let mut ask = |question, claim: Option<String>| {
        if let Some(claim) = claim {
            out.push((question, claim));
        }
    };
    let Some((now, c)) = pair.now.as_ref().and_then(|n| Some((n, claims(n)?))) else {
        return out;
    };
    let (r, ty) = (kind(now.result), now.result);
    let ensures = |contract: &Contract, name: &str| all(&contract.ensures, &names(contract, name));
    let Claims {
        params,
        bounds,
        requires,
    } = &c;
    let one = format!("(r : {r}) → ");
    let (r_bound, s_bound) = (bound("r", ty), bound("s", ty));

    if !is_diff {
        // An example settles some of these, so that AnTT needn't.
        use Verdict::{Always, Nothing, One, Several};
        let verdict = &pair.verdict;
        let mut ask = |question, claim| {
            let is_open = match question {
                Question::NoCall => !matches!(
                    verdict,
                    One { .. } | Several { .. } | Always { .. } | Nothing { .. }
                ),
                Question::NoAnswer => {
                    !matches!(verdict, One { .. } | Several { .. } | Always { .. })
                }
                Question::AnyAnswer => !matches!(verdict, One { .. } | Nothing { .. }),
                _ => !matches!(verdict, Several { .. } | Always { .. }),
            };
            if is_open {
                ask(question, claim);
            }
        };
        ask(
            Question::NoCall,
            Some(format!("{params}{bounds}{requires}⊥")),
        );
        ask(
            Question::NoAnswer,
            ensures(now, "r").map(|e| format!("{params}{one}{bounds}{r_bound}{requires}{e} → ⊥")),
        );
        ask(
            Question::AnyAnswer,
            ensures(now, "r").map(|e| format!("{params}{one}{bounds}{r_bound}{requires}{e}")),
        );
        ask(
            Question::OneAnswer,
            ensures(now, "r").zip(ensures(now, "s")).map(|(e, f)| {
                format!("{params}{one}(s : {r}) → {bounds}{r_bound}{s_bound}{requires}{e} → {f} → r ≡ s")
            }),
        );
        return out;
    }

    let Some(before) = pair.before.as_ref().filter(|b| b.has_types_of(now)) else {
        return out;
    };
    let Some(old) = claims(before) else {
        return out;
    };
    let accepts = all(&now.requires, &names(now, "r"));
    ask(
        Question::KeepsCalls,
        accepts.map(|a| format!("{params}{bounds}{}{a}", old.requires)),
    );
    let both = ensures(now, "r").zip(ensures(before, "r"));
    let start = format!("{params}{one}{bounds}{r_bound}{}", old.requires);
    ask(
        Question::KeepsAnswers,
        both.as_ref()
            .map(|(new, old)| format!("{start}{new} → {old}")),
    );
    ask(
        Question::AddsNothing,
        both.as_ref()
            .map(|(new, old)| format!("{start}{old} → {new}")),
    );
    out
}

/// What AnTT proved of a contract, for a scan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Said {
    /// Every answer meets a clause. `is_new` if that is worth a finding of its
    /// own: every clause is like that, and other code can see the function.
    AnyAnswer {
        is_new: bool,
    },
    NoCall,
    NoAnswer,
}

#[derive(Debug, Clone)]
pub struct Fact {
    pub file: String,
    pub name: String,
    /// The lines of what it is about: a clause, or all of a kind.
    pub lines: RangeInclusive<usize>,
    pub said: Said,
}

/// Has AnTT prove what is wrong with the contracts of a scan. It is only asked
/// what small inputs don't settle already, so most contracts cost nothing. With
/// `new_only`, contracts that say the same as at the base are left out.
pub fn facts(target: &Path, opts: &ScanOptions, prover: &Prover) -> Result<Vec<Fact>, String> {
    let context = passes::context(target, opts).map_err(|e| visible(&e.to_string()))?;
    let none = Specs::default();
    let mut asked: Vec<(usize, Said, Option<usize>)> = Vec::new();
    let mut texts = Vec::new();
    let mut about = Vec::new();
    for (rel, raw) in context.files.iter().filter(|(rel, _)| rel.ends_with(".rt")) {
        if opts.only_files.as_ref().is_some_and(|f| !f.contains(rel)) {
            continue;
        }
        let of = |all, text: &str| {
            passes::every_function(text, passes::specs_of(all, rel).unwrap_or(&none))
        };
        let old = match context.old_files.get(rel) {
            Some(old) if opts.new_only => of(&context.old_specs, old),
            _ => Vec::new(),
        };
        let lines = LineIndex::new(
            &clean_rt(&crate::macros::text(raw))
                .chars()
                .collect::<Vec<_>>(),
        );
        for f in of(&context.specs, raw) {
            let Some(c) = &f.contract else { continue };
            let is_old = old.iter().filter_map(|o| o.contract.as_ref());
            if is_old.filter(|o| o.name == c.name).any(|o| o.says_as(c)) {
                continue;
            }
            let Some(start) = claims(c) else { continue };
            let Claims {
                params,
                bounds,
                requires,
            } = &start;
            let places = |keyword: &str| -> Vec<usize> {
                let of_kind = f.decl.clauses.iter();
                of_kind
                    .filter(|c| c.keyword == keyword && !c.io)
                    .map(|c| lines.locate(c.offset).0)
                    .collect()
            };
            let (asks, says) = (places("requires"), places("ensures"));
            let at = about.len();
            let mut ask = |said, nth, claim: Option<String>| {
                if let Some(claim) = claim {
                    asked.push((at, said, nth));
                    texts.push(claim);
                }
            };
            if !asks.is_empty() && c.inputs(&c.constants()).is_empty() {
                let claim = format!("{params}{bounds}{requires}⊥");
                ask(Said::NoCall, None, Some(claim));
            }
            let head = format!(
                "{params}(r : {}) → {bounds}{}{requires}",
                kind(c.result),
                bound("r", c.result)
            );
            let holds =
                |of: &Contract| all(&of.ensures, &names(of, "r")).map(|e| format!("{head}{e}"));
            let verdict = passes::judge(c);
            if matches!(verdict, Verdict::Nothing { .. } | Verdict::Unknown) {
                ask(Said::NoAnswer, None, holds(c).map(|e| format!("{e} → ⊥")));
            }
            for nth in 0..c.ensures.len() {
                let one = c.with_only(nth);
                let is_open = match passes::judge(&one) {
                    Verdict::Several { strength, .. } => strength == 0,
                    Verdict::Unknown => true,
                    _ => false,
                };
                if is_open {
                    ask(Said::AnyAnswer { is_new: false }, Some(nth), holds(&one));
                }
            }
            about.push((
                rel.clone(),
                f.decl.name.clone(),
                f.decl.is_shared(),
                asks,
                says,
            ));
        }
    }
    let mut proved: Vec<Vec<(Said, Option<usize>)>> = vec![Vec::new(); about.len()];
    for i in prover.prove_all(&texts)? {
        let (at, said, nth) = asked[i];
        proved[at].push((said, nth));
    }
    let mut out = Vec::new();
    for ((file, name, is_shared, asks, says), found) in about.into_iter().zip(proved) {
        let mut add = |lines: RangeInclusive<usize>, said| {
            out.push(Fact {
                file: file.clone(),
                name: name.clone(),
                lines,
                said,
            });
        };
        let span = |of: &[usize]| of[0]..=of[of.len() - 1];
        // From a `requires` that nobody meets, everything follows.
        if found.iter().any(|(said, _)| *said == Said::NoCall) {
            add(span(&asks), Said::NoCall);
            continue;
        }
        if found.iter().any(|(said, _)| *said == Said::NoAnswer) {
            add(span(&says), Said::NoAnswer);
            continue;
        }
        let open: Vec<usize> = found.iter().filter_map(|(_, nth)| *nth).collect();
        if open.len() == says.len() {
            add(span(&says), Said::AnyAnswer { is_new: is_shared });
        } else {
            for nth in open {
                add(says[nth]..=says[nth], Said::AnyAnswer { is_new: false });
            }
        }
    }
    Ok(out)
}

/// A folder that is removed with all that is in it.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> io::Result<Self> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        let stamp = now.map_or(0, |d| d.as_nanos());
        let dir = env::temp_dir().join(format!("rattle-guard-{}-{stamp}", std::process::id()));
        // Fails if it is there, so nobody else can have prepared it.
        fs::create_dir(&dir)?;
        Ok(Scratch(dir))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// AnTT, and the folder with its standard library.
pub struct Prover {
    antt: PathBuf,
    lib: PathBuf,
}

const NO_ANTT: &str = "this needs AnTT, which comes with Rattle. Build it with `cargo build --release` in the `antt` \
folder of https://github.com/anthropics/rattle, then pass --antt PATH or set ANTT";

impl Prover {
    /// `--antt`, then `$ANTT`, then `antt` on the PATH.
    pub fn find(given: Option<&str>) -> Result<Self, String> {
        let set = |name: &str| {
            env::var_os(name)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        };
        let antt = match given.map(PathBuf::from).or_else(|| set("ANTT")) {
            Some(path) => path,
            None => {
                let name = format!("antt{}", env::consts::EXE_SUFFIX);
                let path = env::var_os("PATH").unwrap_or_default();
                env::split_paths(&path)
                    // An empty or relative entry could name the scanned project.
                    .filter(|dir| dir.is_absolute())
                    .map(|dir| dir.join(&name))
                    .find(|file| file.is_file())
                    .ok_or(NO_ANTT)?
            }
        };
        let antt = fs::canonicalize(&antt)
            .ok()
            .filter(|p| p.is_file())
            .ok_or_else(|| format!("no AnTT at {}", visible(&antt.display().to_string())))?;
        let is_lib =
            |dir: &Path| dir.join("src/Logic.antt").is_file() && dir.join("native").is_dir();
        let lib = match set("ANTT_LIB") {
            Some(dir) => fs::canonicalize(dir).ok().filter(|d| is_lib(d)),
            None => antt
                .ancestors()
                .skip(1)
                .flat_map(|dir| [dir.join("lib"), dir.join("antt/lib")])
                .find(|dir| is_lib(dir)),
        };
        let lib = lib.ok_or(
            "can't find AnTT's library. Set ANTT_LIB to the `antt/lib` folder of a Rattle checkout",
        )?;
        Ok(Prover {
            antt: plain(antt),
            lib: plain(lib),
        })
    }

    /// The same for a list of any length, a file at a time.
    pub fn prove_all(&self, claims: &[String]) -> Result<Vec<usize>, String> {
        let mut out = Vec::new();
        for (nth, part) in claims.chunks(PER_FILE).enumerate() {
            let part: Vec<&str> = part.iter().map(String::as_str).collect();
            let proved = self.prove(&part)?;
            out.extend(proved.into_iter().map(|i| nth * PER_FILE + i));
        }
        Ok(out)
    }

    /// The claims that AnTT proves, by their place in the list.
    fn prove(&self, claims: &[&str]) -> Result<BTreeSet<usize>, String> {
        let failed = |e: io::Error| format!("can't write the claims: {e}");
        let scratch = Scratch::new().map_err(failed)?;
        let dir = &scratch.0;
        let path = |p: &Path| escape_json(&p.to_string_lossy());
        let project = format!(
            "{{\"name\":\"claims\",\"src\":\".\",\"mounts\":{{\"std\":\"{}\",\"native\":\"{}\"}},\"native-extensions\":[\"nat\"]}}",
            path(&self.lib),
            path(&self.lib.join("native"))
        );
        fs::write(dir.join("antt-project.json"), project).map_err(failed)?;
        fs::write(dir.join("Lib.antt"), "mod Claims\n").map_err(failed)?;

        let mut left: BTreeSet<usize> = (0..claims.len()).collect();
        // A false claim that has to be refused, so that a yes means something.
        let mut is_first = true;
        // The first run may refuse only the false claim.
        let mut may_repeat = true;
        loop {
            // Two lines a claim, so that a line says which one it is of.
            let mut text = HEADER.to_string();
            let start = text.lines().count() + 1;
            for i in &left {
                let _ = writeln!(text, "c{i} : {}\nc{i} = grind", claims[*i]);
            }
            let order: Vec<usize> = left.iter().copied().collect();
            if is_first {
                text.push_str("wrong : 1 ≤ 0\nwrong = grind\n");
            }
            fs::write(dir.join("Claims.antt"), text).map_err(failed)?;
            let (code, said) = self.check(dir)?;
            let refused: BTreeSet<usize> = refused(&said)
                .into_iter()
                .filter_map(|line| Some(line.checked_sub(start)? / 2))
                .collect();
            let is_sound =
                refused.contains(&order.len()) && said.contains("NoProofFound: in `wrong`");
            if is_first && !is_sound {
                let first = said.lines().find(|l| !l.contains("warning:")).unwrap_or("");
                return Err(format!("AnTT couldn't read the claims: {}", visible(first)));
            }
            // Only a run that accepts the whole file counts as a proof of it.
            if !is_first && code == Some(0) {
                return Ok(left);
            }
            is_first = false;
            let before = left.len();
            for at in &refused {
                order.get(*at).map(|i| left.remove(i));
            }
            if left.is_empty() {
                return Ok(left);
            }
            // Each later run has to refuse something new, so this ends.
            if left.len() == before && !std::mem::take(&mut may_repeat) {
                let first = said.lines().find(|l| !l.contains("warning:")).unwrap_or("");
                return Err(format!("AnTT gave no clear answer: {}", visible(first)));
            }
        }
    }

    fn check(&self, dir: &Path) -> Result<(Option<i32>, String), String> {
        let failed = |e: io::Error| format!("can't run AnTT: {e}");
        let log = dir.join("log");
        let out = fs::File::create(&log).map_err(failed)?;
        let mut child = Command::new(&self.antt)
            // No cache, so that no earlier run's word is taken for anything.
            .args(["check", "--no-cache", "--step-limit", STEPS, "Claims.antt"])
            .current_dir(dir)
            .env("TERM", "dumb")
            .stdin(Stdio::null())
            .stderr(out.try_clone().map_err(failed)?)
            .stdout(out)
            .spawn()
            .map_err(failed)?;
        let start = Instant::now();
        let status = loop {
            if let Some(status) = child.try_wait().map_err(failed)? {
                break status;
            }
            if start.elapsed() > MOST_TIME {
                let _ = child.kill();
                let _ = child.wait();
                return Err("AnTT took over 5 minutes".into());
            }
            sleep(Duration::from_millis(20));
        };
        let said = fs::read(&log).map_err(failed)?;
        Ok((status.code(), String::from_utf8_lossy(&said).into_owned()))
    }
}

/// The lines that AnTT refuses, from `Claims.antt:LINE:COLUMN: KIND: ..`.
fn refused(said: &str) -> BTreeSet<usize> {
    said.lines()
        .filter_map(|l| l.strip_prefix("Claims.antt:")?.split_once(": "))
        .filter(|(_, what)| !what.starts_with("warning:"))
        .filter_map(|(place, _)| place.split(':').next()?.parse().ok())
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Answer {
    NoCall,
    Stuck,
    Empty,
    Exact,
    /// With a base: the same contract in other words, or a stronger one.
    Same,
    Stronger,
    Unknown,
}

impl Answer {
    fn key(self) -> &'static str {
        match self {
            Answer::NoCall => "no_call",
            Answer::Stuck => "no_answer",
            Answer::Empty => "any_answer",
            Answer::Exact => "one_answer",
            Answer::Same => "same",
            Answer::Stronger => "stronger",
            Answer::Unknown => "not_proved",
        }
    }

    fn text(self) -> &'static str {
        match self {
            Answer::NoCall => "PROVED: `requires` accepts no call, so the contract says nothing",
            Answer::Stuck => "PROVED: no answer ever fits, so it can't return",
            Answer::Empty => "PROVED: every answer fits every call, so it says nothing",
            Answer::Exact => "PROVED: no call has two right answers",
            Answer::Same => "PROVED: the new contract says the same as the old one",
            Answer::Stronger => "PROVED: the new contract says all that the old one did",
            Answer::Unknown => "Not proved",
        }
    }

    fn is_bad(self) -> bool {
        matches!(self, Answer::NoCall | Answer::Stuck | Answer::Empty)
    }
}

fn answer(proved: &BTreeSet<Question>) -> Answer {
    let has = |q| proved.contains(&q);
    if has(Question::NoCall) {
        Answer::NoCall
    } else if has(Question::NoAnswer) {
        Answer::Stuck
    } else if has(Question::AnyAnswer) {
        // Also of a type with one value, but no type here has one.
        Answer::Empty
    } else if has(Question::OneAnswer) {
        Answer::Exact
    } else if has(Question::KeepsCalls) && has(Question::KeepsAnswers) {
        if has(Question::AddsNothing) {
            Answer::Same
        } else {
            Answer::Stronger
        }
    } else {
        Answer::Unknown
    }
}

pub struct Proofs {
    is_diff: bool,
    found: Vec<(Pair, Answer)>,
    /// Contracts with a type or a word that this can't state as a claim, and how
    /// many of those say outright what `result` equals.
    left_out: usize,
    by_form: usize,
}

pub fn run(target: &Path, opts: &ScanOptions, prover: &Prover) -> Result<Proofs, String> {
    let is_diff = opts.diff_base.is_some();
    let pairs = passes::pairs(target, opts).map_err(|e| visible(&e.to_string()))?;
    let mut out = Proofs {
        is_diff,
        found: Vec::new(),
        left_out: 0,
        by_form: 0,
    };
    let mut asked = Vec::new();
    let mut wanted = Vec::new();
    for pair in pairs {
        let questions = questions(&pair, is_diff);
        if questions.is_empty() && !pair.is_read(is_diff) {
            out.left_out += 1;
            out.by_form += usize::from(pair.is_pinned);
            continue;
        }
        let at = wanted.len();
        asked.extend(questions.into_iter().map(|(q, claim)| (at, q, claim)));
        wanted.push((pair, BTreeSet::new()));
    }
    for part in asked.chunks(PER_FILE) {
        let claims: Vec<&str> = part.iter().map(|(_, _, claim)| claim.as_str()).collect();
        for i in prover.prove(&claims)? {
            let (at, question, _) = &part[i];
            wanted[*at].1.insert(*question);
        }
    }
    let answers = wanted.into_iter().map(|(mut pair, proved)| {
        let answer = answer(&proved);
        let is_narrower = proved.contains(&Question::KeepsAnswers);
        if is_diff && answer == Answer::Unknown && is_narrower && pair.example.is_none() {
            pair.example = Some("it may refuse a call that the old one took".to_string());
        }
        (pair, answer)
    });
    out.found = answers.collect();
    Ok(out)
}

impl Proofs {
    /// Whether AnTT proved a contract empty, or couldn't prove a change safe.
    pub fn has_bad(&self) -> bool {
        let mut answers = self.found.iter().map(|(_, a)| *a);
        answers.any(|a| a.is_bad() || (self.is_diff && a == Answer::Unknown))
    }

    pub fn text(&self, target: &str) -> String {
        let mut out = String::new();
        let what = if self.is_diff {
            "changed contracts"
        } else {
            "contracts"
        };
        let _ = writeln!(
            out,
            "What AnTT proves of the {what} in {}\n",
            visible(target)
        );
        for (pair, answer) in &self.found {
            let _ = writeln!(
                out,
                "  {}",
                visible(&format!("{}:{}  {}", pair.file, pair.line, pair.name))
            );
            let mut said = answer.text().replace('`', "");
            if let (Answer::Unknown, Some(example)) = (answer, &pair.example) {
                let _ = write!(said, ": {}", example.replace('`', ""));
            }
            let _ = writeln!(out, "    {}\n", wrap(&visible(&said), 90, "    "));
        }
        if self.found.is_empty() {
            let _ = writeln!(out, "  No {what} that it can state as a claim.\n");
        }
        if self.left_out > 0 {
            let _ = write!(
                out,
                "{} more have a type or a definition that this can't state yet.",
                self.left_out
            );
            let _ = match self.by_form {
                0 => writeln!(out),
                n => writeln!(out, " {n} of those say outright what result equals."),
            };
        }
        out.push_str(
            "Each proof covers every input. It is about the contract alone, not the function's body,\n\
             and rests on AnTT and on how rattle-guard reads the contract.\n",
        );
        out
    }

    pub fn json(&self) -> String {
        let text = |s: &str| format!("\"{}\"", escape_json(s));
        let found: Vec<String> = self
            .found
            .iter()
            .map(|(pair, answer)| {
                format!(
                    "{{\"name\":{},\"file\":{},\"line\":{},\"proved\":\"{}\",\"example\":{}}}",
                    text(&pair.name),
                    text(&pair.file),
                    pair.line,
                    answer.key(),
                    pair.example.as_deref().map_or("null".to_string(), text)
                )
            })
            .collect();
        format!(
            "{{\"diff\":{},\"contracts\":[{}],\"left_out\":{},\"left_out_but_exact\":{}}}\n",
            self.is_diff,
            found.join(","),
            self.left_out,
            self.by_form
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::parse;

    #[test]
    fn writes_what_it_read() {
        let names = [("x", "x".to_string()), ("y", "y".to_string())];
        for claim in [
            "x ≤ y → y < x ⊎ x ≡ 3 × min x (y + 1) ≢ 2 - 1 - 1",
            "(x ≡ 1 ↔ y ≡ 2 ^ 3 ^ 2) × (ltb x y ≡ (true && false || true))",
            "cond (leb x y) (bit_xor x 1) (suc y) ≡ x % 3 * y / 2",
        ] {
            let read = parse(claim).unwrap();
            let written = write(&read, &names).unwrap();
            assert_eq!(parse(&written), Some(read), "{written}");
        }
        let odd = parse("x ≤ zz").unwrap();
        assert_eq!(write(&odd, &names), None);
        let not = parse("¬ (x ≤ y)").unwrap();
        assert_eq!(write(&not, &names).as_deref(), Some("((x ≤ y) → ⊥)"));
    }

    #[test]
    fn reads_refusals() {
        let said = "Claims.antt:1:36: warning: `ℕ` is not used\nClaims.antt:12:6: NoProofFound: in `c0`: x\n  \
                    Claims.antt:3:1: quoted\nClaims.antt:31:6: ResourceLimit: y\nClaims.antt: 2 admitted\n";
        assert_eq!(refused(said), BTreeSet::from([12, 31]));
    }
}
