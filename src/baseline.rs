//! A list of known findings, so that a gate can fail on new ones alone.

use std::collections::BTreeMap;

use crate::model::Finding;

const HEADER: &str = "# rattle-guard baseline: known findings that the gate leaves out.\n\
     # Write it again with `rattle-guard scan --write-baseline FILE`.\n";

/// Known findings, each with how many times it occurs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Baseline(BTreeMap<String, usize>);

/// Names a finding by its rule, file and text, so that it survives moved lines.
pub fn fingerprint(f: &Finding) -> String {
    // FNV-1a: stable across versions and platforms, and not meant to be secret.
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    let text = f.snippet.split_whitespace().collect::<Vec<_>>().join(" ");
    for byte in f.message.bytes().chain([0]).chain(text.bytes()) {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    }
    let file: String = f
        .file
        .chars()
        .map(|c| if c.is_control() { '\u{FFFD}' } else { c })
        .collect();
    format!("{} {hash:016x} {file}", f.rule_id)
}

impl Baseline {
    pub fn from_findings(findings: &[Finding]) -> Self {
        let mut known = Self::default();
        for f in findings {
            *known.0.entry(fingerprint(f)).or_default() += 1;
        }
        known
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let mut known = Self::default();
        for (i, line) in text.lines().enumerate() {
            if line.trim().is_empty() || line.starts_with('#') {
                continue;
            }
            let mut parts = line.splitn(3, ' ');
            let rule = parts.next().unwrap_or("");
            let hash = parts.next().unwrap_or("");
            let is_valid = rule.starts_with("RG")
                && hash.len() == 16
                && hash.bytes().all(|b| b.is_ascii_hexdigit())
                && parts.next().is_some_and(|p| !p.is_empty());
            if !is_valid {
                return Err(format!("line {}: expected `RULE HASH FILE`", i + 1));
            }
            *known.0.entry(line.to_string()).or_default() += 1;
        }
        Ok(known)
    }

    pub fn render(&self) -> String {
        let mut out = HEADER.to_string();
        for (entry, count) in &self.0 {
            for _ in 0..*count {
                out.push_str(entry);
                out.push('\n');
            }
        }
        out
    }

    /// Uses up one occurrence, if there is one.
    pub fn take(&mut self, fingerprint: &str) -> bool {
        match self.0.get_mut(fingerprint) {
            Some(count) if *count > 1 => *count -= 1,
            Some(_) => {
                self.0.remove(fingerprint);
            }
            None => return false,
        }
        true
    }

    pub fn len(&self) -> usize {
        self.0.values().sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_counts() {
        let entry = "RG010 0123456789abcdef src/a b.rt";
        let mut known = Baseline::parse(&format!("# note\n{entry}\n{entry}\n")).unwrap();
        assert_eq!(Baseline::parse(&known.render()).unwrap(), known);
        assert_eq!(known.len(), 2);
        assert!(known.take(entry) && known.take(entry) && !known.take(entry));
        for bad in ["RG010", "RG010 xyz f", "RG010 0123456789abcdef ", "x"] {
            assert!(Baseline::parse(bad).is_err(), "{bad}");
        }
    }
}
