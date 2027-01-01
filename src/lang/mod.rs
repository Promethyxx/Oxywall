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

/// Declares the languages, in the order they are listed. Each row gives the texts,
/// the name in the language and in English, the system locales (the first one being
/// its code) and the tag in the Microsoft Store manifest.
macro_rules! languages {
    ($($(#[$attribute:meta])* $language:ident($text:path, $name:literal, $english:literal,
        [$code:literal $(, $alias:literal)*], $msix:expr),)+) => {
        #[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug, Default)]
        #[serde(rename_all = "lowercase")]
        pub enum Language {
            $($(#[$attribute])* $language,)+
        }

        impl Language {
            pub const ALL: [Language; [$($code),+].len()] = [$(Language::$language),+];

            pub fn name(self) -> &'static str {
                match self {
                    $(Language::$language => $name,)+
                }
            }

            pub fn english(self) -> &'static str {
                match self {
                    $(Language::$language => $english,)+
                }
            }

            #[cfg(feature = "screenshots")]
            pub fn code(self) -> &'static str {
                match self {
                    $(Language::$language => $code,)+
                }
            }

            fn locales(self) -> &'static [&'static str] {
                match self {
                    $(Language::$language => &[$code $(, $alias)*],)+
                }
            }

            pub fn text(self) -> &'static Lang {
                match self {
                    $(Language::$language => &$text,)+
                }
            }

            /// `None` for a language the Microsoft Store does not know.
            #[cfg(test)]
            fn msix(self) -> Option<&'static str> {
                match self {
                    $(Language::$language => $msix,)+
                }
            }
        }
    };
}

languages! {
    Am(am::AM, "አማርኛ", "Amharic", ["am"], Some("am-et")),
    Bn(bn::BN, "বাংলা", "Bengali", ["bn"], Some("bn-in")),
    Zh(zh::ZH, "中文", "Chinese, Simplified", ["zh"], Some("zh-cn")),
    Nl(nl::NL, "Nederlands", "Dutch", ["nl"], Some("nl-nl")),
    #[default]
    En(en::EN, "English", "English", ["en"], Some("en-us")),
    Fr(fr::FR, "Français", "French", ["fr"], Some("fr-fr")),
    De(de::DE, "Deutsch", "German", ["de"], Some("de-de")),
    Ha(ha::HA, "Hausa", "Hausa", ["ha"], Some("ha-latn-ng")),
    Hi(hi::HI, "हिन्दी", "Hindi", ["hi"], Some("hi-in")),
    Id(id::ID, "Bahasa Indonesia", "Indonesian", ["id", "in"], Some("id-id")),
    It(it::IT, "Italiano", "Italian", ["it"], Some("it-it")),
    Ja(ja::JA, "日本語", "Japanese", ["ja"], Some("ja-jp")),
    Ko(ko::KO, "한국어", "Korean", ["ko"], Some("ko-kr")),
    Mr(mr::MR, "मराठी", "Marathi", ["mr"], Some("mr-in")),
    Pcm(pcm::PCM, "Naijá", "Nigerian Pidgin", ["pcm"], None),
    Pl(pl::PL, "Polski", "Polish", ["pl"], Some("pl-pl")),
    Pt(pt::PT, "Português", "Portuguese, Brazil", ["pt"], Some("pt-pt")),
    Ru(ru::RU, "Русский", "Russian", ["ru"], Some("ru-ru")),
    Sl(sl::SL, "Slovenščina", "Slovenian", ["sl"], Some("sl-si")),
    Es(es::ES, "Español", "Spanish", ["es"], Some("es-es")),
    Sw(sw::SW, "Kiswahili", "Swahili", ["sw"], Some("sw-ke")),
    Tl(tl::TL, "Tagalog", "Tagalog", ["tl", "fil"], Some("fil-ph")),
    Ta(ta::TA, "தமிழ்", "Tamil", ["ta"], Some("ta-in")),
    Te(te::TE, "తెలుగు", "Telugu", ["te"], Some("te-in")),
    Th(th::TH, "ไทย", "Thai", ["th"], Some("th-th")),
    Tr(tr::TR, "Türkçe", "Turkish", ["tr"], Some("tr-tr")),
    Uk(uk::UK, "Українська", "Ukrainian", ["uk"], Some("uk-ua")),
    Vi(vi::VI, "Tiếng Việt", "Vietnamese", ["vi"], Some("vi-vn")),
}

impl Language {
    pub fn label(self) -> String {
        if self.name() == self.english() {
            self.english().to_string()
        } else {
            format!("{} ({})", self.english(), self.name())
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
    from_locale(base)
}

fn from_locale(base: &str) -> Language {
    Language::ALL
        .into_iter()
        .find(|language| language.locales().contains(&base))
        .unwrap_or_default()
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
    fn the_store_manifest_lists_the_languages() {
        const MANIFEST: &str = include_str!("../../packaging/windows/AppxManifest.xml");
        let tags: Vec<&str> = Language::ALL
            .into_iter()
            .filter_map(Language::msix)
            .collect();
        for tag in &tags {
            let line = format!("<Resource Language=\"{tag}\" />");
            assert!(MANIFEST.contains(&line), "{tag}");
        }
        assert_eq!(MANIFEST.matches("<Resource Language=").count(), tags.len());
    }

    #[test]
    fn a_locale_picks_its_language() {
        assert_eq!(from_locale("fr"), Language::Fr);
        assert_eq!(from_locale("fil"), Language::Tl);
        assert_eq!(from_locale("in"), Language::Id);
        assert_eq!(from_locale("xx"), Language::En);
    }

    #[test]
    fn values_are_placed_by_name() {
        assert_eq!(
            fill("{b} then {a}, {unknown} {", &[("a", &1), ("b", &"{a}")]),
            "{a} then 1, {unknown} {"
        );
    }
}
