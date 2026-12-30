mod de;
mod en;
mod es;
mod fr;
mod ha;
mod id;
mod it;
mod ja;
mod ko;
mod nl;
mod pcm;
mod pl;
mod pt;
mod ru;
mod sl;
mod sw;
mod tl;
mod tr;
mod uk;
mod vi;
mod zh;

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    En,
    Fr,
    De,
    Es,
    It,
    Nl,
    Pl,
    Pt,
    Tr,
    Ru,
    Uk,
    Zh,
    Ja,
    Ko,
    Id,
    Vi,
    Tl,
    Sw,
    Ha,
    Pcm,
    Sl,
}

impl Language {
    pub const ALL: [Language; 21] = [
        Language::Zh,
        Language::Nl,
        Language::En,
        Language::Fr,
        Language::De,
        Language::Ha,
        Language::Id,
        Language::It,
        Language::Ja,
        Language::Ko,
        Language::Pcm,
        Language::Pl,
        Language::Pt,
        Language::Ru,
        Language::Sl,
        Language::Es,
        Language::Sw,
        Language::Tl,
        Language::Tr,
        Language::Uk,
        Language::Vi,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Language::En => "English",
            Language::Fr => "Français",
            Language::De => "Deutsch",
            Language::Es => "Español",
            Language::It => "Italiano",
            Language::Nl => "Nederlands",
            Language::Pl => "Polski",
            Language::Pt => "Português",
            Language::Tr => "Türkçe",
            Language::Ru => "Русский",
            Language::Uk => "Українська",
            Language::Zh => "中文",
            Language::Ja => "日本語",
            Language::Ko => "한국어",
            Language::Id => "Bahasa Indonesia",
            Language::Vi => "Tiếng Việt",
            Language::Tl => "Tagalog",
            Language::Sw => "Kiswahili",
            Language::Ha => "Hausa",
            Language::Pcm => "Naijá",
            Language::Sl => "Slovenščina",
        }
    }

    pub fn english(self) -> &'static str {
        match self {
            Language::En => "English",
            Language::Fr => "French",
            Language::De => "German",
            Language::Es => "Spanish",
            Language::It => "Italian",
            Language::Nl => "Dutch",
            Language::Pl => "Polish",
            Language::Pt => "Portuguese, Brazil",
            Language::Tr => "Turkish",
            Language::Ru => "Russian",
            Language::Uk => "Ukrainian",
            Language::Zh => "Chinese, Simplified",
            Language::Ja => "Japanese",
            Language::Ko => "Korean",
            Language::Id => "Indonesian",
            Language::Vi => "Vietnamese",
            Language::Tl => "Tagalog",
            Language::Sw => "Swahili",
            Language::Ha => "Hausa",
            Language::Pcm => "Nigerian Pidgin",
            Language::Sl => "Slovenian",
        }
    }

    pub fn label(self) -> String {
        if self.name() == self.english() {
            self.english().to_string()
        } else {
            format!("{} ({})", self.english(), self.name())
        }
    }

    #[cfg(feature = "screenshots")]
    pub fn code(self) -> &'static str {
        match self {
            Language::En => "en",
            Language::Fr => "fr",
            Language::De => "de",
            Language::Es => "es",
            Language::It => "it",
            Language::Nl => "nl",
            Language::Pl => "pl",
            Language::Pt => "pt",
            Language::Tr => "tr",
            Language::Ru => "ru",
            Language::Uk => "uk",
            Language::Zh => "zh",
            Language::Ja => "ja",
            Language::Ko => "ko",
            Language::Id => "id",
            Language::Vi => "vi",
            Language::Tl => "tl",
            Language::Sw => "sw",
            Language::Ha => "ha",
            Language::Pcm => "pcm",
            Language::Sl => "sl",
        }
    }

    pub fn text(self) -> &'static Lang {
        match self {
            Language::En => &en::EN,
            Language::Fr => &fr::FR,
            Language::De => &de::DE,
            Language::Es => &es::ES,
            Language::It => &it::IT,
            Language::Nl => &nl::NL,
            Language::Pl => &pl::PL,
            Language::Pt => &pt::PT,
            Language::Tr => &tr::TR,
            Language::Ru => &ru::RU,
            Language::Uk => &uk::UK,
            Language::Zh => &zh::ZH,
            Language::Ja => &ja::JA,
            Language::Ko => &ko::KO,
            Language::Id => &id::ID,
            Language::Vi => &vi::VI,
            Language::Tl => &tl::TL,
            Language::Sw => &sw::SW,
            Language::Ha => &ha::HA,
            Language::Pcm => &pcm::PCM,
            Language::Sl => &sl::SL,
        }
    }

    pub fn cjk_face(self) -> u32 {
        match self {
            Language::Ko => 1,
            Language::Zh => 2,
            _ => 0,
        }
    }
}

#[cfg_attr(target_os = "android", allow(dead_code))]
pub struct Lang {
    pub theme_names: &'static [&'static str; THEME_COUNT],
    pub tab_download: &'static str,
    pub tab_themes: &'static str,
    pub tab_config: &'static str,
    pub theme_light: &'static str,
    pub theme_dark: &'static str,
    pub language: &'static str,
    pub lang_auto: &'static str,
    pub env_title: &'static str,
    pub env_hint: &'static str,
    pub browse: &'static str,
    pub sources_title: &'static str,
    pub no_key: &'static str,
    pub optional: &'static str,
    pub copy: &'static str,
    pub env_save: &'static str,
    pub env_update: &'static str,
    pub output_title: &'static str,
    pub output_hint: &'static str,
    pub sizes: &'static str,
    pub custom: &'static str,
    pub need_sub: &'static str,
    pub need_size: &'static str,
    pub need_source: &'static str,
    pub get: &'static str,
    pub running: &'static str,
    pub stop: &'static str,
    pub estimate: &'static str,
    pub check_all: &'static str,
    pub uncheck_all: &'static str,
    pub restore_defaults: &'static str,
    pub checked_count: &'static str,
    pub new_theme: &'static str,
    pub add_theme: &'static str,
    pub delete_sub: &'static str,
    pub new_sub: &'static str,
    pub add: &'static str,
    pub delete_theme: &'static str,
    pub dialog_env_filter: &'static str,
    pub dialog_open_env: &'static str,
    pub dialog_output: &'static str,
    pub dialog_save_env: &'static str,
    pub env_saved: &'static str,
    pub keys_imported: &'static str,
    pub write_failed: &'static str,
    pub save_failed: &'static str,
    pub themes_invalid: &'static str,
    pub config_invalid: &'static str,
    pub output_dir: &'static str,
    pub stopped: &'static str,
    pub no_source: &'static str,
    pub searching: &'static str,
    pub results: &'static str,
    pub disabled: &'static str,
    pub new_images: &'static str,
    pub folder_done: &'static str,
    pub done: &'static str,
    pub wrong_size: &'static str,
    pub limits_hint: &'static str,
    pub per_hour: &'static str,
    pub per_minute: &'static str,
    pub limit_reached: &'static str,
    pub all_limited: &'static str,
    pub set_wallpaper: &'static str,
    pub wallpaper_set: &'static str,
    pub wallpaper_failed: &'static str,
    pub rotation_title: &'static str,
    pub rotation_enable: &'static str,
    pub unit_minutes: &'static str,
    pub unit_hours: &'static str,
    pub unit_days: &'static str,
    pub rotation_at: &'static str,
    pub rotation_folder: &'static str,
    pub rotation_now: &'static str,
    pub rotation_on: &'static str,
    pub rotation_off: &'static str,
    #[cfg(target_os = "android")]
    pub live_wallpaper: &'static str,
    #[cfg(target_os = "android")]
    pub paste: &'static str,
}

impl Lang {
    pub fn theme_name<'a>(&self, name: &'a str) -> &'a str {
        THEME_KEYS
            .iter()
            .position(|key| *key == name)
            .map_or(name, |i| self.theme_names[i])
    }
}

/// The language of the system locale, English when there is none.
pub fn detect() -> Language {
    let locale = sys_locale::get_locale().unwrap_or_default();
    let base = locale.split(['-', '_', '.']).next().unwrap_or_default();
    match base {
        "zh" => Language::Zh,
        "nl" => Language::Nl,
        "fr" => Language::Fr,
        "de" => Language::De,
        "ha" => Language::Ha,
        "in" | "id" => Language::Id,
        "ja" => Language::Ja,
        "ko" => Language::Ko,
        "pcm" => Language::Pcm,
        "pl" => Language::Pl,
        "pt" => Language::Pt,
        "ru" => Language::Ru,
        "sl" => Language::Sl,
        "es" => Language::Es,
        "sw" => Language::Sw,
        "fil" | "tl" => Language::Tl,
        "tr" => Language::Tr,
        "uk" => Language::Uk,
        "vi" => Language::Vi,
        _ => Language::En,
    }
}

pub fn fill(template: &str, args: &[&dyn std::fmt::Display]) -> String {
    let mut parts = template.split("{}");
    let mut out = parts.next().unwrap_or_default().to_string();
    let mut args = args.iter();
    for part in parts {
        if let Some(arg) = args.next() {
            out.push_str(&arg.to_string());
        }
        out.push_str(part);
    }
    out
}

pub const THEME_COUNT: usize = 193;

pub const THEME_KEYS: [&str; THEME_COUNT] = [
    "nature landscape",
    "countryside fields",
    "valley panorama",
    "river stream nature",
    "waterfall tropical",
    "prairie wildflowers",
    "savanna landscape",
    "desert dunes",
    "canyon landscape",
    "lake reflection nature",
    "spring blossoms landscape",
    "autumn foliage scenery",
    "space galaxy",
    "nebula stars",
    "milky way night sky",
    "planet surface",
    "solar system",
    "aurora borealis sky",
    "cosmos deep space",
    "starfield universe",
    "supernova explosion",
    "astronaut space",
    "space station orbit",
    "moon surface craters",
    "architecture",
    "architecture building",
    "modern architecture",
    "gothic cathedral",
    "skyscraper cityscape",
    "ancient ruins",
    "japanese temple",
    "brutalist architecture",
    "art deco building",
    "bridge engineering",
    "interior design luxury",
    "mosque architecture",
    "castle medieval",
    "abstract",
    "abstract colorful",
    "geometric patterns",
    "fractal art",
    "abstract gradient",
    "minimalist abstract",
    "liquid abstract",
    "abstract smoke",
    "neon abstract",
    "abstract texture",
    "abstract waves",
    "marble texture abstract",
    "abstract light trails",
    "mountains",
    "mountains landscape",
    "snowy mountain peaks",
    "mountain lake alpine",
    "himalaya mountains",
    "volcano landscape",
    "mountain forest fog",
    "rocky mountains",
    "mountain sunset",
    "dolomites italy",
    "mountain trail hiking",
    "mountain clouds aerial",
    "fjord mountains norway",
    "art",
    "renaissance painting",
    "oil painting classic",
    "impressionist art",
    "baroque art painting",
    "watercolor painting",
    "surrealist art",
    "art nouveau illustration",
    "classical sculpture",
    "fresco painting",
    "romantic era painting",
    "ukiyo-e japanese art",
    "mosaic art ancient",
    "animals",
    "wildlife animal",
    "lion portrait",
    "eagle bird flight",
    "underwater fish coral",
    "wolf forest",
    "elephant savanna",
    "butterfly macro",
    "horse running",
    "owl night bird",
    "tiger jungle",
    "bear wilderness",
    "fox nature wildlife",
    "ocean",
    "ocean waves",
    "underwater coral reef",
    "deep sea creatures",
    "tropical beach turquoise",
    "ocean aerial view",
    "whale underwater",
    "surfing big wave",
    "jellyfish underwater",
    "shipwreck diving",
    "ocean sunset horizon",
    "manta ray underwater",
    "arctic ice ocean",
    "city",
    "city skyline night",
    "neon city street",
    "tokyo night city",
    "new york skyline",
    "cyberpunk city",
    "rainy city street",
    "city aerial view",
    "hong kong cityscape",
    "city traffic lights",
    "dubai skyline",
    "paris city night",
    "urban street photography",
    "forest",
    "dark forest fog",
    "enchanted forest",
    "bamboo forest",
    "autumn forest path",
    "tropical rainforest",
    "forest sunlight rays",
    "redwood giant trees",
    "forest snow winter",
    "mossy forest creek",
    "birch forest white",
    "forest aerial drone",
    "jungle dense vegetation",
    "macro",
    "macro water drops",
    "macro insect eyes",
    "macro flower petals",
    "snowflake macro crystal",
    "macro spider web dew",
    "macro feather detail",
    "macro leaf veins",
    "macro bubbles",
    "macro rust texture",
    "macro ice crystals",
    "macro dandelion seeds",
    "macro gemstone mineral",
    "weather",
    "lightning storm",
    "aurora borealis",
    "tornado storm",
    "dramatic clouds sky",
    "rainbow landscape",
    "blizzard snow storm",
    "fog mist morning",
    "sandstorm desert",
    "sunset dramatic sky",
    "thunder dark clouds",
    "ice storm frozen",
    "monsoon rain tropical",
    "vehicles",
    "supercar sports car",
    "motorcycle road",
    "vintage classic car",
    "fighter jet aircraft",
    "sailboat ocean",
    "train landscape scenic",
    "helicopter aerial",
    "racing car track",
    "spaceship concept",
    "submarine underwater",
    "hot air balloon",
    "off road 4x4 adventure",
    "fantasy",
    "fantasy landscape castle",
    "dragon fantasy art",
    "fantasy forest magical",
    "concept art sci-fi",
    "fantasy underwater city",
    "steampunk illustration",
    "dark fantasy artwork",
    "celestial fantasy art",
    "mythical creatures art",
    "enchanted kingdom",
    "fantasy warrior artwork",
    "alien planet landscape",
    "pop culture",
    "anime wallpaper",
    "anime scenery",
    "manga art style",
    "video game screenshot",
    "retro gaming pixel art",
    "pop art colorful",
    "synthwave retrowave",
    "vaporwave aesthetic",
    "comic book art",
    "cyberpunk anime",
    "studio ghibli style",
    "neon retro 80s",
];
