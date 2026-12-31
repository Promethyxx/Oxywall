use super::flex::{flex, flex_id, flex_opt};
use super::http::api_error;
use super::{Api, HOUR, KeyKind, Parsed, Search, Spec, is_picture_url, picture};
use crate::config::SizeFilter;
use crate::credits::Credit;
use anyhow::Result;
use reqwest::{Client, RequestBuilder, Url};
use serde::Deserialize;

pub(super) struct Flickr;

#[derive(Deserialize)]
struct FlickrSearch {
    stat: String,
    #[serde(default)]
    message: Option<String>,
    #[serde(default)]
    photos: Option<FlickrPage>,
}

#[derive(Deserialize)]
struct FlickrPage {
    #[serde(deserialize_with = "flex")]
    page: u32,
    #[serde(deserialize_with = "flex")]
    pages: u32,
    photo: Vec<FlickrPhoto>,
}

#[derive(Deserialize)]
struct FlickrPhoto {
    #[serde(deserialize_with = "flex_id")]
    id: String,
    #[serde(default)]
    owner: Option<String>,
    #[serde(default)]
    ownername: Option<String>,
    #[serde(default, deserialize_with = "flex_opt")]
    license: Option<u32>,
    url_o: Option<String>,
    #[serde(default, deserialize_with = "flex_opt")]
    width_o: Option<u32>,
    #[serde(default, deserialize_with = "flex_opt")]
    height_o: Option<u32>,
    url_k: Option<String>,
    #[serde(default, deserialize_with = "flex_opt")]
    width_k: Option<u32>,
    #[serde(default, deserialize_with = "flex_opt")]
    height_k: Option<u32>,
    url_h: Option<String>,
    #[serde(default, deserialize_with = "flex_opt")]
    width_h: Option<u32>,
    #[serde(default, deserialize_with = "flex_opt")]
    height_h: Option<u32>,
}

impl FlickrPhoto {
    fn variants(&self) -> [(Option<&String>, Option<u32>, Option<u32>); 3] {
        [
            (self.url_o.as_ref(), self.width_o, self.height_o),
            (self.url_k.as_ref(), self.width_k, self.height_k),
            (self.url_h.as_ref(), self.width_h, self.height_h),
        ]
    }
}

impl Api for Flickr {
    fn spec(&self) -> Spec {
        Spec {
            id: "flickr",
            key_url: Some("https://www.flickr.com/services/apps/create/"),
            name: "Flickr",
            key: KeyKind::Required("FLICKR_API_KEY"),
            window: HOUR,
            default_limit: 1000,
            enabled_by_default: false,
            daily: false,
        }
    }
    fn request(&self, client: &Client, search: &Search) -> Result<RequestBuilder> {
        let query = search.query;
        let key = search.key;
        let orientation = search.filter.orientation();
        let mut params: Vec<(&str, String)> = Vec::new();

        params.extend([
            ("method", "flickr.photos.search".into()),
            ("api_key", key.into()),
            ("text", query.into()),
            ("per_page", "100".into()),
            ("sort", "relevance".into()),
            ("safe_search", "1".into()),
            ("content_types", "0".into()),
            ("media", "photos".into()),
            ("license", "1,2,3,4,5,6,7,8,9,10".into()),
            ("extras", "url_o,url_k,url_h,owner_name,license".into()),
            ("format", "json".into()),
            ("nojsoncallback", "1".into()),
        ]);
        if let Some(o) = orientation {
            params.push(("orientation", o.into()));
        }
        params.push(("page", search.page.to_string()));
        let url = Url::parse_with_params("https://api.flickr.com/services/rest/", &params)?;
        Ok(client.get(url))
    }
    fn parse(&self, body: &[u8], filter: &SizeFilter, _page: u32) -> Result<Parsed> {
        let image = |prefix: &str, id: &str, url: String, size: (u32, u32), credit| {
            picture(self, prefix, id, url, size, credit)
        };

        let data: FlickrSearch = serde_json::from_slice(body)?;
        if data.stat != "ok" {
            return Err(api_error(401, data.message.unwrap_or(data.stat)));
        }
        let Some(photos) = data.photos else {
            return Ok((Vec::new(), 0, false));
        };
        let scanned = photos.photo.len();
        let more = photos.page < photos.pages;
        let images = photos
            .photo
            .iter()
            .filter_map(|p| {
                p.variants().into_iter().find_map(|(url, w, h)| {
                    let url = url.filter(|u| is_picture_url(u))?;
                    let size = filter.pick(w?, h?)?;
                    let credit = Credit {
                        author: p.ownername.clone(),
                        page: p
                            .owner
                            .as_ref()
                            .map(|owner| format!("https://www.flickr.com/photos/{owner}/{}", p.id)),
                        license: p.license.and_then(flickr_license).map(String::from),
                        ..Credit::default()
                    };
                    Some(image("flickr", &p.id, url.clone(), size, credit))
                })
            })
            .collect();
        Ok((images, scanned, more))
    }
}

fn flickr_license(id: u32) -> Option<&'static str> {
    Some(match id {
        1 => "CC BY-NC-SA 2.0",
        2 => "CC BY-NC 2.0",
        3 => "CC BY-NC-ND 2.0",
        4 => "CC BY 2.0",
        5 => "CC BY-SA 2.0",
        6 => "CC BY-ND 2.0",
        7 => "No known copyright restrictions",
        8 => "United States Government Work",
        9 => "CC0 1.0",
        10 => "Public Domain Mark 1.0",
        _ => return None,
    })
}
