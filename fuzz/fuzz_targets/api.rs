#![no_main]
#![allow(dead_code)]

#[path = "../../src/config.rs"]
mod config;
#[path = "../../src/credits.rs"]
mod credits;
#[path = "../../src/lang/mod.rs"]
mod lang;
#[path = "../../src/limits.rs"]
mod limits;
#[path = "../../src/sources/mod.rs"]
mod sources;

use libfuzzer_sys::fuzz_target;

fuzz_target!(|bytes: &[u8]| {
    let [source, page, body @ ..] = bytes else {
        return;
    };
    let source = sources::Source::ALL[usize::from(*source) % sources::Source::ALL.len()];
    let filter = config::SizeFilter {
        targets: config::Sizes::default().targets(),
    };
    let _ = source.parse(body, &filter, u32::from(*page));
});
