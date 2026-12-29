//! Reads a file that a project has at a fixed place, such as its settings.
//!
//! A scan is for projects that nobody trusts yet, and an agent may only see what
//! is in the project. So this follows no link, opens nothing but plain files, and
//! no error says what a file holds.

use std::fs;
use std::io::{ErrorKind, Read};
use std::path::Path;

const MOST: u64 = 1 << 20;

/// Whether two looks at a file saw the same one. A link may have taken its place.
#[cfg(unix)]
fn is_same(a: &fs::Metadata, b: &fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    a.dev() == b.dev() && a.ino() == b.ino()
}
#[cfg(not(unix))]
fn is_same(a: &fs::Metadata, b: &fs::Metadata) -> bool {
    a.len() == b.len() && a.modified().ok() == b.modified().ok()
}

/// The text of `name`, a path with `/` below `base`, or nothing if there is no such file.
pub fn read(base: &Path, name: &str) -> Result<Option<String>, String> {
    match bytes(base, name)? {
        // Some editors put a mark at the start of each file.
        Some(bytes) => String::from_utf8(bytes)
            .map(|t| Some(t.strip_prefix('\u{FEFF}').map_or(t.clone(), String::from)))
            .map_err(|_| format!("{name} isn't UTF-8 text")),
        None => Ok(None),
    }
}

/// The same, for a file that other tools read however it is written.
pub fn read_lossy(base: &Path, name: &str) -> Result<Option<String>, String> {
    Ok(bytes(base, name)?.map(|b| String::from_utf8_lossy(&b).into_owned()))
}

fn bytes(base: &Path, name: &str) -> Result<Option<Vec<u8>>, String> {
    let mut path = base.to_path_buf();
    let mut seen = None;
    for part in name.split('/') {
        path.push(part);
        let meta = match fs::symlink_metadata(&path) {
            Ok(meta) => meta,
            Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
                return Ok(None)
            }
            Err(e) => return Err(format!("can't read {name}: {e}")),
        };
        if meta.file_type().is_symlink() {
            return Err(format!(
                "{name} is a symbolic link or in a linked folder, and rattle-guard doesn't follow it"
            ));
        }
        seen = Some(meta);
    }
    let Some(meta) = seen.filter(fs::Metadata::is_file) else {
        return Err(format!("{name} isn't a plain file"));
    };
    if meta.len() > MOST {
        return Err(format!("{name} is larger than 1 MB"));
    }
    let failed = |e: std::io::Error| format!("can't read {name}: {e}");
    let file = fs::File::open(&path).map_err(failed)?;
    if !is_same(&meta, &file.metadata().map_err(failed)?) {
        return Err(format!("{name} changed while rattle-guard read it"));
    }
    let mut bytes = Vec::new();
    file.take(MOST).read_to_end(&mut bytes).map_err(failed)?;
    Ok(Some(bytes))
}

/// What a folder of the project holds, or nothing if it's a link or in a linked one.
pub fn folder(base: &Path, name: &str) -> Option<fs::ReadDir> {
    let mut path = base.to_path_buf();
    for part in name.split('/') {
        path.push(part);
        if !fs::symlink_metadata(&path).ok()?.is_dir() {
            return None;
        }
    }
    fs::read_dir(path).ok()
}
