use super::flex::{flex, flex_opt};
use super::{Api, HOUR, KeyKind, Parsed, Search, Spec, is_picture_url, picture};
use crate::config::SizeFilter;
use crate::credits::Credit;
use anyhow::Result;
use reqwest::{Client, RequestBuilder, Url};
use serde::Deserialize;

pub(super) struct Openverse;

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
    #[serde(default)]
    creator: Option<String>,
    #[serde(default)]
    creator_url: Option<String>,
    #[serde(default)]
    foreign_landing_url: Option<String>,
    #[serde(default)]
    license: Option<String>,
    #[serde(default)]
    license_version: Option<String>,
    #[serde(default, deserialize_with = "flex_opt")]
    width: Option<u32>,
    #[serde(default, deserialize_with = "flex_opt")]
    height: Option<u32>,
}

impl Api for Openverse {
    fn spec(&self) -> Spec {
        Spec {
            id: "openverse",
            key_url: None,
            name: "Openverse",
            key: KeyKind::None,
            window: HOUR,
            default_limit: 60,
            enabled_by_default: false,
            daily: false,
        }
    }
    fn request(&self, client: &Client, search: &Search) -> Result<RequestBuilder> {
        let query = search.query;
        let orientation = search.filter.orientation();
        let mut params: Vec<(&str, String)> = Vec::new();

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
        params.push(("page", search.page.to_string()));
        let url = Url::parse_with_params("https://api.openverse.org/v1/images/", &params)?;
        Ok(client.get(url))
    }
    fn parse(&self, body: &[u8], filter: &SizeFilter, page: u32) -> Result<Parsed> {
        let image = |prefix: &str, id: &str, url: String, size: (u32, u32), credit| {
            picture(self, prefix, id, url, size, credit)
        };

        let data: OpenverseSearch = serde_json::from_slice(body)?;
        let scanned = data.results.len();
        let more = page < data.page_count;
        let images = data
            .results
            .into_iter()
            .filter(|p| is_picture_url(&p.url))
            .filter_map(|p| {
                let size = filter.pick(p.width?, p.height?)?;
                let license = p.license.map(|name| {
                    let version = p.license_version.unwrap_or_default();
                    format!("{name} {version}").trim().to_string()
                });
                let credit = Credit {
                    author: p.creator,
                    author_url: p.creator_url,
                    page: p.foreign_landing_url,
                    license,
                    ..Credit::default()
                };
                Some(image("openverse", &p.id, p.url, size, credit))
            })
            .collect();
        Ok((images, scanned, more))
    }
}
