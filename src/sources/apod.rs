use super::{Api, HOUR, KeyKind, Parsed, Search, Spec, is_picture_url, picture};
use crate::config::SizeFilter;
use crate::credits::{Credit, plain_text};
use anyhow::Result;
use reqwest::{Client, RequestBuilder, Url};
use serde::Deserialize;

pub(super) struct Apod;

#[derive(Deserialize)]
struct ApodPicture {
    date: String,
    media_type: String,
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    hdurl: Option<String>,
    #[serde(default)]
    copyright: Option<String>,
}

impl Api for Apod {
    fn spec(&self) -> Spec {
        Spec {
            id: "apod",
            key_url: Some("https://api.nasa.gov/"),
            name: "NASA APOD",
            key: KeyKind::Optional("NASA_API_KEY"),
            window: HOUR,
            default_limit: 30,
            enabled_by_default: false,
            daily: true,
        }
    }
    fn request(&self, client: &Client, search: &Search) -> Result<RequestBuilder> {
        let key = search.key;
        let mut params: Vec<(&str, String)> = Vec::new();

        let key = if key.is_empty() { "DEMO_KEY" } else { key };
        params.push(("api_key", key.into()));
        let url = Url::parse_with_params("https://api.nasa.gov/planetary/apod", &params)?;
        Ok(client.get(url))
    }
    fn parse(&self, body: &[u8], _filter: &SizeFilter, _page: u32) -> Result<Parsed> {
        let image = |prefix: &str, id: &str, url: String, size: (u32, u32), credit| {
            picture(self, prefix, id, url, size, credit)
        };

        let data: ApodPicture = serde_json::from_slice(body)?;
        // The size is unknown until the file is downloaded.
        let images = data
            .hdurl
            .or(data.url)
            .filter(|u| data.media_type == "image" && is_picture_url(u))
            .map(|url| {
                let day = data.date.replace('-', "");
                let credit = Credit {
                    author: data.copyright.as_deref().and_then(plain_text),
                    page: day
                        .get(2..)
                        .map(|day| format!("https://apod.nasa.gov/apod/ap{day}.html")),
                    ..Credit::default()
                };
                image("apod", &data.date, url, (0, 0), credit)
            })
            .into_iter()
            .collect();
        Ok((images, 1, false))
    }
}
