use super::http::api_error;
use super::parse::{UTM, file_safe};
use super::request::utc_date;
use super::*;
use crate::config::SizeFilter;
use anyhow::Result;
use reqwest::Client;

fn filter() -> SizeFilter {
    SizeFilter {
        targets: vec![(1920, 1080)],
    }
}

#[test]
fn wallhaven() {
    let body = br#"{"data":[{"id":"abc","path":"https://w.wallhaven.cc/full/ab/wallhaven-abc.jpg","dimension_x":1920,"dimension_y":1080},{"id":"small","path":"https://x/y.png","dimension_x":800,"dimension_y":600}],"meta":{"current_page":1,"last_page":4}}"#;
    let (images, scanned, more) = Source::Wallhaven.parse(body, &filter(), 1).unwrap();
    assert_eq!((images.len(), scanned, more), (1, 2, true));
    assert_eq!(images[0].id, "wallhaven_abc");
    assert_eq!((images[0].width, images[0].height), (1920, 1080));
}

#[test]
fn alphacoders() {
    let ok = br#"{"success":true,"page":1,"contents":[{"content_id":12345,"width":"1920","height":1080,"src":"https://images.alphacoders.com/1/12345.jpg"}],"tag":{}}"#;
    let (images, _, more) = Source::AlphaCoders.parse(ok, &filter(), 1).unwrap();
    assert_eq!(images[0].id, "alphacoders_12345");
    assert!(!more);
    let err = br#"{"success":false,"error":"invalid_auth"}"#;
    let e = Source::AlphaCoders.parse(err, &filter(), 1).err().unwrap();
    assert!(blocks_source(&e));
}

#[test]
fn flickr() {
    let body = br#"{"photos":{"page":1,"pages":"3","perpage":100,"total":250,"photo":[{"id":"42","url_k":"https://live.staticflickr.com/1/42_k.jpg","width_k":1920,"height_k":"1080","url_h":"https://live.staticflickr.com/1/42_h.jpg","width_h":1600,"height_h":1067},{"id":"43","url_h":"https://x/43.jpg","width_h":1600,"height_h":1067}]},"stat":"ok"}"#;
    let (images, scanned, more) = Source::Flickr.parse(body, &filter(), 1).unwrap();
    assert_eq!((images.len(), scanned, more), (1, 2, true));
    assert!(images[0].url.ends_with("42_k.jpg"));
    let fail =
        br#"{"stat":"fail","code":100,"message":"Invalid API Key (Key has invalid format)"}"#;
    assert!(blocks_source(
        &Source::Flickr.parse(fail, &filter(), 1).err().unwrap()
    ));
}

#[test]
fn openverse() {
    let body = br#"{"result_count":240,"page_count":12,"page_size":20,"page":1,"results":[{"id":"9f","url":"https://live.staticflickr.com/a.jpg","width":1920,"height":1080},{"id":"no","url":"https://x/b.jpg","width":null,"height":null}]}"#;
    let (images, scanned, more) = Source::Openverse.parse(body, &filter(), 1).unwrap();
    assert_eq!((images.len(), scanned, more), (1, 2, true));
    let (_, _, more) = Source::Openverse.parse(body, &filter(), 12).unwrap();
    assert!(!more);
}

#[test]
fn wikimedia() {
    let body = br#"{"batchcomplete":true,"continue":{"gsroffset":50,"continue":"gsroffset||"},"query":{"pages":[{"pageid":7,"ns":6,"title":"File:A.jpg","index":1,"imageinfo":[{"size":5000000,"width":1920,"height":1080,"url":"https://upload.wikimedia.org/a.jpg","mime":"image/jpeg"}]},{"pageid":8,"ns":6,"title":"File:B.tif","index":2,"imageinfo":[{"size":5000,"width":6000,"height":4000,"url":"https://upload.wikimedia.org/b.tif","mime":"image/tiff"}]}]}}"#;
    let (images, scanned, more) = Source::Wikimedia.parse(body, &filter(), 1).unwrap();
    assert_eq!((images.len(), scanned, more), (1, 2, true));
    let empty = br#"{"batchcomplete":true}"#;
    assert_eq!(Source::Wikimedia.parse(empty, &filter(), 1).unwrap().1, 0);
}

#[test]
fn nasa() {
    let body = br#"{"collection":{"items":[{"href":"https://images-assets.nasa.gov/image/PIA14417/collection.json","data":[{"nasa_id":"PIA14417"}],"links":[{"href":"https://images-assets.nasa.gov/image/PIA14417/PIA14417~thumb.jpg","rel":"preview","render":"image","width":640,"height":320},{"href":"https://images-assets.nasa.gov/image/PIA14417/PIA14417~orig.jpg","rel":"canonical","render":"image","width":1920,"height":1080}]}],"links":[{"rel":"next","prompt":"Next","href":"http://images-api.nasa.gov/search?page=2"}],"metadata":{"total_hits":316}}}"#;
    let (images, scanned, more) = Source::Nasa.parse(body, &filter(), 1).unwrap();
    assert_eq!((images.len(), scanned, more), (1, 1, true));
    assert!(images[0].url.ends_with("~orig.jpg"));
}

#[test]
fn cleveland() {
    let body = br#"{"info":{"total":546},"data":[{"id":93014,"images":{"web":{"url":"https://c/w.jpg","width":"1263","height":"775"},"print":{"url":"https://openaccess-cdn.clevelandart.org/1917.1335/1917.1335_print.jpg","width":"1920","height":"1080"}}},{"id":1,"images":null}]}"#;
    let (images, scanned, more) = Source::Cleveland.parse(body, &filter(), 1).unwrap();
    assert_eq!((images.len(), scanned, more), (1, 2, false));
    assert_eq!(images[0].id, "cleveland_93014");
}

#[test]
fn bing() -> Result<()> {
    let body = br#"{"images":[{"startdate":"20261223","urlbase":"/th?id=OHR.X_EN-US1"}]}"#;
    let (images, scanned, more) = Source::Bing.parse(body, &filter(), 1)?;
    assert_eq!((images.len(), scanned, more), (1, 1, false));
    assert!(images.iter().all(|i| i.id == "bing_20261223"
        && i.url == "https://www.bing.com/th?id=OHR.X_EN-US1_1920x1080.jpg"));
    Ok(())
}

#[test]
fn apod_keeps_pictures_only() -> Result<()> {
    let picture = br#"{"date":"2026-12-23","media_type":"image","url":"https://a/s.jpg","hdurl":"https://a/l.jpg"}"#;
    let (images, _, _) = Source::Apod.parse(picture, &filter(), 1)?;
    assert!(
        images
            .iter()
            .all(|i| i.url == "https://a/l.jpg" && i.width == 0)
    );
    assert_eq!(images.len(), 1);
    let video = br#"{"date":"2026-12-23","media_type":"video","url":"https://a/v"}"#;
    assert!(Source::Apod.parse(video, &filter(), 1)?.0.is_empty());
    Ok(())
}

#[test]
fn picture_of_the_day_is_a_single_page() -> Result<()> {
    let body = br#"{"continue":{"iistart":"x"},"query":{"pages":[{"pageid":9,"imageinfo":[{"size":5000,"width":1920,"height":1080,"url":"https://u/a.jpg","mime":"image/jpeg"}]}]}}"#;
    let (images, _, more) = Source::Potd.parse(body, &filter(), 1)?;
    assert!(images.iter().all(|i| i.id == "potd_9"));
    assert_eq!((images.len(), more), (1, false));
    Ok(())
}

#[test]
fn dates_are_formatted_in_utc() {
    assert_eq!(utc_date(0), "1970-01-01");
    assert_eq!(utc_date(951_782_400), "2000-02-29");
    assert_eq!(utc_date(1_798_761_599), "2026-12-31");
}

#[test]
fn request_urls() {
    let client = Client::new();
    let f = filter();
    let url = |s: Source, key: &str| {
        s.request(&client, "space galaxy", 2, key, &f)
            .unwrap()
            .build()
            .unwrap()
            .url()
            .to_string()
    };
    let c = url(Source::Cleveland, "");
    assert!(c.ends_with("&cc0") && c.contains("skip=100"), "{c}");
    let w = url(Source::Wikimedia, "");
    assert!(w.contains("gsroffset=50") && !w.contains("page="), "{w}");
    assert!(!url(Source::Wallhaven, "").contains("apikey"));
    assert!(url(Source::Wallhaven, "k").contains("apikey=k"));
    assert!(url(Source::Wallhaven, "").contains("resolutions=1920x1080"));
}

#[test]
fn pexels() -> Result<()> {
    let body = br#"{"next_page":"x","photos":[
        {"id":1,"width":1920,"height":1080,"src":{"original":"https://a/1.jpg"}},
        {"id":2,"width":4000,"height":3000,"src":{"original":"https://a/2.jpg"}},
        {"id":3,"width":10,"height":10,"src":{"original":"https://a/3.jpg"}}]}"#;
    let (images, scanned, more) = Source::Pexels.parse(body, &filter(), 1)?;
    assert_eq!((images.len(), scanned, more), (1, 3, true));
    assert_eq!(
        images.first().map(|i| i.url.as_str()),
        Some("https://a/1.jpg")
    );
    Ok(())
}

#[test]
fn unsplash_pictures_carry_their_credit() -> Result<()> {
    let body = br#"{"results":[{"id":"u","width":1920,"height":1080,"urls":{"raw":"https://a/u"},
        "user":{"name":"Jane","links":{"html":"https://unsplash.com/@jane"}},
        "links":{"html":"https://unsplash.com/photos/u","download_location":"https://api.unsplash.com/photos/u/download?ixid=1"}}]}"#;
    let (images, _, _) = Source::Unsplash.parse(body, &filter(), 1)?;
    let found = images.first().map(|i| (i.credit.clone(), i.ping.clone()));
    let (credit, ping) = found.unwrap_or_default();
    assert_eq!(credit.author.as_deref(), Some("Jane"));
    assert!(credit.author_url.is_some_and(|url| url.ends_with(UTM)));
    assert!(ping.is_some_and(|url| url.contains("/download")));
    Ok(())
}

#[test]
fn unsplash() -> Result<()> {
    let body = br#"{"results":[
        {"id":"u","width":1920,"height":1080,"urls":{"raw":"https://a/u?x=1"}},
        {"id":"v","width":10,"height":10,"urls":{"raw":"https://a/v?x=1"}}]}"#;
    let (images, scanned, more) = Source::Unsplash.parse(body, &filter(), 1)?;
    assert_eq!((images.len(), scanned, more), (1, 2, true));
    assert!(
        images
            .iter()
            .all(|i| i.id == "unsplash_u" && i.url == "https://a/u?x=1")
    );
    Ok(())
}

#[test]
fn pixabay() -> Result<()> {
    let body = br#"{"hits":[
        {"id":1,"imageWidth":1920,"imageHeight":1080,"imageURL":"https://a/1.jpg"},
        {"id":2,"imageWidth":1920,"imageHeight":1080,"fullHDURL":"https://a/2.jpg"},
        {"id":3,"imageWidth":1920,"imageHeight":1080,"largeImageURL":"https://a/3.jpg"},
        {"id":4,"imageWidth":1920,"imageHeight":1080}]}"#;
    let (images, scanned, more) = Source::Pixabay.parse(body, &filter(), 1)?;
    assert_eq!((scanned, more), (4, false));
    assert!(
        images
            .iter()
            .any(|i| i.id == "pixabay_1" && i.url == "https://a/1.jpg")
    );
    assert!(!images.iter().any(|i| i.id == "pixabay_4"));
    Ok(())
}

#[test]
fn identifiers_cannot_leave_their_folder() {
    assert_eq!(file_safe("x/../..\\y\n"), "x_.._.._y_");
    assert_eq!(file_safe("PIA 14417"), "PIA 14417");
}

#[test]
fn errors_that_disable_a_source() {
    assert!(blocks_source(&api_error(401, "key")));
    assert!(!blocks_source(&api_error(500, "server")));
    assert!(!blocks_source(&api_error(400, "query")));
    assert!(api_error(429, "slow").to_string().contains("429"));
}
