use anyhow::{Context, Result, bail};
use std::path::PathBuf;
use std::process::Command;

pub(crate) fn run(command: &mut Command) -> Result<String> {
    let program = command.get_program().to_string_lossy().into_owned();
    let output = command
        .output()
        .with_context(|| format!("{program} did not start"))?;
    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr);
        bail!(
            "{program}: {}",
            error.trim().lines().next().unwrap_or_default()
        );
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::os::windows::process::CommandExt;

    const SCRIPT: &str = include_str!("wallpaper.ps1");
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    /// A PowerShell run of `script` that opens no window.
    pub(crate) fn powershell(script: &str) -> Command {
        // A bare name would run a `powershell.exe` placed next to the app first.
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        let program = PathBuf::from(root).join("System32\\WindowsPowerShell\\v1.0\\powershell.exe");
        let mut command = Command::new(program);
        command
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .creation_flags(CREATE_NO_WINDOW);
        command
    }

    fn desktop(images: &str) -> Result<String> {
        run(powershell(SCRIPT).env("OXYWALL_IMAGES", images))
    }

    pub fn set(images: &[PathBuf]) -> Result<()> {
        // `|` cannot appear in a Windows path.
        let list: Vec<_> = images.iter().map(|p| p.to_string_lossy()).collect();
        desktop(&list.join("|")).map(drop)
    }

    pub fn screens() -> Result<Vec<(u32, u32)>> {
        Ok(desktop("")?.lines().filter_map(parse_size).collect())
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::*;

    const SCRIPT: &str = "on run argv
    tell application \"System Events\"
        repeat with i from 1 to count of desktops
            set picture of desktop i to item (((i - 1) mod (count of argv)) + 1) of argv
        end repeat
    end tell
end run";

    pub fn set(images: &[PathBuf]) -> Result<()> {
        run(Command::new("osascript").args(["-e", SCRIPT]).args(images)).map(drop)
    }

    pub fn screens() -> Result<Vec<(u32, u32)>> {
        let report = run(Command::new("system_profiler").args(["SPDisplaysDataType", "-json"]))?;
        let report: serde_json::Value = serde_json::from_str(&report)?;
        let cards = report["SPDisplaysDataType"].as_array();
        Ok(cards
            .into_iter()
            .flatten()
            .filter_map(|card| card["spdisplays_ndrvs"].as_array())
            .flatten()
            .filter_map(|screen| parse_size(screen["_spdisplays_pixels"].as_str()?))
            .collect())
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod platform {
    use super::*;

    /// The preferred mode of each connected output, which works on X11 and Wayland alike.
    pub fn screens() -> Result<Vec<(u32, u32)>> {
        // The kernel ignores rotation, which only the display server knows.
        let portrait = run(Command::new("xrandr").arg("--query"))
            .map(|report| orientations(&report))
            .unwrap_or_default();
        let mut sizes = Vec::new();
        for entry in std::fs::read_dir("/sys/class/drm")? {
            let path = entry?.path();
            let status = std::fs::read_to_string(path.join("status")).unwrap_or_default();
            if status.trim() != "connected" {
                continue;
            }
            let modes = std::fs::read_to_string(path.join("modes")).unwrap_or_default();
            let connector = path.file_name().unwrap_or_default().to_string_lossy();
            let size = modes.lines().next().and_then(parse_size);
            sizes.extend(size.map(|size| oriented(size, &connector, &portrait)));
        }
        Ok(sizes)
    }

    pub fn set(images: &[PathBuf]) -> Result<()> {
        if sandboxed() {
            return set_through_portal(images);
        }
        let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
        let desktop = desktop.to_ascii_uppercase();
        let uris: Vec<String> = images.iter().map(|p| file_uri(p)).collect();
        if desktop.contains("KDE") {
            set_kde(&uris)
        } else if desktop.contains("GNOME") || desktop.contains("UNITY") {
            set_gnome(&uris)
        } else {
            bail!("unsupported desktop: {desktop}")
        }
    }

    /// Asks the desktop, which shows a preview to accept. It takes a single picture.
    #[cfg(target_os = "linux")]
    fn set_through_portal(images: &[PathBuf]) -> Result<()> {
        use ashpd::desktop::wallpaper::{SetOn, WallpaperRequest};

        let Some(image) = images.first() else {
            return Ok(());
        };
        let file = std::fs::File::open(image)?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        runtime.block_on(async {
            WallpaperRequest::default()
                .set_on(SetOn::Both)
                .show_preview(true)
                .build_file(&file)
                .await?
                .response()
        })?;
        Ok(())
    }

    #[cfg(not(target_os = "linux"))]
    fn set_through_portal(_images: &[PathBuf]) -> Result<()> {
        bail!("changing the wallpaper is not supported in this sandbox")
    }

    /// GNOME has a single wallpaper for all screens.
    fn set_gnome(uris: &[String]) -> Result<()> {
        let Some(uri) = uris.first() else {
            return Ok(());
        };
        for key in ["picture-uri", "picture-uri-dark"] {
            run(Command::new("gsettings").args(["set", "org.gnome.desktop.background", key, uri]))?;
        }
        run(Command::new("gsettings").args([
            "set",
            "org.gnome.desktop.background",
            "picture-options",
            "zoom",
        ]))
        .map(drop)
    }

    fn set_kde(uris: &[String]) -> Result<()> {
        let list: Vec<String> = uris.iter().map(|u| format!("'{u}'")).collect();
        let script = format!(
            "var images = [{}]; var all = desktops(); \
             for (var i = 0; i < all.length; i++) {{ \
             all[i].wallpaperPlugin = 'org.kde.image'; \
             all[i].currentConfigGroup = ['Wallpaper', 'org.kde.image', 'General']; \
             all[i].writeConfig('Image', images[i % images.length]); }}",
            list.join(",")
        );
        run(Command::new("dbus-send").args([
            "--session",
            "--print-reply",
            "--dest=org.kde.plasmashell",
            "/PlasmaShell",
            "org.kde.PlasmaShell.evaluateScript",
            &format!("string:{script}"),
        ]))
        .map(drop)
    }
}

/// `HDMI-A-1`, `HDMI-1` and `card1-HDMI-A-1` name the same output.
#[cfg(any(test, all(unix, not(target_os = "macos"))))]
fn output_name(connector: &str) -> String {
    let name = match connector.split_once('-') {
        Some((card, rest)) if card.starts_with("card") => rest,
        _ => connector,
    };
    name.replace("-A-", "-")
}

/// Whether each output listed by `xrandr --query` is taller than wide.
#[cfg(any(test, all(unix, not(target_os = "macos"))))]
fn orientations(report: &str) -> Vec<(String, bool)> {
    report
        .lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            let name = words.next()?;
            if words.next()? != "connected" {
                return None;
            }
            let geometry = words.find(|word| word.contains('x') && word.contains('+'))?;
            let (width, height) = parse_size(geometry.split('+').next()?)?;
            Some((output_name(name), height > width))
        })
        .collect()
}

#[cfg(any(test, all(unix, not(target_os = "macos"))))]
fn oriented(
    (width, height): (u32, u32),
    connector: &str,
    portrait: &[(String, bool)],
) -> (u32, u32) {
    let name = output_name(connector);
    match portrait.iter().find(|(output, _)| *output == name) {
        Some(&(_, tall)) if tall != (height > width) => (height, width),
        _ => (width, height),
    }
}

/// A `file://` URI in which only unreserved characters and `/` are left as they are.
#[cfg(any(test, all(unix, not(target_os = "macos"))))]
fn file_uri(path: &std::path::Path) -> String {
    let mut uri = String::from("file://");
    for byte in path.to_string_lossy().bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~".contains(&byte) {
            uri.push(char::from(byte));
        } else {
            uri.push_str(&format!("%{byte:02X}"));
        }
    }
    uri
}

#[cfg(windows)]
pub(crate) use platform::powershell;

/// Reads `1920x1080` or `1920 x 1080`.
fn parse_size(text: &str) -> Option<(u32, u32)> {
    let (width, height) = text.trim().split_once('x')?;
    Some((width.trim().parse().ok()?, height.trim().parse().ok()?))
}

fn sandboxed() -> bool {
    std::env::var_os("FLATPAK_ID").is_some()
}

/// Whether the wallpaper can be changed without asking, which the Flatpak sandbox forbids.
pub fn can_rotate() -> bool {
    !sandboxed()
}

/// The pixel size of each attached screen.
pub fn screens() -> Result<Vec<(u32, u32)>> {
    platform::screens()
}

/// Shows one image per screen, starting over when there are more screens than images.
pub fn set(images: &[PathBuf]) -> Result<()> {
    if images.is_empty() {
        return Ok(());
    }
    platform::set(images)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_uris_are_percent_encoded() {
        assert_eq!(
            file_uri(std::path::Path::new("/a b/it's é.jpg")),
            "file:///a%20b/it%27s%20%C3%A9.jpg"
        );
    }

    #[test]
    fn screen_sizes_are_parsed() {
        assert_eq!(parse_size("2560x1440\r"), Some((2560, 1440)));
        assert_eq!(parse_size("3456 x 2234"), Some((3456, 2234)));
        assert_eq!(parse_size("auto"), None);
    }

    #[test]
    fn rotated_outputs_are_turned() {
        let report = "Screen 0: minimum 16 x 16\n\
            DP-1 connected primary 2560x1440+1080+0 (normal) 600mm x 340mm\n\
            HDMI-1 connected 1080x1920+0+0 left (normal) 530mm x 300mm\n\
            DP-2 disconnected (normal)\n";
        let portrait = orientations(report);
        assert_eq!(
            oriented((1920, 1080), "card1-HDMI-A-1", &portrait),
            (1080, 1920)
        );
        assert_eq!(
            oriented((2560, 1440), "card1-DP-1", &portrait),
            (2560, 1440)
        );
        assert_eq!(
            oriented((1920, 1080), "card1-eDP-1", &portrait),
            (1920, 1080)
        );
    }

    #[test]
    fn setting_nothing_does_nothing() {
        assert!(set(&[]).is_ok());
    }
}
