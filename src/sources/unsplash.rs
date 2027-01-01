use super::{Api, HOUR, Image, KeyKind, Parsed, Search, Source, Spec, picture};
use crate::config::SizeFilter;
use crate::credits::Credit;
use anyhow::Result;
use reqwest::{Client, RequestBuilder, Url};
use serde::Deserialize;

pub(super) const UTM: &str = "?utm_source=oxywall&utm_medium=referral";

pub(super) struct Unsplash;

#[derive(Deserialize)]
struct UnsplashSearch {
    results: Vec<UnsplashPhoto>,
}

#[derive(Deserialize)]
struct UnsplashPhoto {
    id: String,
    width: u32,
    height: u32,
    urls: UnsplashUrls,
    #[serde(default)]
    user: Option<UnsplashUser>,
    #[serde(default)]
    links: UnsplashLinks,
}

#[derive(Deserialize)]
struct UnsplashUser {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    links: UnsplashLinks,
}

#[derive(Deserialize, Default)]
struct UnsplashLinks {
    #[serde(default)]
    html: Option<String>,
    #[serde(default)]
    download_location: Option<String>,
}

#[derive(Deserialize)]
struct UnsplashUrls {
    raw: String,
}

impl Api for Unsplash {
    fn spec(&self) -> Spec {
        Spec {
            id: "unsplash",
            key_url: Some("https://unsplash.com/oauth/applications"),
            name: "Unsplash",
            key: KeyKind::Required("UNSPLASH_API_KEY"),
            window: HOUR,
            default_limit: 50,
            enabled_by_default: true,
            daily: false,
        }
    }
    fn request(&self, client: &Client, search: &Search) -> Result<RequestBuilder> {
        let query = search.query;
        let key = search.key;
        let orientation = search.filter.orientation();
        let mut params: Vec<(&str, String)> = Vec::new();

        params.extend([
            ("query", query.into()),
            ("per_page", "30".into()),
            ("client_id", key.into()),
        ]);
        if let Some(o) = orientation {
            params.push(("orientation", o.into()));
        }
        params.push(("page", search.page.to_string()));
        let url = Url::parse_with_params("https://api.unsplash.com/search/photos", &params)?;
        Ok(client.get(url))
    }
    fn ping(&self, client: &Client, url: &str, key: &str) -> RequestBuilder {
        client
            .get(url)
            .header("Authorization", format!("Client-ID {key}"))
    }
    fn parse(&self, body: &[u8], filter: &SizeFilter, _page: u32) -> Result<Parsed> {
        let image = |prefix: &str, id: &str, url: String, size: (u32, u32), credit| {
            picture(self, prefix, id, url, size, credit)
        };
        let data: UnsplashSearch = serde_json::from_slice(body)?;
        let scanned = data.results.len();
        let images = data
            .results
            .into_iter()
            .filter_map(|p| {
                let size = filter.pick(p.width, p.height)?;
                let (author, author_url) = p.user.map_or((None, None), |u| (u.name, u.links.html));
                let credit = Credit {
                    author,
                    author_url: author_url.map(|url| url + UTM),
                    page: p.links.html.map(|url| url + UTM),
                    license: Some("Unsplash License".to_string()),
                    ..Credit::default()
                };
                Some(Image {
                    ping: p.links.download_location.map(|url| (Source::Unsplash, url)),
                    ..image("unsplash", &p.id, p.urls.raw, size, credit)
                })
            })
            .collect();
        Ok((images, scanned, scanned > 0))
    }
}
