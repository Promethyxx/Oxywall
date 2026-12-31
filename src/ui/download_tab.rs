use super::OxywallApp;
#[cfg(not(target_os = "android"))]
use super::dialog::{DialogKind, path_row};
use crate::config::{RATIOS, SizeFilter};
use crate::download::{Job, MAX_PAGES, run_download};
use crate::lang::fill;
use crate::limits::{self, format_wait};
use crate::themes::selected_queries;
use eframe::egui;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;

const MAX_LOG_LINES: usize = 500;

impl OxywallApp {
    fn start_download(&mut self, ctx: &egui::Context) {
        self.persist_config();
        self.cancel = Arc::new(AtomicBool::new(false));
        let job = Job {
            queries: selected_queries(&self.themes),
            keys: self.keys(),
            filter: SizeFilter {
                targets: self.sizes.targets(),
            },
            output_dir: PathBuf::from(&self.output_dir),
            cancel: self.cancel.clone(),
            limits: self.limits.clone(),
            waits: self.waits.clone(),
        };

        let (tx, rx) = mpsc::channel();
        self.log_rx = Some(rx);
        self.is_running = true;
        self.log_lines.clear();
        self.push_log(fill(self.language.text().output_dir, &[&self.output_dir]));

        let ctx = ctx.clone();
        std::thread::spawn(move || {
            run_download(job, |event| {
                let _ = tx.send(event);
                ctx.request_repaint();
            });
        });
    }

    pub(super) fn drain_log(&mut self) {
        loop {
            let Some(rx) = &self.log_rx else { return };
            match rx.try_recv() {
                Ok(event) => self.push_log(event.text(self.language.text())),
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.is_running = false;
                    self.log_rx = None;
                    break;
                }
            }
        }
    }

    pub(super) fn push_log(&mut self, line: String) {
        self.log_lines.push(line);
        let excess = self.log_lines.len().saturating_sub(MAX_LOG_LINES);
        self.log_lines.drain(..excess);
    }

    fn limited_sources(&self, ui: &mut egui::Ui) {
        let Ok(waits) = self.waits.lock() else { return };
        let now = limits::now();
        let pending: Vec<String> = waits
            .iter()
            .filter(|&(_, &until)| until > now)
            .map(|(name, &until)| format!("⏳ {}: {}", name, format_wait(until - now)))
            .collect();
        if pending.is_empty() {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            for text in pending {
                ui.colored_label(ui.visuals().warn_fg_color, text);
            }
        });
        ui.ctx().request_repaint_after(Duration::from_secs(1));
    }

    #[cfg(not(target_os = "android"))]
    fn output_group(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let idle = self.dialog.is_none();
        let lang = self.language.text();

        ui.group(|ui| {
            ui.label(egui::RichText::new(lang.output_title).strong());
            let (edit, browse) = path_row(
                ui,
                &mut self.output_dir,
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

    #[cfg(target_os = "android")]
    fn output_group(&self, ui: &mut egui::Ui) {
        let lang = self.language.text();

        ui.group(|ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new(lang.output_title).strong());
            ui.label(&self.output_dir);
        });
    }

    pub(super) fn download_tab(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let lang = self.language.text();

        self.output_group(ui);

        ui.group(|ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new(lang.sizes).strong());
            let mut changed = false;
            for (ratio, sizes) in RATIOS {
                ui.horizontal_wrapped(|ui| {
                    ui.add_sized([48.0, 20.0], egui::Label::new(ratio));
                    for size in sizes {
                        let mut on = self.sizes.selected.contains(&size);
                        if ui
                            .checkbox(&mut on, format!("{}×{}", size.0, size.1))
                            .changed()
                        {
                            self.sizes.toggle(size, on);
                            changed = true;
                        }
                    }
                });
            }
            let others = self.sizes.other_sizes();
            if !others.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.add_sized([48.0, 20.0], egui::Label::new("🖥"));
                    for size in others {
                        let mut on = self.sizes.selected.contains(&size);
                        if ui
                            .checkbox(&mut on, format!("{}×{}", size.0, size.1))
                            .changed()
                        {
                            self.sizes.toggle(size, on);
                            changed = true;
                        }
                    }
                });
            }
            ui.horizontal(|ui| {
                changed |= ui.checkbox(&mut self.sizes.custom, lang.custom).changed();
                ui.add_enabled_ui(self.sizes.custom, |ui| {
                    changed |= ui
                        .add(egui::DragValue::new(&mut self.sizes.custom_width).range(320..=15360))
                        .changed();
                    ui.label("×");
                    changed |= ui
                        .add(egui::DragValue::new(&mut self.sizes.custom_height).range(320..=15360))
                        .changed();
                });
            });
            if changed {
                self.persist_config();
            }
        });

        let selected = selected_queries(&self.themes).len();
        let daily = self.keys().iter().any(|(source, _)| source.is_daily());
        let problem = if selected == 0 && !daily {
            Some(lang.need_sub)
        } else if self.sizes.targets().is_empty() {
            Some(lang.need_size)
        } else if self.keys().is_empty() {
            Some(lang.need_source)
        } else {
            None
        };

        ui.horizontal_wrapped(|ui| {
            let label = if self.is_running {
                lang.running
            } else {
                lang.get
            };
            let button = egui::Button::new(egui::RichText::new(label).size(16.0));
            if ui
                .add_enabled(!self.is_running && problem.is_none(), button)
                .clicked()
            {
                self.start_download(&ctx);
            }
            #[cfg(not(target_os = "android"))]
            if crate::wallpaper::supported() {
                let idle = self.dialog.is_none() && self.applying.is_none();
                if ui
                    .add_enabled(idle, egui::Button::new(lang.set_wallpaper))
                    .clicked()
                {
                    self.open_dialog(DialogKind::Wallpaper, &ctx);
                }
            }
            if self.is_running {
                if ui.button(lang.stop).clicked() {
                    self.cancel.store(true, Ordering::Relaxed);
                }
                ui.spinner();
            }
            match problem {
                Some(text) => ui.label(text),
                None => ui.label(fill(
                    lang.estimate,
                    &[&selected, &(selected * MAX_PAGES as usize)],
                )),
            };
        });

        self.limited_sources(ui);

        ui.separator();

        let scroll = egui::ScrollArea::vertical()
            .id_salt("log")
            .auto_shrink([false; 2])
            .stick_to_bottom(true);
        #[cfg(target_os = "android")]
        let scroll = scroll.max_height(240.0);
        scroll.show(ui, |ui| {
            let text = self.log_lines.join("\n");
            ui.add(
                egui::TextEdit::multiline(&mut text.as_str())
                    .font(egui::FontId::monospace(12.0))
                    .desired_width(f32::INFINITY),
            );
        });
    }
}
