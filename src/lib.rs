#[cfg(target_os = "android")]
mod android;
mod lang;
mod limits;

use anyhow::Result;
use eframe::egui;
use lang::{fill, Lang, Language};
use limits::{format_wait, Limits, Usage};
use reqwest::{Client, StatusCode, Url};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::env;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
#[cfg(not(target_os = "android"))]
use std::sync::Mutex;
use tokio::fs::{create_dir_all, OpenOptions};
use tokio::io::AsyncWriteExt;
use tokio::time::{sleep, Duration};

// -----------------------------------------------------------------------------
// Embedded assets
// -----------------------------------------------------------------------------
const LOGO_DARK: &[u8] = include_bytes!("../assets/Oxywall_dark.png");
const LOGO_LIGHT: &[u8] = include_bytes!("../assets/Oxywall_light.png");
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
    ("nature landscape", &[
        "nature landscape", "countryside fields", "valley panorama",
        "river stream nature", "waterfall tropical", "prairie wildflowers",
        "savanna landscape", "desert dunes", "canyon landscape",
        "lake reflection nature", "spring blossoms landscape", "autumn foliage scenery",
    ]),
    ("space galaxy", &[
        "space galaxy", "nebula stars", "milky way night sky",
        "planet surface", "solar system", "aurora borealis sky",
        "cosmos deep space", "starfield universe", "supernova explosion",
        "astronaut space", "space station orbit", "moon surface craters",
    ]),
    ("architecture", &[
        "architecture building", "modern architecture", "gothic cathedral",
        "skyscraper cityscape", "ancient ruins", "japanese temple",
        "brutalist architecture", "art deco building", "bridge engineering",
        "interior design luxury", "mosque architecture", "castle medieval",
    ]),
    ("abstract", &[
        "abstract colorful", "geometric patterns", "fractal art",
        "abstract gradient", "minimalist abstract", "liquid abstract",
        "abstract smoke", "neon abstract", "abstract texture",
        "abstract waves", "marble texture abstract", "abstract light trails",
    ]),
    ("mountains", &[
        "mountains landscape", "snowy mountain peaks", "mountain lake alpine",
        "himalaya mountains", "volcano landscape", "mountain forest fog",
        "rocky mountains", "mountain sunset", "dolomites italy",
        "mountain trail hiking", "mountain clouds aerial", "fjord mountains norway",
    ]),
    ("art", &[
        "renaissance painting", "oil painting classic", "impressionist art",
        "baroque art painting", "watercolor painting", "surrealist art",
        "art nouveau illustration", "classical sculpture", "fresco painting",
        "romantic era painting", "ukiyo-e japanese art", "mosaic art ancient",
    ]),
    ("animals", &[
        "wildlife animal", "lion portrait", "eagle bird flight",
        "underwater fish coral", "wolf forest", "elephant savanna",
        "butterfly macro", "horse running", "owl night bird",
        "tiger jungle", "bear wilderness", "fox nature wildlife",
    ]),
    ("ocean", &[
        "ocean waves", "underwater coral reef", "deep sea creatures",
        "tropical beach turquoise", "ocean aerial view", "whale underwater",
        "surfing big wave", "jellyfish underwater", "shipwreck diving",
        "ocean sunset horizon", "manta ray underwater", "arctic ice ocean",
    ]),
    ("city", &[
        "city skyline night", "neon city street", "tokyo night city",
        "new york skyline", "cyberpunk city", "rainy city street",
        "city aerial view", "hong kong cityscape", "city traffic lights",
        "dubai skyline", "paris city night", "urban street photography",
    ]),
    ("forest", &[
        "dark forest fog", "enchanted forest", "bamboo forest",
        "autumn forest path", "tropical rainforest", "forest sunlight rays",
        "redwood giant trees", "forest snow winter", "mossy forest creek",
        "birch forest white", "forest aerial drone", "jungle dense vegetation",
    ]),
    ("macro", &[
        "macro water drops", "macro insect eyes", "macro flower petals",
        "snowflake macro crystal", "macro spider web dew", "macro feather detail",
        "macro leaf veins", "macro bubbles", "macro rust texture",
        "macro ice crystals", "macro dandelion seeds", "macro gemstone mineral",
    ]),
    ("weather", &[
        "lightning storm", "aurora borealis", "tornado storm",
        "dramatic clouds sky", "rainbow landscape", "blizzard snow storm",
        "fog mist morning", "sandstorm desert", "sunset dramatic sky",
        "thunder dark clouds", "ice storm frozen", "monsoon rain tropical",
    ]),
    ("vehicles", &[
        "supercar sports car", "motorcycle road", "vintage classic car",
        "fighter jet aircraft", "sailboat ocean", "train landscape scenic",
        "helicopter aerial", "racing car track", "spaceship concept",
        "submarine underwater", "hot air balloon", "off road 4x4 adventure",
    ]),
    ("fantasy", &[
        "fantasy landscape castle", "dragon fantasy art", "fantasy forest magical",
        "concept art sci-fi", "fantasy underwater city", "steampunk illustration",
        "dark fantasy artwork", "celestial fantasy art", "mythical creatures art",
        "enchanted kingdom", "fantasy warrior artwork", "alien planet landscape",
    ]),
    ("pop culture", &[
        "anime wallpaper", "anime scenery", "manga art style",
        "video game screenshot", "retro gaming pixel art", "pop art colorful",
        "synthwave retrowave", "vaporwave aesthetic", "comic book art",
        "cyberpunk anime", "studio ghibli style", "neon retro 80s",
    ]),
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
                .map(|s| SubTheme { name: s.to_string(), enabled: false })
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
    themes.push(Theme { name: name.to_string(), subs: Vec::new() });
    true
}

fn add_sub(theme: &mut Theme, name: &str) -> bool {
    let name = name.trim();
    if name.is_empty() || theme.subs.iter().any(|s| s.name.eq_ignore_ascii_case(name)) {
        return false;
    }
    theme.subs.push(SubTheme { name: name.to_string(), enabled: true });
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
        .map(|c| if c.is_control() || " <>:\"/\\|?*".contains(c) { '_' } else { c })
        .collect();
    let name = name.trim_matches('.');
    if name.is_empty() { "theme".to_string() } else { name.to_string() }
}

// -----------------------------------------------------------------------------
// Sizes
// -----------------------------------------------------------------------------
#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
struct Sizes {
    full_hd: bool,
    qhd: bool,
    uhd: bool,
    custom: bool,
    custom_width: u32,
    custom_height: u32,
    exact_only: bool,
}

impl Default for Sizes {
    fn default() -> Self {
        Self {
            full_hd: true,
            qhd: false,
            uhd: true,
            custom: false,
            custom_width: 3440,
            custom_height: 1440,
            exact_only: false,
        }
    }
}

impl Sizes {
    fn targets(&self) -> Vec<(u32, u32)> {
        let mut list = Vec::new();
        if self.full_hd { list.push((1920, 1080)); }
        if self.qhd { list.push((2560, 1440)); }
        if self.uhd { list.push((3840, 2160)); }
        if self.custom { list.push((self.custom_width, self.custom_height)); }
        list.sort_by_key(|&(w, h)| std::cmp::Reverse(w as u64 * h as u64));
        list.dedup();
        list
    }
}

#[derive(Clone)]
struct SizeFilter {
    targets: Vec<(u32, u32)>,
    exact_only: bool,
}

impl SizeFilter {
    fn pick(&self, width: u32, height: u32) -> Option<(u32, u32)> {
        self.targets.iter().copied().find(|&(w, h)| {
            if self.exact_only {
                width == w && height == h
            } else {
                width >= w && height >= h
            }
        })
    }

    fn orientation(&self) -> Option<&'static str> {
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
// API responses
// -----------------------------------------------------------------------------
#[derive(Debug, Deserialize)]
struct PexelsSearch {
    photos: Vec<PexelsPhoto>,
    next_page: Option<String>,
}

#[derive(Debug, Deserialize)]
struct PexelsPhoto {
    id: u64,
    width: u32,
    height: u32,
    src: PexelsSrc,
}

#[derive(Debug, Deserialize)]
struct PexelsSrc {
    original: String,
}

#[derive(Debug, Deserialize)]
struct UnsplashSearch {
    results: Vec<UnsplashPhoto>,
}

#[derive(Debug, Deserialize)]
struct UnsplashPhoto {
    id: String,
    width: u32,
    height: u32,
    urls: UnsplashUrls,
}

#[derive(Debug, Deserialize)]
struct UnsplashUrls {
    raw: String,
}

#[derive(Debug, Deserialize)]
struct PixabaySearch {
    hits: Vec<PixabayPhoto>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PixabayPhoto {
    id: u64,
    image_width: u32,
    image_height: u32,
    #[serde(rename = "imageURL")]
    image_url: Option<String>,
    #[serde(rename = "fullHDURL")]
    full_hd_url: Option<String>,
    #[serde(rename = "largeImageURL")]
    large_image_url: Option<String>,
}

fn scale_to_box(width: u32, height: u32, max: u32) -> (u32, u32) {
    let longest = width.max(height);
    if longest <= max {
        return (width, height);
    }
    let ratio = max as f64 / longest as f64;
    (
        (width as f64 * ratio).round() as u32,
        (height as f64 * ratio).round() as u32,
    )
}

impl PixabayPhoto {
    fn best_source(&self) -> Option<(&str, u32, u32)> {
        let (w, h) = (self.image_width, self.image_height);
        if let Some(url) = &self.image_url {
            return Some((url, w, h));
        }
        if let Some(url) = &self.full_hd_url {
            let (w, h) = scale_to_box(w, h, 1920);
            return Some((url, w, h));
        }
        self.large_image_url.as_deref().map(|url| {
            let (w, h) = scale_to_box(w, h, 1280);
            (url, w, h)
        })
    }
}

struct Image {
    id: String,
    url: String,
    width: u32,
    height: u32,
    resize_locally: bool,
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

#[derive(Debug)]
struct HttpError {
    status: StatusCode,
    detail: String,
}

impl std::fmt::Display for HttpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "HTTP {} {}", self.status, self.detail)
    }
}

impl std::error::Error for HttpError {}

async fn http_error(resp: reqwest::Response) -> anyhow::Error {
    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    let detail: String = body.trim().chars().take(200).collect();
    HttpError { status, detail }.into()
}

fn blocks_source(error: &anyhow::Error) -> bool {
    error
        .downcast_ref::<HttpError>()
        .is_some_and(|e| matches!(e.status.as_u16(), 400 | 401 | 403 | 429))
}

// -----------------------------------------------------------------------------
// Sources
// -----------------------------------------------------------------------------
#[derive(Clone, Copy, PartialEq)]
enum Source {
    Pexels,
    Unsplash,
    Pixabay,
}

impl Source {
    fn name(self) -> &'static str {
        match self {
            Source::Pexels => "Pexels",
            Source::Unsplash => "Unsplash",
            Source::Pixabay => "Pixabay",
        }
    }

    fn window(self) -> u64 {
        match self {
            Source::Pexels | Source::Unsplash => 3600,
            Source::Pixabay => 60,
        }
    }

    fn limit(self, limits: &Limits) -> u32 {
        match self {
            Source::Pexels => limits.pexels,
            Source::Unsplash => limits.unsplash,
            Source::Pixabay => limits.pixabay,
        }
    }

    fn search_url(self, query: &str, page: u32, key: &str, filter: &SizeFilter) -> Result<Url> {
        let page = page.to_string();
        let mut params = vec![("page", page.as_str())];
        let base = match self {
            Source::Pexels => {
                params.extend([("query", query), ("per_page", "80")]);
                if let Some(o) = filter.orientation() {
                    params.push(("orientation", o));
                }
                "https://api.pexels.com/v1/search"
            }
            Source::Unsplash => {
                params.extend([("query", query), ("per_page", "30"), ("client_id", key)]);
                if let Some(o) = filter.orientation() {
                    params.push(("orientation", o));
                }
                "https://api.unsplash.com/search/photos"
            }
            Source::Pixabay => {
                let orientation = match filter.orientation() {
                    Some("landscape") => "horizontal",
                    Some("portrait") => "vertical",
                    _ => "all",
                };
                params.extend([
                    ("key", key),
                    ("q", query),
                    ("image_type", "photo"),
                    ("orientation", orientation),
                    ("per_page", "200"),
                    ("safesearch", "true"),
                ]);
                "https://pixabay.com/api/"
            }
        };
        Ok(Url::parse_with_params(base, &params)?)
    }

    fn parse(self, body: &[u8], filter: &SizeFilter) -> Result<(Vec<Image>, usize, bool)> {
        match self {
            Source::Pexels => {
                let data: PexelsSearch = serde_json::from_slice(body)?;
                let scanned = data.photos.len();
                let more = data.next_page.is_some();
                let images = data
                    .photos
                    .into_iter()
                    .filter_map(|p| {
                        let (w, h) = filter.pick(p.width, p.height)?;
                        let url = if (w, h) == (p.width, p.height) {
                            p.src.original
                        } else {
                            format!(
                                "{}?auto=compress&cs=tinysrgb&fm=jpg&fit=crop&w={}&h={}",
                                p.src.original, w, h
                            )
                        };
                        Some(Image {
                            id: format!("pexels_{}", p.id),
                            url,
                            width: w,
                            height: h,
                            resize_locally: false,
                        })
                    })
                    .collect();
                Ok((images, scanned, more))
            }
            Source::Unsplash => {
                let data: UnsplashSearch = serde_json::from_slice(body)?;
                let scanned = data.results.len();
                let images = data
                    .results
                    .into_iter()
                    .filter_map(|p| {
                        let (w, h) = filter.pick(p.width, p.height)?;
                        Some(Image {
                            id: format!("unsplash_{}", p.id),
                            url: format!("{}&w={}&h={}&fit=crop&fm=jpg&q=100", p.urls.raw, w, h),
                            width: w,
                            height: h,
                            resize_locally: false,
                        })
                    })
                    .collect();
                Ok((images, scanned, scanned > 0))
            }
            Source::Pixabay => {
                let data: PixabaySearch = serde_json::from_slice(body)?;
                let scanned = data.hits.len();
                let images = data
                    .hits
                    .iter()
                    .filter_map(|p| {
                        let (url, avail_w, avail_h) = p.best_source()?;
                        let (w, h) = filter.pick(avail_w, avail_h)?;
                        Some(Image {
                            id: format!("pixabay_{}", p.id),
                            url: url.to_string(),
                            width: w,
                            height: h,
                            resize_locally: true,
                        })
                    })
                    .collect();
                Ok((images, scanned, scanned == 200))
            }
        }
    }
}

struct Quota {
    limits: Limits,
    usage: Usage,
    path: PathBuf,
}

impl Quota {
    fn acquire(&mut self, source: Source) -> Result<(), u64> {
        let limit = source.limit(&self.limits);
        self.usage.acquire(source.name(), limit, source.window(), limits::now())?;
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
        let mut request = client.get(source.search_url(query, page, key, filter)?);
        if source == Source::Pexels {
            request = request.header("Authorization", key);
        }
        let resp = request.send().await.map_err(reqwest::Error::without_url)?;
        if !resp.status().is_success() {
            if scanned == 0 {
                return Err(http_error(resp).await);
            }
            break;
        }
        let body = resp.bytes().await.map_err(reqwest::Error::without_url)?;
        let (images, count, more) = source.parse(&body, filter)?;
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
        log(fill(lang.searching, &[&(index + 1), &job.queries.len(), &lang.theme_name(query)]));

        let mut images = Vec::new();
        let mut blocked = Vec::new();
        let mut waits = Vec::new();
        for (source, key) in &keys {
            match search(client, *source, query, key, &job.filter, &mut quota).await {
                Ok(Search::Limited(wait)) => {
                    waits.push(wait);
                    if announced.insert(source.name()) {
                        let unit = if source.window() == 60 { lang.per_minute } else { lang.per_hour };
                        let limit = format!("{}{}", source.limit(&quota.limits), unit);
                        log(fill(lang.limit_reached, &[&source.name(), &limit, &format_wait(wait)]));
                    }
                }
                Ok(Search::Found(found, scanned)) => {
                    announced.remove(source.name());
                    log(fill(lang.results, &[&source.name(), &found.len(), &scanned]));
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
                    log(format!("  ✅ [{}/{}] {} — {}", downloaded, images.len(), size, img.id));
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
    let builder = Client::builder().timeout(Duration::from_secs(60));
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
fn load_texture(ctx: &egui::Context, name: &str, bytes: &[u8]) -> egui::TextureHandle {
    let image = image::load_from_memory(bytes)
        .expect("Failed to decode image")
        .to_rgba8();
    let (w, h) = image.dimensions();
    let color_image = egui::ColorImage::from_rgba_unmultiplied(
        [w as usize, h as usize],
        image.as_raw(),
    );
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
            let browse = ui.add_enabled(enabled, egui::Button::new(browse_label)).clicked();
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
#[derive(Serialize, Deserialize, Default)]
struct AppConfig {
    output_dir: Option<String>,
    env_path: Option<String>,
    #[serde(default)]
    sizes: Sizes,
    #[serde(default)]
    language: Language,
    #[serde(default)]
    limits: Limits,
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

    pexels_key: String,
    unsplash_key: String,
    pixabay_key: String,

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
        let (themes, themes_error) = load_themes(cfg.language.text());

        let mut app = Self {
            dark_mode: true,
            tex_dark: load_texture(ctx, "logo_dark", LOGO_DARK),
            tex_light: load_texture(ctx, "logo_light", LOGO_LIGHT),
            tab: Tab::Download,
            language: cfg.language,
            pexels_key: env::var("PEXELS_API_KEY").unwrap_or_default(),
            unsplash_key: env::var("UNSPLASH_API_KEY").unwrap_or_default(),
            pixabay_key: env::var("PIXABAY_API_KEY").unwrap_or_default(),
            env_path: String::new(),
            #[cfg(not(target_os = "android"))]
            output_dir: cfg
                .output_dir
                .unwrap_or_else(|| default_output_dir().to_string_lossy().into_owned()),
            #[cfg(target_os = "android")]
            output_dir: android::pictures_dir().join("Oxywall").to_string_lossy().into_owned(),
            sizes: cfg.sizes,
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
        let Ok(content) = std::fs::read_to_string(path) else { return };
        for line in content.trim_start_matches('\u{feff}').lines() {
            let line = line.trim();
            if line.starts_with('#') {
                continue;
            }
            let Some((key, val)) = line.split_once('=') else { continue };
            let val = val.trim().trim_matches('"').trim_matches('\'').trim().to_string();
            match key.trim() {
                "PEXELS_API_KEY" => self.pexels_key = val,
                "UNSPLASH_API_KEY" => self.unsplash_key = val,
                "PIXABAY_API_KEY" => self.pixabay_key = val,
                _ => {}
            }
        }
    }

    #[cfg(target_os = "android")]
    fn save_keys(&mut self) {
        let dir = config_dir();
        let path = dir.join(".env");
        let saved = std::fs::create_dir_all(&dir)
            .and_then(|()| std::fs::write(&path, self.env_content()));
        if saved.is_err() {
            self.log_lines.push(fill(self.language.text().write_failed, &[&path.display()]));
        }
    }

    fn env_content(&self) -> String {
        format!(
            "PEXELS_API_KEY={}\nUNSPLASH_API_KEY={}\nPIXABAY_API_KEY={}\n",
            self.pexels_key, self.unsplash_key, self.pixabay_key
        )
    }

    #[cfg(not(target_os = "android"))]
    fn write_env_file(&mut self, path: &Path) {
        if std::fs::write(path, self.env_content()).is_ok() {
            self.env_path = path.to_string_lossy().into_owned();
            self.persist_config();
            self.log_lines.push(fill(self.language.text().env_saved, &[&path.display()]));
        } else {
            self.log_lines.push(fill(self.language.text().write_failed, &[&path.display()]));
        }
    }

    fn persist_config(&mut self) {
        let config = AppConfig {
            output_dir: Some(self.output_dir.clone()),
            env_path: (!self.env_path.is_empty()).then(|| self.env_path.clone()),
            sizes: self.sizes.clone(),
            language: self.language,
            limits: self.limits,
        };
        if let Err(e) = write_json("config.json", &config) {
            self.log_lines.push(fill(self.language.text().save_failed, &[&"config.json", &e]));
        }
    }

    fn persist_themes(&mut self) {
        if let Err(e) = write_json("themes.json", &self.themes) {
            self.log_lines.push(fill(self.language.text().save_failed, &[&"themes.json", &e]));
        }
    }

    fn keys(&self) -> Vec<(Source, String)> {
        [
            (Source::Pexels, &self.pexels_key),
            (Source::Unsplash, &self.unsplash_key),
            (Source::Pixabay, &self.pixabay_key),
        ]
        .into_iter()
        .map(|(source, key)| (source, key.trim().to_string()))
        .filter(|(_, key)| !key.is_empty())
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
            limits: self.limits,
        };

        let (tx, rx) = mpsc::channel::<String>();
        self.log_rx = Some(rx);
        self.is_running = true;
        self.log_lines.clear();
        self.log_lines.push(fill(self.language.text().output_dir, &[&self.output_dir]));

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
                DialogKind::OutputDir => dialog
                    .set_title(lang.dialog_output)
                    .pick_folder(),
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
        let Some(picked) = dialog.result.lock().unwrap().clone() else { return };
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

    fn keys_group(&mut self, ui: &mut egui::Ui) {
        let lang = self.language.text();
        #[cfg(target_os = "android")]
        let mut edited = false;

        ui.group(|ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new(lang.api_keys).strong());
            let field_width = (ui.available_width() - 160.0).clamp(100.0, 280.0);
            egui::Grid::new("api_keys_grid")
                .num_columns(3)
                .spacing([8.0, 6.0])
                .show(ui, |ui| {
                    for (label, hint, key) in [
                        ("Pexels", "PEXELS_API_KEY", &mut self.pexels_key),
                        ("Unsplash", "UNSPLASH_API_KEY", &mut self.unsplash_key),
                        ("Pixabay", "PIXABAY_API_KEY", &mut self.pixabay_key),
                    ] {
                        ui.label(label);
                        let _field = ui.add_sized(
                            [field_width, 20.0],
                            egui::TextEdit::singleline(key).hint_text(hint).password(true),
                        );
                        #[cfg(not(target_os = "android"))]
                        if ui.button(lang.copy).clicked() {
                            ui.ctx().copy_text(key.clone());
                        }
                        #[cfg(target_os = "android")]
                        {
                            edited |= _field.lost_focus();
                            if ui.button(lang.paste).clicked()
                                && let Some(text) = android::clipboard_text()
                            {
                                *key = text.trim().to_string();
                                edited = true;
                            }
                        }
                        ui.end_row();
                    }
                });
            #[cfg(not(target_os = "android"))]
            if !self.keys().is_empty() {
                let label = if self.env_path.is_empty() { lang.env_save } else { lang.env_update };
                if ui.add_enabled(self.dialog.is_none(), egui::Button::new(label)).clicked() {
                    let ctx = ui.ctx().clone();
                    self.open_dialog(DialogKind::SaveEnv, &ctx);
                }
            }
        });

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
            let (edit, browse) = path_row(ui, &mut self.output_dir, lang.output_hint, lang.browse, idle);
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

        #[cfg(not(target_os = "android"))]
        self.env_group(ui);
        self.keys_group(ui);
        self.output_group(ui);

        ui.group(|ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new(lang.sizes).strong());
            let mut changed = false;
            ui.horizontal_wrapped(|ui| {
                changed |= ui.checkbox(&mut self.sizes.full_hd, "1920×1080").changed();
                changed |= ui.checkbox(&mut self.sizes.qhd, "2560×1440").changed();
                changed |= ui.checkbox(&mut self.sizes.uhd, "3840×2160").changed();
            });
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
            Some(lang.need_key)
        } else {
            None
        };
        #[cfg(target_os = "android")]
        let problem = problem.or((!self.storage_access).then_some(lang.storage_needed));

        ui.horizontal_wrapped(|ui| {
            let label = if self.is_running { lang.running } else { lang.get };
            let button = egui::Button::new(egui::RichText::new(label).size(16.0));
            if ui.add_enabled(!self.is_running && problem.is_none(), button).clicked() {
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
                None => ui.label(fill(lang.estimate, &[&selected, &(selected * MAX_PAGES as usize)])),
            };
        });

        ui.separator();

        let scroll = egui::ScrollArea::vertical()
            .id_salt("log")
            .auto_shrink([false; 2])
            .stick_to_bottom(true);
        #[cfg(target_os = "android")]
        let scroll = scroll.max_height(240.0);
        scroll
            .show(ui, |ui| {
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
                self.themes.iter_mut().flat_map(|t| &mut t.subs).for_each(|s| s.enabled = true);
                changed = true;
            }
            if ui.button(lang.uncheck_all).clicked() {
                self.themes.iter_mut().flat_map(|t| &mut t.subs).for_each(|s| s.enabled = false);
                changed = true;
            }
            if ui.button(lang.restore_defaults).clicked() {
                restore_defaults(&mut self.themes);
                changed = true;
            }
            ui.label(fill(lang.checked_count, &[&selected_queries(&self.themes).len()]));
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

        let mut delete_theme = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false; 2])
            .show(ui, |ui| {
                for (index, theme) in self.themes.iter_mut().enumerate() {
                    let id = ui.make_persistent_id(("theme", theme.name.as_str()));
                    egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, false)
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
                                    if ui.small_button("✖").on_hover_text(lang.delete_sub).clicked() {
                                        delete_sub = Some(sub_index);
                                    }
                                    changed |= ui.checkbox(&mut sub.enabled, lang.theme_name(&sub.name)).changed();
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
                                let enter = edit.lost_focus()
                                    && ui.input(|i| i.key_pressed(egui::Key::Enter));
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
        let lang = self.language.text();
        let mut changed = false;
        ui.group(|ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new(lang.language).strong());
            ui.horizontal(|ui| {
                for language in Language::ALL {
                    changed |= ui
                        .radio_value(&mut self.language, language, language.name())
                        .changed();
                }
            });
        });
        ui.group(|ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new(lang.limits_title).strong());
            egui::Grid::new("limits_grid")
                .num_columns(3)
                .spacing([8.0, 6.0])
                .show(ui, |ui| {
                    for (source, value) in [
                        (Source::Pexels, &mut self.limits.pexels),
                        (Source::Unsplash, &mut self.limits.unsplash),
                        (Source::Pixabay, &mut self.limits.pixabay),
                    ] {
                        ui.label(source.name());
                        changed |= ui
                            .add(egui::DragValue::new(value).range(1..=100_000))
                            .changed();
                        ui.label(if source.window() == 60 { lang.per_minute } else { lang.per_hour });
                        ui.end_row();
                    }
                });
            ui.label(lang.limits_hint);
        });
        if changed {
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

        egui::Panel::top("header")
            .min_size(72.0)
            .show(ui, |ui| {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let tex = if self.dark_mode { &self.tex_dark } else { &self.tex_light };
                    let logo_h = 52.0;
                    let aspect = tex.resolution_vec2().x / tex.resolution_vec2().y;
                    ui.add(
                        egui::Image::new(tex)
                            .fit_to_exact_size(egui::vec2(logo_h * aspect, logo_h)),
                    );
                    ui.add_space(12.0);
                    ui.label(
                        egui::RichText::new(format!("Oxywall {}", APP_VERSION))
                            .size(22.0)
                            .strong(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let icon = if self.dark_mode { lang.theme_light } else { lang.theme_dark };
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
