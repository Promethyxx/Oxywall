#[cfg(target_os = "android")]
mod android;
mod config;
mod download;
mod lang;
mod limits;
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
