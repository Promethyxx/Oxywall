mod alphacoders;
mod apod;
mod bing;
mod cleveland;
mod flex;
mod flickr;
mod http;
mod nasa;
mod openverse;
mod pexels;
mod pixabay;
#[cfg(test)]
mod tests;
mod unsplash;
mod wallhaven;
mod wikimedia;

pub use http::{MAX_JSON_BYTES, blocks_source, http_error, read_body};

use crate::config::SizeFilter;
use crate::credits::Credit;
use anyhow::Result;
use reqwest::{Client, RequestBuilder};

const MINUTE: u64 = 60;
const HOUR: u64 = 3600;

pub struct Image {
    pub id: String,
    pub url: String,
    pub width: u32,
    pub height: u32,
    pub credit: Credit,
    /// Address its source asks to call when the picture is downloaded.
    pub ping: Option<(Source, String)>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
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

/// What never changes about a source.
struct Spec {
    id: &'static str,
    name: &'static str,
    key: KeyKind,
    /// Page where a key can be requested.
    #[cfg_attr(target_os = "android", allow(dead_code))]
    key_url: Option<&'static str>,
    window: u64,
    default_limit: u32,
    enabled_by_default: bool,
    /// Daily pictures ignore the search words and are fetched once per run.
    daily: bool,
}

struct Search<'a> {
    query: &'a str,
    page: u32,
    key: &'a str,
    filter: &'a SizeFilter,
}

/// The pictures of a page, the number of results read and whether another page follows.
type Parsed = (Vec<Image>, usize, bool);

/// What each source implements.
trait Api {
    fn spec(&self) -> Spec;
    fn request(&self, client: &Client, search: &Search) -> Result<RequestBuilder>;
    fn parse(&self, body: &[u8], filter: &SizeFilter, page: u32) -> Result<Parsed>;
    fn ping(&self, client: &Client, url: &str, _key: &str) -> RequestBuilder {
        client.get(url)
    }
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

    fn api(self) -> &'static dyn Api {
        match self {
            Source::Pexels => &pexels::Pexels,
            Source::Unsplash => &unsplash::Unsplash,
            Source::Pixabay => &pixabay::Pixabay,
            Source::Wallhaven => &wallhaven::Wallhaven,
            Source::AlphaCoders => &alphacoders::AlphaCoders,
            Source::Flickr => &flickr::Flickr,
            Source::Openverse => &openverse::Openverse,
            Source::Wikimedia => &wikimedia::Wikimedia,
            Source::Nasa => &nasa::Nasa,
            Source::Cleveland => &cleveland::Cleveland,
            Source::Bing => &bing::Bing,
            Source::Apod => &apod::Apod,
            Source::Potd => &wikimedia::Potd,
        }
    }

    pub fn name(self) -> &'static str {
        self.api().spec().name
    }

    pub fn id(self) -> &'static str {
        self.api().spec().id
    }

    pub fn key(self) -> KeyKind {
        self.api().spec().key
    }

    #[cfg(not(target_os = "android"))]
    pub fn key_url(self) -> Option<&'static str> {
        self.api().spec().key_url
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
        self.api().spec().enabled_by_default
    }

    /// The choice saved for this source, or else its default.
    pub fn is_enabled(self, choices: &std::collections::BTreeMap<String, bool>) -> bool {
        choices
            .get(self.id())
            .copied()
            .unwrap_or_else(|| self.enabled_by_default())
    }

    pub fn is_daily(self) -> bool {
        self.api().spec().daily
    }

    pub fn window(self) -> u64 {
        self.api().spec().window
    }

    pub fn default_limit(self) -> u32 {
        self.api().spec().default_limit
    }

    pub fn request(
        self,
        client: &Client,
        query: &str,
        page: u32,
        key: &str,
        filter: &SizeFilter,
    ) -> Result<RequestBuilder> {
        let search = Search {
            query,
            page,
            key,
            filter,
        };
        self.api().request(client, &search)
    }

    pub fn parse(self, body: &[u8], filter: &SizeFilter, page: u32) -> Result<Parsed> {
        self.api().parse(body, filter, page)
    }

    pub fn ping(self, client: &Client, url: &str, key: &str) -> RequestBuilder {
        self.api().ping(client, url, key)
    }
}

fn picture(
    source: &dyn Api,
    prefix: &str,
    id: &str,
    url: String,
    (width, height): (u32, u32),
    credit: Credit,
) -> Image {
    Image {
        id: format!("{}_{}", prefix, file_safe(id)),
        url: secure(url),
        width,
        height,
        credit: Credit {
            source: source.spec().name.to_string(),
            ..credit
        },
        ping: None,
    }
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
