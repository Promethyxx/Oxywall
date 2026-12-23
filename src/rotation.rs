use crate::config::{Rotation, config_dir, write_json};
use crate::{limits, wallpaper};
use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};
use std::hash::{BuildHasher, RandomState};
use std::path::{Path, PathBuf};

const MAX_DEPTH: u32 = 4;
/// Ratios this close are considered the same shape.
const RATIO_TOLERANCE: f64 = 0.05;

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct State {
    changed_at: u64,
    shown: Vec<PathBuf>,
}

fn is_picture(path: &Path) -> bool {
    path.extension().is_some_and(|e| {
        ["jpg", "jpeg", "png"]
            .iter()
            .any(|wanted| e.eq_ignore_ascii_case(wanted))
    })
}

fn collect(folder: &Path, depth: u32, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if depth < MAX_DEPTH {
                collect(&path, depth + 1, found);
            }
        } else if is_picture(&path) {
            found.push(path);
        }
    }
}

fn ratio((width, height): (u32, u32)) -> f64 {
    f64::from(width) / f64::from(height.max(1))
}

/// The first picture shaped like the screen, or else the closest one.
fn best_match(
    candidates: &[&PathBuf],
    screen: (u32, u32),
    size_of: impl Fn(&Path) -> Option<(u32, u32)>,
) -> Option<PathBuf> {
    let mut closest: Option<(f64, &PathBuf)> = None;
    for &path in candidates {
        let Some(size) = size_of(path) else { continue };
        let distance = (ratio(size) / ratio(screen)).ln().abs();
        if distance <= RATIO_TOLERANCE {
            return Some(path.clone());
        }
        if closest.is_none_or(|(best, _)| distance < best) {
            closest = Some((distance, path));
        }
    }
    closest.map(|(_, path)| path.clone())
}

/// One picture per screen, not repeating any until all the others have been shown.
fn choose(
    pictures: &[PathBuf],
    screens: &[(u32, u32)],
    shown: &mut Vec<PathBuf>,
    size_of: impl Fn(&Path) -> Option<(u32, u32)>,
) -> Vec<PathBuf> {
    let mut chosen: Vec<PathBuf> = Vec::new();
    for &screen in screens {
        let mut candidates: Vec<&PathBuf> = pictures
            .iter()
            .filter(|p| !shown.contains(p) && !chosen.contains(p))
            .collect();
        if candidates.is_empty() {
            shown.clear();
            candidates = pictures.iter().filter(|p| !chosen.contains(p)).collect();
        }
        if let Some(path) = best_match(&candidates, screen, &size_of) {
            chosen.push(path);
        }
    }
    shown.extend(chosen.iter().cloned());
    chosen
}

/// Changes the wallpaper when it is due, or right away when `now` is set.
pub fn rotate(rotation: &Rotation, downloads: &Path, now: bool) -> Result<()> {
    let state_path = config_dir().join("rotation.json");
    let mut state: State = std::fs::read_to_string(&state_path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    let time = limits::now();
    // Schedulers are not punctual to the second.
    let elapsed = time.saturating_sub(state.changed_at) + 30;
    if !now && elapsed < rotation.seconds() {
        return Ok(());
    }

    let folder = if rotation.folder.trim().is_empty() {
        downloads
    } else {
        Path::new(rotation.folder.trim())
    };
    let folder = std::path::absolute(folder)?;
    let mut pictures = Vec::new();
    collect(&folder, 0, &mut pictures);
    if pictures.is_empty() {
        bail!("no JPEG or PNG image in {}", folder.display());
    }
    let random = RandomState::new();
    pictures.sort_by_cached_key(|p| random.hash_one(p));

    let mut screens = wallpaper::screens()?;
    if screens.is_empty() {
        screens.push((1920, 1080));
    }
    let chosen = choose(&pictures, &screens, &mut state.shown, |p| {
        image::image_dimensions(p).ok()
    });
    wallpaper::set(&chosen)?;
    state.changed_at = time;
    write_json("rotation.json", &state)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size_of(path: &Path) -> Option<(u32, u32)> {
        match path.to_str()? {
            "wide" | "wide2" => Some((3840, 2160)),
            "tall" => Some((1080, 1920)),
            _ => None,
        }
    }

    fn paths(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn each_screen_gets_a_picture_of_its_shape() {
        let mut shown = Vec::new();
        let chosen = choose(
            &paths(&["wide", "tall", "broken"]),
            &[(1080, 1920), (2560, 1440)],
            &mut shown,
            size_of,
        );
        assert_eq!(chosen, paths(&["tall", "wide"]));
    }

    #[test]
    fn pictures_come_back_only_once_all_were_shown() {
        let pictures = paths(&["wide", "wide2"]);
        let screen = [(1920, 1080)];
        let mut shown = Vec::new();
        assert_eq!(
            choose(&pictures, &screen, &mut shown, size_of),
            paths(&["wide"])
        );
        assert_eq!(
            choose(&pictures, &screen, &mut shown, size_of),
            paths(&["wide2"])
        );
        assert_eq!(
            choose(&pictures, &screen, &mut shown, size_of),
            paths(&["wide"])
        );
    }

    #[test]
    fn pictures_are_found_in_sub_folders() -> Result<()> {
        let root = std::env::temp_dir().join(format!("oxywall_rotate_{}", std::process::id()));
        std::fs::create_dir_all(root.join("sub"))?;
        std::fs::write(root.join("a.JPG"), "")?;
        std::fs::write(root.join("sub").join("b.png"), "")?;
        std::fs::write(root.join("c.txt"), "")?;
        let mut found = Vec::new();
        collect(&root, 0, &mut found);
        std::fs::remove_dir_all(root).ok();
        assert_eq!(found.len(), 2);
        Ok(())
    }
}
