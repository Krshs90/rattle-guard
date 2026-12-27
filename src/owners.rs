//! `CODEOWNERS`: whether a change to the files that decide what a proof is worth needs a
//! person's review. `doctor` says which of them have no owner.

use std::fs;
use std::path::Path;

/// Where GitHub looks for it, in this order.
const PLACES: [&str; 3] = [".github/CODEOWNERS", "CODEOWNERS", "docs/CODEOWNERS"];

/// Whether one part of a path is what a pattern says, where `*` is any text and `?` one character.
fn fits_part(pattern: &[char], name: &[char]) -> bool {
    match pattern.split_first() {
        None => name.is_empty(),
        Some(('*', rest)) => (0..=name.len()).any(|at| fits_part(rest, &name[at..])),
        Some((c, rest)) => name
            .split_first()
            .is_some_and(|(n, name)| (*c == '?' || c == n) && fits_part(rest, name)),
    }
}

fn fits_parts(pattern: &[&str], path: &[&str]) -> bool {
    match pattern.split_first() {
        // What is below a folder is its owner's too.
        None => true,
        Some((&"**", rest)) => (0..=path.len()).any(|at| fits_parts(rest, &path[at..])),
        Some((part, rest)) => path.split_first().is_some_and(|(name, path)| {
            let chars = |s: &str| s.chars().collect::<Vec<_>>();
            // `docs/*` is the files right in that folder, and not those below.
            let is_last = rest.is_empty() && part.contains('*') && !path.is_empty();
            !is_last && fits_part(&chars(part), &chars(name)) && fits_parts(rest, path)
        }),
    }
}

/// Whether the file's last fitting line names an owner of `path`.
fn has_owner(text: &str, path: &str) -> bool {
    let parts: Vec<&str> = path.split('/').collect();
    let mut found = false;
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("");
        let mut words = line.split_whitespace();
        // So that no line can keep this busy.
        let Some(pattern) = words
            .next()
            .filter(|p| p.len() < 300 && p.matches('*').count() < 9)
        else {
            continue;
        };
        let is_folder = pattern.ends_with('/');
        let plain = pattern.trim_matches('/');
        // One without a `/` inside fits in any folder.
        let is_here = pattern.starts_with('/') || plain.contains('/');
        let mut wanted: Vec<&str> = if is_here { vec![] } else { vec!["**"] };
        wanted.extend(plain.split('/'));
        let fits = if is_folder {
            fits_parts(&wanted, &parts[..parts.len() - 1])
        } else {
            fits_parts(&wanted, &parts)
        };
        if fits {
            found = words.next().is_some();
        }
    }
    found
}

/// The ones of these files, by their path in the repository, that nobody owns. `None` if there
/// is no `CODEOWNERS`.
pub fn without(top: &Path, paths: &[String]) -> Option<Vec<String>> {
    let text = PLACES.iter().find_map(|place| {
        let path = top.join(place);
        let meta = fs::symlink_metadata(&path).ok()?;
        let is_fine = meta.is_file() && meta.len() < 3 << 20;
        is_fine.then(|| fs::read_to_string(&path).ok()).flatten()
    })?;
    let free = paths.iter().filter(|p| !has_owner(&text, p));
    Some(free.cloned().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_line_that_fits_counts() {
        for (text, path, is) in [
            ("* @a", "x/y.rt", true),
            ("*.toml @a", "rattle-guard.toml", true),
            ("*.toml @a", "a/rattle-guard.toml", true),
            ("/a.toml @a", "b/a.toml", false),
            (".github/ @a", ".github/workflows/ci.yml", true),
            ("/.github/workflows/ @a", ".github/workflows/ci.yml", true),
            ("/docs/* @a", "docs/a.md", true),
            ("/docs/* @a", "docs/b/a.md", false),
            ("**/specs @a", "c/d/specs/A.antt", true),
            ("specs/ @a", "specs", false),
            ("* @a\n/specs/", "specs/A.antt", false),
            ("# * @a", "x", false),
            ("", "x", false),
        ] {
            assert_eq!(has_owner(text, path), is, "{text:?} {path}");
        }
    }
}
