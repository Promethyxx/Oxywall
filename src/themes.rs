use crate::config::config_dir;
use crate::lang::{Lang, fill};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

const DEFAULT_THEMES: &[(&str, &[&str])] = &[
    (
        "nature landscape",
        &[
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
        ],
    ),
    (
        "space galaxy",
        &[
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
        ],
    ),
    (
        "architecture",
        &[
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
        ],
    ),
    (
        "abstract",
        &[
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
        ],
    ),
    (
        "mountains",
        &[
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
        ],
    ),
    (
        "art",
        &[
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
        ],
    ),
    (
        "animals",
        &[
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
        ],
    ),
    (
        "ocean",
        &[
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
        ],
    ),
    (
        "city",
        &[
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
        ],
    ),
    (
        "forest",
        &[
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
        ],
    ),
    (
        "macro",
        &[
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
        ],
    ),
    (
        "weather",
        &[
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
        ],
    ),
    (
        "vehicles",
        &[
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
        ],
    ),
    (
        "fantasy",
        &[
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
        ],
    ),
    (
        "pop culture",
        &[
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
        ],
    ),
];

#[derive(Serialize, Deserialize, Clone)]
pub(crate) struct SubTheme {
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) enabled: bool,
}

#[derive(Serialize, Deserialize, Clone)]
pub(crate) struct Theme {
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) subs: Vec<SubTheme>,
}

pub(crate) fn default_themes() -> Vec<Theme> {
    DEFAULT_THEMES
        .iter()
        .map(|(name, subs)| Theme {
            name: name.to_string(),
            subs: subs
                .iter()
                .map(|s| SubTheme {
                    name: s.to_string(),
                    enabled: false,
                })
                .collect(),
        })
        .collect()
}

pub(crate) fn restore_defaults(themes: &mut Vec<Theme>) {
    for default in default_themes() {
        match themes.iter_mut().find(|t| t.name == default.name) {
            Some(theme) => {
                for sub in default.subs {
                    if !theme.subs.iter().any(|s| s.name == sub.name) {
                        theme.subs.push(sub);
                    }
                }
            }
            None => themes.push(default),
        }
    }
}

pub(crate) fn add_theme(themes: &mut Vec<Theme>, name: &str) -> bool {
    let name = name.trim();
    if name.is_empty() || themes.iter().any(|t| t.name.eq_ignore_ascii_case(name)) {
        return false;
    }
    themes.push(Theme {
        name: name.to_string(),
        subs: Vec::new(),
    });
    true
}

pub(crate) fn add_sub(theme: &mut Theme, name: &str) -> bool {
    let name = name.trim();
    if name.is_empty() || theme.subs.iter().any(|s| s.name.eq_ignore_ascii_case(name)) {
        return false;
    }
    theme.subs.push(SubTheme {
        name: name.to_string(),
        enabled: true,
    });
    true
}

pub(crate) fn selected_queries(themes: &[Theme]) -> Vec<String> {
    let mut seen = HashSet::new();
    themes
        .iter()
        .flat_map(|t| t.subs.iter())
        .filter(|s| s.enabled)
        .map(|s| s.name.trim().to_string())
        .filter(|s| !s.is_empty() && seen.insert(s.to_lowercase()))
        .collect()
}

pub(crate) fn load_themes(lang: &Lang) -> (Vec<Theme>, Option<String>) {
    let path = config_dir().join("themes.json");
    let Ok(content) = std::fs::read_to_string(&path) else {
        return (default_themes(), None);
    };
    match serde_json::from_str(content.trim_start_matches('\u{feff}')) {
        Ok(themes) => (themes, None),
        Err(e) => {
            let backup = path.with_file_name("themes.invalid.json");
            let _ = std::fs::copy(&path, &backup);
            let message = fill(lang.themes_invalid, &[&e, &backup.display()]);
            (default_themes(), Some(message))
        }
    }
}
