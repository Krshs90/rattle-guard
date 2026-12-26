use std::fs;
use std::path::Path;

use crate::model::Severity;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Config {
    pub ignore: Vec<String>,
    pub disable_rules: Vec<String>,
    pub min_score: Option<u32>,
    pub min_covered: Option<u32>,
    pub fail_on: Option<Severity>,
}

impl Config {
    pub fn load_file(path: &Path) -> Result<Self, String> {
        let content = fs::read_to_string(path)
            .map_err(|e| format!("failed to read config '{}': {e}", path.display()))?;
        Self::parse_toml(&content)
    }

    pub fn parse_toml(src: &str) -> Result<Self, String> {
        let mut cfg = Config::default();

        for (idx, raw_line) in src.lines().enumerate() {
            let line_no = idx + 1;
            let stripped = strip_comment(raw_line);
            let line = stripped.trim();
            if line.is_empty() || (line.starts_with('[') && line.ends_with(']')) {
                continue;
            }
            let Some((key_raw, val_raw)) = line.split_once('=') else {
                return Err(format!("line {line_no}: expected `key = value`"));
            };
            let key = key_raw.trim();
            let val = val_raw.trim();

            match key {
                "ignore" => cfg.ignore = parse_string_array(val, line_no)?,
                "disable_rules" => {
                    cfg.disable_rules = parse_string_array(val, line_no)?
                        .into_iter()
                        .map(|s| s.to_ascii_uppercase())
                        .collect();
                }
                "min_score" | "min_covered" => {
                    let v = val
                        .parse::<u32>()
                        .map_err(|_| format!("line {line_no}: invalid {key} '{val}'"))?;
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
                    let sev = Severity::parse(&s)
                        .ok_or_else(|| format!("line {line_no}: invalid fail_on '{s}'"))?;
                    cfg.fail_on = Some(sev);
                }
                other => {
                    return Err(format!("line {line_no}: unknown config key '{other}'"));
                }
            }
        }

        Ok(cfg)
    }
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
        Err(format!("line {line_no}: expected quoted string, got '{v}'"))
    }
}

fn parse_string_array(val: &str, line_no: usize) -> Result<Vec<String>, String> {
    let v = val.trim();
    if !v.starts_with('[') || !v.ends_with(']') {
        return Err(format!("line {line_no}: expected array [...], got '{v}'"));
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
