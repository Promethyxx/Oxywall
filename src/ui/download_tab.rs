use super::state::Progress;
use super::{OxywallApp, PlatformUi};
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
        self.download.cancel = Arc::new(AtomicBool::new(false));
        let job = Job {
            queries: selected_queries(&self.themes),
            keys: self.keys.usable(&self.settings.enabled),
            filter: SizeFilter {
                targets: self.settings.sizes.targets(),
            },
            output_dir: PathBuf::from(&self.settings.output_dir),
            cancel: self.download.cancel.clone(),
            limits: self.settings.limits.clone(),
            waits: self.download.waits.clone(),
            max_bytes: u64::from(self.settings.storage_gb) * 1_000_000_000,
        };

        let (tx, rx) = mpsc::channel();
        self.download.rx = Some(rx);
        self.download.running = true;
        self.download.log.clear();
        self.download.progress = Progress::default();
        self.push_log(fill(
            self.settings.language.text().output_dir,
            &[("folder", &self.settings.output_dir)],
        ));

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
            let Some(rx) = &self.download.rx else { return };
            match rx.try_recv() {
                Ok(event) => {
                    self.download.progress.follow(&event);
                    self.push_log(event.text(self.settings.language.text()));
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.download.running = false;
                    self.gallery.outdate();
                    self.download.rx = None;
                    break;
                }
            }
        }
    }

    pub(super) fn push_log(&mut self, line: String) {
        self.download.log.push(line);
        let excess = self.download.log.len().saturating_sub(MAX_LOG_LINES);
        self.download.log.drain(..excess);
    }

    fn limited_sources(&self, ui: &mut egui::Ui) {
        let Ok(waits) = self.download.waits.lock() else {
            return;
        };
        let now = limits::now();
        let pending: Vec<String> = waits
            .iter()
            .filter(|&(_, &until)| until > now)
            .map(|(source, &until)| format!("⏳ {}: {}", source.name(), format_wait(until - now)))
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

    pub(super) fn download_tab(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let lang = self.settings.language.text();

        self.output_group(ui);

        ui.group(|ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new(lang.sizes).strong());
            let mut changed = false;
            for (ratio, sizes) in RATIOS {
                ui.horizontal_wrapped(|ui| {
                    ui.add_sized([48.0, 20.0], egui::Label::new(ratio));
                    for size in sizes {
                        let mut on = self.settings.sizes.selected.contains(&size);
                        if ui
                            .checkbox(&mut on, format!("{}×{}", size.0, size.1))
                            .changed()
                        {
                            self.settings.sizes.toggle(size, on);
                            changed = true;
                        }
                    }
                });
            }
            let others = self.settings.sizes.other_sizes();
            if !others.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.add_sized([48.0, 20.0], egui::Label::new("🖥"));
                    for size in others {
                        let mut on = self.settings.sizes.selected.contains(&size);
                        if ui
                            .checkbox(&mut on, format!("{}×{}", size.0, size.1))
                            .changed()
                        {
                            self.settings.sizes.toggle(size, on);
                            changed = true;
                        }
                    }
                });
            }
            ui.horizontal(|ui| {
                changed |= ui
                    .checkbox(&mut self.settings.sizes.custom, lang.custom)
                    .changed();
                ui.add_enabled_ui(self.settings.sizes.custom, |ui| {
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut self.settings.sizes.custom_width)
                                .range(320..=15360),
                        )
                        .changed();
                    ui.label("×");
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut self.settings.sizes.custom_height)
                                .range(320..=15360),
                        )
                        .changed();
                });
            });
            if changed {
                self.persist_config();
            }
        });

        let selected = selected_queries(&self.themes).len();
        let usable = self.keys.usable(&self.settings.enabled);
        let daily = usable.iter().any(|(source, _)| source.is_daily());
        let problem = if selected == 0 && !daily {
            Some(lang.need_sub)
        } else if self.settings.sizes.targets().is_empty() {
            Some(lang.need_size)
        } else if usable.is_empty() {
            Some(lang.need_source)
        } else {
            None
        };

        ui.horizontal_wrapped(|ui| {
            let label = if self.download.running {
                lang.running
            } else {
                lang.get
            };
            let button = egui::Button::new(egui::RichText::new(label).size(16.0));
            if ui
                .add_enabled(!self.download.running && problem.is_none(), button)
                .clicked()
            {
                self.start_download(&ctx);
            }
            self.wallpaper_button(ui);
            if self.download.running {
                if ui.button(lang.stop).clicked() {
                    self.download.cancel.store(true, Ordering::Relaxed);
                }
                ui.spinner();
            }
            match problem {
                Some(text) => ui.label(text),
                None => ui.label(fill(
                    lang.estimate,
                    &[
                        ("count", &selected),
                        ("requests", &(selected * MAX_PAGES as usize)),
                    ],
                )),
            };
        });

        if self.download.running {
            let progress = &self.download.progress;
            ui.add(egui::ProgressBar::new(progress.fraction()).text(progress.label()));
        }

        self.limited_sources(ui);

        ui.separator();

        let scroll = egui::ScrollArea::vertical()
            .id_salt("log")
            .auto_shrink([false; 2])
            .stick_to_bottom(true);
        Self::limit_log(scroll).show(ui, |ui| {
            let text = self.download.log.join("\n");
            ui.add(
                egui::TextEdit::multiline(&mut text.as_str())
                    .font(egui::FontId::monospace(12.0))
                    .desired_width(f32::INFINITY),
            );
        });
    }
}
