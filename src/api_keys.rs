//! The API keys of the sources, and where they are kept.

use crate::envfile;
#[cfg(not(target_os = "android"))]
use crate::platform::keys;
use crate::sources::Source;
use std::collections::{BTreeMap, HashMap};
use std::ops::{Deref, DerefMut};
use std::path::Path;

#[derive(Default)]
pub(crate) struct ApiKeys(HashMap<Source, String>);

impl Deref for ApiKeys {
    type Target = HashMap<Source, String>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl DerefMut for ApiKeys {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl ApiKeys {
    pub(crate) fn from_environment() -> Self {
        Self(
            Source::ALL
                .into_iter()
                .filter_map(|s| Some((s, std::env::var(s.env_var()?).ok()?)))
                .collect(),
        )
    }

    fn value(&self, source: Source) -> &str {
        self.0.get(&source).map_or("", |k| k.trim())
    }

    #[cfg(not(target_os = "android"))]
    pub(crate) fn any(&self) -> bool {
        self.0.values().any(|k| !k.trim().is_empty())
    }

    /// The sources a run can use, with their key.
    pub(crate) fn usable(&self, enabled: &BTreeMap<String, bool>) -> Vec<(Source, String)> {
        Source::ALL
            .into_iter()
            .filter(|s| s.is_enabled(enabled))
            .map(|s| (s, self.value(s).to_string()))
            .filter(|(s, key)| !s.key_required() || !key.is_empty())
            .collect()
    }

    /// Returns the sources whose key the file holds.
    pub(crate) fn load_file(&mut self, path: &Path) -> Vec<Source> {
        let mut found = Vec::new();
        let Ok(content) = std::fs::read_to_string(path) else {
            return found;
        };
        for (name, value) in envfile::parse(&content) {
            if let Some(source) = Source::ALL.into_iter().find(|s| s.env_var() == Some(name)) {
                self.0.insert(source, value.to_string());
                if !value.is_empty() {
                    found.push(source);
                }
            }
        }
        found
    }

    /// Writes the keys into `path`, keeping the lines it does not manage.
    pub(crate) fn save_file(&self, path: &Path) -> std::io::Result<()> {
        let existing = match std::fs::read_to_string(path) {
            Ok(content) => content,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(e),
        };
        let values: Vec<(&str, &str)> = Source::ALL
            .into_iter()
            .filter_map(|s| Some((s.env_var()?, self.value(s))))
            .collect();
        write_private(path, &envfile::merge(&existing, &values))
    }

    #[cfg(not(target_os = "android"))]
    pub(crate) fn load_keyring(&mut self) {
        for source in Source::ALL {
            if let Some(key) = source.env_var().and_then(keys::load) {
                self.0.insert(source, key);
            }
        }
    }

    /// Puts the key of `source` in the keyring, or says which one failed and why.
    #[cfg(not(target_os = "android"))]
    pub(crate) fn store(&self, source: Source) -> Result<(), (&'static str, String)> {
        let Some(name) = source.env_var() else {
            return Ok(());
        };
        keys::store(name, self.value(source)).map_err(|e| (name, e.to_string()))
    }
}

/// Only the owner may read the keys. Written in place, as a file picked through the
/// Flatpak portal cannot be renamed over.
fn write_private(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = file.set_permissions(std::fs::Permissions::from_mode(0o600));
    }
    file.write_all(text.as_bytes())?;
    file.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_source_is_usable_when_enabled_and_keyed_if_it_has_to_be() {
        let mut api = ApiKeys::default();
        let enabled = Source::ALL
            .into_iter()
            .map(|s| (s.id().to_string(), s == Source::Pexels))
            .collect();
        assert!(api.usable(&enabled).is_empty());
        api.insert(Source::Pexels, " abc ".to_string());
        assert_eq!(
            api.usable(&enabled),
            vec![(Source::Pexels, "abc".to_string())]
        );
    }
}
