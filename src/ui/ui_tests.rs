use std::sync::{Mutex, MutexGuard, PoisonError};

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use super::{OxywallApp, Tab};
use crate::config::{config_dir, load_config, write_json};
use crate::download::Event;
use crate::lang::Language;
use crate::sources::Source;
use crate::themes::selected_queries;

type Outcome = Result<(), Box<dyn std::error::Error>>;

/// The settings folder is shared by the whole test process.
static SETTINGS: Mutex<()> = Mutex::new(());

fn app() -> (MutexGuard<'static, ()>, Harness<'static, OxywallApp>) {
    let guard = SETTINGS.lock().unwrap_or_else(PoisonError::into_inner);
    let _ = std::fs::remove_dir_all(config_dir());
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(900.0, 1800.0))
        .with_accessibility_check(false)
        // Emoji come from the system fonts, which the harness does not load.
        .allow_missing_glyphs()
        .build_eframe(|cc| {
            let mut app = OxywallApp::new(cc);
            app.settings.language = Language::En;
            app.settings.lang_auto = false;
            app.keys.clear();
            app.settings.output_dir = config_dir().join("wallpapers").display().to_string();
            app
        });
    harness.step();
    (guard, harness)
}

fn click(harness: &mut Harness<'static, OxywallApp>, label: &str) {
    harness.get_by_label(label).click();
    harness.run_steps(4);
}

#[test]
fn sizes_are_ticked_and_remembered() {
    let (_guard, mut harness) = app();
    click(&mut harness, "2560×1440");
    assert!(
        harness
            .state()
            .settings
            .sizes
            .selected
            .contains(&(2560, 1440))
    );
    assert!(load_config().sizes.selected.contains(&(2560, 1440)));
    click(&mut harness, Language::En.text().custom);
    let saved = load_config().sizes;
    assert!(saved.custom);
}

#[test]
fn themes_are_checked_added_and_restored() {
    let (_guard, mut harness) = app();
    let lang = Language::En.text();
    click(&mut harness, lang.tab_themes);
    click(&mut harness, lang.uncheck_all);
    assert!(selected_queries(&harness.state().themes_tab.themes).is_empty());
    click(&mut harness, lang.check_all);
    assert!(!selected_queries(&harness.state().themes_tab.themes).is_empty());
    harness.state_mut().themes_tab.new_theme = "my theme".to_string();
    let count = harness.state().themes_tab.themes.len();
    click(&mut harness, lang.add_theme);
    assert_eq!(harness.state().themes_tab.themes.len(), count + 1);
    click(&mut harness, lang.restore_defaults);
    assert!(config_dir().join("themes.json").exists());
}

#[test]
fn settings_tab_changes_the_theme_and_shows_every_language() {
    let (_guard, mut harness) = app();
    let lang = Language::En.text();
    click(&mut harness, lang.theme_light);
    assert!(!harness.state().settings.dark_mode);
    assert!(load_config().light_theme);
    click(&mut harness, lang.tab_config);
    let before = Source::Wallhaven.is_enabled(&harness.state().settings.enabled);
    click(&mut harness, Source::Wallhaven.name());
    assert_ne!(
        Source::Wallhaven.is_enabled(&harness.state().settings.enabled),
        before
    );
    for language in Language::ALL {
        harness.state_mut().settings.language = language;
        for tab in [Tab::Download, Tab::Themes, Tab::Config] {
            harness.state_mut().tab = tab;
            harness.step();
        }
        click(&mut harness, language.text().tab_config);
    }
}

#[test]
fn a_download_over_the_limit_reports_the_wait() -> Outcome {
    let (_guard, mut harness) = app();
    let lang = Language::En.text();
    let now = crate::limits::now();
    let source = Source::Wallhaven;
    write_json(
        "usage.json",
        &std::collections::HashMap::from([(source.id(), vec![now])]),
    )?;
    {
        let app = harness.state_mut();
        for sub in app.themes_tab.themes.iter_mut().flat_map(|t| &mut t.subs) {
            sub.enabled = true;
        }
        for other in Source::ALL {
            app.settings
                .enabled
                .insert(other.id().to_string(), other == source);
        }
        *app.settings.limits.get_mut(source.id(), 1) = 1;
    }
    harness.step();
    harness.get_by_label(lang.get).click();
    for _ in 0..200 {
        harness.step();
        if !harness.state().download.running && harness.state().download.log.len() > 1 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let log = harness.state().download.log.join("\n");
    assert!(
        log.contains(&format!("limit of 1{} reached", lang.per_minute)),
        "log: {log:?} running: {}",
        harness.state().download.running
    );
    assert!(!harness.state().download.running);
    Ok(())
}

#[test]
fn keys_are_written_to_and_read_from_an_env_file() {
    let (_guard, mut harness) = app();
    let path = config_dir().join("keys.env");
    let _ = std::fs::create_dir_all(config_dir());
    let app = harness.state_mut();
    app.keys.insert(Source::Pexels, " secret ".to_string());
    app.write_env_file(&path);
    app.keys.clear();
    app.load_env_file(&path);
    assert_eq!(
        app.keys.get(&Source::Pexels).map(String::as_str),
        Some("secret")
    );
    assert!(app.keys.any());
    assert_eq!(load_config().env_path.as_deref(), path.to_str());
    app.write_env_file(&config_dir().join("missing/keys.env"));
    assert!(app.download.log.len() >= 2);
}

#[test]
fn a_failed_schedule_unticks_the_rotation() {
    let (_guard, mut harness) = app();
    let app = harness.state_mut();
    let (tx, rx) = std::sync::mpsc::channel();
    app.settings.rotation.enabled = true;
    app.platform.scheduling = Some(true);
    app.platform.applying = Some(rx);
    assert!(tx.send(Err("no scheduler".to_string())).is_ok());
    app.poll_wallpaper();
    assert!(!app.settings.rotation.enabled);
    assert!(!load_config().rotation.enabled);
}

#[test]
fn progress_follows_searches_and_files() {
    let mut progress = super::download_tab::Progress::default();
    assert_eq!(progress.fraction(), 0.0);
    progress.follow(&Event::Searching {
        index: 2,
        total: 4,
        query: None,
        daily: String::new(),
    });
    assert_eq!(progress.fraction(), 0.25);
    progress.follow(&Event::Saved {
        index: 1,
        total: 2,
        width: 1,
        height: 1,
        id: String::new(),
    });
    assert_eq!(progress.fraction(), 0.375);
    assert_eq!(progress.label(), "2/4");
}

#[test]
fn themes_can_be_searched() {
    let (_guard, mut harness) = app();
    click(&mut harness, Language::En.text().tab_themes);
    harness.state_mut().themes_tab.search = "nebula".to_string();
    harness.run_steps(4);
    assert!(harness.query_by_label("nebula stars").is_some());
    assert!(harness.query_by_label("solar system").is_none());
}

#[test]
fn gallery_deletes_after_a_second_click() -> Outcome {
    let (_guard, mut harness) = app();
    let folder = config_dir().join("wallpapers");
    std::fs::create_dir_all(&folder)?;
    let picture = folder.join("a.jpg");
    std::fs::write(&picture, b"not an image")?;
    let lang = Language::En.text();
    click(&mut harness, lang.tab_gallery);
    click(&mut harness, lang.delete);
    assert!(picture.exists());
    click(&mut harness, lang.confirm_delete);
    assert!(!picture.exists());
    assert!(harness.query_by_label(lang.gallery_empty).is_some());
    Ok(())
}
