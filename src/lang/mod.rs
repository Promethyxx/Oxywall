mod am;
mod bn;
mod de;
mod en;
mod es;
mod fr;
mod ha;
mod hi;
mod id;
mod it;
mod ja;
mod ko;
mod mr;
mod nl;
mod pcm;
mod pl;
mod pt;
mod ru;
mod sl;
mod sw;
mod ta;
mod te;
mod th;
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
    Am,
    Bn,
    Hi,
    Mr,
    Ta,
    Te,
    Th,
}

impl Language {
    pub const ALL: [Language; 28] = [
        Language::Am,
        Language::Bn,
        Language::Zh,
        Language::Nl,
        Language::En,
        Language::Fr,
        Language::De,
        Language::Ha,
        Language::Hi,
        Language::Id,
        Language::It,
        Language::Ja,
        Language::Ko,
        Language::Mr,
        Language::Pcm,
        Language::Pl,
        Language::Pt,
        Language::Ru,
        Language::Sl,
        Language::Es,
        Language::Sw,
        Language::Tl,
        Language::Ta,
        Language::Te,
        Language::Th,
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
            Language::Am => "አማርኛ",
            Language::Bn => "বাংলা",
            Language::Hi => "हिन्दी",
            Language::Mr => "मराठी",
            Language::Ta => "தமிழ்",
            Language::Te => "తెలుగు",
            Language::Th => "ไทย",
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
            Language::Am => "Amharic",
            Language::Bn => "Bengali",
            Language::Hi => "Hindi",
            Language::Mr => "Marathi",
            Language::Ta => "Tamil",
            Language::Te => "Telugu",
            Language::Th => "Thai",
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
            Language::Am => "am",
            Language::Bn => "bn",
            Language::Hi => "hi",
            Language::Mr => "mr",
            Language::Ta => "ta",
            Language::Te => "te",
            Language::Th => "th",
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
            Language::Am => &am::AM,
            Language::Bn => &bn::BN,
            Language::Hi => &hi::HI,
            Language::Mr => &mr::MR,
            Language::Ta => &ta::TA,
            Language::Te => &te::TE,
            Language::Th => &th::TH,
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
    /// Each default theme with its translation, none in English.
    pub theme_names: &'static [(&'static str, &'static str)],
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
    pub get_key: &'static str,
    pub api_key: &'static str,
    pub search_themes: &'static str,
    pub tab_gallery: &'static str,
    pub gallery_empty: &'static str,
    pub refresh: &'static str,
    pub delete: &'static str,
    pub confirm_delete: &'static str,
    pub delete_failed: &'static str,
    pub storage: &'static str,
    pub storage_hint: &'static str,
    pub trimmed: &'static str,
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
    /// The texts holding values, by field name.
    #[cfg(test)]
    fn templates(&self) -> Vec<(&'static str, &'static str)> {
        vec![
            ("estimate", self.estimate),
            ("checked_count", self.checked_count),
            ("env_saved", self.env_saved),
            ("keys_imported", self.keys_imported),
            ("write_failed", self.write_failed),
            ("save_failed", self.save_failed),
            ("themes_invalid", self.themes_invalid),
            ("config_invalid", self.config_invalid),
            ("output_dir", self.output_dir),
            ("searching", self.searching),
            ("results", self.results),
            ("disabled", self.disabled),
            ("new_images", self.new_images),
            ("folder_done", self.folder_done),
            ("done", self.done),
            ("wrong_size", self.wrong_size),
            ("delete_failed", self.delete_failed),
            ("trimmed", self.trimmed),
            ("limit_reached", self.limit_reached),
            ("all_limited", self.all_limited),
            ("wallpaper_failed", self.wallpaper_failed),
        ]
    }

    pub fn theme_name<'a>(&self, name: &'a str) -> &'a str {
        self.theme_names
            .iter()
            .find(|(key, _)| *key == name)
            .map_or(name, |(_, translation)| translation)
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
        "am" => Language::Am,
        "bn" => Language::Bn,
        "hi" => Language::Hi,
        "mr" => Language::Mr,
        "ta" => Language::Ta,
        "te" => Language::Te,
        "th" => Language::Th,
        "es" => Language::Es,
        "sw" => Language::Sw,
        "fil" | "tl" => Language::Tl,
        "tr" => Language::Tr,
        "uk" => Language::Uk,
        "vi" => Language::Vi,
        _ => Language::En,
    }
}

/// `template` with each `{name}` replaced by its value, in whatever order the
/// language puts them.
pub fn fill(template: &str, args: &[(&str, &dyn std::fmt::Display)]) -> String {
    let mut out = String::new();
    let mut rest = template;
    while let Some((before, after)) = rest.split_once('{') {
        out.push_str(before);
        let found = after.split_once('}').and_then(|(name, next)| {
            let (_, value) = args.iter().find(|(wanted, _)| *wanted == name)?;
            Some((value, next))
        });
        match found {
            Some((value, next)) => {
                out.push_str(&value.to_string());
                rest = next;
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn placeholders(text: &str) -> Vec<&str> {
        let mut names: Vec<&str> = text
            .split('{')
            .skip(1)
            .filter_map(|part| part.split_once('}'))
            .map(|(name, _)| name)
            .collect();
        names.sort_unstable();
        names
    }

    #[test]
    fn every_language_keeps_the_placeholders_of_english() {
        let english = Language::En.text().templates();
        for language in Language::ALL {
            for ((field, expected), (_, text)) in english.iter().zip(language.text().templates()) {
                assert_eq!(
                    placeholders(text),
                    placeholders(expected),
                    "{language:?} {field}"
                );
            }
        }
    }

    #[test]
    fn values_are_placed_by_name() {
        assert_eq!(
            fill("{b} then {a}, {unknown} {", &[("a", &1), ("b", &"{a}")]),
            "{a} then 1, {unknown} {"
        );
    }
}
