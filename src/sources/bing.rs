use super::{Api, HOUR, KeyKind, Parsed, Search, Spec, picture};
use crate::config::SizeFilter;
use crate::credits::Credit;
use anyhow::Result;
use reqwest::{Client, RequestBuilder, Url};
use serde::Deserialize;

const SIZES: [((u32, u32), &str); 2] = [((3840, 2160), "UHD"), ((1920, 1080), "1920x1080")];

pub(super) struct Bing;

#[derive(Deserialize)]
struct BingArchive {
    images: Vec<BingImage>,
}

#[derive(Deserialize)]
struct BingImage {
    startdate: String,
    urlbase: String,
    #[serde(default)]
    copyright: Option<String>,
    #[serde(default)]
    copyrightlink: Option<String>,
}

impl Api for Bing {
    fn spec(&self) -> Spec {
        Spec {
            id: "bing",
            key_url: None,
            name: "Bing daily",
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
            ("format", "js".into()),
            ("idx", "0".into()),
            ("n", "1".into()),
            ("mkt", "en-US".into()),
        ]);
        let url = Url::parse_with_params("https://www.bing.com/HPImageArchive.aspx", &params)?;
        Ok(client.get(url))
    }
    fn parse(&self, body: &[u8], filter: &SizeFilter, _page: u32) -> Result<Parsed> {
        let image = |prefix: &str, id: &str, url: String, size: (u32, u32), credit| {
            picture(self, prefix, id, url, size, credit)
        };

        let data: BingArchive = serde_json::from_slice(body)?;
        let scanned = data.images.len();
        let images = data
            .images
            .into_iter()
            .filter_map(|p| {
                let (size, suffix) = SIZES
                    .iter()
                    .find_map(|&((w, h), suffix)| Some((filter.pick(w, h)?, suffix)))?;
                let url = format!("https://www.bing.com{}_{}.jpg", p.urlbase, suffix);
                let credit = Credit {
                    author: p.copyright,
                    page: p.copyrightlink,
                    ..Credit::default()
                };
                Some(image("bing", &p.startdate, url, size, credit))
            })
            .collect();
        Ok((images, scanned, false))
    }
}
