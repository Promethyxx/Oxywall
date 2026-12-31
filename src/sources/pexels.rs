use super::{Api, HOUR, KeyKind, Parsed, Search, Spec, picture};
use crate::config::SizeFilter;
use crate::credits::Credit;
use anyhow::Result;
use reqwest::{Client, RequestBuilder, Url};
use serde::Deserialize;

pub(super) struct Pexels;

#[derive(Deserialize)]
struct PexelsSearch {
    photos: Vec<PexelsPhoto>,
    next_page: Option<String>,
}

#[derive(Deserialize)]
struct PexelsPhoto {
    id: u64,
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    photographer: Option<String>,
    #[serde(default)]
    photographer_url: Option<String>,
    width: u32,
    height: u32,
    src: PexelsSrc,
}

#[derive(Deserialize)]
struct PexelsSrc {
    original: String,
}

impl Api for Pexels {
    fn spec(&self) -> Spec {
        Spec {
            id: "pexels",
            key_url: Some("https://www.pexels.com/api/"),
            name: "Pexels",
            key: KeyKind::Required("PEXELS_API_KEY"),
            window: HOUR,
            default_limit: 200,
            enabled_by_default: true,
            daily: false,
        }
    }
    fn request(&self, client: &Client, search: &Search) -> Result<RequestBuilder> {
        let query = search.query;
        let orientation = search.filter.orientation();
        let mut params: Vec<(&str, String)> = Vec::new();

        params.extend([("query", query.into()), ("per_page", "80".into())]);
        if let Some(o) = orientation {
            params.push(("orientation", o.into()));
        }
        params.push(("page", search.page.to_string()));
        let url = Url::parse_with_params("https://api.pexels.com/v1/search", &params)?;
        Ok(client.get(url).header("Authorization", search.key))
    }
    fn parse(&self, body: &[u8], filter: &SizeFilter, _page: u32) -> Result<Parsed> {
        let image = |prefix: &str, id: &str, url: String, size: (u32, u32), credit| {
            picture(self, prefix, id, url, size, credit)
        };

        let data: PexelsSearch = serde_json::from_slice(body)?;
        let scanned = data.photos.len();
        let more = data.next_page.is_some();
        let images = data
            .photos
            .into_iter()
            .filter_map(|p| {
                let size = filter.pick(p.width, p.height)?;
                let credit = Credit {
                    author: p.photographer,
                    author_url: p.photographer_url,
                    page: p.url,
                    license: Some("Pexels License".to_string()),
                    ..Credit::default()
                };
                Some(image(
                    "pexels",
                    &p.id.to_string(),
                    p.src.original,
                    size,
                    credit,
                ))
            })
            .collect();
        Ok((images, scanned, more))
    }
}
