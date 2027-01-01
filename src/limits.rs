use crate::sources::Source;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

/// Time at which each rate-limited source is available again.
pub type Waits = Arc<Mutex<BTreeMap<Source, u64>>>;

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Limits(BTreeMap<String, u32>);

impl Limits {
    pub fn get(&self, id: &str, default: u32) -> u32 {
        self.0.get(id).copied().unwrap_or(default)
    }

    pub fn get_mut(&mut self, id: &str, default: u32) -> &mut u32 {
        self.0.entry(id.to_string()).or_insert(default)
    }
}

#[derive(Serialize, Deserialize, Default)]
pub struct Usage(HashMap<String, Vec<u64>>);

impl Usage {
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        crate::config::write_atomic(path, &serde_json::to_vec(self)?)
    }

    /// Records one request, or returns the seconds to wait before one is allowed.
    pub fn acquire(&mut self, name: &str, limit: u32, window: u64, now: u64) -> Result<(), u64> {
        let limit = limit.max(1) as usize;
        let times = self.0.entry(name.to_string()).or_default();
        times.retain(|&t| t <= now && now - t < window);
        if times.len() >= limit {
            return Err(times[times.len() - limit] + window - now);
        }
        times.push(now);
        Ok(())
    }
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

pub fn format_wait(seconds: u64) -> String {
    if seconds < 60 {
        format!("{} s", seconds)
    } else {
        format!("{} min", seconds.div_ceil(60))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("oxywall_{}_{}", name, std::process::id()))
    }

    #[test]
    fn acquire_allows_up_to_the_limit() {
        let mut usage = Usage::default();
        assert_eq!(usage.acquire("a", 2, 60, 100), Ok(()));
        assert_eq!(usage.acquire("a", 2, 60, 110), Ok(()));
        assert!(usage.acquire("a", 2, 60, 120).is_err());
    }

    #[test]
    fn acquire_reports_the_remaining_wait() {
        let mut usage = Usage::default();
        usage.acquire("a", 2, 60, 100).ok();
        usage.acquire("a", 2, 60, 110).ok();
        assert_eq!(usage.acquire("a", 2, 60, 120), Err(40));
        assert_eq!(usage.acquire("a", 2, 60, 159), Err(1));
    }

    #[test]
    fn acquire_frees_a_slot_when_the_window_expires() {
        let mut usage = Usage::default();
        usage.acquire("a", 2, 60, 100).ok();
        usage.acquire("a", 2, 60, 110).ok();
        assert_eq!(usage.acquire("a", 2, 60, 160), Ok(()));
        assert_eq!(usage.acquire("a", 2, 60, 161), Err(9));
    }

    #[test]
    fn rejected_requests_are_not_recorded() {
        let mut usage = Usage::default();
        usage.acquire("a", 1, 60, 100).ok();
        assert!(usage.acquire("a", 1, 60, 130).is_err());
        assert_eq!(usage.acquire("a", 1, 60, 160), Ok(()));
    }

    #[test]
    fn sources_are_tracked_independently() {
        let mut usage = Usage::default();
        usage.acquire("a", 1, 60, 100).ok();
        assert_eq!(usage.acquire("b", 1, 60, 100), Ok(()));
        assert!(usage.acquire("a", 1, 60, 100).is_err());
    }

    #[test]
    fn a_limit_of_zero_still_allows_one_request() {
        let mut usage = Usage::default();
        assert_eq!(usage.acquire("a", 0, 60, 100), Ok(()));
        assert!(usage.acquire("a", 0, 60, 100).is_err());
    }

    #[test]
    fn timestamps_in_the_future_are_discarded() {
        let mut usage = Usage::default();
        usage.acquire("a", 1, 60, 1000).ok();
        assert_eq!(usage.acquire("a", 1, 60, 500), Ok(()));
    }

    #[test]
    fn hourly_window_counts_whole_hours() {
        let mut usage = Usage::default();
        usage.acquire("a", 1, 3600, 0).ok();
        assert_eq!(usage.acquire("a", 1, 3600, 100), Err(3500));
        assert_eq!(usage.acquire("a", 1, 3600, 3600), Ok(()));
    }

    #[test]
    fn usage_survives_a_save_and_load() {
        let path = temp_path("usage").join("nested").join("usage.json");
        let mut usage = Usage::default();
        usage.acquire("a", 1, 60, 100).ok();
        assert!(usage.save(&path).is_ok());
        let mut loaded = Usage::load(&path);
        assert_eq!(loaded.acquire("a", 1, 60, 100), Err(60));
        std::fs::remove_dir_all(temp_path("usage")).ok();
    }

    #[test]
    fn loading_a_missing_or_corrupt_file_gives_an_empty_usage() {
        let missing = temp_path("missing").join("usage.json");
        assert_eq!(Usage::load(&missing).acquire("a", 1, 60, 100), Ok(()));

        let dir = temp_path("corrupt");
        let corrupt = dir.join("usage.json");
        std::fs::create_dir_all(&dir).ok();
        std::fs::write(&corrupt, "not json").ok();
        assert_eq!(Usage::load(&corrupt).acquire("a", 1, 60, 100), Ok(()));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn limits_fall_back_to_the_default() {
        let mut limits = Limits::default();
        assert_eq!(limits.get("a", 30), 30);
        *limits.get_mut("a", 30) = 5;
        assert_eq!(limits.get("a", 30), 5);
        assert_eq!(limits.get("b", 7), 7);
    }

    #[test]
    fn format_wait_switches_to_minutes() {
        assert_eq!(format_wait(0), "0 s");
        assert_eq!(format_wait(59), "59 s");
        assert_eq!(format_wait(60), "1 min");
        assert_eq!(format_wait(61), "2 min");
        assert_eq!(format_wait(3600), "60 min");
    }
}
