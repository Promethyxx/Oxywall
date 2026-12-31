use super::flex::{flex, flex_id};
use super::http::api_error;
use super::{Api, KeyKind, MINUTE, Parsed, Search, Spec, is_picture_url, picture};
use crate::config::SizeFilter;
use crate::credits::Credit;
use anyhow::Result;
use reqwest::{Client, RequestBuilder, Url};
use serde::Deserialize;

const PAGE_SIZE: usize = 30;

pub(super) struct AlphaCoders;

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

impl Api for AlphaCoders {
    fn spec(&self) -> Spec {
        Spec {
            id: "alphacoders",
            key_url: Some("https://api.alphacoders.com/api/instructions"),
            name: "Alpha Coders",
            key: KeyKind::Required("ALPHACODERS_API_KEY"),
            window: MINUTE,
            default_limit: 30,
            enabled_by_default: false,
            daily: false,
        }
    }
    fn request(&self, client: &Client, search: &Search) -> Result<RequestBuilder> {
        let query = search.query;
        let key = search.key;
        let orientation = search.filter.orientation();
        let mut params: Vec<(&str, String)> = Vec::new();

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
        params.push(("page", search.page.to_string()));
        let url = Url::parse_with_params("https://api.alphacoders.com/4.0/search", &params)?;
        Ok(client.get(url))
    }
    fn parse(&self, body: &[u8], filter: &SizeFilter, _page: u32) -> Result<Parsed> {
        let image = |prefix: &str, id: &str, url: String, size: (u32, u32), credit| {
            picture(self, prefix, id, url, size, credit)
        };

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
                let credit = Credit::default();
                Some(image("alphacoders", &p.content_id, url, size, credit))
            })
            .collect();
        Ok((images, scanned, scanned >= PAGE_SIZE))
    }
}
