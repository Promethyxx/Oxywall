use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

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
        std::fs::write(path, serde_json::to_vec(self)?)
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
