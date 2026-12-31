use crate::config::{AppConfig, Rotation, Sizes};
use crate::download::Event;
use crate::lang::Language;
use crate::limits::{Limits, Waits};
use std::collections::BTreeMap;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, mpsc};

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

/// The current or last download run.
#[derive(Default)]
pub(super) struct Download {
    pub(super) running: bool,
    pub(super) cancel: Arc<AtomicBool>,
    pub(super) log: Vec<String>,
    pub(super) rx: Option<mpsc::Receiver<Event>>,
    pub(super) waits: Waits,
    pub(super) progress: Progress,
}

#[derive(Default)]
pub(super) struct Progress {
    task: usize,
    tasks: usize,
    files: f32,
}

impl Progress {
    pub(super) fn follow(&mut self, event: &Event) {
        match *event {
            Event::Searching { index, total, .. } => {
                (self.task, self.tasks, self.files) = (index, total, 0.0);
            }
            Event::Saved { index, total, .. } => {
                self.files = index as f32 / total.max(1) as f32;
            }
            _ => {}
        }
    }

    pub(super) fn fraction(&self) -> f32 {
        if self.tasks == 0 {
            return 0.0;
        }
        (self.task.saturating_sub(1) as f32 + self.files) / self.tasks as f32
    }

    pub(super) fn label(&self) -> String {
        format!("{}/{}", self.task, self.tasks)
    }
}

impl Download {
    pub(super) fn with_log(log: Vec<String>) -> Self {
        Self {
            log,
            ..Self::default()
        }
    }
}
