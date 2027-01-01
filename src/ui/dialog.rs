use super::OxywallApp;
use crate::lang::fill;
use crate::platform::{rotation, scheduler, wallpaper};
use eframe::egui;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError, mpsc};

#[derive(Clone, Copy)]
pub(super) enum DialogKind {
    EnvFile,
    OutputDir,
    SaveEnv,
    Wallpaper,
    RotationFolder,
}

/// What a background task achieved, to report it in the current language.
#[derive(Clone, Copy)]
pub(super) enum Done {
    Wallpaper,
    Scheduled,
    Unscheduled,
}

pub(super) struct Dialog {
    kind: DialogKind,
    result: Arc<Mutex<Option<Vec<PathBuf>>>>,
}

impl OxywallApp {
    pub(super) fn open_dialog(&mut self, kind: DialogKind, ctx: &egui::Context) {
        let result = Arc::new(Mutex::new(None));
        let result_clone = result.clone();
        let ctx = ctx.clone();
        let lang = self.settings.language.text();
        let output_dir = self.settings.output_dir.clone();
        std::thread::spawn(move || {
            let dialog = rfd::FileDialog::new();
            let picked: Vec<PathBuf> = match kind {
                DialogKind::EnvFile => dialog
                    .add_filter(lang.dialog_env_filter, &["env", "txt"])
                    .set_title(lang.dialog_open_env)
                    .pick_file()
                    .into_iter()
                    .collect(),
                DialogKind::OutputDir => dialog
                    .set_title(lang.dialog_output)
                    .pick_folder()
                    .into_iter()
                    .collect(),
                DialogKind::SaveEnv => dialog
                    .set_title(lang.dialog_save_env)
                    .set_file_name(".env")
                    .save_file()
                    .into_iter()
                    .collect(),
                DialogKind::Wallpaper => dialog
                    .set_title(lang.set_wallpaper)
                    .set_directory(output_dir)
                    .add_filter("JPEG, PNG, JPEG XL", &["jpg", "jpeg", "png", "jxl"])
                    .pick_files()
                    .unwrap_or_default(),
                DialogKind::RotationFolder => dialog
                    .set_title(lang.rotation_folder)
                    .pick_folder()
                    .into_iter()
                    .collect(),
            };
            *result_clone.lock().unwrap_or_else(PoisonError::into_inner) = Some(picked);
            ctx.request_repaint();
        });
        self.platform.dialog = Some(Dialog { kind, result });
    }

    pub(super) fn poll_dialog(&mut self, ctx: &egui::Context) {
        let Some(dialog) = &self.platform.dialog else {
            return;
        };
        let result = dialog.result.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(picked) = result.clone() else {
            return;
        };
        drop(result);
        let kind = dialog.kind;
        self.platform.dialog = None;
        if matches!(kind, DialogKind::Wallpaper) {
            self.apply_wallpaper(picked, ctx);
            return;
        }
        let Some(path) = picked.into_iter().next() else {
            return;
        };
        match kind {
            DialogKind::EnvFile => {
                self.import_env_file(&path);
                self.persist_config();
            }
            DialogKind::OutputDir => {
                self.settings.output_dir = path.to_string_lossy().into_owned();
                self.persist_config();
            }
            DialogKind::SaveEnv => self.write_env_file(&path),
            DialogKind::Wallpaper => {}
            DialogKind::RotationFolder => {
                self.settings.rotation.folder = path.to_string_lossy().into_owned();
                self.persist_config();
            }
        }
    }
}

impl OxywallApp {
    pub(super) fn apply_wallpaper(&mut self, images: Vec<PathBuf>, ctx: &egui::Context) {
        if images.is_empty() {
            return;
        }
        self.in_background(ctx, move || {
            wallpaper::set(&images).map(|()| Done::Wallpaper)
        });
    }

    pub(super) fn schedule_rotation(&mut self, ctx: &egui::Context) {
        self.persist_config();
        let rotation = self.settings.rotation.clone();
        self.platform.scheduling = Some(rotation.enabled);
        self.in_background(ctx, move || {
            scheduler::apply(&rotation).map(|()| {
                if rotation.enabled {
                    Done::Scheduled
                } else {
                    Done::Unscheduled
                }
            })
        });
    }

    pub(super) fn rotate_now(&mut self, ctx: &egui::Context) {
        self.persist_config();
        let settings = self.settings.rotation.clone();
        let downloads = PathBuf::from(&self.settings.output_dir);
        self.in_background(ctx, move || {
            rotation::rotate(&settings, &downloads, true).map(|()| Done::Wallpaper)
        });
    }

    fn in_background(
        &mut self,
        ctx: &egui::Context,
        task: impl FnOnce() -> anyhow::Result<Done> + Send + 'static,
    ) {
        let (tx, rx) = mpsc::channel();
        self.platform.applying = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(task().map_err(|e| format!("{e:#}")));
            ctx.request_repaint();
        });
    }

    pub(super) fn poll_wallpaper(&mut self) {
        let Some(rx) = &self.platform.applying else {
            return;
        };
        let result = match rx.try_recv() {
            Err(mpsc::TryRecvError::Empty) => return,
            Ok(result) => result,
            Err(e) => Err(e.to_string()),
        };
        self.platform.applying = None;
        if let Some(enabled) = self.platform.scheduling.take()
            && result.is_err()
        {
            self.settings.rotation.enabled = !enabled;
            self.persist_config();
        }
        let lang = self.settings.language.text();
        let message = match result {
            Ok(Done::Wallpaper) => lang.wallpaper_set.to_string(),
            Ok(Done::Scheduled) => lang.rotation_on.to_string(),
            Ok(Done::Unscheduled) => lang.rotation_off.to_string(),
            Err(e) => fill(lang.wallpaper_failed, &[("error", &e)]),
        };
        self.platform.rotation_status.clone_from(&message);
        self.download.push(message);
    }
}

pub(super) fn path_row(
    ui: &mut egui::Ui,
    value: &mut String,
    hint: &str,
    browse_label: &str,
    enabled: bool,
) -> (egui::Response, bool) {
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let browse = ui
                .add_enabled(enabled, egui::Button::new(browse_label))
                .clicked();
            let edit = ui.add(
                egui::TextEdit::singleline(value)
                    .hint_text(hint)
                    .desired_width(f32::INFINITY),
            );
            (edit, browse)
        })
        .inner
    })
    .inner
}
