use std::fs;
use std::path::Path;

use crate::model::Severity;
use crate::own::{OwnRule, Place, REQUIRED};
use crate::own_file;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Config {
    pub ignore: Vec<String>,
    pub disable_rules: Vec<String>,
    pub min_score: Option<u32>,
    pub min_covered: Option<u32>,
    pub fail_on: Option<Severity>,
    /// Files and folders whose contracts only a person may change.
    pub locked: Vec<String>,
    /// Rules that the project made for itself.
    pub rules: Vec<OwnRule>,
}

/// Where a project has its settings.
pub const FILE: &str = "rattle-guard.toml";

// No error here quotes the file. It might not be a settings file at all, and
// whoever reads the error may not be allowed to read the file.
impl Config {
    /// The project's own settings, or none if it has no such file.
    pub fn of_project(folder: &Path) -> Result<Option<Self>, String> {
        let Some(text) = own_file::read(folder, FILE)? else {
            return Ok(None);
        };
        Self::parse_toml(&text)
            .map(Some)
            .map_err(|e| format!("{FILE}, {e}"))
    }

    /// A file that the user named, wherever it is.
    pub fn load_file(path: &Path) -> Result<Self, String> {
        let content = fs::read_to_string(path)
            .map_err(|e| format!("failed to read config '{}': {e}", path.display()))?;
        Self::parse_toml(&content)
    }

    pub fn parse_toml(src: &str) -> Result<Self, String> {
        // Some editors put a mark at the start of each file.
        let src = src.strip_prefix('\u{FEFF}').unwrap_or(src);
        let mut cfg = Config::default();
        // The line of the rule that this is in.
        let mut in_rule: Option<usize> = None;

        for (idx, raw_line) in src.lines().enumerate() {
            let line_no = idx + 1;
            let stripped = strip_comment(raw_line);
            let line = stripped.trim();
            if line.replace(' ', "") == "[[rule]]" {
                if cfg.rules.len() == MAX_RULES {
                    return Err(format!("line {line_no}: more than {MAX_RULES} rules"));
                }
                cfg.rules.push(OwnRule {
                    id: "",
                    message: String::new(),
                    severity: Severity::Medium,
                    files: Vec::new(),
                    except: Vec::new(),
                    functions: Vec::new(),
                    forbid: Vec::new(),
                    place: Place::Code,
                    require: Vec::new(),
                    min_strength: None,
                });
                in_rule = Some(line_no);
                continue;
            }
            if line.is_empty() || (line.starts_with('[') && line.ends_with(']')) {
                if !line.is_empty() {
                    in_rule = None;
                }
                continue;
            }
            let Some((key_raw, val_raw)) = line.split_once('=') else {
                return Err(format!("line {line_no}: expected `key = value`"));
            };
            let key = key_raw.trim();
            let val = val_raw.trim();

            if let (Some(_), Some(rule)) = (in_rule, cfg.rules.last_mut()) {
                read_rule(rule, key, val, line_no)?;
                continue;
            }
            match key {
                "ignore" => cfg.ignore = parse_string_array(val, line_no)?,
                "locked" => cfg.locked = parse_string_array(val, line_no)?,
                "disable_rules" => {
                    cfg.disable_rules = parse_string_array(val, line_no)?
                        .into_iter()
                        .map(|s| s.to_ascii_uppercase())
                        .collect();
                }
                "min_score" | "min_covered" => {
                    let v = val
                        .parse::<u32>()
                        .map_err(|_| format!("line {line_no}: {key} must be a number"))?;
                    if v > 100 {
                        return Err(format!("line {line_no}: {key} must be in 0..=100"));
                    }
                    let of = if key == "min_score" {
                        &mut cfg.min_score
                    } else {
                        &mut cfg.min_covered
                    };
                    *of = Some(v);
                }
                "fail_on" => {
                    let s = parse_string(val, line_no)?;
                    let sev = Severity::parse(&s).ok_or_else(|| {
                        format!("line {line_no}: fail_on is info, low, medium, high or critical")
                    })?;
                    cfg.fail_on = Some(sev);
                }
                _ => {
                    return Err(format!("line {line_no}: no such setting; there are ignore, disable_rules, min_score, min_covered, fail_on and [[rule]]"));
                }
            }
        }

        for (i, rule) in cfg.rules.iter().enumerate() {
            let name = if rule.id.is_empty() {
                return Err(format!("rule {}: it needs an `id`", i + 1));
            } else {
                rule.id
            };
            if cfg.rules[..i].iter().any(|r| r.id == rule.id) {
                return Err(format!("rule {name}: another one has that id"));
            }
            if rule.forbid.is_empty() && rule.require.is_empty() && rule.min_strength.is_none() {
                return Err(format!(
                    "rule {name}: it needs `forbid`, `require` or `min_strength`"
                ));
            }
        }
        Ok(cfg)
    }
}

/// Each rule's id lives as long as the program, so there is a limit to them.
const MAX_RULES: usize = 100;

fn read_rule(rule: &mut OwnRule, key: &str, val: &str, line_no: usize) -> Result<(), String> {
    let list = |val: &str| {
        if val.starts_with('[') {
            parse_string_array(val, line_no)
        } else {
            parse_string(val, line_no).map(|one| vec![one])
        }
    };
    match key {
        "id" => {
            let id = parse_string(val, line_no)?;
            let is_plain = |c: char| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-';
            if id.is_empty() || id.len() > 32 || !id.chars().all(is_plain) || id.starts_with("RG") {
                return Err(format!(
                    "line {line_no}: an id has capitals, digits and `-`, and doesn't start with RG"
                ));
            }
            rule.id = Box::leak(id.into_boxed_str());
        }
        "message" => rule.message = parse_string(val, line_no)?,
        "severity" => {
            let s = parse_string(val, line_no)?;
            rule.severity = Severity::parse(&s)
                .ok_or_else(|| format!("line {line_no}: severity is info, low, medium, high or critical"))?;
        }
        "files" => rule.files = list(val)?,
        "except" => rule.except = list(val)?,
        "functions" => {
            rule.functions = list(val)?;
            let is_odd = |f: &String| f.len() > 100 || f.matches('*').count() > 4;
            if rule.functions.iter().any(is_odd) {
                return Err(format!("line {line_no}: a name in `functions` can have up to 4 `*`"));
            }
        }
        "forbid" => {
            rule.forbid = list(val)?;
            if rule
                .forbid
                .iter()
                .any(|f| f.replace('*', "").trim().is_empty())
            {
                return Err(format!("line {line_no}: `forbid` needs some text"));
            }
        }
        "in" => {
            let s = parse_string(val, line_no)?;
            rule.place = Place::read(&s).ok_or_else(|| {
                format!("line {line_no}: `in` is code, contracts, proofs or builds")
            })?;
        }
        "require" => {
            rule.require = list(val)?;
            if rule
                .require
                .iter()
                .any(|r| !REQUIRED.contains(&r.as_str()))
            {
                return Err(format!(
                    "line {line_no}: `require` can be {}",
                    REQUIRED.join(", ")
                ));
            }
        }
        "min_strength" => {
            let n = val.parse::<u32>().ok().filter(|n| (1..=100).contains(n));
            rule.min_strength =
                Some(n.ok_or_else(|| format!("line {line_no}: min_strength must be in 1..=100"))?);
        }
        _ => return Err(format!("line {line_no}: a rule has id, message, severity, files, except, functions, in, forbid, require and min_strength")),
    }
    Ok(())
}

fn strip_comment(line: &str) -> String {
    let mut in_double = false;
    let mut in_single = false;
    let mut out = String::with_capacity(line.len());
    for ch in line.chars() {
        match ch {
            '"' if !in_single => {
                in_double = !in_double;
                out.push(ch);
            }
            '\'' if !in_double => {
                in_single = !in_single;
                out.push(ch);
            }
            '#' if !in_double && !in_single => break,
            _ => out.push(ch),
        }
    }
    out
}

fn parse_string(val: &str, line_no: usize) -> Result<String, String> {
    let v = val.trim();
    if (v.starts_with('"') && v.ends_with('"') && v.len() >= 2)
        || (v.starts_with('\'') && v.ends_with('\'') && v.len() >= 2)
    {
        Ok(v[1..v.len() - 1].to_string())
    } else {
        Err(format!("line {line_no}: expected a quoted text"))
    }
}

fn parse_string_array(val: &str, line_no: usize) -> Result<Vec<String>, String> {
    let v = val.trim();
    if !v.starts_with('[') || !v.ends_with(']') {
        return Err(format!(
            "line {line_no}: expected a list, as in [\"a\", \"b\"]"
        ));
    }
    let inner = v[1..v.len() - 1].trim();
    if inner.is_empty() {
        return Ok(Vec::new());
    }
    let mut items = Vec::new();
    for part in inner.split(',') {
        let p = part.trim();
        if p.is_empty() {
            continue;
        }
        items.push(parse_string(p, line_no)?);
    }
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_config() {
        let toml = r#"
# Project overrides
ignore = ["vendor/", 'generated/']
disable_rules = ["rg010", "RG012"]
min_score = 85 # gate threshold
fail_on = "high"
"#;
        let cfg = Config::parse_toml(toml).unwrap();
        assert_eq!(cfg.ignore, vec!["vendor/", "generated/"]);
        assert_eq!(cfg.disable_rules, vec!["RG010", "RG012"]);
        assert_eq!(cfg.min_score, Some(85));
        assert_eq!(cfg.fail_on, Some(Severity::High));
    }

    #[test]
    fn parses_empty_arrays() {
        let cfg = Config::parse_toml("ignore = []\ndisable_rules = []\n").unwrap();
        assert!(cfg.ignore.is_empty());
        assert!(cfg.disable_rules.is_empty());
    }

    #[test]
    fn rejects_invalid_keys_and_values() {
        assert!(Config::parse_toml("bogus = true").is_err());
        assert!(Config::parse_toml("min_score = 150").is_err());
        assert!(Config::parse_toml("fail_on = \"severe\"").is_err());
    }
}
