use crate::lang::Language;
use crate::limits::Limits;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
#[cfg(not(target_os = "android"))]
use std::path::Path;
use std::path::PathBuf;

pub(crate) const RATIOS: [(&str, [(u32, u32); 3]); 5] = [
    ("16/9", [(1920, 1080), (2560, 1440), (3840, 2160)]),
    ("16/10", [(1920, 1200), (2560, 1600), (3840, 2400)]),
    ("21/9", [(2560, 1080), (3440, 1440), (5120, 2160)]),
    ("32/9", [(3840, 1080), (5120, 1440), (7680, 2160)]),
    ("3/2", [(2160, 1440), (3000, 2000), (3840, 2560)]),
];

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub(crate) struct Sizes {
    pub(crate) selected: Vec<(u32, u32)>,
    pub(crate) custom: bool,
    pub(crate) custom_width: u32,
    pub(crate) custom_height: u32,
    pub(crate) exact_only: bool,
    /// Screen sizes already seen, so that unticking one is remembered.
    pub(crate) screens: Vec<(u32, u32)>,
    #[serde(skip_serializing)]
    full_hd: Option<bool>,
    #[serde(skip_serializing)]
    qhd: Option<bool>,
    #[serde(skip_serializing)]
    uhd: Option<bool>,
}

impl Default for Sizes {
    fn default() -> Self {
        Self {
            selected: vec![(1920, 1080), (3840, 2160)],
            custom: false,
            custom_width: 3440,
            custom_height: 1440,
            exact_only: false,
            screens: Vec::new(),
            full_hd: None,
            qhd: None,
            uhd: None,
        }
    }
}

impl Sizes {
    pub(crate) fn migrated(mut self) -> Self {
        if self.full_hd.is_some() || self.qhd.is_some() || self.uhd.is_some() {
            self.selected.clear();
            for (flag, size) in [
                (self.full_hd, (1920, 1080)),
                (self.qhd, (2560, 1440)),
                (self.uhd, (3840, 2160)),
            ] {
                if flag.unwrap_or(false) {
                    self.selected.push(size);
                }
            }
            self.full_hd = None;
            self.qhd = None;
            self.uhd = None;
        }
        self
    }

    pub(crate) fn toggle(&mut self, size: (u32, u32), on: bool) {
        self.selected.retain(|&s| s != size);
        if on {
            self.selected.push(size);
        }
    }

    /// Ticks the screens seen for the first time, in place of the sizes nobody chose.
    /// Returns whether anything changed.
    pub(crate) fn add_screens(&mut self, detected: &[(u32, u32)]) -> bool {
        let new: Vec<_> = detected
            .iter()
            .copied()
            .filter(|s| !self.screens.contains(s))
            .collect();
        if new.is_empty() {
            return false;
        }
        if self.screens.is_empty() && self.selected == Self::default().selected {
            self.selected.clear();
        }
        for size in new {
            self.toggle(size, true);
            if !self.screens.contains(&size) {
                self.screens.push(size);
            }
        }
        true
    }

    /// Screen sizes and selected sizes that have no preset checkbox.
    pub(crate) fn other_sizes(&self) -> Vec<(u32, u32)> {
        let mut list: Vec<_> = self
            .screens
            .iter()
            .chain(&self.selected)
            .copied()
            .filter(|size| !RATIOS.iter().any(|(_, sizes)| sizes.contains(size)))
            .collect();
        list.sort_unstable();
        list.dedup();
        list
    }

    pub(crate) fn targets(&self) -> Vec<(u32, u32)> {
        let mut list = self.selected.clone();
        if self.custom {
            list.push((self.custom_width, self.custom_height));
        }
        list.sort_by_key(|&(w, h)| std::cmp::Reverse(w as u64 * h as u64));
        list.dedup();
        list
    }
}

#[derive(Clone)]
pub(crate) struct SizeFilter {
    pub(crate) targets: Vec<(u32, u32)>,
    pub(crate) exact_only: bool,
}

impl SizeFilter {
    pub(crate) fn smallest(&self) -> Option<(u32, u32)> {
        self.targets
            .iter()
            .copied()
            .min_by_key(|&(w, h)| w as u64 * h as u64)
    }

    pub(crate) fn pick(&self, width: u32, height: u32) -> Option<(u32, u32)> {
        self.targets.iter().copied().find(|&(w, h)| {
            if self.exact_only {
                width == w && height == h
            } else {
                width >= w && height >= h
            }
        })
    }

    pub(crate) fn orientation(&self) -> Option<&'static str> {
        if self.targets.iter().all(|(w, h)| w >= h) {
            Some("landscape")
        } else if self.targets.iter().all(|(w, h)| h > w) {
            Some("portrait")
        } else {
            None
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Unit {
    #[default]
    Minutes,
    Hours,
    Days,
}

impl Unit {
    pub(crate) fn max(self) -> u32 {
        match self {
            Unit::Minutes => 59,
            Unit::Hours => 23,
            Unit::Days => 7,
        }
    }

    fn seconds(self) -> u64 {
        match self {
            Unit::Minutes => 60,
            Unit::Hours => 3600,
            Unit::Days => 86_400,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub(crate) struct Rotation {
    pub(crate) enabled: bool,
    pub(crate) every: u32,
    pub(crate) unit: Unit,
    /// Minutes after midnight at which an interval in days changes the wallpaper.
    pub(crate) at: u32,
    /// Empty to rotate the downloaded wallpapers.
    pub(crate) folder: String,
}

impl Default for Rotation {
    fn default() -> Self {
        Self {
            enabled: false,
            every: 10,
            unit: Unit::Minutes,
            at: 0,
            folder: String::new(),
        }
    }
}

impl Rotation {
    pub(crate) fn seconds(&self) -> u64 {
        u64::from(self.every.clamp(1, self.unit.max())) * self.unit.seconds()
    }

    /// The fixed time of day of the changes, which only an interval in days has.
    pub(crate) fn time_of_day(&self) -> Option<u32> {
        (self.unit == Unit::Days).then(|| self.at.min(24 * 60 - 1))
    }
}

#[derive(Serialize, Deserialize)]
pub(crate) struct AppConfig {
    pub(crate) output_dir: Option<String>,
    pub(crate) env_path: Option<String>,
    #[serde(default)]
    pub(crate) sizes: Sizes,
    #[serde(default)]
    pub(crate) language: Language,
    #[serde(default)]
    pub(crate) lang_auto: bool,
    #[serde(default)]
    pub(crate) limits: Limits,
    #[serde(default)]
    pub(crate) sources: BTreeMap<String, bool>,
    #[serde(default)]
    pub(crate) rotation: Rotation,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            output_dir: None,
            env_path: None,
            sizes: Sizes::default(),
            language: Language::default(),
            lang_auto: true,
            limits: Limits::default(),
            sources: BTreeMap::new(),
            rotation: Rotation::default(),
        }
    }
}

/// The executable's directory when it is writable (portable use),
/// otherwise None (MSIX, Flatpak, Program Files).
#[cfg(not(target_os = "android"))]
fn portable_root() -> Option<PathBuf> {
    static ROOT: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    ROOT.get_or_init(|| {
        let root = std::env::current_exe().ok()?.parent()?.to_path_buf();
        is_writable(&root.join("oxywall_config")).then_some(root)
    })
    .clone()
}

#[cfg(not(target_os = "android"))]
fn is_writable(dir: &Path) -> bool {
    let probe = dir.join(".write_test");
    let ok = std::fs::create_dir_all(dir).is_ok() && std::fs::write(&probe, b"").is_ok();
    let _ = std::fs::remove_file(probe);
    ok
}

#[cfg(not(target_os = "android"))]
pub(crate) fn config_dir() -> PathBuf {
    if cfg!(test) {
        return std::env::temp_dir().join(format!("oxywall_test_{}", std::process::id()));
    }
    match portable_root() {
        Some(root) => root.join("oxywall_config"),
        None => dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("oxywall"),
    }
}

#[cfg(not(target_os = "android"))]
pub(crate) fn default_output_dir() -> PathBuf {
    match portable_root() {
        Some(root) => root.join("wallpapers"),
        None => dirs::picture_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Oxywall"),
    }
}

#[cfg(target_os = "android")]
pub(crate) fn config_dir() -> PathBuf {
    crate::android::data_dir().join("oxywall_config")
}

pub(crate) fn write_json<T: Serialize>(name: &str, value: &T) -> Result<()> {
    let dir = config_dir();
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join(name), serde_json::to_string_pretty(value)?)?;
    Ok(())
}

pub(crate) fn load_config() -> AppConfig {
    std::fs::read_to_string(config_dir().join("config.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_sizes_are_full_hd_and_uhd() {
        assert_eq!(Sizes::default().targets(), vec![(3840, 2160), (1920, 1080)]);
    }

    #[test]
    fn targets_are_sorted_from_largest_and_deduplicated() {
        let sizes = Sizes {
            selected: vec![(1920, 1080), (3840, 2160), (2560, 1440)],
            custom: true,
            custom_width: 2560,
            custom_height: 1440,
            ..Sizes::default()
        };
        assert_eq!(
            sizes.targets(),
            vec![(3840, 2160), (2560, 1440), (1920, 1080)]
        );
    }

    #[test]
    fn new_screens_are_ticked_once() {
        let mut sizes = Sizes::default();
        assert!(sizes.add_screens(&[(2560, 1440), (1366, 768), (2560, 1440)]));
        assert_eq!(sizes.targets(), vec![(2560, 1440), (1366, 768)]);
        assert_eq!(sizes.other_sizes(), vec![(1366, 768)]);
        sizes.toggle((1366, 768), false);
        assert!(!sizes.add_screens(&[(2560, 1440), (1366, 768)]));
        assert_eq!(sizes.selected, vec![(2560, 1440)]);
        assert_eq!(sizes.other_sizes(), vec![(1366, 768)]);
    }

    #[test]
    fn a_new_screen_keeps_the_chosen_sizes() {
        let mut sizes = Sizes {
            selected: vec![(1920, 1200)],
            ..Sizes::default()
        };
        assert!(sizes.add_screens(&[(3840, 2160)]));
        assert_eq!(sizes.selected, vec![(1920, 1200), (3840, 2160)]);
    }

    #[test]
    fn custom_size_is_ignored_when_disabled() {
        let sizes = Sizes {
            selected: vec![(1920, 1080)],
            custom: false,
            ..Sizes::default()
        };
        assert_eq!(sizes.targets(), vec![(1920, 1080)]);
    }

    #[test]
    fn targets_can_be_empty() {
        let sizes = Sizes {
            selected: Vec::new(),
            ..Sizes::default()
        };
        assert!(sizes.targets().is_empty());
    }

    #[test]
    fn toggle_adds_once_and_removes() {
        let mut sizes = Sizes {
            selected: Vec::new(),
            ..Sizes::default()
        };
        sizes.toggle((1920, 1080), true);
        sizes.toggle((1920, 1080), true);
        assert_eq!(sizes.selected, vec![(1920, 1080)]);
        sizes.toggle((1920, 1080), false);
        assert!(sizes.selected.is_empty());
    }

    #[test]
    fn legacy_flags_are_migrated_to_sizes() {
        let sizes = Sizes {
            full_hd: Some(true),
            qhd: Some(false),
            uhd: Some(true),
            ..Sizes::default()
        }
        .migrated();
        assert_eq!(sizes.selected, vec![(1920, 1080), (3840, 2160)]);
        assert!(sizes.full_hd.is_none() && sizes.qhd.is_none() && sizes.uhd.is_none());
    }

    #[test]
    fn legacy_flags_all_off_migrate_to_nothing() {
        let sizes = Sizes {
            full_hd: Some(false),
            ..Sizes::default()
        }
        .migrated();
        assert!(sizes.selected.is_empty());
    }

    #[test]
    fn migration_leaves_current_config_untouched() {
        let sizes = Sizes {
            selected: vec![(2560, 1440)],
            ..Sizes::default()
        }
        .migrated();
        assert_eq!(sizes.selected, vec![(2560, 1440)]);
    }

    #[test]
    fn legacy_json_is_migrated_end_to_end() -> anyhow::Result<()> {
        let config: AppConfig = serde_json::from_str(
            r#"{"output_dir":null,"env_path":null,"sizes":{"full_hd":false,"qhd":true,"uhd":false}}"#,
        )?;
        assert_eq!(config.sizes.migrated().selected, vec![(2560, 1440)]);
        Ok(())
    }

    #[test]
    fn migrated_flags_are_not_written_back() -> anyhow::Result<()> {
        let json = serde_json::to_string(&Sizes::default().migrated())?;
        assert!(!json.contains("full_hd") && !json.contains("qhd") && !json.contains("uhd"));
        Ok(())
    }

    #[test]
    fn app_config_defaults_apply_to_missing_fields() -> anyhow::Result<()> {
        let config: AppConfig = serde_json::from_str(r#"{"output_dir":"x","env_path":null}"#)?;
        assert_eq!(config.output_dir.as_deref(), Some("x"));
        assert_eq!(config.sizes.selected, Sizes::default().selected);
        assert!(config.sources.is_empty());
        Ok(())
    }

    fn filter(targets: &[(u32, u32)], exact_only: bool) -> SizeFilter {
        SizeFilter {
            targets: targets.to_vec(),
            exact_only,
        }
    }

    #[test]
    fn pick_returns_the_largest_target_that_fits() {
        let filter = filter(&[(3840, 2160), (1920, 1080)], false);
        assert_eq!(filter.pick(4000, 3000), Some((3840, 2160)));
        assert_eq!(filter.pick(2560, 1440), Some((1920, 1080)));
        assert_eq!(filter.pick(1920, 1080), Some((1920, 1080)));
        assert_eq!(filter.pick(1920, 1000), None);
    }

    #[test]
    fn pick_requires_both_dimensions() {
        let filter = filter(&[(1920, 1080)], false);
        assert_eq!(filter.pick(1920, 1079), None);
        assert_eq!(filter.pick(1919, 1080), None);
    }

    #[test]
    fn pick_with_exact_only_needs_an_exact_match() {
        let filter = filter(&[(3840, 2160), (1920, 1080)], true);
        assert_eq!(filter.pick(1920, 1080), Some((1920, 1080)));
        assert_eq!(filter.pick(2560, 1440), None);
    }

    #[test]
    fn smallest_picks_the_lowest_pixel_count() {
        assert_eq!(
            filter(&[(3840, 2160), (1920, 1080), (2560, 1080)], false).smallest(),
            Some((1920, 1080))
        );
        assert_eq!(filter(&[], false).smallest(), None);
    }

    #[test]
    fn orientation_follows_the_targets() {
        assert_eq!(
            filter(&[(1920, 1080)], false).orientation(),
            Some("landscape")
        );
        assert_eq!(
            filter(&[(1080, 1920)], false).orientation(),
            Some("portrait")
        );
        assert_eq!(
            filter(&[(1080, 1080)], false).orientation(),
            Some("landscape")
        );
        assert_eq!(
            filter(&[(1920, 1080), (1080, 1920)], false).orientation(),
            None
        );
    }
}
