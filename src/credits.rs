//! Who made each picture, kept in a `credits.json` next to it.

use crate::config::write_atomic;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub struct Credit {
    pub source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
}

/// Text of a field that some services send as HTML.
pub fn plain_text(html: &str) -> Option<String> {
    let mut text = String::new();
    let mut tag = false;
    for c in html.chars() {
        match c {
            '<' => tag = true,
            '>' if tag => tag = false,
            _ if !tag => text.push(c),
            _ => {}
        }
    }
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    (!text.is_empty()).then_some(text)
}

pub fn record(folder: &Path, file_name: &str, credit: &Credit) -> anyhow::Result<()> {
    let path = folder.join("credits.json");
    let mut all: BTreeMap<String, Credit> = match std::fs::read_to_string(&path) {
        Ok(content) => serde_json::from_str(&content)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => BTreeMap::new(),
        Err(e) => return Err(e.into()),
    };
    all.insert(file_name.to_string(), credit.clone());
    write_atomic(&path, serde_json::to_string_pretty(&all)?.as_bytes())?;
    Ok(())
}

/// The files of `folder` that Oxywall downloaded.
pub fn downloaded(folder: &Path) -> BTreeSet<String> {
    std::fs::read_to_string(folder.join("credits.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<BTreeMap<String, Credit>>(&s).ok())
        .map(|all| all.into_keys().collect())
        .unwrap_or_default()
}

pub fn forget(folder: &Path, file_name: &str) -> anyhow::Result<()> {
    let path = folder.join("credits.json");
    let mut all: BTreeMap<String, Credit> = serde_json::from_str(&std::fs::read_to_string(&path)?)?;
    if all.remove(file_name).is_some() {
        write_atomic(&path, serde_json::to_string_pretty(&all)?.as_bytes())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markup_is_removed() {
        assert_eq!(
            plain_text("<a href=\"x\">Jane\n <b>Doe</b></a>").as_deref(),
            Some("Jane Doe")
        );
        assert_eq!(plain_text("<br/>"), None);
    }

    #[test]
    fn credits_accumulate_in_the_folder() -> anyhow::Result<()> {
        let dir = std::env::temp_dir().join(format!("oxywall_credits_{}", std::process::id()));
        std::fs::create_dir_all(&dir)?;
        let credit = Credit {
            source: "Pexels".to_string(),
            ..Credit::default()
        };
        record(&dir, "a.jpg", &credit)?;
        record(&dir, "b.jpg", &credit)?;
        let content = std::fs::read_to_string(dir.join("credits.json"))?;
        let all: BTreeMap<String, Credit> = serde_json::from_str(&content)?;
        assert_eq!(all.len(), 2);
        std::fs::remove_dir_all(dir)?;
        Ok(())
    }
}
