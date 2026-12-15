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
