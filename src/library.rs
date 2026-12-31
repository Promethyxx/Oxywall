//! The pictures kept in the output folder.

use crate::credits;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const MAX_DEPTH: u32 = 4;

fn is_picture(path: &Path) -> bool {
    path.extension().is_some_and(|e| {
        ["jpg", "jpeg", "png", "jxl"]
            .iter()
            .any(|wanted| e.eq_ignore_ascii_case(wanted))
    })
}

fn walk(folder: &Path, depth: u32, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if depth < MAX_DEPTH {
                walk(&path, depth + 1, found);
            }
        } else if is_picture(&path) {
            found.push(path);
        }
    }
}

pub fn pictures(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    walk(folder, 0, &mut found);
    found
}

pub fn newest_first(folder: &Path) -> Vec<PathBuf> {
    let mut found: Vec<(SystemTime, PathBuf)> = pictures(folder)
        .into_iter()
        .map(|path| {
            let modified = path.metadata().and_then(|m| m.modified());
            (modified.unwrap_or(SystemTime::UNIX_EPOCH), path)
        })
        .collect();
    found.sort_by(|a, b| b.cmp(a));
    found.into_iter().map(|(_, path)| path).collect()
}

/// Deletes the oldest downloaded pictures until they fit in `max_bytes`. Files that
/// Oxywall did not download are neither counted nor touched. Returns how many went.
pub fn trim(folder: &Path, max_bytes: u64) -> usize {
    let mut credited: BTreeMap<PathBuf, BTreeSet<String>> = BTreeMap::new();
    let mut ours = Vec::new();
    for path in newest_first(folder) {
        let Some((parent, name)) = path.parent().zip(path.file_name()) else {
            continue;
        };
        let names = credited
            .entry(parent.to_path_buf())
            .or_insert_with(|| credits::downloaded(parent));
        if names.contains(name.to_string_lossy().as_ref())
            && let Ok(metadata) = path.metadata()
        {
            ours.push((path, metadata.len()));
        }
    }
    let mut total: u64 = ours.iter().map(|(_, size)| size).sum();
    let mut deleted = 0;
    for (path, size) in ours.into_iter().rev() {
        if total <= max_bytes {
            break;
        }
        if delete(&path).is_ok() {
            total -= size;
            deleted += 1;
        }
    }
    deleted
}

/// Removes a picture and its credit. It stays in the history, so it is not fetched again.
pub fn delete(path: &Path) -> std::io::Result<()> {
    std::fs::remove_file(path)?;
    if let Some((folder, name)) = path.parent().zip(path.file_name()) {
        // The picture is gone either way: a credit left behind does no harm.
        let _ = credits::forget(folder, &name.to_string_lossy());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_oldest_downloads_are_trimmed() -> anyhow::Result<()> {
        let dir = std::env::temp_dir().join(format!("oxywall_trim_{}", std::process::id()));
        std::fs::create_dir_all(&dir)?;
        for (age, name) in [(300, "old.jpg"), (200, "mine.jpg"), (100, "new.jpg")] {
            let file = std::fs::File::create(dir.join(name))?;
            file.set_len(10)?;
            file.set_modified(SystemTime::now() - std::time::Duration::from_secs(age))?;
        }
        for name in ["old.jpg", "new.jpg"] {
            credits::record(&dir, name, &credits::Credit::default())?;
        }
        assert_eq!(trim(&dir, 20), 0);
        assert_eq!(trim(&dir, 10), 1);
        assert!(!dir.join("old.jpg").exists());
        assert!(dir.join("mine.jpg").exists() && dir.join("new.jpg").exists());
        std::fs::remove_dir_all(dir)?;
        Ok(())
    }

    #[test]
    fn pictures_are_listed_and_deleted_with_their_credit() -> anyhow::Result<()> {
        let dir = std::env::temp_dir().join(format!("oxywall_library_{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub"))?;
        let picture = dir.join("sub").join("a.jpg");
        std::fs::write(&picture, b"x")?;
        std::fs::write(dir.join("notes.txt"), b"x")?;
        credits::record(&dir.join("sub"), "a.jpg", &credits::Credit::default())?;
        assert_eq!(newest_first(&dir), vec![picture.clone()]);
        delete(&picture)?;
        assert!(newest_first(&dir).is_empty());
        assert!(!std::fs::read_to_string(dir.join("sub").join("credits.json"))?.contains("a.jpg"));
        std::fs::remove_dir_all(dir)?;
        Ok(())
    }
}
