use super::{OxywallApp, PlatformUi};
use crate::config::{RATIOS, SizeFilter, Sizes};
use crate::download::{Event, Job, MAX_PAGES, run_download};
use crate::lang::{Lang, fill};
use crate::limits::{self, Waits, format_wait};
use crate::themes::selected_queries;
use eframe::egui;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;

const MAX_LOG_LINES: usize = 500;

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

    /// Runs `job` in the background, in a log that begins with `first`.
    fn start(&mut self, job: Job, first: String, ctx: &egui::Context) {
        self.cancel = job.cancel.clone();
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.running = true;
        self.log.clear();
        self.progress = Progress::default();
        self.push(first);

        let ctx = ctx.clone();
        std::thread::spawn(move || {
            run_download(job, |event| {
                let _ = tx.send(event);
                ctx.request_repaint();
            });
        });
    }

    fn stop(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    /// Takes in what the run reported. Returns whether it has just ended.
    fn drain(&mut self, lang: &Lang) -> bool {
        loop {
            let Some(rx) = &self.rx else { return false };
            match rx.try_recv() {
                Ok(event) => {
                    self.progress.follow(&event);
                    self.push(event.text(lang));
                }
                Err(mpsc::TryRecvError::Empty) => return false,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.running = false;
                    self.rx = None;
                    return true;
                }
            }
        }
    }

    pub(super) fn push(&mut self, line: String) {
        self.log.push(line);
        let excess = self.log.len().saturating_sub(MAX_LOG_LINES);
        self.log.drain(..excess);
    }

    /// The progress, the sources waiting for their limit and the log.
    fn show(&self, ui: &mut egui::Ui, limit: fn(egui::ScrollArea) -> egui::ScrollArea) {
        if self.running {
            let progress = &self.progress;
            ui.add(egui::ProgressBar::new(progress.fraction()).text(progress.label()));
        }

        self.limited_sources(ui);

        ui.separator();

        let scroll = egui::ScrollArea::vertical()
            .id_salt("log")
            .auto_shrink([false; 2])
            .stick_to_bottom(true);
        limit(scroll).show(ui, |ui| {
            let text = self.log.join("\n");
            ui.add(
                egui::TextEdit::multiline(&mut text.as_str())
                    .font(egui::FontId::monospace(12.0))
                    .desired_width(f32::INFINITY),
            );
        });
    }

    fn limited_sources(&self, ui: &mut egui::Ui) {
        let Ok(waits) = self.waits.lock() else {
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
}

impl OxywallApp {
    fn start_download(&mut self, ctx: &egui::Context) {
        self.persist_config();
        let job = Job {
            queries: selected_queries(&self.themes_tab.themes),
            keys: self.keys.usable(&self.settings.enabled),
            filter: SizeFilter {
                targets: self.settings.sizes.targets(),
            },
            output_dir: PathBuf::from(&self.settings.output_dir),
            cancel: Arc::new(AtomicBool::new(false)),
            limits: self.settings.limits.clone(),
            waits: self.download.waits.clone(),
            max_bytes: u64::from(self.settings.storage_gb) * 1_000_000_000,
        };
        let first = fill(
            self.settings.language.text().output_dir,
            &[("folder", &self.settings.output_dir)],
        );
        self.download.start(job, first, ctx);
    }

    pub(super) fn drain_log(&mut self) {
        if self.download.drain(self.settings.language.text()) {
            self.gallery.outdate();
        }
    }

    pub(super) fn download_tab(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let lang = self.settings.language.text();

        self.output_group(ui);

        if sizes_group(ui, &mut self.settings.sizes, lang) {
            self.persist_config();
        }

        let selected = selected_queries(&self.themes_tab.themes).len();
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
                    self.download.stop();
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

        self.download.show(ui, Self::limit_log);
    }
}

/// Returns whether the selection changed.
fn sizes_group(ui: &mut egui::Ui, sizes: &mut Sizes, lang: &Lang) -> bool {
    let mut changed = false;
    ui.group(|ui| {
        ui.set_width(ui.available_width());
        ui.label(egui::RichText::new(lang.sizes).strong());
        for (ratio, presets) in RATIOS {
            ui.horizontal_wrapped(|ui| {
                ui.add_sized([48.0, 20.0], egui::Label::new(ratio));
                for size in presets {
                    let mut on = sizes.selected.contains(&size);
                    if ui
                        .checkbox(&mut on, format!("{}×{}", size.0, size.1))
                        .changed()
                    {
                        sizes.toggle(size, on);
                        changed = true;
                    }
                }
            });
        }
        let others = sizes.other_sizes();
        if !others.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.add_sized([48.0, 20.0], egui::Label::new("🖥"));
                for size in others {
                    let mut on = sizes.selected.contains(&size);
                    if ui
                        .checkbox(&mut on, format!("{}×{}", size.0, size.1))
                        .changed()
                    {
                        sizes.toggle(size, on);
                        changed = true;
                    }
                }
            });
        }
        ui.horizontal(|ui| {
            changed |= ui.checkbox(&mut sizes.custom, lang.custom).changed();
            ui.add_enabled_ui(sizes.custom, |ui| {
                changed |= ui
                    .add(egui::DragValue::new(&mut sizes.custom_width).range(320..=15360))
                    .changed();
                ui.label("×");
                changed |= ui
                    .add(egui::DragValue::new(&mut sizes.custom_height).range(320..=15360))
                    .changed();
            });
        });
    });

    changed
}
