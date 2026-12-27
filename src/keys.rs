//! API keys kept in the keyring of the system.

use anyhow::Result;
use keyring::{Entry, Error};

const SERVICE: &str = "Oxywall";

fn entry(name: &str) -> Result<Entry> {
    Ok(Entry::new(SERVICE, name)?)
}

/// Whether there is a keyring to use. Tests and screenshots never touch the real one.
pub fn available() -> bool {
    if cfg!(any(test, feature = "screenshots")) {
        return false;
    }
    entry("probe").is_ok_and(|e| matches!(e.get_password(), Ok(_) | Err(Error::NoEntry)))
}

pub fn load(name: &str) -> Option<String> {
    entry(name).ok()?.get_password().ok()
}

/// Stores `value`, or removes the entry when it is empty.
pub fn store(name: &str, value: &str) -> Result<()> {
    let entry = entry(name)?;
    if value.is_empty() {
        match entry.delete_credential() {
            Ok(()) | Err(Error::NoEntry) => Ok(()),
            Err(e) => Err(e.into()),
        }
    } else {
        Ok(entry.set_password(value)?)
    }
}
