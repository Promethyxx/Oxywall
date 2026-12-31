use super::flex::flex;
use super::utc_date;
use super::{Api, HOUR, KeyKind, Parsed, Search, Spec, picture};
use crate::config::SizeFilter;
use crate::credits::{Credit, plain_text};
use anyhow::Result;
use reqwest::{Client, RequestBuilder, Url};
use serde::Deserialize;

const PAGE_SIZE: u32 = 50;
const MAX_BYTES: u64 = 60_000_000;

pub(super) struct Wikimedia;

pub(super) struct Potd;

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
    #[serde(default)]
    descriptionurl: Option<String>,
    #[serde(default)]
    extmetadata: serde_json::Value,
}

impl Api for Wikimedia {
    fn spec(&self) -> Spec {
        Spec {
            id: "wikimedia",
            key_url: None,
            name: "Wikimedia Commons",
            key: KeyKind::None,
            window: HOUR,
            default_limit: 500,
            enabled_by_default: false,
            daily: false,
        }
    }
    fn request(&self, client: &Client, search: &Search) -> Result<RequestBuilder> {
        let query = search.query;
        let page = search.page;
        let filter = search.filter;
        let mut params: Vec<(&str, String)> = Vec::new();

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
            ("gsrlimit", PAGE_SIZE.to_string()),
            ("gsroffset", ((page - 1) * PAGE_SIZE).to_string()),
            ("prop", "imageinfo".into()),
            ("iiprop", "url|size|mime|extmetadata".into()),
            ("iiextmetadatafilter", "Artist|LicenseShortName".into()),
        ]);
        let url = Url::parse_with_params("https://commons.wikimedia.org/w/api.php", &params)?;
        Ok(client.get(url))
    }
    fn parse(&self, body: &[u8], filter: &SizeFilter, _page: u32) -> Result<Parsed> {
        parse(self, true, body, filter)
    }
}

impl Api for Potd {
    fn spec(&self) -> Spec {
        Spec {
            id: "potd",
            key_url: None,
            name: "Wikimedia picture of the day",
            key: KeyKind::None,
            window: HOUR,
            default_limit: 500,
            enabled_by_default: false,
            daily: true,
        }
    }
    fn request(&self, client: &Client, _search: &Search) -> Result<RequestBuilder> {
        let mut params: Vec<(&str, String)> = Vec::new();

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
            ("iiprop", "url|size|mime|extmetadata".into()),
            ("iiextmetadatafilter", "Artist|LicenseShortName".into()),
        ]);
        let url = Url::parse_with_params("https://commons.wikimedia.org/w/api.php", &params)?;
        Ok(client.get(url))
    }
    fn parse(&self, body: &[u8], filter: &SizeFilter, _page: u32) -> Result<Parsed> {
        parse(self, false, body, filter)
    }
}

fn parse(source: &dyn Api, paged: bool, body: &[u8], filter: &SizeFilter) -> Result<Parsed> {
    let data: WikimediaSearch = serde_json::from_slice(body)?;
    let more = paged && data.next.is_some();
    let pages = data.query.map(|q| q.pages).unwrap_or_default();
    let scanned = pages.len();
    let images = pages
        .into_iter()
        .filter_map(|p| {
            let info = p.imageinfo.into_iter().next()?;
            if !matches!(info.mime.as_str(), "image/jpeg" | "image/png" | "image/jxl")
                || info.size > MAX_BYTES
            {
                return None;
            }
            let size = filter.pick(info.width, info.height)?;
            let meta = |key: &str| plain_text(info.extmetadata.get(key)?.get("value")?.as_str()?);
            let credit = Credit {
                author: meta("Artist"),
                license: meta("LicenseShortName"),
                page: info.descriptionurl,
                ..Credit::default()
            };
            Some(picture(
                source,
                source.spec().id,
                &p.pageid.to_string(),
                info.url,
                size,
                credit,
            ))
        })
        .collect();
    Ok((images, scanned, more))
}
