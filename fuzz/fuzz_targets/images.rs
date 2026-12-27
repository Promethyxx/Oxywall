#![no_main]

#[path = "../../src/picture.rs"]
mod picture;

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = picture::inspect(data, (0, 0));
});
