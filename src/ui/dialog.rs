use super::OxywallApp;
use eframe::egui;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy)]
pub(super) enum DialogKind {
    EnvFile,
    OutputDir,
    SaveEnv,
}

pub(super) struct Dialog {
    kind: DialogKind,
    result: Arc<Mutex<Option<Option<PathBuf>>>>,
}

impl OxywallApp {
    pub(super) fn open_dialog(&mut self, kind: DialogKind, ctx: &egui::Context) {
        let result = Arc::new(Mutex::new(None));
        let result_clone = result.clone();
        let ctx = ctx.clone();
        let lang = self.language.text();
        std::thread::spawn(move || {
            let dialog = rfd::FileDialog::new();
            let picked = match kind {
                DialogKind::EnvFile => dialog
                    .add_filter(lang.dialog_env_filter, &["env", "txt"])
                    .set_title(lang.dialog_open_env)
                    .pick_file(),
                DialogKind::OutputDir => dialog.set_title(lang.dialog_output).pick_folder(),
                DialogKind::SaveEnv => dialog
                    .set_title(lang.dialog_save_env)
                    .set_file_name(".env")
                    .save_file(),
            };
            *result_clone.lock().unwrap() = Some(picked);
            ctx.request_repaint();
        });
        self.dialog = Some(Dialog { kind, result });
    }

    pub(super) fn poll_dialog(&mut self) {
        let Some(dialog) = &self.dialog else { return };
        let Some(picked) = dialog.result.lock().unwrap().clone() else {
            return;
        };
        let kind = dialog.kind;
        self.dialog = None;
        let Some(path) = picked else { return };
        match kind {
            DialogKind::EnvFile => {
                self.load_env_file(&path);
                self.persist_config();
            }
            DialogKind::OutputDir => {
                self.output_dir = path.to_string_lossy().into_owned();
                self.persist_config();
            }
            DialogKind::SaveEnv => self.write_env_file(&path),
        }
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
