#![no_main]
#![allow(dead_code)]

#[path = "../../src/config.rs"]
mod config;
#[path = "../../src/credits.rs"]
mod credits;
#[path = "../../src/envfile.rs"]
mod envfile;
#[path = "../../src/lang/mod.rs"]
mod lang;
#[path = "../../src/limits.rs"]
mod limits;
#[path = "../../src/sources/mod.rs"]
mod sources;
#[path = "../../src/themes.rs"]
mod themes;

use libfuzzer_sys::fuzz_target;
use std::sync::LazyLock;

static CLIENT: LazyLock<reqwest::Client> = LazyLock::new(reqwest::Client::new);

fuzz_target!(|text: &str| {
    if let Ok(app) = serde_json::from_str::<config::AppConfig>(text) {
        let sizes = app.sizes.migrated();
        let filter = config::SizeFilter {
            targets: sizes.targets(),
        };
        for source in sources::Source::ALL {
            let _ = source.request(&CLIENT, "query", 1, "key", &filter);
        }
    }
    if let Ok(mut list) = serde_json::from_str::<Vec<themes::Theme>>(text) {
        themes::restore_defaults(&mut list);
        themes::selected_queries(&list);
    }
    if let Ok(mut usage) = serde_json::from_str::<limits::Usage>(text) {
        let _ = usage.acquire("pexels", 1, 3600, limits::now());
    }
    let _ = envfile::parse(text).count();
    let values = [("PEXELS_API_KEY", "key"), ("FLICKR_API_KEY", "")];
    let merged = envfile::merge(text, &values);
    if !text.contains('\r') {
        assert_eq!(envfile::merge(&merged, &values), merged);
    }
});
