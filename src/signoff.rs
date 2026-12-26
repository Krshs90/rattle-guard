//! Which contracts a person has read. `review --approve` writes them down in
//! `rattle-guard.reviewed`, and a scan then says which ones changed since, or
//! were never read.
//!
//! What counts is the whole of what the contract says: its clauses, the types,
//! and each definition and constant that it cites, however deep.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::model::Finding;
use crate::output::text::visible;
use crate::review::{contracts, Contract};
use crate::scanner::{push_finding, ScanOptions};

pub const FILE: &str = "rattle-guard.reviewed";

/// What was approved: the hash of each contract, by its file and function. A
/// file can have several functions of one name.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Reviewed {
    known: BTreeMap<(String, String), Vec<String>>,
}

/// SHA-256, so that nobody can write another contract that passes for this one.
fn sha256(text: &str) -> String {
    const K: [u32; 64] = [
        0x428a_2f98,
        0x7137_4491,
        0xb5c0_fbcf,
        0xe9b5_dba5,
        0x3956_c25b,
        0x59f1_11f1,
        0x923f_82a4,
        0xab1c_5ed5,
        0xd807_aa98,
        0x1283_5b01,
        0x2431_85be,
        0x550c_7dc3,
        0x72be_5d74,
        0x80de_b1fe,
        0x9bdc_06a7,
        0xc19b_f174,
        0xe49b_69c1,
        0xefbe_4786,
        0x0fc1_9dc6,
        0x240c_a1cc,
        0x2de9_2c6f,
        0x4a74_84aa,
        0x5cb0_a9dc,
        0x76f9_88da,
        0x983e_5152,
        0xa831_c66d,
        0xb003_27c8,
        0xbf59_7fc7,
        0xc6e0_0bf3,
        0xd5a7_9147,
        0x06ca_6351,
        0x1429_2967,
        0x27b7_0a85,
        0x2e1b_2138,
        0x4d2c_6dfc,
        0x5338_0d13,
        0x650a_7354,
        0x766a_0abb,
        0x81c2_c92e,
        0x9272_2c85,
        0xa2bf_e8a1,
        0xa81a_664b,
        0xc24b_8b70,
        0xc76c_51a3,
        0xd192_e819,
        0xd699_0624,
        0xf40e_3585,
        0x106a_a070,
        0x19a4_c116,
        0x1e37_6c08,
        0x2748_774c,
        0x34b0_bcb5,
        0x391c_0cb3,
        0x4ed8_aa4a,
        0x5b9c_ca4f,
        0x682e_6ff3,
        0x748f_82ee,
        0x78a5_636f,
        0x84c8_7814,
        0x8cc7_0208,
        0x90be_fffa,
        0xa450_6ceb,
        0xbef9_a3f7,
        0xc671_78f2,
    ];
    let mut state: [u32; 8] = [
        0x6a09_e667,
        0xbb67_ae85,
        0x3c6e_f372,
        0xa54f_f53a,
        0x510e_527f,
        0x9b05_688c,
        0x1f83_d9ab,
        0x5be0_cd19,
    ];
    let mut bytes = text.as_bytes().to_vec();
    let bits = bytes.len() as u64 * 8;
    bytes.push(0x80);
    while bytes.len() % 64 != 56 {
        bytes.push(0);
    }
    bytes.extend(bits.to_be_bytes());
    for block in bytes.chunks_exact(64) {
        let mut w = [0u32; 64];
        for (i, word) in block.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..64 {
            let a = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let b = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(a)
                .wrapping_add(w[i - 7])
                .wrapping_add(b);
        }
        let mut v = state;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7]
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            v = [
                t1.wrapping_add(s0.wrapping_add(maj)),
                v[0],
                v[1],
                v[2],
                v[3].wrapping_add(t1),
                v[4],
                v[5],
                v[6],
            ];
        }
        for (s, v) in state.iter_mut().zip(v) {
            *s = s.wrapping_add(v);
        }
    }
    state.iter().map(|s| format!("{s:08x}")).collect()
}

fn hash(contract: &Contract) -> String {
    sha256(&contract.says)
}

/// A name with a line break in it would write a line of its own.
fn key(contract: &Contract) -> (String, String) {
    (visible(&contract.file), contract.name.clone())
}

fn folder(target: &Path) -> PathBuf {
    if target.is_dir() {
        target.to_path_buf()
    } else {
        target
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
    }
}

impl Reviewed {
    /// `HASH FILE FUNCTION`, with `#` for comments. A name has no spaces, so the
    /// last word is the function.
    pub fn parse(text: &str) -> Result<Reviewed, String> {
        let mut out = Reviewed::default();
        for (i, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let row = line
                .split_once(' ')
                .and_then(|(hash, rest)| Some((hash, rest.rsplit_once(' ')?)));
            let Some((hash, (file, name))) = row else {
                return Err(format!("line {}: expected `HASH FILE FUNCTION`", i + 1));
            };
            if hash.len() != 64 || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err(format!("line {}: that is no SHA-256", i + 1));
            }
            let key = (file.trim().to_string(), name.to_string());
            out.known.entry(key).or_default().push(hash.to_string());
        }
        Ok(out)
    }

    fn render(&self) -> String {
        let mut out = String::from(
            "# Contracts that a person has read and approved. `rattle-guard review --approve` writes this.\n\
             # Let only people change it, for example with CODEOWNERS.\n",
        );
        for ((file, name), hashes) in &self.known {
            for hash in hashes {
                out.push_str(&format!("{hash} {file} {name}\n"));
            }
        }
        out
    }

    /// Where a scan of `target` finds it.
    pub fn load(target: &Path) -> Result<Option<Reviewed>, String> {
        let path = folder(target).join(FILE);
        if !path.is_file() {
            return Ok(None);
        }
        let text = fs::read_to_string(&path).map_err(|e| format!("can't read {FILE}: {e}"))?;
        Reviewed::parse(&text)
            .map(Some)
            .map_err(|e| format!("{FILE}, {e}"))
    }

    fn state(&self, contract: &Contract) -> State {
        match self.known.get(&key(contract)) {
            Some(hashes) if hashes.contains(&hash(contract)) => State::Read,
            Some(_) => State::Changed,
            None => State::New,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Read,
    Changed,
    New,
}

/// The findings about contracts that nobody approved as they are now.
pub fn check(target: &Path, opts: &ScanOptions, reviewed: &Reviewed) -> io::Result<Vec<Finding>> {
    let mut out = Vec::new();
    // A change below a contract changes what it says, so each one is looked at.
    let everything = ScanOptions {
        only_files: None,
        ..opts.clone()
    };
    for contract in contracts(target, &everything)? {
        let what = match reviewed.state(&contract) {
            State::Read => continue,
            State::Changed => "says something else than when someone last approved it",
            State::New => "has a contract that nobody approved yet",
        };
        push_finding(
            &mut out,
            "RG041",
            &contract.file,
            contract.line,
            1,
            &contract.head,
            format!("Public function `{}` {what}.", contract.name),
        );
    }
    Ok(out)
}

/// Approves what is there now, or only one function of it.
pub fn approve(
    target: &Path,
    opts: &ScanOptions,
    function: Option<&str>,
) -> Result<String, String> {
    if !target.is_dir() {
        return Err("give the folder that has, or will have, `rattle-guard.reviewed`".into());
    }
    let mut reviewed = Reviewed::load(target)?.unwrap_or_default();
    let all = contracts(target, opts).map_err(|e| visible(&e.to_string()))?;
    let wanted: Vec<_> = all
        .iter()
        .filter(|c| function.is_none_or(|f| f == c.name))
        .collect();
    if wanted.is_empty() {
        return Err(match function {
            Some(f) => format!("no public function `{}` here has a contract", visible(f)),
            None => "no public function here has a contract".into(),
        });
    }
    let new = wanted
        .iter()
        .filter(|c| reviewed.state(c) != State::Read)
        .count();
    let mut fresh: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    for c in &wanted {
        fresh.entry(key(c)).or_default().push(hash(c));
    }
    reviewed.known.extend(fresh);
    // Forget those that are gone.
    let there: BTreeSet<(String, String)> = all.iter().map(key).collect();
    reviewed.known.retain(|key, _| there.contains(key));
    crate::review::write_file(&target.join(FILE), &reviewed.render())
        .map_err(|e| format!("can't write {FILE}: {e}"))?;
    Ok(format!(
        "Approved {} contract(s), {new} of them new or changed, in {FILE}.\n\
         Commit it. From now on, `rattle-guard scan` says when one of them says something else.\n",
        wanted.len()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_as_sha_256_does() {
        assert_eq!(
            sha256(""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256("abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256(&"a".repeat(1_000)),
            "41edece42d63e8d9bf515a9ba6932e1c20cbc9f5a5d134645adb5db1b9737ea3"
        );
    }

    #[test]
    fn reads_what_it_writes() {
        let hash = sha256("x");
        let text = format!("# note\n{hash} src/a b.rt larger\n{hash} src/lib.rt new\n");
        let reviewed = Reviewed::parse(&text).unwrap();
        assert_eq!(reviewed.known.len(), 2);
        assert_eq!(Reviewed::parse(&reviewed.render()).unwrap(), reviewed);
        assert!(Reviewed::parse("abc src/lib.rt f").is_err());
        assert!(Reviewed::parse("nothing").is_err());
    }
}
