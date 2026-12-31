use super::OxywallApp;
use crate::config::{config_dir, write_json};
use crate::lang::fill;
use crate::platform::android;
use crate::sources::Source;
use eframe::egui;
use std::path::PathBuf;

/// The folder is fixed on Android.
pub(super) fn initial_output_dir(_saved: Option<String>) -> String {
    android::pictures_dir()
        .join("Oxywall")
        .to_string_lossy()
        .into_owned()
}

/// What only the Android interface keeps track of.
pub(super) struct Platform {
    /// Sizes of the system bars, and when they were last read.
    pub(super) insets: ([i32; 4], f64),
    pub(super) status: String,
}

impl Platform {
    pub(super) fn new() -> Self {
        Self {
            insets: ([0; 4], 0.0),
            status: String::new(),
        }
    }
}

impl OxywallApp {
    pub(super) fn start_platform(&mut self, _ctx: &egui::Context, _env_path: Option<String>) {
        let _ = self.load_env_file(&config_dir().join(".env"));
        if self
            .settings
            .sizes
            .add_screens(&Vec::from_iter(android::screen_size()))
        {
            self.persist_config();
        }
        self.write_live_settings();
    }

    pub(super) fn poll_platform(&mut self, ui: &mut egui::Ui) {
        self.system_bars(ui);
        let ctx = ui.ctx().clone();
        self.poll_android(&ctx);
    }

    pub(super) fn config_saved(&mut self) {
        self.write_live_settings();
    }

    pub(super) fn env_group(&mut self, _ui: &mut egui::Ui) {}

    pub(super) fn rotation_supported(&self) -> bool {
        true
    }

    /// Returns the key to use instead, which only pasting provides.
    pub(super) fn key_button(
        &self,
        ui: &mut egui::Ui,
        enabled: bool,
        _key: &str,
    ) -> Option<String> {
        let button = egui::Button::new(self.settings.language.text().paste);
        if ui.add_enabled(enabled, button).clicked()
            && let Some(text) = android::clipboard_text()
        {
            return Some(text.trim().to_string());
        }
        None
    }

    pub(super) fn key_link(&self, _ui: &mut egui::Ui, _source: Source) {}

    pub(super) fn keys_footer(&mut self, _ui: &mut egui::Ui) {}

    pub(super) fn keys_edited(&mut self, edited: Vec<Source>) {
        if !edited.is_empty() {
            self.save_keys();
        }
    }

    pub(super) fn can_set_wallpaper(&self) -> bool {
        true
    }

    pub(super) fn set_picture(&mut self, picture: PathBuf, _ctx: &egui::Context) {
        android::apply_wallpaper(&picture);
    }

    pub(super) fn wallpaper_status(&self) -> &str {
        &self.platform.status
    }

    pub(super) fn wallpaper_button(&mut self, _ui: &mut egui::Ui) {}

    pub(super) fn download_panel(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical()
            .auto_shrink([false; 2])
            .show(ui, |ui| self.download_tab(ui));
    }

    pub(super) fn limit_log(area: egui::ScrollArea) -> egui::ScrollArea {
        area.max_height(240.0)
    }

    pub(super) fn save_keys(&mut self) {
        let dir = config_dir();
        let path = dir.join(".env");
        let saved = std::fs::create_dir_all(&dir).and_then(|()| self.save_env(&path));
        if saved.is_err() {
            self.push_log(fill(
                self.settings.language.text().write_failed,
                &[&path.display()],
            ));
        }
    }

    /// What the live wallpaper reads.
    pub(super) fn write_live_settings(&mut self) {
        let folder = match self.settings.rotation.folder.as_str() {
            "" => &self.settings.output_dir,
            folder => folder,
        };
        let settings = serde_json::json!({
            "seconds": self.settings.rotation.seconds(),
            "at": self.settings.rotation.time_of_day(),
            "folder": folder,
        });
        if let Err(e) = write_json("live.json", &settings) {
            self.push_log(fill(
                self.settings.language.text().save_failed,
                &[&"live.json", &e],
            ));
        }
    }

    pub(super) fn poll_android(&mut self, ctx: &egui::Context) {
        if let Some(folder) = android::take_folder() {
            self.settings.rotation.folder = folder;
            self.persist_config();
        }
        if let Some(result) = android::take_result() {
            let lang = self.settings.language.text();
            self.platform.status = if result == "ok" {
                lang.wallpaper_set.to_string()
            } else {
                fill(lang.wallpaper_failed, &[&result])
            };
            self.push_log(self.platform.status.clone());
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(500));
    }

    fn system_bars(&mut self, ui: &mut egui::Ui) {
        let time = ui.input(|i| i.time);
        if (self.platform.insets.1 == 0.0 || time - self.platform.insets.1 > 0.5)
            && let Some(insets) = android::system_insets()
        {
            self.platform.insets = (insets, time);
        }
        let scale = ui.ctx().pixels_per_point();
        let [left, top, right, bottom] = self.platform.insets.0.map(|v| v as f32 / scale);
        let frame = egui::Frame::new().fill(ui.visuals().panel_fill);
        for (panel, size) in [
            (egui::Panel::top("inset_top"), top),
            (egui::Panel::bottom("inset_bottom"), bottom),
            (egui::Panel::left("inset_left"), left),
            (egui::Panel::right("inset_right"), right),
        ] {
            panel
                .frame(frame)
                .exact_size(size)
                .resizable(false)
                .show_separator_line(false)
                .show(ui, |_| {});
        }
    }

    pub(super) fn rotation_group(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.language.text();

        ui.group(|ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new(lang.rotation_title).strong());
            let edited = ui
                .horizontal_wrapped(|ui| {
                    ui.label(lang.rotation_enable);
                    self.interval(ui)
                })
                .inner;
            if edited {
                self.persist_config();
            }
            ui.label(lang.rotation_folder);
            ui.horizontal_wrapped(|ui| {
                if ui.button(lang.browse).clicked() {
                    android::pick_folder();
                }
                if !self.settings.rotation.folder.is_empty() {
                    let name = self
                        .settings
                        .rotation
                        .folder
                        .rsplit('/')
                        .next()
                        .unwrap_or_default();
                    ui.label(name.replace("%3A", ":").replace("%2F", "/"));
                    if ui.button("✖").clicked() {
                        self.settings.rotation.folder.clear();
                        self.persist_config();
                    }
                }
            });
            if ui.button(lang.live_wallpaper).clicked() {
                self.persist_config();
                if let Some(e) = android::open_live_wallpaper() {
                    self.platform.status = fill(lang.wallpaper_failed, &[&e]);
                }
            }
            if ui.button(lang.set_wallpaper).clicked() {
                android::pick_wallpaper();
            }
            ui.label(&self.platform.status);
        });
    }

    pub(super) fn output_group(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.language.text();

        ui.group(|ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new(lang.output_title).strong());
            ui.label(&self.settings.output_dir);
        });
    }
}
