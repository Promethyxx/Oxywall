use serde::{Deserialize, Deserializer};

fn flex<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    flex_opt(d).map(Option::unwrap_or_default)
}

fn flex_opt<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u32>, D::Error> {
    Ok(match serde_json::Value::deserialize(d)? {
        serde_json::Value::Number(n) => n.as_u64().and_then(|v| u32::try_from(v).ok()),
        serde_json::Value::String(s) => s.trim().parse().ok(),
        _ => None,
    })
}

fn flex_id<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(match serde_json::Value::deserialize(d)? {
        serde_json::Value::String(s) => s,
        other => other.to_string(),
    })
}

#[derive(Deserialize)]
pub(super) struct PexelsSearch {
    pub(super) photos: Vec<PexelsPhoto>,
    pub(super) next_page: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct PexelsPhoto {
    pub(super) id: u64,
    #[serde(default)]
    pub(super) url: Option<String>,
    #[serde(default)]
    pub(super) photographer: Option<String>,
    #[serde(default)]
    pub(super) photographer_url: Option<String>,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) src: PexelsSrc,
}

#[derive(Deserialize)]
pub(super) struct PexelsSrc {
    pub(super) original: String,
}

#[derive(Deserialize)]
pub(super) struct UnsplashSearch {
    pub(super) results: Vec<UnsplashPhoto>,
}

#[derive(Deserialize)]
pub(super) struct UnsplashPhoto {
    pub(super) id: String,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) urls: UnsplashUrls,
    #[serde(default)]
    pub(super) user: Option<UnsplashUser>,
    #[serde(default)]
    pub(super) links: UnsplashLinks,
}

#[derive(Deserialize)]
pub(super) struct UnsplashUser {
    #[serde(default)]
    pub(super) name: Option<String>,
    #[serde(default)]
    pub(super) links: UnsplashLinks,
}

#[derive(Deserialize, Default)]
pub(super) struct UnsplashLinks {
    #[serde(default)]
    pub(super) html: Option<String>,
    #[serde(default)]
    pub(super) download_location: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct UnsplashUrls {
    pub(super) raw: String,
}

#[derive(Deserialize)]
pub(super) struct PixabaySearch {
    pub(super) hits: Vec<PixabayPhoto>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PixabayPhoto {
    pub(super) id: u64,
    pub(super) image_width: u32,
    pub(super) image_height: u32,
    #[serde(rename = "imageURL")]
    pub(super) image_url: Option<String>,
    #[serde(rename = "fullHDURL")]
    pub(super) full_hd_url: Option<String>,
    #[serde(rename = "largeImageURL")]
    pub(super) large_image_url: Option<String>,
    #[serde(default)]
    pub(super) user: Option<String>,
    #[serde(default, rename = "pageURL")]
    pub(super) page_url: Option<String>,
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
    pub(super) fn best_source(&self) -> Option<(&str, u32, u32)> {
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

#[derive(Deserialize)]
pub(super) struct WallhavenSearch {
    pub(super) data: Vec<WallhavenPhoto>,
    pub(super) meta: WallhavenMeta,
}

#[derive(Deserialize)]
pub(super) struct WallhavenPhoto {
    pub(super) id: String,
    pub(super) path: String,
    #[serde(default)]
    pub(super) url: Option<String>,
    #[serde(deserialize_with = "flex")]
    pub(super) dimension_x: u32,
    #[serde(deserialize_with = "flex")]
    pub(super) dimension_y: u32,
}

#[derive(Deserialize)]
pub(super) struct WallhavenMeta {
    #[serde(deserialize_with = "flex")]
    pub(super) current_page: u32,
    #[serde(deserialize_with = "flex")]
    pub(super) last_page: u32,
}

#[derive(Deserialize)]
pub(super) struct AlphaCodersSearch {
    #[serde(default)]
    pub(super) success: bool,
    #[serde(default)]
    pub(super) error: Option<String>,
    #[serde(default)]
    pub(super) contents: Vec<AlphaCodersPhoto>,
}

#[derive(Deserialize)]
pub(super) struct AlphaCodersPhoto {
    #[serde(deserialize_with = "flex_id")]
    pub(super) content_id: String,
    #[serde(default, deserialize_with = "flex")]
    pub(super) width: u32,
    #[serde(default, deserialize_with = "flex")]
    pub(super) height: u32,
    #[serde(default)]
    pub(super) src: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct FlickrSearch {
    pub(super) stat: String,
    #[serde(default)]
    pub(super) message: Option<String>,
    #[serde(default)]
    pub(super) photos: Option<FlickrPage>,
}

#[derive(Deserialize)]
pub(super) struct FlickrPage {
    #[serde(deserialize_with = "flex")]
    pub(super) page: u32,
    #[serde(deserialize_with = "flex")]
    pub(super) pages: u32,
    pub(super) photo: Vec<FlickrPhoto>,
}

#[derive(Deserialize)]
pub(super) struct FlickrPhoto {
    #[serde(deserialize_with = "flex_id")]
    pub(super) id: String,
    #[serde(default)]
    pub(super) owner: Option<String>,
    #[serde(default)]
    pub(super) ownername: Option<String>,
    #[serde(default, deserialize_with = "flex_opt")]
    pub(super) license: Option<u32>,
    pub(super) url_o: Option<String>,
    #[serde(default, deserialize_with = "flex_opt")]
    pub(super) width_o: Option<u32>,
    #[serde(default, deserialize_with = "flex_opt")]
    pub(super) height_o: Option<u32>,
    pub(super) url_k: Option<String>,
    #[serde(default, deserialize_with = "flex_opt")]
    pub(super) width_k: Option<u32>,
    #[serde(default, deserialize_with = "flex_opt")]
    pub(super) height_k: Option<u32>,
    pub(super) url_h: Option<String>,
    #[serde(default, deserialize_with = "flex_opt")]
    pub(super) width_h: Option<u32>,
    #[serde(default, deserialize_with = "flex_opt")]
    pub(super) height_h: Option<u32>,
}

impl FlickrPhoto {
    pub(super) fn variants(&self) -> [(Option<&String>, Option<u32>, Option<u32>); 3] {
        [
            (self.url_o.as_ref(), self.width_o, self.height_o),
            (self.url_k.as_ref(), self.width_k, self.height_k),
            (self.url_h.as_ref(), self.width_h, self.height_h),
        ]
    }
}

#[derive(Deserialize)]
pub(super) struct OpenverseSearch {
    pub(super) results: Vec<OpenversePhoto>,
    #[serde(default, deserialize_with = "flex")]
    pub(super) page_count: u32,
}

#[derive(Deserialize)]
pub(super) struct OpenversePhoto {
    pub(super) id: String,
    pub(super) url: String,
    #[serde(default)]
    pub(super) creator: Option<String>,
    #[serde(default)]
    pub(super) creator_url: Option<String>,
    #[serde(default)]
    pub(super) foreign_landing_url: Option<String>,
    #[serde(default)]
    pub(super) license: Option<String>,
    #[serde(default)]
    pub(super) license_version: Option<String>,
    #[serde(default, deserialize_with = "flex_opt")]
    pub(super) width: Option<u32>,
    #[serde(default, deserialize_with = "flex_opt")]
    pub(super) height: Option<u32>,
}

#[derive(Deserialize)]
pub(super) struct WikimediaSearch {
    #[serde(rename = "continue")]
    pub(super) next: Option<serde_json::Value>,
    pub(super) query: Option<WikimediaQuery>,
}

#[derive(Deserialize)]
pub(super) struct WikimediaQuery {
    pub(super) pages: Vec<WikimediaPage>,
}

#[derive(Deserialize)]
pub(super) struct WikimediaPage {
    pub(super) pageid: u64,
    #[serde(default)]
    pub(super) imageinfo: Vec<WikimediaInfo>,
}

#[derive(Deserialize)]
pub(super) struct WikimediaInfo {
    pub(super) url: String,
    #[serde(deserialize_with = "flex")]
    pub(super) width: u32,
    #[serde(deserialize_with = "flex")]
    pub(super) height: u32,
    #[serde(default)]
    pub(super) size: u64,
    #[serde(default)]
    pub(super) mime: String,
    #[serde(default)]
    pub(super) descriptionurl: Option<String>,
    #[serde(default)]
    pub(super) extmetadata: serde_json::Value,
}

#[derive(Deserialize)]
pub(super) struct BingArchive {
    pub(super) images: Vec<BingImage>,
}

#[derive(Deserialize)]
pub(super) struct BingImage {
    pub(super) startdate: String,
    pub(super) urlbase: String,
    #[serde(default)]
    pub(super) copyright: Option<String>,
    #[serde(default)]
    pub(super) copyrightlink: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct ApodPicture {
    pub(super) date: String,
    pub(super) media_type: String,
    #[serde(default)]
    pub(super) url: Option<String>,
    #[serde(default)]
    pub(super) hdurl: Option<String>,
    #[serde(default)]
    pub(super) copyright: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct NasaSearch {
    pub(super) collection: NasaCollection,
}

#[derive(Deserialize)]
pub(super) struct NasaCollection {
    pub(super) items: Vec<NasaItem>,
    #[serde(default)]
    pub(super) links: Vec<NasaLink>,
}

#[derive(Deserialize)]
pub(super) struct NasaItem {
    #[serde(default)]
    pub(super) data: Vec<NasaData>,
    #[serde(default)]
    pub(super) links: Vec<NasaLink>,
}

#[derive(Deserialize)]
pub(super) struct NasaData {
    pub(super) nasa_id: String,
    #[serde(default)]
    pub(super) photographer: Option<String>,
    #[serde(default)]
    pub(super) secondary_creator: Option<String>,
    #[serde(default)]
    pub(super) center: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct NasaLink {
    pub(super) href: String,
    #[serde(default)]
    pub(super) rel: String,
    #[serde(default, deserialize_with = "flex_opt")]
    pub(super) width: Option<u32>,
    #[serde(default, deserialize_with = "flex_opt")]
    pub(super) height: Option<u32>,
}

#[derive(Deserialize)]
pub(super) struct ClevelandSearch {
    pub(super) data: Vec<ClevelandArtwork>,
}

#[derive(Deserialize)]
pub(super) struct ClevelandArtwork {
    pub(super) id: u64,
    pub(super) images: Option<ClevelandImages>,
    #[serde(default)]
    pub(super) url: Option<String>,
    #[serde(default)]
    pub(super) creators: Vec<ClevelandCreator>,
}

#[derive(Deserialize)]
pub(super) struct ClevelandCreator {
    #[serde(default)]
    pub(super) description: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct ClevelandImages {
    pub(super) print: Option<ClevelandImage>,
}

#[derive(Deserialize)]
pub(super) struct ClevelandImage {
    pub(super) url: String,
    #[serde(deserialize_with = "flex")]
    pub(super) width: u32,
    #[serde(deserialize_with = "flex")]
    pub(super) height: u32,
}
