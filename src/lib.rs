#[cfg(target_os = "android")]
mod android;
mod lang;
mod limits;
mod sources;

use anyhow::Result;
use eframe::egui;
use lang::{Lang, Language, fill};
use limits::{Limits, Usage, format_wait};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use sources::{Image, KeyKind, Source, blocks_source, http_error};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::env;
use std::path::{Path, PathBuf};
#[cfg(not(target_os = "android"))]
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use tokio::fs::{OpenOptions, create_dir_all};
use tokio::io::AsyncWriteExt;
use tokio::time::{Duration, sleep};

// -----------------------------------------------------------------------------
// Embedded assets
// -----------------------------------------------------------------------------
const LOGO_DARK: &[u8] = include_bytes!("../assets/Oxywall_dark.png");
const LOGO_LIGHT: &[u8] = include_bytes!("../assets/Oxywall_light.png");
const NOTO_CJK: &[u8] = include_bytes!("../assets/fonts/NotoSansCJK-Regular.ttc");
const NOTO_SANS: &[u8] = include_bytes!("../assets/fonts/NotoSans-Regular.ttf");
#[cfg(not(target_os = "android"))]
const LOGO_ICON_PNG: &[u8] = include_bytes!("../assets/Oxywall_icon.png");

// -----------------------------------------------------------------------------
// Constants
// -----------------------------------------------------------------------------
const MAX_PAGES: u32 = 3;
const MAX_PER_SOURCE: usize = 50;
const MAX_QUERY_LEN: usize = 100;
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

// -----------------------------------------------------------------------------
// Default themes
// -----------------------------------------------------------------------------
const DEFAULT_THEMES: &[(&str, &[&str])] = &[
    (
        "nature landscape",
        &[
            "nature landscape",
            "countryside fields",
            "valley panorama",
            "river stream nature",
            "waterfall tropical",
            "prairie wildflowers",
            "savanna landscape",
            "desert dunes",
            "canyon landscape",
            "lake reflection nature",
            "spring blossoms landscape",
            "autumn foliage scenery",
        ],
    ),
    (
        "space galaxy",
        &[
            "space galaxy",
            "nebula stars",
            "milky way night sky",
            "planet surface",
            "solar system",
            "aurora borealis sky",
            "cosmos deep space",
            "starfield universe",
            "supernova explosion",
            "astronaut space",
            "space station orbit",
            "moon surface craters",
        ],
    ),
    (
        "architecture",
        &[
            "architecture building",
            "modern architecture",
            "gothic cathedral",
            "skyscraper cityscape",
            "ancient ruins",
            "japanese temple",
            "brutalist architecture",
            "art deco building",
            "bridge engineering",
            "interior design luxury",
            "mosque architecture",
            "castle medieval",
        ],
    ),
    (
        "abstract",
        &[
            "abstract colorful",
            "geometric patterns",
            "fractal art",
            "abstract gradient",
            "minimalist abstract",
            "liquid abstract",
            "abstract smoke",
            "neon abstract",
            "abstract texture",
            "abstract waves",
            "marble texture abstract",
            "abstract light trails",
        ],
    ),
    (
        "mountains",
        &[
            "mountains landscape",
            "snowy mountain peaks",
            "mountain lake alpine",
            "himalaya mountains",
            "volcano landscape",
            "mountain forest fog",
            "rocky mountains",
            "mountain sunset",
            "dolomites italy",
            "mountain trail hiking",
            "mountain clouds aerial",
            "fjord mountains norway",
        ],
    ),
    (
        "art",
        &[
            "renaissance painting",
            "oil painting classic",
            "impressionist art",
            "baroque art painting",
            "watercolor painting",
            "surrealist art",
            "art nouveau illustration",
            "classical sculpture",
            "fresco painting",
            "romantic era painting",
            "ukiyo-e japanese art",
            "mosaic art ancient",
        ],
    ),
    (
        "animals",
        &[
            "wildlife animal",
            "lion portrait",
            "eagle bird flight",
            "underwater fish coral",
            "wolf forest",
            "elephant savanna",
            "butterfly macro",
            "horse running",
            "owl night bird",
            "tiger jungle",
            "bear wilderness",
            "fox nature wildlife",
        ],
    ),
    (
        "ocean",
        &[
            "ocean waves",
            "underwater coral reef",
            "deep sea creatures",
            "tropical beach turquoise",
            "ocean aerial view",
            "whale underwater",
            "surfing big wave",
            "jellyfish underwater",
            "shipwreck diving",
            "ocean sunset horizon",
            "manta ray underwater",
            "arctic ice ocean",
        ],
    ),
    (
        "city",
        &[
            "city skyline night",
            "neon city street",
            "tokyo night city",
            "new york skyline",
            "cyberpunk city",
            "rainy city street",
            "city aerial view",
            "hong kong cityscape",
            "city traffic lights",
            "dubai skyline",
            "paris city night",
            "urban street photography",
        ],
    ),
    (
        "forest",
        &[
            "dark forest fog",
            "enchanted forest",
            "bamboo forest",
            "autumn forest path",
            "tropical rainforest",
            "forest sunlight rays",
            "redwood giant trees",
            "forest snow winter",
            "mossy forest creek",
            "birch forest white",
            "forest aerial drone",
            "jungle dense vegetation",
        ],
    ),
    (
        "macro",
        &[
            "macro water drops",
            "macro insect eyes",
            "macro flower petals",
            "snowflake macro crystal",
            "macro spider web dew",
            "macro feather detail",
            "macro leaf veins",
            "macro bubbles",
            "macro rust texture",
            "macro ice crystals",
            "macro dandelion seeds",
            "macro gemstone mineral",
        ],
    ),
    (
        "weather",
        &[
            "lightning storm",
            "aurora borealis",
            "tornado storm",
            "dramatic clouds sky",
            "rainbow landscape",
            "blizzard snow storm",
            "fog mist morning",
            "sandstorm desert",
            "sunset dramatic sky",
            "thunder dark clouds",
            "ice storm frozen",
            "monsoon rain tropical",
        ],
    ),
    (
        "vehicles",
        &[
            "supercar sports car",
            "motorcycle road",
            "vintage classic car",
            "fighter jet aircraft",
            "sailboat ocean",
            "train landscape scenic",
            "helicopter aerial",
            "racing car track",
            "spaceship concept",
            "submarine underwater",
            "hot air balloon",
            "off road 4x4 adventure",
        ],
    ),
    (
        "fantasy",
        &[
            "fantasy landscape castle",
            "dragon fantasy art",
            "fantasy forest magical",
            "concept art sci-fi",
            "fantasy underwater city",
            "steampunk illustration",
            "dark fantasy artwork",
            "celestial fantasy art",
            "mythical creatures art",
            "enchanted kingdom",
            "fantasy warrior artwork",
            "alien planet landscape",
        ],
    ),
    (
        "pop culture",
        &[
            "anime wallpaper",
            "anime scenery",
            "manga art style",
            "video game screenshot",
            "retro gaming pixel art",
            "pop art colorful",
            "synthwave retrowave",
            "vaporwave aesthetic",
            "comic book art",
            "cyberpunk anime",
            "studio ghibli style",
            "neon retro 80s",
        ],
    ),
];

// -----------------------------------------------------------------------------
// Themes (themes.json)
// -----------------------------------------------------------------------------
#[derive(Serialize, Deserialize, Clone)]
struct SubTheme {
    name: String,
    #[serde(default)]
    enabled: bool,
}

#[derive(Serialize, Deserialize, Clone)]
struct Theme {
    name: String,
    #[serde(default)]
    subs: Vec<SubTheme>,
}

fn default_themes() -> Vec<Theme> {
    DEFAULT_THEMES
        .iter()
        .map(|(name, subs)| Theme {
            name: name.to_string(),
            subs: subs
                .iter()
                .map(|s| SubTheme {
                    name: s.to_string(),
                    enabled: false,
                })
                .collect(),
        })
        .collect()
}

fn restore_defaults(themes: &mut Vec<Theme>) {
    for default in default_themes() {
        match themes.iter_mut().find(|t| t.name == default.name) {
            Some(theme) => {
                for sub in default.subs {
                    if !theme.subs.iter().any(|s| s.name == sub.name) {
                        theme.subs.push(sub);
                    }
                }
            }
            None => themes.push(default),
        }
    }
}

fn add_theme(themes: &mut Vec<Theme>, name: &str) -> bool {
    let name = name.trim();
    if name.is_empty() || themes.iter().any(|t| t.name.eq_ignore_ascii_case(name)) {
        return false;
    }
    themes.push(Theme {
        name: name.to_string(),
        subs: Vec::new(),
    });
    true
}

fn add_sub(theme: &mut Theme, name: &str) -> bool {
    let name = name.trim();
    if name.is_empty() || theme.subs.iter().any(|s| s.name.eq_ignore_ascii_case(name)) {
        return false;
    }
    theme.subs.push(SubTheme {
        name: name.to_string(),
        enabled: true,
    });
    true
}

fn selected_queries(themes: &[Theme]) -> Vec<String> {
    let mut seen = HashSet::new();
    themes
        .iter()
        .flat_map(|t| t.subs.iter())
        .filter(|s| s.enabled)
        .map(|s| s.name.trim().to_string())
        .filter(|s| !s.is_empty() && seen.insert(s.to_lowercase()))
        .collect()
}

fn folder_name(query: &str) -> String {
    let name: String = query
        .chars()
        .map(|c| {
            if c.is_control() || " <>:\"/\\|?*".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let name = name.trim_matches('.');
    if name.is_empty() {
        "theme".to_string()
    } else {
        name.to_string()
    }
}

// -----------------------------------------------------------------------------
// Sizes
// -----------------------------------------------------------------------------
const RATIOS: [(&str, [(u32, u32); 3]); 5] = [
    ("16/9", [(1920, 1080), (2560, 1440), (3840, 2160)]),
    ("16/10", [(1920, 1200), (2560, 1600), (3840, 2400)]),
    ("21/9", [(2560, 1080), (3440, 1440), (5120, 2160)]),
    ("32/9", [(3840, 1080), (5120, 1440), (7680, 2160)]),
    ("3/2", [(2160, 1440), (3000, 2000), (3840, 2560)]),
];

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
struct Sizes {
    selected: Vec<(u32, u32)>,
    custom: bool,
    custom_width: u32,
    custom_height: u32,
    exact_only: bool,
    #[serde(skip_serializing)]
    full_hd: Option<bool>,
    #[serde(skip_serializing)]
    qhd: Option<bool>,
    #[serde(skip_serializing)]
    uhd: Option<bool>,
}

impl Default for Sizes {
    fn default() -> Self {
        Self {
            selected: vec![(1920, 1080), (3840, 2160)],
            custom: false,
            custom_width: 3440,
            custom_height: 1440,
            exact_only: false,
            full_hd: None,
            qhd: None,
            uhd: None,
        }
    }
}

impl Sizes {
    fn migrated(mut self) -> Self {
        if self.full_hd.is_some() || self.qhd.is_some() || self.uhd.is_some() {
            self.selected.clear();
            for (flag, size) in [
                (self.full_hd, (1920, 1080)),
                (self.qhd, (2560, 1440)),
                (self.uhd, (3840, 2160)),
            ] {
                if flag.unwrap_or(false) {
                    self.selected.push(size);
                }
            }
            self.full_hd = None;
            self.qhd = None;
            self.uhd = None;
        }
        self
    }

    fn toggle(&mut self, size: (u32, u32), on: bool) {
        self.selected.retain(|&s| s != size);
        if on {
            self.selected.push(size);
        }
    }

    fn targets(&self) -> Vec<(u32, u32)> {
        let mut list = self.selected.clone();
        if self.custom {
            list.push((self.custom_width, self.custom_height));
        }
        list.sort_by_key(|&(w, h)| std::cmp::Reverse(w as u64 * h as u64));
        list.dedup();
        list
    }
}

#[derive(Clone)]
pub(crate) struct SizeFilter {
    pub(crate) targets: Vec<(u32, u32)>,
    pub(crate) exact_only: bool,
}

impl SizeFilter {
    pub(crate) fn smallest(&self) -> Option<(u32, u32)> {
        self.targets
            .iter()
            .copied()
            .min_by_key(|&(w, h)| w as u64 * h as u64)
    }

    pub(crate) fn pick(&self, width: u32, height: u32) -> Option<(u32, u32)> {
        self.targets.iter().copied().find(|&(w, h)| {
            if self.exact_only {
                width == w && height == h
            } else {
                width >= w && height >= h
            }
        })
    }

    pub(crate) fn orientation(&self) -> Option<&'static str> {
        if self.targets.iter().all(|(w, h)| w >= h) {
            Some("landscape")
        } else if self.targets.iter().all(|(w, h)| h > w) {
            Some("portrait")
        } else {
            None
        }
    }
}

// -----------------------------------------------------------------------------
// Downloaded IDs
// -----------------------------------------------------------------------------
async fn load_log(log_file: &Path) -> Result<HashSet<String>> {
    if !log_file.exists() {
        return Ok(HashSet::new());
    }
    let content = tokio::fs::read_to_string(log_file).await?;
    let ids: HashSet<String> = content
        .lines()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    Ok(ids)
}

async fn save_log(log_file: &Path, id: &str) -> Result<()> {
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_file)
        .await?;
    file.write_all(format!("{}\n", id).as_bytes()).await?;
    Ok(())
}

struct Quota {
    limits: Limits,
    usage: Usage,
    path: PathBuf,
}

impl Quota {
    fn acquire(&mut self, source: Source) -> Result<(), u64> {
        let limit = self.limits.get(source.id(), source.default_limit());
        self.usage
            .acquire(source.name(), limit, source.window(), limits::now())?;
        let _ = self.usage.save(&self.path);
        Ok(())
    }
}

enum Search {
    Found(Vec<Image>, usize),
    Limited(u64),
}

async fn search(
    client: &Client,
    source: Source,
    query: &str,
    key: &str,
    filter: &SizeFilter,
    quota: &mut Quota,
) -> Result<Search> {
    let mut found = Vec::new();
    let mut scanned = 0;

    for page in 1..=MAX_PAGES {
        if let Err(wait) = quota.acquire(source) {
            if page == 1 {
                return Ok(Search::Limited(wait));
            }
            break;
        }
        let resp = source
            .request(client, query, page, key, filter)?
            .send()
            .await
            .map_err(reqwest::Error::without_url)?;
        if !resp.status().is_success() {
            if scanned == 0 {
                return Err(http_error(resp).await);
            }
            break;
        }
        let body = resp.bytes().await.map_err(reqwest::Error::without_url)?;
        let (images, count, more) = source.parse(&body, filter, page)?;
        scanned += count;
        found.extend(images);
        if !more || found.len() >= MAX_PER_SOURCE {
            break;
        }
        sleep(Duration::from_millis(200)).await;
    }

    found.truncate(MAX_PER_SOURCE);
    Ok(Search::Found(found, scanned))
}

// -----------------------------------------------------------------------------
// Download
// -----------------------------------------------------------------------------
fn fit_to_size(bytes: &[u8], width: u32, height: u32, lang: &Lang) -> Result<Vec<u8>> {
    let decoded = image::load_from_memory(bytes)?;
    if decoded.width() < width || decoded.height() < height {
        anyhow::bail!(fill(lang.too_small, &[&decoded.width(), &decoded.height()]));
    }
    if (decoded.width(), decoded.height()) == (width, height)
        && image::guess_format(bytes)? == image::ImageFormat::Jpeg
    {
        return Ok(bytes.to_vec());
    }
    let resized = decoded
        .resize_to_fill(width, height, image::imageops::FilterType::Lanczos3)
        .to_rgb8();
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 95).encode_image(&resized)?;
    Ok(out)
}

async fn download_image(client: &Client, img: &Image, path: &Path, lang: &Lang) -> Result<()> {
    let resp = client
        .get(&img.url)
        .send()
        .await
        .map_err(reqwest::Error::without_url)?;
    if !resp.status().is_success() {
        anyhow::bail!("HTTP {}", resp.status());
    }
    let bytes = resp.bytes().await.map_err(reqwest::Error::without_url)?;
    if img.resize_locally {
        let fitted = fit_to_size(&bytes, img.width, img.height, lang)?;
        tokio::fs::write(path, fitted).await?;
    } else {
        tokio::fs::write(path, &bytes).await?;
    }
    Ok(())
}

struct Job {
    queries: Vec<String>,
    keys: Vec<(Source, String)>,
    filter: SizeFilter,
    output_dir: PathBuf,
    cancel: Arc<AtomicBool>,
    lang: &'static Lang,
    limits: Limits,
}

async fn download_job(client: &Client, job: Job, log: &dyn Fn(String)) -> Result<()> {
    let lang = job.lang;
    create_dir_all(&job.output_dir).await?;
    let log_file = job.output_dir.join("downloaded.txt");
    let mut already = load_log(&log_file).await?;
    let mut keys = job.keys;
    let mut total = 0usize;
    let usage_path = config_dir().join("usage.json");
    let mut quota = Quota {
        limits: job.limits,
        usage: Usage::load(&usage_path),
        path: usage_path,
    };
    let mut announced = HashSet::new();

    for (index, query) in job.queries.iter().enumerate() {
        if job.cancel.load(Ordering::Relaxed) {
            log(lang.stopped.to_string());
            break;
        }
        if keys.is_empty() {
            log(lang.no_source.to_string());
            break;
        }
        log(fill(
            lang.searching,
            &[&(index + 1), &job.queries.len(), &lang.theme_name(query)],
        ));

        let mut images = Vec::new();
        let mut blocked = Vec::new();
        let mut waits = Vec::new();
        for (source, key) in &keys {
            match search(client, *source, query, key, &job.filter, &mut quota).await {
                Ok(Search::Limited(wait)) => {
                    waits.push(wait);
                    if announced.insert(source.name()) {
                        let unit = if source.window() == 60 {
                            lang.per_minute
                        } else {
                            lang.per_hour
                        };
                        let limit = format!(
                            "{}{}",
                            quota.limits.get(source.id(), source.default_limit()),
                            unit
                        );
                        log(fill(
                            lang.limit_reached,
                            &[&source.name(), &limit, &format_wait(wait)],
                        ));
                    }
                }
                Ok(Search::Found(found, scanned)) => {
                    announced.remove(source.name());
                    log(fill(
                        lang.results,
                        &[&source.name(), &found.len(), &scanned],
                    ));
                    images.extend(found);
                }
                Err(e) => {
                    log(format!("  ❌ [{}] {}", source.name(), e));
                    if blocks_source(&e) {
                        log(fill(lang.disabled, &[&source.name()]));
                        blocked.push(*source);
                    }
                }
            }
        }
        if waits.len() == keys.len() {
            let wait = waits.iter().copied().min().unwrap_or_default();
            log(fill(lang.all_limited, &[&format_wait(wait)]));
            break;
        }
        keys.retain(|(source, _)| !blocked.contains(source));

        let mut seen = HashSet::new();
        images.retain(|img| !already.contains(&img.id) && seen.insert(img.id.clone()));
        log(fill(lang.new_images, &[&images.len()]));
        if images.is_empty() {
            continue;
        }

        let folder = job.output_dir.join(folder_name(query));
        create_dir_all(&folder).await?;
        let mut downloaded = 0;
        for img in &images {
            if job.cancel.load(Ordering::Relaxed) {
                break;
            }
            let size = format!("{}x{}", img.width, img.height);
            let path = folder.join(format!("{}_{}.jpg", img.id, size));
            match download_image(client, img, &path, lang).await {
                Ok(()) => {
                    save_log(&log_file, &img.id).await?;
                    already.insert(img.id.clone());
                    downloaded += 1;
                    log(format!(
                        "  ✅ [{}/{}] {} — {}",
                        downloaded,
                        images.len(),
                        size,
                        img.id
                    ));
                }
                Err(e) => log(format!("  ⚠️ {} — {}", img.id, e)),
            }
            sleep(Duration::from_millis(100)).await;
        }
        total += downloaded;
        log(fill(lang.folder_done, &[&downloaded, &folder.display()]));
    }

    log(fill(lang.done, &[&total, &job.output_dir.display()]));
    Ok(())
}

fn http_client() -> Result<Client> {
    let builder = Client::builder()
        .timeout(Duration::from_secs(60))
        .user_agent(format!(
            "Oxywall/{} (+https://github.com/Promethyxx/Oxywall)",
            APP_VERSION
        ));
    #[cfg(target_os = "android")]
    let builder = builder.tls_backend_preconfigured(android::tls_config()?);
    Ok(builder.build()?)
}

fn run_download(log_tx: mpsc::Sender<String>, job: Job, ctx: egui::Context) {
    let log = move |msg: String| {
        let _ = log_tx.send(msg);
        ctx.request_repaint();
    };
    let result = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(anyhow::Error::from)
        .and_then(|rt| {
            rt.block_on(async {
                let client = http_client()?;
                download_job(&client, job, &log).await
            })
        });
    if let Err(e) = result {
        log(format!("❌ {}", e));
    }
}

// -----------------------------------------------------------------------------
// GUI helpers
// -----------------------------------------------------------------------------
fn apply_fonts(ctx: &egui::Context, language: Language) {
    let mut fonts = egui::FontDefinitions::default();
    let mut cjk = egui::FontData::from_static(NOTO_CJK);
    cjk.index = language.cjk_face();
    fonts.font_data.insert("noto_cjk".to_owned(), Arc::new(cjk));
    fonts.font_data.insert(
        "noto_sans".to_owned(),
        Arc::new(egui::FontData::from_static(NOTO_SANS)),
    );
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        let faces = fonts.families.entry(family).or_default();
        faces.push("noto_cjk".to_owned());
        faces.push("noto_sans".to_owned());
    }
    ctx.set_fonts(fonts);
}

fn load_texture(ctx: &egui::Context, name: &str, bytes: &[u8]) -> egui::TextureHandle {
    let image = image::load_from_memory(bytes)
        .expect("Failed to decode image")
        .to_rgba8();
    let (w, h) = image.dimensions();
    let color_image =
        egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], image.as_raw());
    ctx.load_texture(name, color_image, egui::TextureOptions::LINEAR)
}

#[cfg(not(target_os = "android"))]
fn path_row(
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

// -----------------------------------------------------------------------------
// JSON files
// -----------------------------------------------------------------------------
#[derive(Serialize, Deserialize)]
struct AppConfig {
    output_dir: Option<String>,
    env_path: Option<String>,
    #[serde(default)]
    sizes: Sizes,
    #[serde(default)]
    language: Language,
    #[serde(default)]
    lang_auto: bool,
    #[serde(default)]
    limits: Limits,
    #[serde(default)]
    sources: BTreeMap<String, bool>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            output_dir: None,
            env_path: None,
            sizes: Sizes::default(),
            language: Language::default(),
            lang_auto: true,
            limits: Limits::default(),
            sources: BTreeMap::new(),
        }
    }
}

/// The executable's directory when it is writable (portable use),
/// otherwise None (MSIX, Flatpak, Program Files).
#[cfg(not(target_os = "android"))]
fn portable_root() -> Option<PathBuf> {
    static ROOT: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    ROOT.get_or_init(|| {
        let root = env::current_exe().ok()?.parent()?.to_path_buf();
        is_writable(&root.join("oxywall_config")).then_some(root)
    })
    .clone()
}

#[cfg(not(target_os = "android"))]
fn is_writable(dir: &Path) -> bool {
    let probe = dir.join(".write_test");
    let ok = std::fs::create_dir_all(dir).is_ok() && std::fs::write(&probe, b"").is_ok();
    let _ = std::fs::remove_file(probe);
    ok
}

#[cfg(not(target_os = "android"))]
fn config_dir() -> PathBuf {
    match portable_root() {
        Some(root) => root.join("oxywall_config"),
        None => dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("oxywall"),
    }
}

#[cfg(not(target_os = "android"))]
fn default_output_dir() -> PathBuf {
    match portable_root() {
        Some(root) => root.join("wallpapers"),
        None => dirs::picture_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Oxywall"),
    }
}

#[cfg(target_os = "android")]
fn config_dir() -> PathBuf {
    android::data_dir().join("oxywall_config")
}

fn write_json<T: Serialize>(name: &str, value: &T) -> Result<()> {
    let dir = config_dir();
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join(name), serde_json::to_string_pretty(value)?)?;
    Ok(())
}

fn load_config() -> AppConfig {
    std::fs::read_to_string(config_dir().join("config.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn load_themes(lang: &Lang) -> (Vec<Theme>, Option<String>) {
    let path = config_dir().join("themes.json");
    let Ok(content) = std::fs::read_to_string(&path) else {
        return (default_themes(), None);
    };
    match serde_json::from_str(content.trim_start_matches('\u{feff}')) {
        Ok(themes) => (themes, None),
        Err(e) => {
            let backup = path.with_file_name("themes.invalid.json");
            let _ = std::fs::copy(&path, &backup);
            let message = fill(lang.themes_invalid, &[&e, &backup.display()]);
            (default_themes(), Some(message))
        }
    }
}

// -----------------------------------------------------------------------------
// GUI state
// -----------------------------------------------------------------------------
#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Download,
    Themes,
    Config,
}

#[cfg(not(target_os = "android"))]
#[derive(Clone, Copy)]
enum DialogKind {
    EnvFile,
    OutputDir,
    SaveEnv,
}

#[cfg(not(target_os = "android"))]
struct Dialog {
    kind: DialogKind,
    result: Arc<Mutex<Option<Option<PathBuf>>>>,
}

struct OxywallApp {
    dark_mode: bool,
    tex_dark: egui::TextureHandle,
    tex_light: egui::TextureHandle,
    tab: Tab,
    language: Language,
    lang_auto: bool,

    keys: HashMap<Source, String>,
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
    #[cfg(target_os = "android")]
    storage_access: bool,
    #[cfg(target_os = "android")]
    insets: ([i32; 4], f64),

    is_running: bool,
    cancel: Arc<AtomicBool>,
    log_lines: Vec<String>,
    log_rx: Option<mpsc::Receiver<String>>,
}

impl OxywallApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = &cc.egui_ctx;
        ctx.set_visuals(egui::Visuals::dark());

        let cfg = load_config();
        let language = if cfg.lang_auto {
            lang::detect()
        } else {
            cfg.language
        };
        apply_fonts(ctx, language);
        let (themes, themes_error) = load_themes(language.text());

        let mut app = Self {
            dark_mode: true,
            tex_dark: load_texture(ctx, "logo_dark", LOGO_DARK),
            tex_light: load_texture(ctx, "logo_light", LOGO_LIGHT),
            tab: Tab::Download,
            language,
            lang_auto: cfg.lang_auto,
            keys: Source::ALL
                .into_iter()
                .filter_map(|s| Some((s, env::var(s.env_var()?).ok()?)))
                .collect(),
            enabled: cfg.sources,
            env_path: String::new(),
            #[cfg(not(target_os = "android"))]
            output_dir: cfg
                .output_dir
                .unwrap_or_else(|| default_output_dir().to_string_lossy().into_owned()),
            #[cfg(target_os = "android")]
            output_dir: android::pictures_dir()
                .join("Oxywall")
                .to_string_lossy()
                .into_owned(),
            sizes: cfg.sizes.migrated(),
            themes,
            new_theme: String::new(),
            new_subs: HashMap::new(),
            limits: cfg.limits,
            #[cfg(not(target_os = "android"))]
            dialog: None,
            #[cfg(target_os = "android")]
            storage_access: false,
            #[cfg(target_os = "android")]
            insets: ([0; 4], 0.0),
            is_running: false,
            cancel: Arc::new(AtomicBool::new(false)),
            log_lines: themes_error.into_iter().collect(),
            log_rx: None,
        };

        #[cfg(not(target_os = "android"))]
        if let Some(path) = cfg.env_path {
            app.load_env_file(Path::new(&path));
        }
        #[cfg(target_os = "android")]
        app.load_env_file(&config_dir().join(".env"));
        app
    }

    fn load_env_file(&mut self, path: &Path) {
        self.env_path = path.to_string_lossy().into_owned();
        let Ok(content) = std::fs::read_to_string(path) else {
            return;
        };
        for line in content.trim_start_matches('\u{feff}').lines() {
            let line = line.trim();
            if line.starts_with('#') {
                continue;
            }
            let Some((key, val)) = line.split_once('=') else {
                continue;
            };
            let val = val
                .trim()
                .trim_matches('"')
                .trim_matches('\'')
                .trim()
                .to_string();
            let name = key.trim();
            if let Some(source) = Source::ALL.into_iter().find(|s| s.env_var() == Some(name)) {
                self.keys.insert(source, val);
            }
        }
    }

    #[cfg(target_os = "android")]
    fn save_keys(&mut self) {
        let dir = config_dir();
        let path = dir.join(".env");
        let saved =
            std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&path, self.env_content()));
        if saved.is_err() {
            self.log_lines
                .push(fill(self.language.text().write_failed, &[&path.display()]));
        }
    }

    fn env_content(&self) -> String {
        Source::ALL
            .into_iter()
            .filter_map(|s| {
                let var = s.env_var()?;
                Some(format!(
                    "{}={}\n",
                    var,
                    self.keys.get(&s).map_or("", |k| k.trim())
                ))
            })
            .collect()
    }

    #[cfg(not(target_os = "android"))]
    fn write_env_file(&mut self, path: &Path) {
        if std::fs::write(path, self.env_content()).is_ok() {
            self.env_path = path.to_string_lossy().into_owned();
            self.persist_config();
            self.log_lines
                .push(fill(self.language.text().env_saved, &[&path.display()]));
        } else {
            self.log_lines
                .push(fill(self.language.text().write_failed, &[&path.display()]));
        }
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
        };
        if let Err(e) = write_json("config.json", &config) {
            self.log_lines.push(fill(
                self.language.text().save_failed,
                &[&"config.json", &e],
            ));
        }
    }

    fn persist_themes(&mut self) {
        if let Err(e) = write_json("themes.json", &self.themes) {
            self.log_lines.push(fill(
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

    #[cfg(not(target_os = "android"))]
    fn has_keys(&self) -> bool {
        self.keys.values().any(|k| !k.trim().is_empty())
    }

    fn keys(&self) -> Vec<(Source, String)> {
        Source::ALL
            .into_iter()
            .filter(|&s| self.is_enabled(s))
            .map(|s| (s, self.keys.get(&s).map_or("", |k| k.trim()).to_string()))
            .filter(|(s, key)| !s.key_required() || !key.is_empty())
            .collect()
    }

    fn start_download(&mut self, ctx: &egui::Context) {
        self.persist_config();
        self.cancel = Arc::new(AtomicBool::new(false));
        let job = Job {
            queries: selected_queries(&self.themes),
            keys: self.keys(),
            filter: SizeFilter {
                targets: self.sizes.targets(),
                exact_only: self.sizes.exact_only,
            },
            output_dir: PathBuf::from(&self.output_dir),
            cancel: self.cancel.clone(),
            lang: self.language.text(),
            limits: self.limits.clone(),
        };

        let (tx, rx) = mpsc::channel::<String>();
        self.log_rx = Some(rx);
        self.is_running = true;
        self.log_lines.clear();
        self.log_lines
            .push(fill(self.language.text().output_dir, &[&self.output_dir]));

        let ctx = ctx.clone();
        std::thread::spawn(move || run_download(tx, job, ctx));
    }

    fn drain_log(&mut self) {
        let Some(rx) = &self.log_rx else { return };
        loop {
            match rx.try_recv() {
                Ok(msg) => self.log_lines.push(msg),
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.is_running = false;
                    self.log_rx = None;
                    break;
                }
            }
        }
    }

    #[cfg(not(target_os = "android"))]
    fn open_dialog(&mut self, kind: DialogKind, ctx: &egui::Context) {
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

    #[cfg(not(target_os = "android"))]
    fn poll_dialog(&mut self) {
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

    #[cfg(not(target_os = "android"))]
    fn env_group(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let idle = self.dialog.is_none();
        let lang = self.language.text();

        ui.group(|ui| {
            ui.label(egui::RichText::new(lang.env_title).strong());
            let (_, browse) = path_row(ui, &mut self.env_path, lang.env_hint, lang.browse, idle);
            if browse {
                self.open_dialog(DialogKind::EnvFile, &ctx);
            }
        });
    }

    fn sources_group(&mut self, ui: &mut egui::Ui) {
        let lang = self.language.text();
        let mut changed = false;
        #[cfg(target_os = "android")]
        let mut edited = false;

        ui.group(|ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new(lang.sources_title).strong());
            let field_width = (ui.available_width() - 360.0).clamp(100.0, 280.0);
            egui::Grid::new("sources_grid")
                .num_columns(4)
                .spacing([8.0, 6.0])
                .show(ui, |ui| {
                    for source in Source::ALL {
                        let mut enabled = self.is_enabled(source);
                        if ui.checkbox(&mut enabled, source.name()).changed() {
                            self.enabled.insert(source.id().to_string(), enabled);
                            changed = true;
                        }
                        let hint = match source.key() {
                            KeyKind::Required(var) => Some(var.to_string()),
                            KeyKind::Optional(var) => Some(format!("{} ({})", var, lang.optional)),
                            KeyKind::None => None,
                        };
                        match hint {
                            Some(hint) => {
                                let key = self.keys.entry(source).or_default();
                                let _field = ui.add_enabled(
                                    enabled,
                                    egui::TextEdit::singleline(key)
                                        .hint_text(hint)
                                        .password(true)
                                        .desired_width(field_width),
                                );
                                #[cfg(not(target_os = "android"))]
                                if ui
                                    .add_enabled(enabled, egui::Button::new(lang.copy))
                                    .clicked()
                                {
                                    ui.ctx().copy_text(key.clone());
                                }
                                #[cfg(target_os = "android")]
                                {
                                    edited |= _field.lost_focus();
                                    if ui
                                        .add_enabled(enabled, egui::Button::new(lang.paste))
                                        .clicked()
                                        && let Some(text) = android::clipboard_text()
                                    {
                                        *key = text.trim().to_string();
                                        edited = true;
                                    }
                                }
                            }
                            None => {
                                ui.add_enabled(enabled, egui::Label::new(lang.no_key));
                                ui.label("");
                            }
                        }
                        let unit = if source.window() == 60 {
                            lang.per_minute
                        } else {
                            lang.per_hour
                        };
                        let limit = self.limits.get_mut(source.id(), source.default_limit());
                        changed |= ui
                            .add_enabled(
                                enabled,
                                egui::DragValue::new(limit).range(1..=100_000).suffix(unit),
                            )
                            .changed();
                        ui.end_row();
                    }
                });
            ui.label(lang.limits_hint);
            #[cfg(not(target_os = "android"))]
            if self.has_keys() {
                let label = if self.env_path.is_empty() {
                    lang.env_save
                } else {
                    lang.env_update
                };
                if ui
                    .add_enabled(self.dialog.is_none(), egui::Button::new(label))
                    .clicked()
                {
                    let ctx = ui.ctx().clone();
                    self.open_dialog(DialogKind::SaveEnv, &ctx);
                }
            }
        });

        if changed {
            self.persist_config();
        }
        #[cfg(target_os = "android")]
        if edited {
            self.save_keys();
        }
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
    fn output_group(&mut self, ui: &mut egui::Ui) {
        let lang = self.language.text();
        if !self.storage_access {
            self.storage_access = android::has_storage_access();
        }

        ui.group(|ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new(lang.output_title).strong());
            ui.label(&self.output_dir);
            if !self.storage_access && ui.button(lang.storage_allow).clicked() {
                android::request_storage_access();
            }
        });
    }

    fn download_tab(&mut self, ui: &mut egui::Ui) {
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
            changed |= ui
                .checkbox(&mut self.sizes.exact_only, lang.exact_only)
                .changed();
            if changed {
                self.persist_config();
            }
        });

        let selected = selected_queries(&self.themes).len();
        let problem = if selected == 0 {
            Some(lang.need_sub)
        } else if self.sizes.targets().is_empty() {
            Some(lang.need_size)
        } else if self.keys().is_empty() {
            Some(lang.need_source)
        } else {
            None
        };
        #[cfg(target_os = "android")]
        let problem = problem.or((!self.storage_access).then_some(lang.storage_needed));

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

    fn themes_tab(&mut self, ui: &mut egui::Ui) {
        let lang = self.language.text();
        let mut changed = false;

        ui.horizontal_wrapped(|ui| {
            if ui.button(lang.check_all).clicked() {
                self.themes
                    .iter_mut()
                    .flat_map(|t| &mut t.subs)
                    .for_each(|s| s.enabled = true);
                changed = true;
            }
            if ui.button(lang.uncheck_all).clicked() {
                self.themes
                    .iter_mut()
                    .flat_map(|t| &mut t.subs)
                    .for_each(|s| s.enabled = false);
                changed = true;
            }
            if ui.button(lang.restore_defaults).clicked() {
                restore_defaults(&mut self.themes);
                changed = true;
            }
            ui.label(fill(
                lang.checked_count,
                &[&selected_queries(&self.themes).len()],
            ));
        });

        ui.horizontal(|ui| {
            let edit = ui.add(
                egui::TextEdit::singleline(&mut self.new_theme)
                    .hint_text(lang.new_theme)
                    .char_limit(MAX_QUERY_LEN),
            );
            let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (ui.button(lang.add_theme).clicked() || enter)
                && add_theme(&mut self.themes, &self.new_theme)
            {
                self.new_theme.clear();
                changed = true;
            }
        });

        ui.separator();

        let total: usize = self.themes.iter().map(|t| t.subs.len()).sum();
        let checked_total: usize = self
            .themes
            .iter()
            .flat_map(|t| &t.subs)
            .filter(|s| s.enabled)
            .count();
        let mut all_checked = total > 0 && checked_total == total;
        let partial = checked_total > 0 && checked_total < total;
        let indent = ui.spacing().indent;
        let master_changed = ui
            .horizontal(|ui| {
                let spacing = ui.spacing().item_spacing.x;
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.add_space(indent);
                ui.spacing_mut().item_spacing.x = spacing;
                ui.add(egui::Checkbox::new(&mut all_checked, lang.check_all).indeterminate(partial))
                    .changed()
            })
            .inner;
        if master_changed {
            self.themes
                .iter_mut()
                .flat_map(|t| &mut t.subs)
                .for_each(|s| s.enabled = all_checked);
            changed = true;
        }

        let mut delete_theme = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false; 2])
            .show(ui, |ui| {
                for (index, theme) in self.themes.iter_mut().enumerate() {
                    let id = ui.make_persistent_id(("theme", theme.name.as_str()));
                    egui::collapsing_header::CollapsingState::load_with_default_open(
                        ui.ctx(),
                        id,
                        false,
                    )
                    .show_header(ui, |ui| {
                        let checked = theme.subs.iter().filter(|s| s.enabled).count();
                        let mut all = checked > 0 && checked == theme.subs.len();
                        let label = format!(
                            "{} ({}/{})",
                            lang.theme_name(&theme.name),
                            checked,
                            theme.subs.len()
                        );
                        let checkbox = egui::Checkbox::new(&mut all, label)
                            .indeterminate(checked > 0 && checked < theme.subs.len());
                        if ui.add(checkbox).changed() {
                            theme.subs.iter_mut().for_each(|s| s.enabled = all);
                            changed = true;
                        }
                    })
                    .body(|ui| {
                        let mut delete_sub = None;
                        for (sub_index, sub) in theme.subs.iter_mut().enumerate() {
                            ui.horizontal(|ui| {
                                if ui
                                    .small_button("✖")
                                    .on_hover_text(lang.delete_sub)
                                    .clicked()
                                {
                                    delete_sub = Some(sub_index);
                                }
                                changed |= ui
                                    .checkbox(&mut sub.enabled, lang.theme_name(&sub.name))
                                    .changed();
                            });
                        }
                        if let Some(i) = delete_sub {
                            theme.subs.remove(i);
                            changed = true;
                        }
                        ui.horizontal(|ui| {
                            let input = self.new_subs.entry(theme.name.clone()).or_default();
                            let edit = ui.add(
                                egui::TextEdit::singleline(input)
                                    .hint_text(lang.new_sub)
                                    .char_limit(MAX_QUERY_LEN),
                            );
                            let enter =
                                edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            if (ui.button(lang.add).clicked() || enter) && add_sub(theme, input) {
                                input.clear();
                                changed = true;
                            }
                        });
                        if ui.button(lang.delete_theme).clicked() {
                            delete_theme = Some(index);
                        }
                    });
                }
            });

        if let Some(i) = delete_theme {
            self.themes.remove(i);
            changed = true;
        }
        if changed {
            self.persist_themes();
        }
    }
}

impl OxywallApp {
    fn config_tab(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::both()
            .auto_shrink([false; 2])
            .show(ui, |ui| {
                self.language_group(ui);
                #[cfg(not(target_os = "android"))]
                self.env_group(ui);
                self.sources_group(ui);
            });
    }

    fn language_group(&mut self, ui: &mut egui::Ui) {
        let lang = self.language.text();
        let previous = self.language;
        let previous_auto = self.lang_auto;
        ui.group(|ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new(lang.language).strong());
            egui::ComboBox::from_id_salt("language")
                .selected_text(if self.lang_auto {
                    lang.lang_auto
                } else {
                    self.language.name()
                })
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(self.lang_auto, lang.lang_auto)
                        .clicked()
                    {
                        self.lang_auto = true;
                        self.language = lang::detect();
                    }
                    for language in Language::ALL {
                        if ui
                            .selectable_label(
                                !self.lang_auto && self.language == language,
                                language.name(),
                            )
                            .clicked()
                        {
                            self.language = language;
                            self.lang_auto = false;
                        }
                    }
                });
        });
        if self.language != previous || self.lang_auto != previous_auto {
            apply_fonts(ui.ctx(), self.language);
            self.persist_config();
        }
    }
}

#[cfg(target_os = "android")]
impl OxywallApp {
    fn system_bars(&mut self, ui: &mut egui::Ui) {
        let time = ui.input(|i| i.time);
        if (self.insets.1 == 0.0 || time - self.insets.1 > 0.5)
            && let Some(insets) = android::system_insets()
        {
            self.insets = (insets, time);
        }
        let scale = ui.ctx().pixels_per_point();
        let [left, top, right, bottom] = self.insets.0.map(|v| v as f32 / scale);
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
}

impl eframe::App for OxywallApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        #[cfg(not(target_os = "android"))]
        self.poll_dialog();
        self.drain_log();
        #[cfg(target_os = "android")]
        self.system_bars(ui);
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
                    egui::RichText::new(format!("Oxywall {}", APP_VERSION))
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
                        ctx.set_visuals(if self.dark_mode {
                            egui::Visuals::dark()
                        } else {
                            egui::Visuals::light()
                        });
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
            #[cfg(not(target_os = "android"))]
            Tab::Download => self.download_tab(ui),
            #[cfg(target_os = "android")]
            Tab::Download => {
                egui::ScrollArea::vertical()
                    .auto_shrink([false; 2])
                    .show(ui, |ui| self.download_tab(ui));
            }
            Tab::Themes => self.themes_tab(ui),
            Tab::Config => self.config_tab(ui),
        });
    }
}

// -----------------------------------------------------------------------------
// Entry points
// -----------------------------------------------------------------------------
fn start(options: eframe::NativeOptions) -> eframe::Result {
    eframe::run_native(
        "Oxywall",
        options,
        Box::new(|cc| Ok(Box::new(OxywallApp::new(cc)))),
    )
}

#[cfg(not(target_os = "android"))]
pub fn run() -> eframe::Result {
    let icon = {
        let img = image::load_from_memory(LOGO_ICON_PNG)
            .expect("icon decode")
            .to_rgba8();
        let (w, h) = img.dimensions();
        egui::IconData {
            rgba: img.into_raw(),
            width: w,
            height: h,
        }
    };

    start(eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Oxywall")
            .with_inner_size([720.0, 700.0])
            .with_min_inner_size([560.0, 560.0])
            .with_maximized(true)
            .with_icon(icon),
        persistence_path: Some(config_dir().join("window.ron")),
        ..Default::default()
    })
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: android_activity::AndroidApp) {
    android::init(app.clone());
    let _ = start(eframe::NativeOptions {
        android_app: Some(app),
        ..Default::default()
    });
    std::process::exit(0);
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
                lang.exact_only,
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
