use crate::config::SizeFilter;
use anyhow::Result;
use reqwest::{Client, RequestBuilder, StatusCode, Url};
use serde::{Deserialize, Deserializer};

pub struct Image {
    pub id: String,
    pub url: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug)]
pub struct HttpError {
    pub status: StatusCode,
    pub detail: String,
}

impl std::fmt::Display for HttpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "HTTP {} {}", self.status, self.detail)
    }
}

impl std::error::Error for HttpError {}

pub const MAX_JSON_BYTES: usize = 20_000_000;

/// The body of `resp`, refused when it is larger than `max` bytes.
pub async fn read_body(mut resp: reqwest::Response, max: usize) -> Result<Vec<u8>> {
    let mut body = Vec::new();
    while let Some(chunk) = resp.chunk().await.map_err(reqwest::Error::without_url)? {
        if body.len().saturating_add(chunk.len()) > max {
            anyhow::bail!("response larger than {} MB", max / 1_000_000);
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

pub async fn http_error(resp: reqwest::Response) -> anyhow::Error {
    let status = resp.status();
    let body = read_body(resp, MAX_JSON_BYTES).await.unwrap_or_default();
    let body = String::from_utf8_lossy(&body);
    let detail: String = body.trim().chars().take(200).collect();
    HttpError { status, detail }.into()
}

fn api_error(status: u16, detail: impl Into<String>) -> anyhow::Error {
    HttpError {
        status: StatusCode::from_u16(status).unwrap_or(StatusCode::BAD_REQUEST),
        detail: detail.into(),
    }
    .into()
}

pub fn blocks_source(error: &anyhow::Error) -> bool {
    error
        .downcast_ref::<HttpError>()
        .is_some_and(|e| matches!(e.status.as_u16(), 401 | 403 | 429))
}

fn flex<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    flex_opt(d).map(Option::unwrap_or_default)
}

fn flex_opt<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u32>, D::Error> {
    Ok(match serde_json::Value::deserialize(d)? {
        serde_json::Value::Number(n) => n.as_u64().and_then(|v| u32::try_from(v).ok()),
        serde_json::Value::String(s) => s.trim().parse().ok(),
        _ => None,
    })
}

fn flex_id<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(match serde_json::Value::deserialize(d)? {
        serde_json::Value::String(s) => s,
        other => other.to_string(),
    })
}

fn is_picture_url(url: &str) -> bool {
    let path = url
        .split(['?', '#'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    [".jpg", ".jpeg", ".png", ".jxl"]
        .iter()
        .any(|ext| path.ends_with(ext))
}

fn secure(url: String) -> String {
    match url.strip_prefix("http://") {
        Some(rest) => format!("https://{rest}"),
        None => url,
    }
}

/// Identifiers end up in file names and in the download history.
fn file_safe(id: &str) -> String {
    id.chars()
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect()
}

// -----------------------------------------------------------------------------
// API responses
// -----------------------------------------------------------------------------
#[derive(Deserialize)]
struct PexelsSearch {
    photos: Vec<PexelsPhoto>,
    next_page: Option<String>,
}

#[derive(Deserialize)]
struct PexelsPhoto {
    id: u64,
    width: u32,
    height: u32,
    src: PexelsSrc,
}

#[derive(Deserialize)]
struct PexelsSrc {
    original: String,
}

#[derive(Deserialize)]
struct UnsplashSearch {
    results: Vec<UnsplashPhoto>,
}

#[derive(Deserialize)]
struct UnsplashPhoto {
    id: String,
    width: u32,
    height: u32,
    urls: UnsplashUrls,
}

#[derive(Deserialize)]
struct UnsplashUrls {
    raw: String,
}

#[derive(Deserialize)]
struct PixabaySearch {
    hits: Vec<PixabayPhoto>,
}

#[derive(Deserialize)]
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

#[derive(Deserialize)]
struct WallhavenSearch {
    data: Vec<WallhavenPhoto>,
    meta: WallhavenMeta,
}

#[derive(Deserialize)]
struct WallhavenPhoto {
    id: String,
    path: String,
    #[serde(deserialize_with = "flex")]
    dimension_x: u32,
    #[serde(deserialize_with = "flex")]
    dimension_y: u32,
}

#[derive(Deserialize)]
struct WallhavenMeta {
    #[serde(deserialize_with = "flex")]
    current_page: u32,
    #[serde(deserialize_with = "flex")]
    last_page: u32,
}

#[derive(Deserialize)]
struct AlphaCodersSearch {
    #[serde(default)]
    success: bool,
    #[serde(default)]
    error: Option<String>,
    #[serde(default)]
    contents: Vec<AlphaCodersPhoto>,
}

#[derive(Deserialize)]
struct AlphaCodersPhoto {
    #[serde(deserialize_with = "flex_id")]
    content_id: String,
    #[serde(default, deserialize_with = "flex")]
    width: u32,
    #[serde(default, deserialize_with = "flex")]
    height: u32,
    #[serde(default)]
    src: Option<String>,
}

#[derive(Deserialize)]
struct FlickrSearch {
    stat: String,
    #[serde(default)]
    message: Option<String>,
    #[serde(default)]
    photos: Option<FlickrPage>,
}

#[derive(Deserialize)]
struct FlickrPage {
    #[serde(deserialize_with = "flex")]
    page: u32,
    #[serde(deserialize_with = "flex")]
    pages: u32,
    photo: Vec<FlickrPhoto>,
}

#[derive(Deserialize)]
struct FlickrPhoto {
    #[serde(deserialize_with = "flex_id")]
    id: String,
    url_o: Option<String>,
    #[serde(default, deserialize_with = "flex_opt")]
    width_o: Option<u32>,
    #[serde(default, deserialize_with = "flex_opt")]
    height_o: Option<u32>,
    url_k: Option<String>,
    #[serde(default, deserialize_with = "flex_opt")]
    width_k: Option<u32>,
    #[serde(default, deserialize_with = "flex_opt")]
    height_k: Option<u32>,
    url_h: Option<String>,
    #[serde(default, deserialize_with = "flex_opt")]
    width_h: Option<u32>,
    #[serde(default, deserialize_with = "flex_opt")]
    height_h: Option<u32>,
}

impl FlickrPhoto {
    fn variants(&self) -> [(Option<&String>, Option<u32>, Option<u32>); 3] {
        [
            (self.url_o.as_ref(), self.width_o, self.height_o),
            (self.url_k.as_ref(), self.width_k, self.height_k),
            (self.url_h.as_ref(), self.width_h, self.height_h),
        ]
    }
}

#[derive(Deserialize)]
struct OpenverseSearch {
    results: Vec<OpenversePhoto>,
    #[serde(default, deserialize_with = "flex")]
    page_count: u32,
}

#[derive(Deserialize)]
struct OpenversePhoto {
    id: String,
    url: String,
    #[serde(default, deserialize_with = "flex_opt")]
    width: Option<u32>,
    #[serde(default, deserialize_with = "flex_opt")]
    height: Option<u32>,
}

#[derive(Deserialize)]
struct WikimediaSearch {
    #[serde(rename = "continue")]
    next: Option<serde_json::Value>,
    query: Option<WikimediaQuery>,
}

#[derive(Deserialize)]
struct WikimediaQuery {
    pages: Vec<WikimediaPage>,
}

#[derive(Deserialize)]
struct WikimediaPage {
    pageid: u64,
    #[serde(default)]
    imageinfo: Vec<WikimediaInfo>,
}

#[derive(Deserialize)]
struct WikimediaInfo {
    url: String,
    #[serde(deserialize_with = "flex")]
    width: u32,
    #[serde(deserialize_with = "flex")]
    height: u32,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    mime: String,
}

#[derive(Deserialize)]
struct BingArchive {
    images: Vec<BingImage>,
}

#[derive(Deserialize)]
struct BingImage {
    startdate: String,
    urlbase: String,
}

#[derive(Deserialize)]
struct ApodPicture {
    date: String,
    media_type: String,
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    hdurl: Option<String>,
}

#[derive(Deserialize)]
struct NasaSearch {
    collection: NasaCollection,
}

#[derive(Deserialize)]
struct NasaCollection {
    items: Vec<NasaItem>,
    #[serde(default)]
    links: Vec<NasaLink>,
}

#[derive(Deserialize)]
struct NasaItem {
    #[serde(default)]
    data: Vec<NasaData>,
    #[serde(default)]
    links: Vec<NasaLink>,
}

#[derive(Deserialize)]
struct NasaData {
    nasa_id: String,
}

#[derive(Deserialize)]
struct NasaLink {
    href: String,
    #[serde(default)]
    rel: String,
    #[serde(default, deserialize_with = "flex_opt")]
    width: Option<u32>,
    #[serde(default, deserialize_with = "flex_opt")]
    height: Option<u32>,
}

#[derive(Deserialize)]
struct ClevelandSearch {
    data: Vec<ClevelandArtwork>,
}

#[derive(Deserialize)]
struct ClevelandArtwork {
    id: u64,
    images: Option<ClevelandImages>,
}

#[derive(Deserialize)]
struct ClevelandImages {
    print: Option<ClevelandImage>,
}

#[derive(Deserialize)]
struct ClevelandImage {
    url: String,
    #[serde(deserialize_with = "flex")]
    width: u32,
    #[serde(deserialize_with = "flex")]
    height: u32,
}

const WIKIMEDIA_PAGE: u32 = 50;
const WIKIMEDIA_MAX_BYTES: u64 = 60_000_000;
const CLEVELAND_PAGE: u32 = 100;
const ALPHACODERS_PAGE: usize = 30;
const BING_SIZES: [((u32, u32), &str); 2] = [((3840, 2160), "UHD"), ((1920, 1080), "1920x1080")];

fn utc_date(seconds: u64) -> String {
    let days = seconds / 86_400 + 719_468;
    let era = days / 146_097;
    let day_of_era = days % 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

// -----------------------------------------------------------------------------
// Sources
// -----------------------------------------------------------------------------
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Source {
    Pexels,
    Unsplash,
    Pixabay,
    Wallhaven,
    AlphaCoders,
    Flickr,
    Openverse,
    Wikimedia,
    Nasa,
    Cleveland,
    Bing,
    Apod,
    Potd,
}

pub enum KeyKind {
    Required(&'static str),
    Optional(&'static str),
    None,
}

impl Source {
    pub const ALL: [Source; 13] = [
        Source::Pexels,
        Source::Unsplash,
        Source::Pixabay,
        Source::Wallhaven,
        Source::AlphaCoders,
        Source::Flickr,
        Source::Openverse,
        Source::Wikimedia,
        Source::Nasa,
        Source::Cleveland,
        Source::Bing,
        Source::Apod,
        Source::Potd,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Source::Pexels => "Pexels",
            Source::Unsplash => "Unsplash",
            Source::Pixabay => "Pixabay",
            Source::Wallhaven => "Wallhaven",
            Source::AlphaCoders => "Alpha Coders",
            Source::Flickr => "Flickr",
            Source::Openverse => "Openverse",
            Source::Wikimedia => "Wikimedia Commons",
            Source::Nasa => "NASA",
            Source::Cleveland => "Cleveland Museum of Art",
            Source::Bing => "Bing daily",
            Source::Apod => "NASA APOD",
            Source::Potd => "Wikimedia picture of the day",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Source::Pexels => "pexels",
            Source::Unsplash => "unsplash",
            Source::Pixabay => "pixabay",
            Source::Wallhaven => "wallhaven",
            Source::AlphaCoders => "alphacoders",
            Source::Flickr => "flickr",
            Source::Openverse => "openverse",
            Source::Wikimedia => "wikimedia",
            Source::Nasa => "nasa",
            Source::Cleveland => "cleveland",
            Source::Bing => "bing",
            Source::Apod => "apod",
            Source::Potd => "potd",
        }
    }

    pub fn key(self) -> KeyKind {
        match self {
            Source::Pexels => KeyKind::Required("PEXELS_API_KEY"),
            Source::Unsplash => KeyKind::Required("UNSPLASH_API_KEY"),
            Source::Pixabay => KeyKind::Required("PIXABAY_API_KEY"),
            Source::Wallhaven => KeyKind::Optional("WALLHAVEN_API_KEY"),
            Source::AlphaCoders => KeyKind::Required("ALPHACODERS_API_KEY"),
            Source::Flickr => KeyKind::Required("FLICKR_API_KEY"),
            Source::Apod => KeyKind::Optional("NASA_API_KEY"),
            Source::Openverse
            | Source::Wikimedia
            | Source::Nasa
            | Source::Cleveland
            | Source::Bing
            | Source::Potd => KeyKind::None,
        }
    }

    pub fn env_var(self) -> Option<&'static str> {
        match self.key() {
            KeyKind::Required(var) | KeyKind::Optional(var) => Some(var),
            KeyKind::None => None,
        }
    }

    pub fn key_required(self) -> bool {
        matches!(self.key(), KeyKind::Required(_))
    }

    pub fn enabled_by_default(self) -> bool {
        matches!(self, Source::Pexels | Source::Unsplash | Source::Pixabay)
    }

    /// Daily pictures ignore the search words and are fetched once per run.
    pub fn is_daily(self) -> bool {
        matches!(self, Source::Bing | Source::Apod | Source::Potd)
    }

    pub fn window(self) -> u64 {
        match self {
            Source::Pixabay | Source::Wallhaven | Source::AlphaCoders => 60,
            _ => 3600,
        }
    }

    pub fn default_limit(self) -> u32 {
        match self {
            Source::Pexels => 200,
            Source::Unsplash => 50,
            Source::Pixabay => 100,
            Source::Wallhaven => 45,
            Source::AlphaCoders => 30,
            Source::Flickr => 1000,
            Source::Openverse => 60,
            Source::Apod => 30,
            Source::Wikimedia | Source::Nasa | Source::Cleveland | Source::Bing | Source::Potd => {
                500
            }
        }
    }

    pub fn request(
        self,
        client: &Client,
        query: &str,
        page: u32,
        key: &str,
        filter: &SizeFilter,
    ) -> Result<RequestBuilder> {
        let page_str = page.to_string();
        let mut params: Vec<(&str, String)> = Vec::new();
        let orientation = filter.orientation();
        let base = match self {
            Source::Pexels => {
                params.extend([("query", query.into()), ("per_page", "80".into())]);
                if let Some(o) = orientation {
                    params.push(("orientation", o.into()));
                }
                "https://api.pexels.com/v1/search"
            }
            Source::Unsplash => {
                params.extend([
                    ("query", query.into()),
                    ("per_page", "30".into()),
                    ("client_id", key.into()),
                ]);
                if let Some(o) = orientation {
                    params.push(("orientation", o.into()));
                }
                "https://api.unsplash.com/search/photos"
            }
            Source::Pixabay => {
                let orientation = match orientation {
                    Some("landscape") => "horizontal",
                    Some("portrait") => "vertical",
                    _ => "all",
                };
                params.extend([
                    ("key", key.into()),
                    ("q", query.into()),
                    ("image_type", "photo".into()),
                    ("orientation", orientation.into()),
                    ("per_page", "200".into()),
                    ("safesearch", "true".into()),
                ]);
                "https://pixabay.com/api/"
            }
            Source::Wallhaven => {
                params.extend([
                    ("q", query.into()),
                    ("categories", "111".into()),
                    ("purity", "100".into()),
                    ("sorting", "relevance".into()),
                ]);
                let list: Vec<String> = filter
                    .targets
                    .iter()
                    .map(|(w, h)| format!("{}x{}", w, h))
                    .collect();
                params.push(("resolutions", list.join(",")));
                if !key.is_empty() {
                    params.push(("apikey", key.into()));
                }
                "https://wallhaven.cc/api/v1/search"
            }
            Source::AlphaCoders => {
                let content_type = match orientation {
                    Some("landscape") => "wallpaper",
                    Some("portrait") => "mobile_wallpaper",
                    _ => "all",
                };
                params.extend([
                    ("auth", key.into()),
                    ("term", query.into()),
                    ("content_type", content_type.into()),
                ]);
                "https://api.alphacoders.com/4.0/search"
            }
            Source::Flickr => {
                params.extend([
                    ("method", "flickr.photos.search".into()),
                    ("api_key", key.into()),
                    ("text", query.into()),
                    ("per_page", "100".into()),
                    ("sort", "relevance".into()),
                    ("safe_search", "1".into()),
                    ("content_types", "0".into()),
                    ("media", "photos".into()),
                    ("license", "1,2,3,4,5,6,7,8,9,10".into()),
                    ("extras", "url_o,url_k,url_h".into()),
                    ("format", "json".into()),
                    ("nojsoncallback", "1".into()),
                ]);
                if let Some(o) = orientation {
                    params.push(("orientation", o.into()));
                }
                "https://api.flickr.com/services/rest/"
            }
            Source::Openverse => {
                params.extend([
                    ("q", query.into()),
                    ("page_size", "20".into()),
                    ("size", "large".into()),
                    ("mature", "false".into()),
                ]);
                match orientation {
                    Some("landscape") => params.push(("aspect_ratio", "wide".into())),
                    Some("portrait") => params.push(("aspect_ratio", "tall".into())),
                    _ => {}
                }
                "https://api.openverse.org/v1/images/"
            }
            Source::Wikimedia => {
                let mut search = format!("{} filetype:bitmap", query);
                if let [(w, h)] = filter.targets[..] {
                    search.push_str(&format!(" filew:{} fileh:{}", w, h));
                } else if let Some((w, h)) = filter.smallest() {
                    search.push_str(&format!(
                        " filew:>{} fileh:>{}",
                        w.saturating_sub(1),
                        h.saturating_sub(1)
                    ));
                }
                params.extend([
                    ("action", "query".into()),
                    ("format", "json".into()),
                    ("formatversion", "2".into()),
                    ("generator", "search".into()),
                    ("gsrsearch", search),
                    ("gsrnamespace", "6".into()),
                    ("gsrlimit", WIKIMEDIA_PAGE.to_string()),
                    ("gsroffset", ((page - 1) * WIKIMEDIA_PAGE).to_string()),
                    ("prop", "imageinfo".into()),
                    ("iiprop", "url|size|mime".into()),
                ]);
                "https://commons.wikimedia.org/w/api.php"
            }
            Source::Nasa => {
                params.extend([
                    ("q", query.into()),
                    ("media_type", "image".into()),
                    ("page_size", "100".into()),
                ]);
                "https://images-api.nasa.gov/search"
            }
            Source::Cleveland => {
                params.extend([
                    ("q", query.into()),
                    ("has_image", "1".into()),
                    ("limit", CLEVELAND_PAGE.to_string()),
                    ("skip", ((page - 1) * CLEVELAND_PAGE).to_string()),
                ]);
                "https://openaccess-api.clevelandart.org/api/artworks/"
            }
            Source::Bing => {
                params.extend([
                    ("format", "js".into()),
                    ("idx", "0".into()),
                    ("n", "1".into()),
                    ("mkt", "en-US".into()),
                ]);
                "https://www.bing.com/HPImageArchive.aspx"
            }
            Source::Apod => {
                let key = if key.is_empty() { "DEMO_KEY" } else { key };
                params.push(("api_key", key.into()));
                "https://api.nasa.gov/planetary/apod"
            }
            Source::Potd => {
                params.extend([
                    ("action", "query".into()),
                    ("format", "json".into()),
                    ("formatversion", "2".into()),
                    ("generator", "images".into()),
                    (
                        "titles",
                        format!("Template:Potd/{}", utc_date(crate::limits::now())),
                    ),
                    ("prop", "imageinfo".into()),
                    ("iiprop", "url|size|mime".into()),
                ]);
                "https://commons.wikimedia.org/w/api.php"
            }
        };
        if !self.is_daily() && !matches!(self, Source::Wikimedia | Source::Cleveland) {
            params.push(("page", page_str));
        }
        let mut url = Url::parse_with_params(base, &params)?;
        if self == Source::Cleveland {
            let query = format!("{}&cc0", url.query().unwrap_or_default());
            url.set_query(Some(&query));
        }
        let mut request = client.get(url);
        if self == Source::Pexels {
            request = request.header("Authorization", key);
        }
        Ok(request)
    }

    pub fn parse(
        self,
        body: &[u8],
        filter: &SizeFilter,
        page: u32,
    ) -> Result<(Vec<Image>, usize, bool)> {
        let image = |prefix: &str, id: &str, url: String, (width, height): (u32, u32)| Image {
            id: format!("{}_{}", prefix, file_safe(id)),
            url: secure(url),
            width,
            height,
        };
        match self {
            Source::Pexels => {
                let data: PexelsSearch = serde_json::from_slice(body)?;
                let scanned = data.photos.len();
                let more = data.next_page.is_some();
                let images = data
                    .photos
                    .into_iter()
                    .filter_map(|p| {
                        let size = filter.pick(p.width, p.height)?;
                        Some(image("pexels", &p.id.to_string(), p.src.original, size))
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
                        let size = filter.pick(p.width, p.height)?;
                        Some(image("unsplash", &p.id, p.urls.raw, size))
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
                        let size = filter.pick(avail_w, avail_h)?;
                        Some(image("pixabay", &p.id.to_string(), url.to_string(), size))
                    })
                    .collect();
                Ok((images, scanned, scanned == 200))
            }
            Source::Wallhaven => {
                let data: WallhavenSearch = serde_json::from_slice(body)?;
                let scanned = data.data.len();
                let more = data.meta.current_page < data.meta.last_page;
                let images = data
                    .data
                    .into_iter()
                    .filter(|p| is_picture_url(&p.path))
                    .filter_map(|p| {
                        let size = filter.pick(p.dimension_x, p.dimension_y)?;
                        Some(image("wallhaven", &p.id, p.path, size))
                    })
                    .collect();
                Ok((images, scanned, more))
            }
            Source::AlphaCoders => {
                let data: AlphaCodersSearch = serde_json::from_slice(body)?;
                if !data.success {
                    let error = data.error.unwrap_or_default();
                    let status = if error.contains("auth") { 401 } else { 400 };
                    return Err(api_error(status, error));
                }
                let scanned = data.contents.len();
                let images = data
                    .contents
                    .into_iter()
                    .filter_map(|p| {
                        let url = p.src.filter(|u| is_picture_url(u))?;
                        let size = filter.pick(p.width, p.height)?;
                        Some(image("alphacoders", &p.content_id, url, size))
                    })
                    .collect();
                Ok((images, scanned, scanned >= ALPHACODERS_PAGE))
            }
            Source::Flickr => {
                let data: FlickrSearch = serde_json::from_slice(body)?;
                if data.stat != "ok" {
                    return Err(api_error(401, data.message.unwrap_or(data.stat)));
                }
                let Some(photos) = data.photos else {
                    return Ok((Vec::new(), 0, false));
                };
                let scanned = photos.photo.len();
                let more = photos.page < photos.pages;
                let images = photos
                    .photo
                    .iter()
                    .filter_map(|p| {
                        p.variants().into_iter().find_map(|(url, w, h)| {
                            let url = url.filter(|u| is_picture_url(u))?;
                            let size = filter.pick(w?, h?)?;
                            Some(image("flickr", &p.id, url.clone(), size))
                        })
                    })
                    .collect();
                Ok((images, scanned, more))
            }
            Source::Openverse => {
                let data: OpenverseSearch = serde_json::from_slice(body)?;
                let scanned = data.results.len();
                let more = page < data.page_count;
                let images = data
                    .results
                    .into_iter()
                    .filter(|p| is_picture_url(&p.url))
                    .filter_map(|p| {
                        let size = filter.pick(p.width?, p.height?)?;
                        Some(image("openverse", &p.id, p.url, size))
                    })
                    .collect();
                Ok((images, scanned, more))
            }
            Source::Wikimedia | Source::Potd => {
                let data: WikimediaSearch = serde_json::from_slice(body)?;
                let more = self == Source::Wikimedia && data.next.is_some();
                let pages = data.query.map(|q| q.pages).unwrap_or_default();
                let scanned = pages.len();
                let images = pages
                    .into_iter()
                    .filter_map(|p| {
                        let info = p.imageinfo.into_iter().next()?;
                        if !matches!(info.mime.as_str(), "image/jpeg" | "image/png" | "image/jxl")
                            || info.size > WIKIMEDIA_MAX_BYTES
                        {
                            return None;
                        }
                        let size = filter.pick(info.width, info.height)?;
                        Some(image(self.id(), &p.pageid.to_string(), info.url, size))
                    })
                    .collect();
                Ok((images, scanned, more))
            }
            Source::Nasa => {
                let data: NasaSearch = serde_json::from_slice(body)?;
                let more = data.collection.links.iter().any(|l| l.rel == "next");
                let scanned = data.collection.items.len();
                let images = data
                    .collection
                    .items
                    .into_iter()
                    .filter_map(|item| {
                        let id = item.data.into_iter().next()?.nasa_id;
                        let link = item.links.into_iter().find(|l| l.rel == "canonical")?;
                        if !is_picture_url(&link.href) {
                            return None;
                        }
                        let size = filter.pick(link.width?, link.height?)?;
                        Some(image("nasa", &id, link.href, size))
                    })
                    .collect();
                Ok((images, scanned, more))
            }
            Source::Cleveland => {
                let data: ClevelandSearch = serde_json::from_slice(body)?;
                let scanned = data.data.len();
                let images = data
                    .data
                    .into_iter()
                    .filter_map(|art| {
                        let print = art.images?.print?;
                        if !is_picture_url(&print.url) {
                            return None;
                        }
                        let size = filter.pick(print.width, print.height)?;
                        Some(image("cleveland", &art.id.to_string(), print.url, size))
                    })
                    .collect();
                Ok((images, scanned, scanned as u32 >= CLEVELAND_PAGE))
            }
            Source::Bing => {
                let data: BingArchive = serde_json::from_slice(body)?;
                let scanned = data.images.len();
                let images = data
                    .images
                    .into_iter()
                    .filter_map(|p| {
                        let (size, suffix) = BING_SIZES
                            .iter()
                            .find_map(|&((w, h), suffix)| Some((filter.pick(w, h)?, suffix)))?;
                        let url = format!("https://www.bing.com{}_{}.jpg", p.urlbase, suffix);
                        Some(image("bing", &p.startdate, url, size))
                    })
                    .collect();
                Ok((images, scanned, false))
            }
            Source::Apod => {
                let data: ApodPicture = serde_json::from_slice(body)?;
                // The size is unknown until the file is downloaded.
                let images = data
                    .hdurl
                    .or(data.url)
                    .filter(|u| data.media_type == "image" && is_picture_url(u))
                    .map(|url| image("apod", &data.date, url, (0, 0)))
                    .into_iter()
                    .collect();
                Ok((images, 1, false))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filter() -> SizeFilter {
        SizeFilter {
            targets: vec![(1920, 1080)],
        }
    }

    #[test]
    fn wallhaven() {
        let body = br#"{"data":[{"id":"abc","path":"https://w.wallhaven.cc/full/ab/wallhaven-abc.jpg","dimension_x":1920,"dimension_y":1080},{"id":"small","path":"https://x/y.png","dimension_x":800,"dimension_y":600}],"meta":{"current_page":1,"last_page":4}}"#;
        let (images, scanned, more) = Source::Wallhaven.parse(body, &filter(), 1).unwrap();
        assert_eq!((images.len(), scanned, more), (1, 2, true));
        assert_eq!(images[0].id, "wallhaven_abc");
        assert_eq!((images[0].width, images[0].height), (1920, 1080));
    }

    #[test]
    fn alphacoders() {
        let ok = br#"{"success":true,"page":1,"contents":[{"content_id":12345,"width":"1920","height":1080,"src":"https://images.alphacoders.com/1/12345.jpg"}],"tag":{}}"#;
        let (images, _, more) = Source::AlphaCoders.parse(ok, &filter(), 1).unwrap();
        assert_eq!(images[0].id, "alphacoders_12345");
        assert!(!more);
        let err = br#"{"success":false,"error":"invalid_auth"}"#;
        let e = Source::AlphaCoders.parse(err, &filter(), 1).err().unwrap();
        assert!(blocks_source(&e));
    }

    #[test]
    fn flickr() {
        let body = br#"{"photos":{"page":1,"pages":"3","perpage":100,"total":250,"photo":[{"id":"42","url_k":"https://live.staticflickr.com/1/42_k.jpg","width_k":1920,"height_k":"1080","url_h":"https://live.staticflickr.com/1/42_h.jpg","width_h":1600,"height_h":1067},{"id":"43","url_h":"https://x/43.jpg","width_h":1600,"height_h":1067}]},"stat":"ok"}"#;
        let (images, scanned, more) = Source::Flickr.parse(body, &filter(), 1).unwrap();
        assert_eq!((images.len(), scanned, more), (1, 2, true));
        assert!(images[0].url.ends_with("42_k.jpg"));
        let fail =
            br#"{"stat":"fail","code":100,"message":"Invalid API Key (Key has invalid format)"}"#;
        assert!(blocks_source(
            &Source::Flickr.parse(fail, &filter(), 1).err().unwrap()
        ));
    }

    #[test]
    fn openverse() {
        let body = br#"{"result_count":240,"page_count":12,"page_size":20,"page":1,"results":[{"id":"9f","url":"https://live.staticflickr.com/a.jpg","width":1920,"height":1080},{"id":"no","url":"https://x/b.jpg","width":null,"height":null}]}"#;
        let (images, scanned, more) = Source::Openverse.parse(body, &filter(), 1).unwrap();
        assert_eq!((images.len(), scanned, more), (1, 2, true));
        let (_, _, more) = Source::Openverse.parse(body, &filter(), 12).unwrap();
        assert!(!more);
    }

    #[test]
    fn wikimedia() {
        let body = br#"{"batchcomplete":true,"continue":{"gsroffset":50,"continue":"gsroffset||"},"query":{"pages":[{"pageid":7,"ns":6,"title":"File:A.jpg","index":1,"imageinfo":[{"size":5000000,"width":1920,"height":1080,"url":"https://upload.wikimedia.org/a.jpg","mime":"image/jpeg"}]},{"pageid":8,"ns":6,"title":"File:B.tif","index":2,"imageinfo":[{"size":5000,"width":6000,"height":4000,"url":"https://upload.wikimedia.org/b.tif","mime":"image/tiff"}]}]}}"#;
        let (images, scanned, more) = Source::Wikimedia.parse(body, &filter(), 1).unwrap();
        assert_eq!((images.len(), scanned, more), (1, 2, true));
        let empty = br#"{"batchcomplete":true}"#;
        assert_eq!(Source::Wikimedia.parse(empty, &filter(), 1).unwrap().1, 0);
    }

    #[test]
    fn nasa() {
        let body = br#"{"collection":{"items":[{"href":"https://images-assets.nasa.gov/image/PIA14417/collection.json","data":[{"nasa_id":"PIA14417"}],"links":[{"href":"https://images-assets.nasa.gov/image/PIA14417/PIA14417~thumb.jpg","rel":"preview","render":"image","width":640,"height":320},{"href":"https://images-assets.nasa.gov/image/PIA14417/PIA14417~orig.jpg","rel":"canonical","render":"image","width":1920,"height":1080}]}],"links":[{"rel":"next","prompt":"Next","href":"http://images-api.nasa.gov/search?page=2"}],"metadata":{"total_hits":316}}}"#;
        let (images, scanned, more) = Source::Nasa.parse(body, &filter(), 1).unwrap();
        assert_eq!((images.len(), scanned, more), (1, 1, true));
        assert!(images[0].url.ends_with("~orig.jpg"));
    }

    #[test]
    fn cleveland() {
        let body = br#"{"info":{"total":546},"data":[{"id":93014,"images":{"web":{"url":"https://c/w.jpg","width":"1263","height":"775"},"print":{"url":"https://openaccess-cdn.clevelandart.org/1917.1335/1917.1335_print.jpg","width":"1920","height":"1080"}}},{"id":1,"images":null}]}"#;
        let (images, scanned, more) = Source::Cleveland.parse(body, &filter(), 1).unwrap();
        assert_eq!((images.len(), scanned, more), (1, 2, false));
        assert_eq!(images[0].id, "cleveland_93014");
    }

    #[test]
    fn bing() -> Result<()> {
        let body = br#"{"images":[{"startdate":"20261223","urlbase":"/th?id=OHR.X_EN-US1"}]}"#;
        let (images, scanned, more) = Source::Bing.parse(body, &filter(), 1)?;
        assert_eq!((images.len(), scanned, more), (1, 1, false));
        assert!(images.iter().all(|i| i.id == "bing_20261223"
            && i.url == "https://www.bing.com/th?id=OHR.X_EN-US1_1920x1080.jpg"));
        Ok(())
    }

    #[test]
    fn apod_keeps_pictures_only() -> Result<()> {
        let picture = br#"{"date":"2026-12-23","media_type":"image","url":"https://a/s.jpg","hdurl":"https://a/l.jpg"}"#;
        let (images, _, _) = Source::Apod.parse(picture, &filter(), 1)?;
        assert!(
            images
                .iter()
                .all(|i| i.url == "https://a/l.jpg" && i.width == 0)
        );
        assert_eq!(images.len(), 1);
        let video = br#"{"date":"2026-12-23","media_type":"video","url":"https://a/v"}"#;
        assert!(Source::Apod.parse(video, &filter(), 1)?.0.is_empty());
        Ok(())
    }

    #[test]
    fn picture_of_the_day_is_a_single_page() -> Result<()> {
        let body = br#"{"continue":{"iistart":"x"},"query":{"pages":[{"pageid":9,"imageinfo":[{"size":5000,"width":1920,"height":1080,"url":"https://u/a.jpg","mime":"image/jpeg"}]}]}}"#;
        let (images, _, more) = Source::Potd.parse(body, &filter(), 1)?;
        assert!(images.iter().all(|i| i.id == "potd_9"));
        assert_eq!((images.len(), more), (1, false));
        Ok(())
    }

    #[test]
    fn dates_are_formatted_in_utc() {
        assert_eq!(utc_date(0), "1970-01-01");
        assert_eq!(utc_date(951_782_400), "2000-02-29");
        assert_eq!(utc_date(1_798_761_599), "2026-12-31");
    }

    #[test]
    fn request_urls() {
        let client = Client::new();
        let f = filter();
        let url = |s: Source, key: &str| {
            s.request(&client, "space galaxy", 2, key, &f)
                .unwrap()
                .build()
                .unwrap()
                .url()
                .to_string()
        };
        let c = url(Source::Cleveland, "");
        assert!(c.ends_with("&cc0") && c.contains("skip=100"), "{c}");
        let w = url(Source::Wikimedia, "");
        assert!(w.contains("gsroffset=50") && !w.contains("page="), "{w}");
        assert!(!url(Source::Wallhaven, "").contains("apikey"));
        assert!(url(Source::Wallhaven, "k").contains("apikey=k"));
        assert!(url(Source::Wallhaven, "").contains("resolutions=1920x1080"));
    }

    #[test]
    fn pexels() -> Result<()> {
        let body = br#"{"next_page":"x","photos":[
            {"id":1,"width":1920,"height":1080,"src":{"original":"https://a/1.jpg"}},
            {"id":2,"width":4000,"height":3000,"src":{"original":"https://a/2.jpg"}},
            {"id":3,"width":10,"height":10,"src":{"original":"https://a/3.jpg"}}]}"#;
        let (images, scanned, more) = Source::Pexels.parse(body, &filter(), 1)?;
        assert_eq!((images.len(), scanned, more), (1, 3, true));
        assert_eq!(
            images.first().map(|i| i.url.as_str()),
            Some("https://a/1.jpg")
        );
        Ok(())
    }

    #[test]
    fn unsplash() -> Result<()> {
        let body = br#"{"results":[
            {"id":"u","width":1920,"height":1080,"urls":{"raw":"https://a/u?x=1"}},
            {"id":"v","width":10,"height":10,"urls":{"raw":"https://a/v?x=1"}}]}"#;
        let (images, scanned, more) = Source::Unsplash.parse(body, &filter(), 1)?;
        assert_eq!((images.len(), scanned, more), (1, 2, true));
        assert!(
            images
                .iter()
                .all(|i| i.id == "unsplash_u" && i.url == "https://a/u?x=1")
        );
        Ok(())
    }

    #[test]
    fn pixabay() -> Result<()> {
        let body = br#"{"hits":[
            {"id":1,"imageWidth":1920,"imageHeight":1080,"imageURL":"https://a/1.jpg"},
            {"id":2,"imageWidth":1920,"imageHeight":1080,"fullHDURL":"https://a/2.jpg"},
            {"id":3,"imageWidth":1920,"imageHeight":1080,"largeImageURL":"https://a/3.jpg"},
            {"id":4,"imageWidth":1920,"imageHeight":1080}]}"#;
        let (images, scanned, more) = Source::Pixabay.parse(body, &filter(), 1)?;
        assert_eq!((scanned, more), (4, false));
        assert!(
            images
                .iter()
                .any(|i| i.id == "pixabay_1" && i.url == "https://a/1.jpg")
        );
        assert!(!images.iter().any(|i| i.id == "pixabay_4"));
        Ok(())
    }

    #[test]
    fn identifiers_cannot_leave_their_folder() {
        assert_eq!(file_safe("x/../..\\y\n"), "x_.._.._y_");
        assert_eq!(file_safe("PIA 14417"), "PIA 14417");
    }

    #[test]
    fn errors_that_disable_a_source() {
        assert!(blocks_source(&api_error(401, "key")));
        assert!(!blocks_source(&api_error(500, "server")));
        assert!(!blocks_source(&api_error(400, "query")));
        assert!(api_error(429, "slow").to_string().contains("429"));
    }
}
