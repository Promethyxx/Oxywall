#[cfg(target_os = "android")]
mod android;
mod config;
mod credits;
mod download;
mod envfile;
#[cfg(not(target_os = "android"))]
mod keys;
mod lang;
mod limits;
mod picture;
#[cfg(not(target_os = "android"))]
mod rotation;
#[cfg(not(target_os = "android"))]
mod scheduler;
mod sources;
mod themes;
mod ui;
#[cfg(not(target_os = "android"))]
mod wallpaper;

#[cfg(not(target_os = "android"))]
use eframe::egui;

#[cfg(not(target_os = "android"))]
const LOGO_ICON_PNG: &[u8] = include_bytes!("../assets/Oxywall_icon.png");
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

fn start(options: eframe::NativeOptions) -> eframe::Result {
    eframe::run_native(
        "Oxywall",
        options,
        Box::new(|cc| Ok(Box::new(ui::OxywallApp::new(cc)))),
    )
}

/// Changes the wallpaper if the rotation is on and due, without opening the window.
#[cfg(not(target_os = "android"))]
pub fn rotate() -> anyhow::Result<()> {
    let result = rotate_if_due();
    if let Err(e) = &result {
        // Nobody sees the output of a scheduled run.
        log_rotation(
            &config::config_dir().join("rotation.log"),
            &format!("{e:#}"),
        );
    }
    result
}

#[cfg(not(target_os = "android"))]
fn log_rotation(path: &std::path::Path, message: &str) {
    use std::io::Write;
    let full = std::fs::metadata(path).is_ok_and(|m| m.len() > MAX_LOG_BYTES);
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let file = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .append(!full)
        .truncate(full)
        .open(path);
    if let Ok(mut file) = file {
        let time = jiff::Timestamp::now()
            .to_zoned_datetime(jiff::tz::TimeZone::system())
            .strftime("%F %T");
        let _ = writeln!(file, "{time} {message}");
    }
}

#[cfg(not(target_os = "android"))]
const MAX_LOG_BYTES: u64 = 100_000;

#[cfg(not(target_os = "android"))]
fn rotate_if_due() -> anyhow::Result<()> {
    let config = config::load_config();
    if !config.rotation.enabled {
        return Ok(());
    }
    let downloads = config
        .output_dir
        .map_or_else(config::default_output_dir, Into::into);
    rotation::rotate(&config.rotation, &downloads, false)
}

#[cfg(not(target_os = "android"))]
pub fn run() -> eframe::Result {
    let icon = image::load_from_memory(LOGO_ICON_PNG).ok().map(|img| {
        let img = img.to_rgba8();
        let (width, height) = img.dimensions();
        egui::IconData {
            rgba: img.into_raw(),
            width,
            height,
        }
    });

    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Oxywall")
            .with_app_id("io.github.Promethyxx.Oxywall")
            .with_inner_size([720.0, 700.0])
            .with_min_inner_size([560.0, 560.0])
            .with_maximized(!cfg!(feature = "screenshots")),
        persistence_path: Some(config::config_dir().join("window.ron")),
        ..Default::default()
    };
    if let Some(icon) = icon {
        options.viewport = options.viewport.with_icon(icon);
    }
    start(options)
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: android_activity::AndroidApp) {
    android::init(app.clone());
    let _ = start(eframe::NativeOptions {
        android_app: Some(app),
        ..Default::default()
    });
    std::process::exit(0);
}

#[cfg(all(test, not(target_os = "android")))]
mod tests {
    use super::*;

    #[test]
    fn the_rotation_log_stays_small() -> anyhow::Result<()> {
        let path = std::env::temp_dir().join(format!("oxywall_log_{}", std::process::id()));
        std::fs::write(&path, vec![b'x'; MAX_LOG_BYTES as usize + 1])?;
        log_rotation(&path, "first");
        log_rotation(&path, "second");
        let content = std::fs::read_to_string(&path)?;
        std::fs::remove_file(path)?;
        assert!(content.len() < 100 && content.contains("first") && content.contains("second"));
        Ok(())
    }
}
