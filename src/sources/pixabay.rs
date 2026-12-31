use super::{Api, KeyKind, MINUTE, Parsed, Search, Spec, picture};
use crate::config::SizeFilter;
use crate::credits::Credit;
use anyhow::Result;
use reqwest::{Client, RequestBuilder, Url};
use serde::Deserialize;

pub(super) struct Pixabay;

#[derive(Deserialize)]
struct PixabaySearch {
    hits: Vec<PixabayPhoto>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PixabayPhoto {
    id: u64,
    image_width: u32,
    image_height: u32,
    #[serde(rename = "imageURL")]
    image_url: Option<String>,
    #[serde(rename = "fullHDURL")]
    full_hd_url: Option<String>,
    #[serde(rename = "largeImageURL")]
    large_image_url: Option<String>,
    #[serde(default)]
    user: Option<String>,
    #[serde(default, rename = "pageURL")]
    page_url: Option<String>,
}

fn scale_to_box(width: u32, height: u32, max: u32) -> (u32, u32) {
    let longest = width.max(height);
    if longest <= max {
        return (width, height);
    }
    let ratio = max as f64 / longest as f64;
    (
        (width as f64 * ratio).round() as u32,
        (height as f64 * ratio).round() as u32,
    )
}

impl PixabayPhoto {
    fn best_source(&self) -> Option<(&str, u32, u32)> {
        let (w, h) = (self.image_width, self.image_height);
        if let Some(url) = &self.image_url {
            return Some((url, w, h));
        }
        if let Some(url) = &self.full_hd_url {
            let (w, h) = scale_to_box(w, h, 1920);
            return Some((url, w, h));
        }
        self.large_image_url.as_deref().map(|url| {
            let (w, h) = scale_to_box(w, h, 1280);
            (url, w, h)
        })
    }
}

impl Api for Pixabay {
    fn spec(&self) -> Spec {
        Spec {
            id: "pixabay",
            key_url: Some("https://pixabay.com/api/docs/"),
            name: "Pixabay",
            key: KeyKind::Required("PIXABAY_API_KEY"),
            window: MINUTE,
            default_limit: 100,
            enabled_by_default: true,
            daily: false,
        }
    }
    fn request(&self, client: &Client, search: &Search) -> Result<RequestBuilder> {
        let query = search.query;
        let key = search.key;
        let orientation = search.filter.orientation();
        let mut params: Vec<(&str, String)> = Vec::new();

        let orientation = match orientation {
            Some("landscape") => "horizontal",
            Some("portrait") => "vertical",
            _ => "all",
        };
        params.extend([
            ("key", key.into()),
            ("q", query.into()),
            ("image_type", "photo".into()),
            ("orientation", orientation.into()),
            ("per_page", "200".into()),
            ("safesearch", "true".into()),
        ]);
        params.push(("page", search.page.to_string()));
        let url = Url::parse_with_params("https://pixabay.com/api/", &params)?;
        Ok(client.get(url))
    }
    fn parse(&self, body: &[u8], filter: &SizeFilter, _page: u32) -> Result<Parsed> {
        let image = |prefix: &str, id: &str, url: String, size: (u32, u32), credit| {
            picture(self, prefix, id, url, size, credit)
        };

        let data: PixabaySearch = serde_json::from_slice(body)?;
        let scanned = data.hits.len();
        let images = data
            .hits
            .iter()
            .filter_map(|p| {
                let (url, avail_w, avail_h) = p.best_source()?;
                let size = filter.pick(avail_w, avail_h)?;
                let credit = Credit {
                    author: p.user.clone(),
                    page: p.page_url.clone(),
                    license: Some("Pixabay Content License".to_string()),
                    ..Credit::default()
                };
                Some(image(
                    "pixabay",
                    &p.id.to_string(),
                    url.to_string(),
                    size,
                    credit,
                ))
            })
            .collect();
        Ok((images, scanned, scanned == 200))
    }
}
