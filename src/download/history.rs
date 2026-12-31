#[cfg(target_os = "android")]
use crate::config::config_dir;
use anyhow::Result;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use tokio::fs::OpenOptions;
use tokio::io::AsyncWriteExt;

#[cfg(not(target_os = "android"))]
pub(super) fn log_path(output_dir: &Path) -> PathBuf {
    output_dir.join("downloaded.txt")
}

#[cfg(target_os = "android")]
pub(super) fn log_path(output_dir: &Path) -> PathBuf {
    let dir = config_dir();
    let path = dir.join("downloaded.txt");
    let _ = std::fs::create_dir_all(&dir);
    if !path.exists() {
        let _ = std::fs::copy(output_dir.join("downloaded.txt"), &path);
    }
    path
}

pub(super) async fn load_log(log_file: &Path) -> Result<HashSet<String>> {
    if !log_file.exists() {
        return Ok(HashSet::new());
    }
    let content = tokio::fs::read_to_string(log_file).await?;
    let ids: HashSet<String> = content
        .lines()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    Ok(ids)
}

pub(super) async fn save_log(log_file: &Path, id: &str) -> Result<()> {
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_file)
        .await?;
    file.write_all(format!("{}\n", id).as_bytes()).await?;
    Ok(())
}

/// Images found to have another size than announced, with their real one.
pub(super) async fn load_rejected(path: &Path) -> HashMap<String, (u32, u32)> {
    let content = tokio::fs::read_to_string(path).await.unwrap_or_default();
    content
        .lines()
        .filter_map(|line| {
            let mut parts = line.rsplitn(3, '\t');
            let height = parts.next()?.parse().ok()?;
            let width = parts.next()?.parse().ok()?;
            Some((parts.next()?.to_string(), (width, height)))
        })
        .collect()
}

pub(super) async fn save_rejected(
    path: &Path,
    id: &str,
    (width, height): (u32, u32),
) -> Result<()> {
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .await?;
    file.write_all(format!("{id}\t{width}\t{height}\n").as_bytes())
        .await?;
    file.flush().await?;
    Ok(())
}
