use crate::config::{Rotation, config_dir, write_json};
use crate::limits;
use crate::platform::wallpaper;
use anyhow::{Result, bail};
use jiff::civil::{DateTime, date};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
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
        ["jpg", "jpeg", "png", "jxl"]
            .iter()
            .any(|wanted| e.eq_ignore_ascii_case(wanted))
    })
}

/// JPEG XL cannot be decoded here, so its size comes from a `_1920x1080` file name.
fn size_of_picture(path: &Path) -> Option<(u32, u32)> {
    if !path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("jxl"))
    {
        return image::image_dimensions(path).ok();
    }
    let named = path.file_stem().and_then(|stem| {
        let (width, height) = stem.to_str()?.rsplit('_').next()?.split_once('x')?;
        Some((width.parse().ok()?, height.parse().ok()?))
    });
    Some(named.unwrap_or((1, 1)))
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
        let unshown: Vec<&PathBuf> = pictures
            .iter()
            .filter(|p| !shown.contains(p) && !chosen.contains(p))
            .collect();
        let next = best_match(&unshown, screen, &size_of).or_else(|| {
            shown.clear();
            let all: Vec<&PathBuf> = pictures.iter().filter(|p| !chosen.contains(p)).collect();
            best_match(&all, screen, &size_of)
        });
        chosen.extend(next);
    }
    shown.extend(chosen.iter().cloned());
    chosen
}

/// The number of the day `time` belongs to, when days start `at` minutes after midnight.
fn day(time: DateTime, at: u32) -> i64 {
    let start = time.saturating_sub(SignedDuration::from_mins(at.into()));
    date(1970, 1, 1)
        .until(start.date())
        .map_or(0, |span| i64::from(span.get_days()))
}

fn local(seconds: u64) -> DateTime {
    let seconds = i64::try_from(seconds).unwrap_or_default();
    Timestamp::from_second(seconds)
        .unwrap_or_default()
        .to_zoned_datetime(TimeZone::system())
        .datetime()
}

fn is_due(rotation: &Rotation, changed_at: u64, time: u64) -> bool {
    // Schedulers are not punctual to the second.
    let time = time + 30;
    match rotation.time_of_day() {
        Some(at) => {
            day(local(time), at) - day(local(changed_at), at) >= i64::from(rotation.every.max(1))
        }
        None => time.saturating_sub(changed_at) >= rotation.seconds(),
    }
}

/// Changes the wallpaper when it is due, or right away when `now` is set.
pub fn rotate(rotation: &Rotation, downloads: &Path, now: bool) -> Result<()> {
    let state_path = config_dir().join("rotation.json");
    let mut state: State = std::fs::read_to_string(&state_path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    let time = limits::now();
    if !now && !is_due(rotation, state.changed_at, time) {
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
        bail!("no JPEG, PNG or JPEG XL image in {}", folder.display());
    }
    let random = RandomState::new();
    pictures.sort_by_cached_key(|p| random.hash_one(p));

    let mut screens = wallpaper::screens()?;
    if screens.is_empty() {
        screens.push((1920, 1080));
    }
    let chosen = choose(&pictures, &screens, &mut state.shown, size_of_picture);
    if chosen.is_empty() {
        bail!("no readable image in {}", folder.display());
    }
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
    fn an_unreadable_picture_does_not_stop_the_rotation() {
        let pictures = paths(&["wide", "broken"]);
        let mut shown = Vec::new();
        for _ in 0..3 {
            assert_eq!(
                choose(&pictures, &[(1920, 1080)], &mut shown, size_of),
                paths(&["wide"])
            );
        }
    }

    #[test]
    fn days_start_at_the_chosen_time() {
        let at = |text: &str| text.parse::<DateTime>().unwrap();
        let midnight = |text| day(at(text), 0);
        assert_eq!(
            midnight("2026-01-02T00:00:00") - midnight("2026-01-01T23:59:00"),
            1
        );
        let morning = |text| day(at(text), 8 * 60);
        assert_eq!(
            morning("2026-01-02T07:59:00"),
            morning("2026-01-01T08:00:00")
        );
        assert_eq!(
            morning("2026-01-02T08:00:00") - morning("2026-01-01T08:00:00"),
            1
        );
    }

    #[test]
    fn jpeg_xl_size_is_read_from_the_name() {
        let size = |name: &str| size_of_picture(Path::new(name));
        assert_eq!(size("nasa_1_1920x1080.jxl"), Some((1920, 1080)));
        assert_eq!(size("holidays.JXL"), Some((1, 1)));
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
