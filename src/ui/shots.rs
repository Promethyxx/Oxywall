use super::{OxywallApp, Tab, apply_fonts};
use crate::lang::Language;
use eframe::egui;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

const SETTLE_FRAMES: u32 = 8;
const TABS: [Tab; 3] = [Tab::Download, Tab::Themes, Tab::Config];

pub(super) struct Shots {
    step: usize,
    frames: u32,
    requested: bool,
    pending: Arc<Mutex<Option<Arc<egui::ColorImage>>>>,
    dir: PathBuf,
}

impl Shots {
    pub(super) fn new() -> Self {
        let dir = std::env::var_os("OXYWALL_SHOTS_DIR")
            .map_or_else(|| PathBuf::from("screenshots"), PathBuf::from);
        let _ = std::fs::create_dir_all(&dir);
        Self {
            step: 0,
            frames: 0,
            requested: false,
            pending: Arc::new(Mutex::new(None)),
            dir,
        }
    }
}

impl OxywallApp {
    pub(super) fn drive_screenshots(&mut self, ctx: &egui::Context) {
        ctx.request_repaint();
        let step = self.shots.step;
        if step >= Language::ALL.len() * TABS.len() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        let language = Language::ALL[step / TABS.len()];
        let index = step % TABS.len();

        if self.shots.frames == 0 {
            self.settings.language = language;
            self.settings.lang_auto = false;
            self.settings.dark_mode = index.is_multiple_of(2);
            self.tab = TABS[index];
            apply_fonts(ctx, language);
            ctx.set_visuals(if self.settings.dark_mode {
                egui::Visuals::dark()
            } else {
                egui::Visuals::light()
            });
        }
        self.shots.frames += 1;

        if self.shots.frames == SETTLE_FRAMES && !self.shots.requested {
            self.shots.requested = true;
            let pending = self.shots.pending.clone();
            ctx.request_screenshot(move |image| {
                if let Ok(mut slot) = pending.lock() {
                    *slot = Some(image);
                }
            });
        }

        let taken = self.shots.pending.lock().ok().and_then(|mut s| s.take());
        if let Some(image) = taken {
            let name = format!("Oxywall_{}_{}.png", language.code(), index + 1);
            let raw: Vec<u8> = image.pixels().iter().flat_map(|p| p.to_array()).collect();
            let [w, h] = image.resolution();
            let saved = image::save_buffer(
                self.shots.dir.join(&name),
                &raw,
                w as u32,
                h as u32,
                image::ExtendedColorType::Rgba8,
            );
            match saved {
                Ok(()) => println!("{name}"),
                Err(e) => eprintln!("{name}: {e}"),
            }
            self.shots.step += 1;
            self.shots.frames = 0;
            self.shots.requested = false;
        }
    }
}
