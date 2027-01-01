use crate::config::{AppConfig, Rotation, Sizes};
use crate::lang::Language;
use crate::limits::Limits;
use std::collections::BTreeMap;

/// What the user chose, saved in `config.json`.
pub(super) struct Settings {
    pub(super) dark_mode: bool,
    pub(super) language: Language,
    pub(super) lang_auto: bool,
    pub(super) env_path: String,
    pub(super) output_dir: String,
    pub(super) sizes: Sizes,
    pub(super) enabled: BTreeMap<String, bool>,
    pub(super) limits: Limits,
    pub(super) rotation: Rotation,
    pub(super) storage_gb: u32,
}

impl Settings {
    pub(super) fn to_config(&self) -> AppConfig {
        AppConfig {
            output_dir: Some(self.output_dir.clone()),
            env_path: (!self.env_path.is_empty()).then(|| self.env_path.clone()),
            sizes: self.sizes.clone(),
            language: self.language,
            lang_auto: self.lang_auto,
            limits: self.limits.clone(),
            sources: self.enabled.clone(),
            rotation: self.rotation.clone(),
            light_theme: !self.dark_mode,
            storage_gb: self.storage_gb,
        }
    }
}
