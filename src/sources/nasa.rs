use super::flex::flex_opt;
use super::{Api, HOUR, KeyKind, Parsed, Search, Spec, is_picture_url, picture};
use crate::config::SizeFilter;
use crate::credits::Credit;
use anyhow::Result;
use reqwest::{Client, RequestBuilder, Url};
use serde::Deserialize;

pub(super) struct Nasa;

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
    #[serde(default)]
    photographer: Option<String>,
    #[serde(default)]
    secondary_creator: Option<String>,
    #[serde(default)]
    center: Option<String>,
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

impl Api for Nasa {
    fn spec(&self) -> Spec {
        Spec {
            id: "nasa",
            key_url: None,
            name: "NASA",
            key: KeyKind::None,
            window: HOUR,
            default_limit: 500,
            enabled_by_default: false,
            daily: false,
        }
    }
    fn request(&self, client: &Client, search: &Search) -> Result<RequestBuilder> {
        let query = search.query;
        let mut params: Vec<(&str, String)> = Vec::new();

        params.extend([
            ("q", query.into()),
            ("media_type", "image".into()),
            ("page_size", "100".into()),
        ]);
        params.push(("page", search.page.to_string()));
        let url = Url::parse_with_params("https://images-api.nasa.gov/search", &params)?;
        Ok(client.get(url))
    }
    fn parse(&self, body: &[u8], filter: &SizeFilter, _page: u32) -> Result<Parsed> {
        let image = |prefix: &str, id: &str, url: String, size: (u32, u32), credit| {
            picture(self, prefix, id, url, size, credit)
        };

        let data: NasaSearch = serde_json::from_slice(body)?;
        let more = data.collection.links.iter().any(|l| l.rel == "next");
        let scanned = data.collection.items.len();
        let images = data
            .collection
            .items
            .into_iter()
            .filter_map(|item| {
                let data = item.data.into_iter().next()?;
                let id = data.nasa_id;
                let link = item.links.into_iter().find(|l| l.rel == "canonical")?;
                if !is_picture_url(&link.href) {
                    return None;
                }
                let size = filter.pick(link.width?, link.height?)?;
                let credit = Credit {
                    author: data.photographer.or(data.secondary_creator).or(data.center),
                    page: Url::parse("https://images.nasa.gov/details/")
                        .and_then(|base| base.join(&id))
                        .ok()
                        .map(String::from),
                    ..Credit::default()
                };
                Some(image("nasa", &id, link.href, size, credit))
            })
            .collect();
        Ok((images, scanned, more))
    }
}
