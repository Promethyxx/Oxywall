//! What the Android live wallpaper reads in `live.json`.

use crate::config::Rotation;
use serde::Serialize;

#[derive(Serialize)]
pub(crate) struct LiveSettings<'a> {
    seconds: u64,
    /// Minutes after midnight, only set for an interval in days.
    at: Option<u32>,
    folder: &'a str,
}

impl<'a> LiveSettings<'a> {
    pub(crate) fn new(rotation: &'a Rotation, output_dir: &'a str) -> Self {
        Self {
            seconds: rotation.seconds(),
            at: rotation.time_of_day(),
            folder: match rotation.folder.as_str() {
                "" => output_dir,
                folder => folder,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const READER: &str = include_str!("../android/kotlin/RotationWallpaper.kt");

    #[test]
    fn every_field_is_one_the_live_wallpaper_reads() -> anyhow::Result<()> {
        let rotation = Rotation::default();
        let json = serde_json::to_value(LiveSettings::new(&rotation, "pictures"))?;
        assert_eq!(
            json,
            serde_json::json!({"seconds": 600, "at": null, "folder": "pictures"})
        );
        for name in json.as_object().into_iter().flatten().map(|(name, _)| name) {
            assert!(READER.contains(&format!("(\"{name}\")")), "{name}");
        }
        Ok(())
    }
}
