use crate::limits::{self, Limits, Usage, Waits};
use crate::sources::Source;
use std::path::PathBuf;

pub(super) struct Quota {
    pub(super) limits: Limits,
    pub(super) usage: Usage,
    pub(super) path: PathBuf,
    pub(super) waits: Waits,
}

impl Quota {
    pub(super) fn acquire(&mut self, source: Source) -> Result<(), u64> {
        let limit = self.limits.get(source.id(), source.default_limit());
        self.usage
            .acquire(source.name(), limit, source.window(), limits::now())?;
        let _ = self.usage.save(&self.path);
        Ok(())
    }
}

pub(super) fn set_wait(waits: &Waits, source: Source, wait: Option<u64>) {
    if let Ok(mut waits) = waits.lock() {
        match wait {
            Some(wait) => waits.insert(source.name(), limits::now() + wait),
            None => waits.remove(source.name()),
        };
    }
}
