use anyhow::{Context, Result, bail};
use std::path::PathBuf;
use std::process::Command;

fn run(command: &mut Command) -> Result<String> {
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

    fn powershell(images: &str) -> Result<String> {
        run(Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
            .env("OXYWALL_IMAGES", images)
            .creation_flags(CREATE_NO_WINDOW))
    }

    pub fn set(images: &[PathBuf]) -> Result<()> {
        // `|` cannot appear in a Windows path.
        let list: Vec<_> = images.iter().map(|p| p.to_string_lossy()).collect();
        powershell(&list.join("|")).map(drop)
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
}

#[cfg(all(unix, not(target_os = "macos")))]
mod platform {
    use super::*;

    pub fn set(images: &[PathBuf]) -> Result<()> {
        if std::env::var_os("FLATPAK_ID").is_some() {
            bail!("the Flatpak sandbox does not allow changing the wallpaper");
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
    fn setting_nothing_does_nothing() {
        assert!(set(&[]).is_ok());
    }
}
