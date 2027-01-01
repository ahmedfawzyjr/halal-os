//! Sorts the files of an ordinary folder, such as Downloads, into folders by
//! kind, and can undo it.

use crate::auto_category_tag;
use crate::store::write_atomic;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

const LOG: &str = ".halalfs-organized.json";

#[derive(Debug, Serialize, Deserialize)]
pub struct Move {
    from: String,
    to: String,
}

fn load(dir: &Path) -> Result<Vec<Move>, String> {
    match fs::read(dir.join(LOG)) {
        Ok(raw) => serde_json::from_slice(&raw).map_err(|e| format!("{}: {}", LOG, e)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e.to_string()),
    }
}

fn save(dir: &Path, moves: &[Move]) -> Result<(), String> {
    let data = serde_json::to_vec_pretty(moves).map_err(|e| e.to_string())?;
    write_atomic(&dir.join(LOG), &data)
}

/// Moves without ever replacing a file: a hard link fails if the name exists.
fn move_new(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::hard_link(from, to)?;
    fs::remove_file(from)
}

/// `name.ext`, then `name (2).ext` and so on.
fn candidate(dir: &Path, name: &str, n: u32) -> PathBuf {
    if n == 1 {
        return dir.join(name);
    }
    let path = Path::new(name);
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    match path.extension() {
        Some(e) => dir.join(format!("{} ({}).{}", stem, n, e.to_string_lossy())),
        None => dir.join(format!("{} ({})", stem, n)),
    }
}

/// Files of unknown kind, hidden files, links and folders stay where they are.
pub fn organize(dir: &Path, dry_run: bool) -> Result<Vec<Move>, String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .map_err(|e| format!("{}: {}", dir.display(), e))?
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| !n.starts_with('.') && auto_category_tag(n) != "general")
        .collect();
    names.sort();
    let mut moves = Vec::new();
    let mut log = load(dir)?;
    for name in names {
        let category = auto_category_tag(&name);
        let folder = dir.join(category);
        let mut target = candidate(&folder, &name, 1);
        if !dry_run {
            fs::create_dir_all(&folder).map_err(|e| format!("{}: {}", folder.display(), e))?;
            let mut n = 1;
            while let Err(e) = move_new(&dir.join(&name), &target) {
                if e.kind() != std::io::ErrorKind::AlreadyExists {
                    return Err(format!("{}: {}", name, e));
                }
                n += 1;
                target = candidate(&folder, &name, n);
            }
        }
        let to = target.strip_prefix(dir).unwrap_or(&target);
        let entry = |from: String| Move {
            from,
            to: to.to_string_lossy().into_owned(),
        };
        if !dry_run {
            log.push(entry(name.clone()));
            save(dir, &log)?;
        }
        moves.push(entry(name));
    }
    Ok(moves)
}

/// Moves everything back that is still where `organize` put it.
pub fn undo(dir: &Path) -> Result<usize, String> {
    let mut count = 0;
    let mut left = Vec::new();
    for m in load(dir)? {
        let plain = |p: &str| !p.starts_with('/') && !p.split('/').any(|c| c == "..");
        if !plain(&m.from) || !plain(&m.to) {
            return Err(format!("{} names a path outside of the folder", LOG));
        }
        if move_new(&dir.join(&m.to), &dir.join(&m.from)).is_ok() {
            count += 1;
        } else if dir.join(&m.to).exists() {
            left.push(m);
        }
    }
    save(dir, &left)?;
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_are_sorted_without_losing_any_and_can_go_back() {
        let d = std::env::temp_dir().join(format!("halalfs-organize-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("documents")).unwrap();
        fs::write(d.join("documents/a.pdf"), "older").unwrap();
        for f in ["a.pdf", "b.jpg", "unknown.xyz", ".hidden.txt"] {
            fs::write(d.join(f), f).unwrap();
        }
        assert_eq!(organize(&d, true).unwrap().len(), 2);
        assert!(d.join("a.pdf").exists());
        organize(&d, false).unwrap();
        let read = |p: &str| fs::read_to_string(d.join(p)).unwrap();
        assert_eq!(read("documents/a.pdf"), "older");
        assert_eq!(read("documents/a (2).pdf"), "a.pdf");
        assert_eq!(read("images/b.jpg"), "b.jpg");
        assert!(d.join("unknown.xyz").exists() && d.join(".hidden.txt").exists());
        assert_eq!(undo(&d).unwrap(), 2);
        assert_eq!(read("a.pdf"), "a.pdf");
        assert_eq!(read("documents/a.pdf"), "older");
        let _ = fs::remove_dir_all(&d);
    }
}
