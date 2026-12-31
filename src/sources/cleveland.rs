use super::flex::flex;
use super::{Api, HOUR, KeyKind, Parsed, Search, Spec, is_picture_url, picture};
use crate::config::SizeFilter;
use crate::credits::Credit;
use anyhow::Result;
use reqwest::{Client, RequestBuilder, Url};
use serde::Deserialize;

const PAGE_SIZE: u32 = 100;

pub(super) struct Cleveland;

#[derive(Deserialize)]
struct ClevelandSearch {
    data: Vec<ClevelandArtwork>,
}

#[derive(Deserialize)]
struct ClevelandArtwork {
    id: u64,
    images: Option<ClevelandImages>,
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    creators: Vec<ClevelandCreator>,
}

#[derive(Deserialize)]
struct ClevelandCreator {
    #[serde(default)]
    description: Option<String>,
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

impl Api for Cleveland {
    fn spec(&self) -> Spec {
        Spec {
            id: "cleveland",
            key_url: None,
            name: "Cleveland Museum of Art",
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
        let mut params: Vec<(&str, String)> = Vec::new();

        params.extend([
            ("q", query.into()),
            ("has_image", "1".into()),
            ("limit", PAGE_SIZE.to_string()),
            ("skip", ((page - 1) * PAGE_SIZE).to_string()),
        ]);
        let mut url = Url::parse_with_params(
            "https://openaccess-api.clevelandart.org/api/artworks/",
            &params,
        )?;
        let query = format!("{}&cc0", url.query().unwrap_or_default());
        url.set_query(Some(&query));
        Ok(client.get(url))
    }
    fn parse(&self, body: &[u8], filter: &SizeFilter, _page: u32) -> Result<Parsed> {
        let image = |prefix: &str, id: &str, url: String, size: (u32, u32), credit| {
            picture(self, prefix, id, url, size, credit)
        };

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
                let credit = Credit {
                    author: art.creators.into_iter().find_map(|c| c.description),
                    page: art.url,
                    license: Some("CC0".to_string()),
                    ..Credit::default()
                };
                Some(image(
                    "cleveland",
                    &art.id.to_string(),
                    print.url,
                    size,
                    credit,
                ))
            })
            .collect();
        Ok((images, scanned, scanned as u32 >= PAGE_SIZE))
    }
}
