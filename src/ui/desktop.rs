use super::OxywallApp;
use super::dialog::{Dialog, DialogKind, Done, path_row};
use crate::config::default_output_dir;
use crate::lang::fill;
use crate::platform::{keys, scheduler, wallpaper};
use crate::sources::Source;
use eframe::egui;
use std::path::Path;
use std::path::PathBuf;
use std::sync::mpsc;

pub(super) fn initial_output_dir(saved: Option<String>) -> String {
    saved.unwrap_or_else(|| default_output_dir().to_string_lossy().into_owned())
}

/// What only the desktop interface keeps track of.
pub(super) struct Platform {
    /// Whether the keys live in the system keyring rather than in a `.env` file.
    pub(super) keyring: bool,
    pub(super) dialog: Option<Dialog>,
    pub(super) applying: Option<mpsc::Receiver<Result<Done, String>>>,
    /// The state of the rotation being scheduled, to undo it when that fails.
    pub(super) scheduling: Option<bool>,
    pub(super) rotation_status: String,
    pub(super) detecting: Option<mpsc::Receiver<Vec<(u32, u32)>>>,
}

impl Platform {
    pub(super) fn new() -> Self {
        Self {
            keyring: keys::available(),
            dialog: None,
            applying: None,
            scheduling: None,
            rotation_status: String::new(),
            detecting: None,
        }
    }
}

impl OxywallApp {
    pub(super) fn start_platform(&mut self, ctx: &egui::Context, env_path: Option<String>) {
        if self.platform.keyring {
            for source in Source::ALL {
                if let Some(key) = source.env_var().and_then(keys::load) {
                    self.keys.insert(source, key);
                }
            }
        }
        if let Some(path) = env_path {
            self.import_env_file(Path::new(&path));
        }
        self.detect_screens(ctx);
        if self.settings.rotation.enabled && scheduler::packaged() {
            self.schedule_rotation(ctx);
        }
    }

    pub(super) fn poll_platform(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.poll_dialog(&ctx);
        self.poll_wallpaper();
        self.poll_screens();
    }

    pub(super) fn config_saved(&mut self) {}

    pub(super) fn rotation_supported(&self) -> bool {
        wallpaper::supported()
    }

    /// Returns the key to use instead, which only pasting provides.
    pub(super) fn key_button(&self, ui: &mut egui::Ui, enabled: bool, key: &str) -> Option<String> {
        let button = egui::Button::new(self.settings.language.text().copy);
        if ui.add_enabled(enabled, button).clicked() {
            ui.ctx().copy_text(key.to_string());
        }
        None
    }

    pub(super) fn key_link(&self, ui: &mut egui::Ui, source: Source) {
        if let Some(url) = source.key_url() {
            ui.hyperlink_to(self.settings.language.text().get_key, url);
        }
    }

    pub(super) fn keys_footer(&mut self, ui: &mut egui::Ui) {
        if !self.has_keys() {
            return;
        }
        let lang = self.settings.language.text();
        let label = if self.settings.env_path.is_empty() {
            lang.env_save
        } else {
            lang.env_update
        };
        if ui
            .add_enabled(self.platform.dialog.is_none(), egui::Button::new(label))
            .clicked()
        {
            let ctx = ui.ctx().clone();
            self.open_dialog(DialogKind::SaveEnv, &ctx);
        }
    }

    pub(super) fn keys_edited(&mut self, edited: Vec<Source>) {
        if self.platform.keyring {
            for source in edited {
                self.store_key(source);
            }
        }
    }

    pub(super) fn can_set_wallpaper(&self) -> bool {
        wallpaper::supported() && self.platform.applying.is_none()
    }

    pub(super) fn set_picture(&mut self, picture: PathBuf, ctx: &egui::Context) {
        self.apply_wallpaper(vec![picture], ctx);
    }

    pub(super) fn wallpaper_status(&self) -> &str {
        &self.platform.rotation_status
    }

    pub(super) fn wallpaper_button(&mut self, ui: &mut egui::Ui) {
        if !wallpaper::supported() {
            return;
        }
        let idle = self.platform.dialog.is_none() && self.platform.applying.is_none();
        let button = egui::Button::new(self.settings.language.text().set_wallpaper);
        if ui.add_enabled(idle, button).clicked() {
            let ctx = ui.ctx().clone();
            self.open_dialog(DialogKind::Wallpaper, &ctx);
        }
    }

    pub(super) fn download_panel(&mut self, ui: &mut egui::Ui) {
        self.download_tab(ui);
    }

    pub(super) fn limit_log(area: egui::ScrollArea) -> egui::ScrollArea {
        area
    }

    /// Asks the system in the background, as it can take a moment.
    pub(super) fn detect_screens(&mut self, ctx: &egui::Context) {
        if cfg!(any(test, feature = "screenshots")) {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.platform.detecting = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(wallpaper::screens().unwrap_or_default());
            ctx.request_repaint();
        });
    }

    pub(super) fn poll_screens(&mut self) {
        let Some(rx) = &self.platform.detecting else {
            return;
        };
        let detected = match rx.try_recv() {
            Err(mpsc::TryRecvError::Empty) => return,
            result => result.unwrap_or_default(),
        };
        self.platform.detecting = None;
        if self.settings.sizes.add_screens(&detected) {
            self.persist_config();
        }
    }

    /// Reads a `.env` file, and moves its keys to the keyring when there is one.
    pub(super) fn import_env_file(&mut self, path: &Path) {
        let found = self.load_env_file(path);
        if !self.platform.keyring || found.is_empty() {
            return;
        }
        let failed = found.into_iter().filter(|&s| !self.store_key(s)).count();
        if failed == 0 {
            self.settings.env_path.clear();
            self.persist_config();
            self.push_log(fill(
                self.settings.language.text().keys_imported,
                &[&path.display()],
            ));
        }
    }

    pub(super) fn store_key(&mut self, source: Source) -> bool {
        let Some(name) = source.env_var() else {
            return true;
        };
        let value = self.keys.get(&source).map_or("", |k| k.trim());
        match keys::store(name, value) {
            Ok(()) => true,
            Err(e) => {
                self.push_log(fill(
                    self.settings.language.text().save_failed,
                    &[&name, &e],
                ));
                false
            }
        }
    }

    pub(super) fn write_env_file(&mut self, path: &Path) {
        if self.save_env(path).is_ok() {
            if !self.platform.keyring {
                self.settings.env_path = path.to_string_lossy().into_owned();
            }
            self.persist_config();
            self.push_log(fill(
                self.settings.language.text().env_saved,
                &[&path.display()],
            ));
        } else {
            self.push_log(fill(
                self.settings.language.text().write_failed,
                &[&path.display()],
            ));
        }
    }

    pub(super) fn has_keys(&self) -> bool {
        self.keys.values().any(|k| !k.trim().is_empty())
    }

    pub(super) fn env_group(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let idle = self.platform.dialog.is_none();
        let lang = self.settings.language.text();

        ui.group(|ui| {
            ui.label(egui::RichText::new(lang.env_title).strong());
            let (_, browse) = path_row(
                ui,
                &mut self.settings.env_path,
                lang.env_hint,
                lang.browse,
                idle,
            );
            if browse {
                self.open_dialog(DialogKind::EnvFile, &ctx);
            }
        });
    }

    pub(super) fn rotation_group(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let idle = self.platform.dialog.is_none() && self.platform.applying.is_none();
        let lang = self.settings.language.text();

        ui.group(|ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new(lang.rotation_title).strong());
            let mut reschedule = false;
            ui.add_enabled_ui(idle, |ui| {
                ui.horizontal_wrapped(|ui| {
                    reschedule |= ui
                        .checkbox(&mut self.settings.rotation.enabled, lang.rotation_enable)
                        .changed();
                    let edited = self.interval(ui);
                    reschedule |= edited && self.settings.rotation.enabled;
                });
            });
            if reschedule {
                self.schedule_rotation(&ctx);
            }

            ui.label(lang.rotation_folder);
            let (edit, browse) = path_row(
                ui,
                &mut self.settings.rotation.folder,
                &self.settings.output_dir,
                lang.browse,
                idle,
            );
            if edit.lost_focus() {
                self.persist_config();
            }
            if browse {
                self.open_dialog(DialogKind::RotationFolder, &ctx);
            }
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(idle, egui::Button::new(lang.rotation_now))
                    .clicked()
                {
                    self.rotate_now(&ctx);
                }
                ui.label(&self.platform.rotation_status);
            });
        });
    }

    pub(super) fn output_group(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let idle = self.platform.dialog.is_none();
        let lang = self.settings.language.text();

        ui.group(|ui| {
            ui.label(egui::RichText::new(lang.output_title).strong());
            let (edit, browse) = path_row(
                ui,
                &mut self.settings.output_dir,
                lang.output_hint,
                lang.browse,
                idle,
            );
            if edit.lost_focus() {
                self.persist_config();
            }
            if browse {
                self.open_dialog(DialogKind::OutputDir, &ctx);
            }
        });
    }
}
