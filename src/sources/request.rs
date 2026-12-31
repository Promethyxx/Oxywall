use super::Source;
use crate::config::SizeFilter;
use anyhow::Result;
use reqwest::{Client, RequestBuilder, Url};

pub(super) const WIKIMEDIA_PAGE: u32 = 50;

pub(super) const CLEVELAND_PAGE: u32 = 100;

pub(super) fn utc_date(seconds: u64) -> String {
    let days = seconds / 86_400 + 719_468;
    let era = days / 146_097;
    let day_of_era = days % 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

impl Source {
    pub fn request(
        self,
        client: &Client,
        query: &str,
        page: u32,
        key: &str,
        filter: &SizeFilter,
    ) -> Result<RequestBuilder> {
        let page_str = page.to_string();
        let mut params: Vec<(&str, String)> = Vec::new();
        let orientation = filter.orientation();
        let base = match self {
            Source::Pexels => {
                params.extend([("query", query.into()), ("per_page", "80".into())]);
                if let Some(o) = orientation {
                    params.push(("orientation", o.into()));
                }
                "https://api.pexels.com/v1/search"
            }
            Source::Unsplash => {
                params.extend([
                    ("query", query.into()),
                    ("per_page", "30".into()),
                    ("client_id", key.into()),
                ]);
                if let Some(o) = orientation {
                    params.push(("orientation", o.into()));
                }
                "https://api.unsplash.com/search/photos"
            }
            Source::Pixabay => {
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
                "https://pixabay.com/api/"
            }
            Source::Wallhaven => {
                params.extend([
                    ("q", query.into()),
                    ("categories", "111".into()),
                    ("purity", "100".into()),
                    ("sorting", "relevance".into()),
                ]);
                let list: Vec<String> = filter
                    .targets
                    .iter()
                    .map(|(w, h)| format!("{}x{}", w, h))
                    .collect();
                params.push(("resolutions", list.join(",")));
                if !key.is_empty() {
                    params.push(("apikey", key.into()));
                }
                "https://wallhaven.cc/api/v1/search"
            }
            Source::AlphaCoders => {
                let content_type = match orientation {
                    Some("landscape") => "wallpaper",
                    Some("portrait") => "mobile_wallpaper",
                    _ => "all",
                };
                params.extend([
                    ("auth", key.into()),
                    ("term", query.into()),
                    ("content_type", content_type.into()),
                ]);
                "https://api.alphacoders.com/4.0/search"
            }
            Source::Flickr => {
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
                "https://api.flickr.com/services/rest/"
            }
            Source::Openverse => {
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
                "https://api.openverse.org/v1/images/"
            }
            Source::Wikimedia => {
                let mut search = format!("{} filetype:bitmap", query);
                if let [(w, h)] = filter.targets[..] {
                    search.push_str(&format!(" filew:{} fileh:{}", w, h));
                } else if let Some((w, h)) = filter.smallest() {
                    search.push_str(&format!(
                        " filew:>{} fileh:>{}",
                        w.saturating_sub(1),
                        h.saturating_sub(1)
                    ));
                }
                params.extend([
                    ("action", "query".into()),
                    ("format", "json".into()),
                    ("formatversion", "2".into()),
                    ("generator", "search".into()),
                    ("gsrsearch", search),
                    ("gsrnamespace", "6".into()),
                    ("gsrlimit", WIKIMEDIA_PAGE.to_string()),
                    ("gsroffset", ((page - 1) * WIKIMEDIA_PAGE).to_string()),
                    ("prop", "imageinfo".into()),
                    ("iiprop", "url|size|mime|extmetadata".into()),
                    ("iiextmetadatafilter", "Artist|LicenseShortName".into()),
                ]);
                "https://commons.wikimedia.org/w/api.php"
            }
            Source::Nasa => {
                params.extend([
                    ("q", query.into()),
                    ("media_type", "image".into()),
                    ("page_size", "100".into()),
                ]);
                "https://images-api.nasa.gov/search"
            }
            Source::Cleveland => {
                params.extend([
                    ("q", query.into()),
                    ("has_image", "1".into()),
                    ("limit", CLEVELAND_PAGE.to_string()),
                    ("skip", ((page - 1) * CLEVELAND_PAGE).to_string()),
                ]);
                "https://openaccess-api.clevelandart.org/api/artworks/"
            }
            Source::Bing => {
                params.extend([
                    ("format", "js".into()),
                    ("idx", "0".into()),
                    ("n", "1".into()),
                    ("mkt", "en-US".into()),
                ]);
                "https://www.bing.com/HPImageArchive.aspx"
            }
            Source::Apod => {
                let key = if key.is_empty() { "DEMO_KEY" } else { key };
                params.push(("api_key", key.into()));
                "https://api.nasa.gov/planetary/apod"
            }
            Source::Potd => {
                params.extend([
                    ("action", "query".into()),
                    ("format", "json".into()),
                    ("formatversion", "2".into()),
                    ("generator", "images".into()),
                    (
                        "titles",
                        format!("Template:Potd/{}", utc_date(crate::limits::now())),
                    ),
                    ("prop", "imageinfo".into()),
                    ("iiprop", "url|size|mime|extmetadata".into()),
                    ("iiextmetadatafilter", "Artist|LicenseShortName".into()),
                ]);
                "https://commons.wikimedia.org/w/api.php"
            }
        };
        if !self.is_daily() && !matches!(self, Source::Wikimedia | Source::Cleveland) {
            params.push(("page", page_str));
        }
        let mut url = Url::parse_with_params(base, &params)?;
        if self == Source::Cleveland {
            let query = format!("{}&cc0", url.query().unwrap_or_default());
            url.set_query(Some(&query));
        }
        let mut request = client.get(url);
        if self == Source::Pexels {
            request = request.header("Authorization", key);
        }
        Ok(request)
    }
}
