#[cfg(target_os = "android")]
mod android;
mod config_tab;
#[cfg(not(target_os = "android"))]
mod desktop;
#[cfg(not(target_os = "android"))]
mod dialog;
mod download_tab;
#[cfg(feature = "screenshots")]
mod shots;
mod themes_tab;
#[cfg(all(test, not(target_os = "android")))]
mod ui_tests;

use crate::config::{AppConfig, Rotation, Sizes, config_dir, read_config, write_json};
use crate::download::Event;
use crate::envfile;
use crate::lang::{self, Language, fill};
use crate::limits::{Limits, Waits};
use crate::sources::Source;
use crate::themes::{Theme, load_themes};
#[cfg(target_os = "android")]
use android::initial_output_dir;
#[cfg(not(target_os = "android"))]
use desktop::initial_output_dir;
#[cfg(not(target_os = "android"))]
use dialog::{Dialog, Done};
use eframe::egui;
use std::collections::{BTreeMap, HashMap};
use std::env;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, mpsc};

const LOGO_DARK: &[u8] = include_bytes!("../../assets/Oxywall_dark.png");
const LOGO_LIGHT: &[u8] = include_bytes!("../../assets/Oxywall_light.png");
const NOTO_CJK: &[u8] = include_bytes!("../../assets/fonts/NotoSansCJK-Regular.ttc");
const NOTO_SANS: &[u8] = include_bytes!("../../assets/fonts/NotoSans-Regular.ttf");
const NOTO_SCRIPTS: [(&str, &[u8]); 6] = [
    (
        "noto_bengali",
        include_bytes!("../../assets/fonts/NotoSansBengali.ttf"),
    ),
    (
        "noto_devanagari",
        include_bytes!("../../assets/fonts/NotoSansDevanagari.ttf"),
    ),
    (
        "noto_ethiopic",
        include_bytes!("../../assets/fonts/NotoSansEthiopic.ttf"),
    ),
    (
        "noto_tamil",
        include_bytes!("../../assets/fonts/NotoSansTamil.ttf"),
    ),
    (
        "noto_telugu",
        include_bytes!("../../assets/fonts/NotoSansTelugu.ttf"),
    ),
    (
        "noto_thai",
        include_bytes!("../../assets/fonts/NotoSansThai.ttf"),
    ),
];

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Download,
    Themes,
    Config,
}

pub(crate) struct OxywallApp {
    dark_mode: bool,
    tex_dark: egui::TextureHandle,
    tex_light: egui::TextureHandle,
    tab: Tab,
    language: Language,
    lang_auto: bool,

    keys: HashMap<Source, String>,
    /// Whether the keys live in the system keyring rather than in a `.env` file.
    #[cfg(not(target_os = "android"))]
    keyring: bool,
    enabled: BTreeMap<String, bool>,

    env_path: String,
    output_dir: String,
    sizes: Sizes,

    themes: Vec<Theme>,
    new_theme: String,
    new_subs: HashMap<String, String>,

    limits: Limits,

    #[cfg(not(target_os = "android"))]
    dialog: Option<Dialog>,
    #[cfg(not(target_os = "android"))]
    applying: Option<mpsc::Receiver<Result<Done, String>>>,
    rotation: Rotation,
    /// The state of the rotation being scheduled, to undo it when that fails.
    #[cfg(not(target_os = "android"))]
    scheduling: Option<bool>,
    #[cfg(not(target_os = "android"))]
    rotation_status: String,
    #[cfg(not(target_os = "android"))]
    detecting: Option<mpsc::Receiver<Vec<(u32, u32)>>>,
    #[cfg(target_os = "android")]
    insets: ([i32; 4], f64),
    #[cfg(target_os = "android")]
    android_status: String,

    is_running: bool,
    cancel: Arc<AtomicBool>,
    log_lines: Vec<String>,
    log_rx: Option<mpsc::Receiver<Event>>,
    waits: Waits,

    #[cfg(feature = "screenshots")]
    shots: shots::Shots,
}

impl OxywallApp {
    pub(crate) fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = &cc.egui_ctx;
        let (cfg, config_error) = read_config(&config_dir().join("config.json"));
        let language = if cfg.lang_auto {
            lang::detect()
        } else {
            cfg.language
        };
        apply_fonts(ctx, language);
        ctx.set_visuals(visuals(!cfg.light_theme));
        let (themes, themes_error) = load_themes(language.text());
        let cfg_env_path = cfg.env_path;

        let mut app = Self {
            dark_mode: !cfg.light_theme,
            tex_dark: load_texture(ctx, "logo_dark", LOGO_DARK),
            tex_light: load_texture(ctx, "logo_light", LOGO_LIGHT),
            tab: Tab::Download,
            language,
            lang_auto: cfg.lang_auto,
            keys: Source::ALL
                .into_iter()
                .filter_map(|s| Some((s, env::var(s.env_var()?).ok()?)))
                .collect(),
            #[cfg(not(target_os = "android"))]
            keyring: crate::platform::keys::available(),
            enabled: cfg.sources,
            env_path: String::new(),
            output_dir: initial_output_dir(cfg.output_dir),
            sizes: cfg.sizes.migrated(),
            themes,
            new_theme: String::new(),
            new_subs: HashMap::new(),
            limits: cfg.limits,
            #[cfg(not(target_os = "android"))]
            dialog: None,
            #[cfg(not(target_os = "android"))]
            applying: None,
            rotation: cfg.rotation,
            #[cfg(not(target_os = "android"))]
            scheduling: None,
            #[cfg(not(target_os = "android"))]
            rotation_status: String::new(),
            #[cfg(not(target_os = "android"))]
            detecting: None,
            #[cfg(target_os = "android")]
            insets: ([0; 4], 0.0),
            #[cfg(target_os = "android")]
            android_status: String::new(),
            is_running: false,
            cancel: Arc::new(AtomicBool::new(false)),
            log_lines: config_error
                .map(|(e, copy)| fill(language.text().config_invalid, &[&e, &copy.display()]))
                .into_iter()
                .chain(themes_error)
                .collect(),
            log_rx: None,
            waits: Waits::default(),
            #[cfg(feature = "screenshots")]
            shots: shots::Shots::new(),
        };

        app.start_platform(ctx, cfg_env_path);
        app
    }

    /// Returns the sources whose key the file holds.
    fn load_env_file(&mut self, path: &Path) -> Vec<Source> {
        self.env_path = path.to_string_lossy().into_owned();
        let mut found = Vec::new();
        let Ok(content) = std::fs::read_to_string(path) else {
            return found;
        };
        for (name, value) in envfile::parse(&content) {
            if let Some(source) = Source::ALL.into_iter().find(|s| s.env_var() == Some(name)) {
                self.keys.insert(source, value.to_string());
                if !value.is_empty() {
                    found.push(source);
                }
            }
        }
        found
    }

    /// Writes the keys into `path`, keeping the lines it does not manage.
    fn save_env(&self, path: &Path) -> std::io::Result<()> {
        let existing = match std::fs::read_to_string(path) {
            Ok(content) => content,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(e),
        };
        let values: Vec<(&str, &str)> = Source::ALL
            .into_iter()
            .filter_map(|s| Some((s.env_var()?, self.keys.get(&s).map_or("", |k| k.trim()))))
            .collect();
        std::fs::write(path, envfile::merge(&existing, &values))
    }

    fn persist_config(&mut self) {
        let config = AppConfig {
            output_dir: Some(self.output_dir.clone()),
            env_path: (!self.env_path.is_empty()).then(|| self.env_path.clone()),
            sizes: self.sizes.clone(),
            language: self.language,
            lang_auto: self.lang_auto,
            limits: self.limits.clone(),
            sources: self.enabled.clone(),
            rotation: self.rotation.clone(),
            light_theme: !self.dark_mode,
        };
        if let Err(e) = write_json("config.json", &config) {
            self.push_log(fill(
                self.language.text().save_failed,
                &[&"config.json", &e],
            ));
        }
        self.config_saved();
    }

    fn persist_themes(&mut self) {
        if let Err(e) = write_json("themes.json", &self.themes) {
            self.push_log(fill(
                self.language.text().save_failed,
                &[&"themes.json", &e],
            ));
        }
    }

    fn is_enabled(&self, source: Source) -> bool {
        self.enabled
            .get(source.id())
            .copied()
            .unwrap_or_else(|| source.enabled_by_default())
    }

    fn keys(&self) -> Vec<(Source, String)> {
        Source::ALL
            .into_iter()
            .filter(|&s| self.is_enabled(s))
            .map(|s| (s, self.keys.get(&s).map_or("", |k| k.trim()).to_string()))
            .filter(|(s, key)| !s.key_required() || !key.is_empty())
            .collect()
    }
}

impl eframe::App for OxywallApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll_platform(ui);
        self.drain_log();
        #[cfg(feature = "screenshots")]
        self.drive_screenshots(&ctx);
        let lang = self.language.text();

        egui::Panel::top("header").min_size(72.0).show(ui, |ui| {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let tex = if self.dark_mode {
                    &self.tex_dark
                } else {
                    &self.tex_light
                };
                let logo_h = 52.0;
                let aspect = tex.resolution_vec2().x / tex.resolution_vec2().y;
                ui.add(
                    egui::Image::new(tex).fit_to_exact_size(egui::vec2(logo_h * aspect, logo_h)),
                );
                ui.add_space(12.0);
                ui.label(
                    egui::RichText::new(format!("Oxywall {}", crate::APP_VERSION))
                        .size(22.0)
                        .strong(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let icon = if self.dark_mode {
                        lang.theme_light
                    } else {
                        lang.theme_dark
                    };
                    if ui.button(icon).clicked() {
                        self.dark_mode = !self.dark_mode;
                        ctx.set_visuals(visuals(self.dark_mode));
                        self.persist_config();
                    }
                });
            });
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.tab, Tab::Download, lang.tab_download);
                ui.selectable_value(&mut self.tab, Tab::Themes, lang.tab_themes);
                ui.selectable_value(&mut self.tab, Tab::Config, lang.tab_config);
            });
            ui.add_space(4.0);
        });

        egui::CentralPanel::default().show(ui, |ui| match self.tab {
            Tab::Download => self.download_panel(ui),
            Tab::Themes => self.themes_tab(ui),
            Tab::Config => self.config_tab(ui),
        });
    }
}

fn visuals(dark: bool) -> egui::Visuals {
    if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    }
}

fn apply_fonts(ctx: &egui::Context, language: Language) {
    let mut fonts = egui::FontDefinitions::default();
    let mut cjk = egui::FontData::from_static(NOTO_CJK);
    cjk.index = language.cjk_face();
    fonts.font_data.insert("noto_cjk".to_owned(), Arc::new(cjk));
    fonts.font_data.insert(
        "noto_sans".to_owned(),
        Arc::new(egui::FontData::from_static(NOTO_SANS)),
    );
    for (name, data) in NOTO_SCRIPTS {
        let tweak = egui::FontTweak {
            coords: egui::epaint::text::VariationCoords::new([(b"wght", 400.0)]),
            ..Default::default()
        };
        fonts.font_data.insert(
            name.to_owned(),
            Arc::new(egui::FontData::from_static(data).tweak(tweak)),
        );
    }
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        let faces = fonts.families.entry(family).or_default();
        faces.push("noto_cjk".to_owned());
        faces.push("noto_sans".to_owned());
        faces.extend(NOTO_SCRIPTS.map(|(name, _)| name.to_owned()));
    }
    ctx.set_fonts(fonts);
}

fn load_texture(ctx: &egui::Context, name: &str, bytes: &[u8]) -> egui::TextureHandle {
    let color_image = image::load_from_memory(bytes).map_or_else(
        |_| egui::ColorImage::example(),
        |image| {
            let image = image.to_rgba8();
            let (w, h) = image.dimensions();
            egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], image.as_raw())
        },
    );
    ctx.load_texture(name, color_image, egui::TextureOptions::LINEAR)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fonts_cover_every_language() {
        for language in Language::ALL {
            let ctx = egui::Context::default();
            apply_fonts(&ctx, language);
            ctx.run_ui(Default::default(), |_| {})
                .textures_delta
                .clear();
            let lang = language.text();
            let mut text: Vec<&str> = lang.theme_names.to_vec();
            text.extend([
                language.name(),
                lang.tab_download,
                lang.tab_config,
                lang.need_source,
                lang.need_sub,
                lang.themes_invalid,
                lang.limit_reached,
                lang.all_limited,
                lang.done,
                lang.limits_hint,
                lang.no_key,
            ]);
            let missing: String = ctx.fonts_mut(|f| {
                text.iter()
                    .flat_map(|s| s.chars())
                    .filter(|c| c.is_alphanumeric())
                    .filter(|c| !f.has_glyph(&egui::FontId::proportional(14.0), *c))
                    .collect()
            });
            assert!(
                missing.is_empty(),
                "{:?} missing glyphs: {}",
                language,
                missing
            );
        }
    }
}
