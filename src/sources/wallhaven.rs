use super::flex::flex;
use super::{Api, KeyKind, MINUTE, Parsed, Search, Spec, is_picture_url, picture};
use crate::config::SizeFilter;
use crate::credits::Credit;
use anyhow::Result;
use reqwest::{Client, RequestBuilder, Url};
use serde::Deserialize;

pub(super) struct Wallhaven;

#[derive(Deserialize)]
struct WallhavenSearch {
    data: Vec<WallhavenPhoto>,
    meta: WallhavenMeta,
}

#[derive(Deserialize)]
struct WallhavenPhoto {
    id: String,
    path: String,
    #[serde(default)]
    url: Option<String>,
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

impl Api for Wallhaven {
    fn spec(&self) -> Spec {
        Spec {
            id: "wallhaven",
            key_url: Some("https://wallhaven.cc/settings/account"),
            name: "Wallhaven",
            key: KeyKind::Optional("WALLHAVEN_API_KEY"),
            window: MINUTE,
            default_limit: 45,
            enabled_by_default: false,
            daily: false,
        }
    }
    fn request(&self, client: &Client, search: &Search) -> Result<RequestBuilder> {
        let query = search.query;
        let key = search.key;
        let filter = search.filter;
        let mut params: Vec<(&str, String)> = Vec::new();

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
        params.push(("page", search.page.to_string()));
        let url = Url::parse_with_params("https://wallhaven.cc/api/v1/search", &params)?;
        Ok(client.get(url))
    }
    fn parse(&self, body: &[u8], filter: &SizeFilter, _page: u32) -> Result<Parsed> {
        let image = |prefix: &str, id: &str, url: String, size: (u32, u32), credit| {
            picture(self, prefix, id, url, size, credit)
        };

        let data: WallhavenSearch = serde_json::from_slice(body)?;
        let scanned = data.data.len();
        let more = data.meta.current_page < data.meta.last_page;
        let images = data
            .data
            .into_iter()
            .filter(|p| is_picture_url(&p.path))
            .filter_map(|p| {
                let size = filter.pick(p.dimension_x, p.dimension_y)?;
                let credit = Credit {
                    page: p.url,
                    ..Credit::default()
                };
                Some(image("wallhaven", &p.id, p.path, size, credit))
            })
            .collect();
        Ok((images, scanned, more))
    }
}
