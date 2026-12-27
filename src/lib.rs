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
    let icon = {
        let img = image::load_from_memory(LOGO_ICON_PNG)
            .expect("icon decode")
            .to_rgba8();
        let (w, h) = img.dimensions();
        egui::IconData {
            rgba: img.into_raw(),
            width: w,
            height: h,
        }
    };

    start(eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Oxywall")
            .with_app_id("io.github.Promethyxx.Oxywall")
            .with_inner_size([720.0, 700.0])
            .with_min_inner_size([560.0, 560.0])
            .with_maximized(!cfg!(feature = "screenshots"))
            .with_icon(icon),
        persistence_path: Some(config::config_dir().join("window.ron")),
        ..Default::default()
    })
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
