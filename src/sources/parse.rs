use super::http::api_error;
use super::request::CLEVELAND_PAGE;
use super::responses::*;
use super::{Image, Source};
use crate::config::SizeFilter;
use crate::credits::{Credit, plain_text};
use anyhow::Result;
use reqwest::Url;

pub(super) const WIKIMEDIA_MAX_BYTES: u64 = 60_000_000;

pub(super) const ALPHACODERS_PAGE: usize = 30;

pub(super) const BING_SIZES: [((u32, u32), &str); 2] =
    [((3840, 2160), "UHD"), ((1920, 1080), "1920x1080")];

pub(super) const UTM: &str = "?utm_source=oxywall&utm_medium=referral";

pub(super) fn flickr_license(id: u32) -> Option<&'static str> {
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

pub(super) fn secure(url: String) -> String {
    match url.strip_prefix("http://") {
        Some(rest) => format!("https://{rest}"),
        None => url,
    }
}

/// Identifiers end up in file names and in the download history.
pub(super) fn file_safe(id: &str) -> String {
    id.chars()
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect()
}

pub(super) fn is_picture_url(url: &str) -> bool {
    let path = url
        .split(['?', '#'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    [".jpg", ".jpeg", ".png", ".jxl"]
        .iter()
        .any(|ext| path.ends_with(ext))
}

impl Source {
    pub fn parse(
        self,
        body: &[u8],
        filter: &SizeFilter,
        page: u32,
    ) -> Result<(Vec<Image>, usize, bool)> {
        let image =
            |prefix: &str, id: &str, url: String, (width, height): (u32, u32), credit| Image {
                id: format!("{}_{}", prefix, file_safe(id)),
                url: secure(url),
                width,
                height,
                credit: Credit {
                    source: self.name().to_string(),
                    ..credit
                },
                ping: None,
            };
        match self {
            Source::Pexels => {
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
            Source::Unsplash => {
                let data: UnsplashSearch = serde_json::from_slice(body)?;
                let scanned = data.results.len();
                let images = data
                    .results
                    .into_iter()
                    .filter_map(|p| {
                        let size = filter.pick(p.width, p.height)?;
                        let (author, author_url) =
                            p.user.map_or((None, None), |u| (u.name, u.links.html));
                        let credit = Credit {
                            author,
                            author_url: author_url.map(|url| url + UTM),
                            page: p.links.html.map(|url| url + UTM),
                            license: Some("Unsplash License".to_string()),
                            ..Credit::default()
                        };
                        Some(Image {
                            ping: p.links.download_location,
                            ..image("unsplash", &p.id, p.urls.raw, size, credit)
                        })
                    })
                    .collect();
                Ok((images, scanned, scanned > 0))
            }
            Source::Pixabay => {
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
            Source::Wallhaven => {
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
            Source::AlphaCoders => {
                let data: AlphaCodersSearch = serde_json::from_slice(body)?;
                if !data.success {
                    let error = data.error.unwrap_or_default();
                    let status = if error.contains("auth") { 401 } else { 400 };
                    return Err(api_error(status, error));
                }
                let scanned = data.contents.len();
                let images = data
                    .contents
                    .into_iter()
                    .filter_map(|p| {
                        let url = p.src.filter(|u| is_picture_url(u))?;
                        let size = filter.pick(p.width, p.height)?;
                        let credit = Credit::default();
                        Some(image("alphacoders", &p.content_id, url, size, credit))
                    })
                    .collect();
                Ok((images, scanned, scanned >= ALPHACODERS_PAGE))
            }
            Source::Flickr => {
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
                                page: p.owner.as_ref().map(|owner| {
                                    format!("https://www.flickr.com/photos/{owner}/{}", p.id)
                                }),
                                license: p.license.and_then(flickr_license).map(String::from),
                                ..Credit::default()
                            };
                            Some(image("flickr", &p.id, url.clone(), size, credit))
                        })
                    })
                    .collect();
                Ok((images, scanned, more))
            }
            Source::Openverse => {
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
            Source::Wikimedia | Source::Potd => {
                let data: WikimediaSearch = serde_json::from_slice(body)?;
                let more = self == Source::Wikimedia && data.next.is_some();
                let pages = data.query.map(|q| q.pages).unwrap_or_default();
                let scanned = pages.len();
                let images = pages
                    .into_iter()
                    .filter_map(|p| {
                        let info = p.imageinfo.into_iter().next()?;
                        if !matches!(info.mime.as_str(), "image/jpeg" | "image/png" | "image/jxl")
                            || info.size > WIKIMEDIA_MAX_BYTES
                        {
                            return None;
                        }
                        let size = filter.pick(info.width, info.height)?;
                        let meta = |key: &str| {
                            plain_text(info.extmetadata.get(key)?.get("value")?.as_str()?)
                        };
                        let credit = Credit {
                            author: meta("Artist"),
                            license: meta("LicenseShortName"),
                            page: info.descriptionurl,
                            ..Credit::default()
                        };
                        Some(image(
                            self.id(),
                            &p.pageid.to_string(),
                            info.url,
                            size,
                            credit,
                        ))
                    })
                    .collect();
                Ok((images, scanned, more))
            }
            Source::Nasa => {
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
            Source::Cleveland => {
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
                Ok((images, scanned, scanned as u32 >= CLEVELAND_PAGE))
            }
            Source::Bing => {
                let data: BingArchive = serde_json::from_slice(body)?;
                let scanned = data.images.len();
                let images = data
                    .images
                    .into_iter()
                    .filter_map(|p| {
                        let (size, suffix) = BING_SIZES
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
            Source::Apod => {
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
    }
}
