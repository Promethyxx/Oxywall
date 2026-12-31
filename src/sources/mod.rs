mod http;
mod parse;
mod request;
mod responses;
#[cfg(test)]
mod tests;

pub use http::{MAX_JSON_BYTES, blocks_source, http_error, read_body};

use crate::credits::Credit;

pub struct Image {
    pub id: String,
    pub url: String,
    pub width: u32,
    pub height: u32,
    pub credit: Credit,
    /// Address Unsplash asks to call when one of its pictures is downloaded.
    pub ping: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Source {
    Pexels,
    Unsplash,
    Pixabay,
    Wallhaven,
    AlphaCoders,
    Flickr,
    Openverse,
    Wikimedia,
    Nasa,
    Cleveland,
    Bing,
    Apod,
    Potd,
}

pub enum KeyKind {
    Required(&'static str),
    Optional(&'static str),
    None,
}

impl Source {
    pub const ALL: [Source; 13] = [
        Source::Pexels,
        Source::Unsplash,
        Source::Pixabay,
        Source::Wallhaven,
        Source::AlphaCoders,
        Source::Flickr,
        Source::Openverse,
        Source::Wikimedia,
        Source::Nasa,
        Source::Cleveland,
        Source::Bing,
        Source::Apod,
        Source::Potd,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Source::Pexels => "Pexels",
            Source::Unsplash => "Unsplash",
            Source::Pixabay => "Pixabay",
            Source::Wallhaven => "Wallhaven",
            Source::AlphaCoders => "Alpha Coders",
            Source::Flickr => "Flickr",
            Source::Openverse => "Openverse",
            Source::Wikimedia => "Wikimedia Commons",
            Source::Nasa => "NASA",
            Source::Cleveland => "Cleveland Museum of Art",
            Source::Bing => "Bing daily",
            Source::Apod => "NASA APOD",
            Source::Potd => "Wikimedia picture of the day",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Source::Pexels => "pexels",
            Source::Unsplash => "unsplash",
            Source::Pixabay => "pixabay",
            Source::Wallhaven => "wallhaven",
            Source::AlphaCoders => "alphacoders",
            Source::Flickr => "flickr",
            Source::Openverse => "openverse",
            Source::Wikimedia => "wikimedia",
            Source::Nasa => "nasa",
            Source::Cleveland => "cleveland",
            Source::Bing => "bing",
            Source::Apod => "apod",
            Source::Potd => "potd",
        }
    }

    pub fn key(self) -> KeyKind {
        match self {
            Source::Pexels => KeyKind::Required("PEXELS_API_KEY"),
            Source::Unsplash => KeyKind::Required("UNSPLASH_API_KEY"),
            Source::Pixabay => KeyKind::Required("PIXABAY_API_KEY"),
            Source::Wallhaven => KeyKind::Optional("WALLHAVEN_API_KEY"),
            Source::AlphaCoders => KeyKind::Required("ALPHACODERS_API_KEY"),
            Source::Flickr => KeyKind::Required("FLICKR_API_KEY"),
            Source::Apod => KeyKind::Optional("NASA_API_KEY"),
            Source::Openverse
            | Source::Wikimedia
            | Source::Nasa
            | Source::Cleveland
            | Source::Bing
            | Source::Potd => KeyKind::None,
        }
    }

    pub fn env_var(self) -> Option<&'static str> {
        match self.key() {
            KeyKind::Required(var) | KeyKind::Optional(var) => Some(var),
            KeyKind::None => None,
        }
    }

    pub fn key_required(self) -> bool {
        matches!(self.key(), KeyKind::Required(_))
    }

    pub fn enabled_by_default(self) -> bool {
        matches!(self, Source::Pexels | Source::Unsplash | Source::Pixabay)
    }

    /// Daily pictures ignore the search words and are fetched once per run.
    pub fn is_daily(self) -> bool {
        matches!(self, Source::Bing | Source::Apod | Source::Potd)
    }

    pub fn window(self) -> u64 {
        match self {
            Source::Pixabay | Source::Wallhaven | Source::AlphaCoders => 60,
            _ => 3600,
        }
    }

    pub fn default_limit(self) -> u32 {
        match self {
            Source::Pexels => 200,
            Source::Unsplash => 50,
            Source::Pixabay => 100,
            Source::Wallhaven => 45,
            Source::AlphaCoders => 30,
            Source::Flickr => 1000,
            Source::Openverse => 60,
            Source::Apod => 30,
            Source::Wikimedia | Source::Nasa | Source::Cleveland | Source::Bing | Source::Potd => {
                500
            }
        }
    }
}
