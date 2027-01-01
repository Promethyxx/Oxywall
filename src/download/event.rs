use crate::lang::{Lang, fill};
use crate::limits::format_wait;
use crate::sources::Source;
use std::fmt::Display;
use std::path::PathBuf;

/// What happens during a download run, worded only when shown.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Event {
    Searching {
        index: usize,
        total: usize,
        query: Option<String>,
        daily: String,
    },
    Results {
        source: Source,
        valid: usize,
        scanned: usize,
    },
    SourceFailed {
        source: Source,
        error: String,
    },
    SourceDisabled(Source),
    LimitReached {
        source: Source,
        limit: u32,
        wait: u64,
    },
    AllLimited(u64),
    Retrying {
        name: String,
        reason: String,
        wait: u64,
    },
    NewImages(usize),
    Saved {
        index: usize,
        total: usize,
        width: u32,
        height: u32,
        id: String,
    },
    WrongSize {
        id: String,
        width: u32,
        height: u32,
    },
    ImageFailed {
        id: String,
        error: String,
    },
    FileFailed {
        path: PathBuf,
        error: String,
    },
    CreditsFailed(String),
    PingFailed {
        source: Source,
        error: String,
    },
    FolderDone {
        count: usize,
        folder: PathBuf,
    },
    Done {
        total: usize,
        folder: PathBuf,
    },
    Trimmed(usize),
    Stopped,
    NoSource,
    Failed(String),
}

impl Event {
    pub(crate) fn text(&self, lang: &Lang) -> String {
        match self {
            Event::Searching {
                index,
                total,
                query,
                daily,
            } => {
                let label = query
                    .as_deref()
                    .map_or(daily.as_str(), |q| lang.theme_name(q));
                fill(
                    lang.searching,
                    &[("index", index), ("total", total), ("query", &label)],
                )
            }
            Event::Results {
                source,
                valid,
                scanned,
            } => fill(
                lang.results,
                &[
                    ("source", &source.name()),
                    ("valid", valid),
                    ("scanned", scanned),
                ],
            ),
            Event::SourceFailed { source, error } => format!("  ❌ [{}] {}", source.name(), error),
            Event::SourceDisabled(source) => fill(lang.disabled, &[("source", &source.name())]),
            Event::LimitReached {
                source,
                limit,
                wait,
            } => {
                let unit = if source.window() == 60 {
                    lang.per_minute
                } else {
                    lang.per_hour
                };
                let limit: &dyn Display = &format!("{limit}{unit}");
                fill(
                    lang.limit_reached,
                    &[
                        ("source", &source.name()),
                        ("limit", limit),
                        ("wait", &format_wait(*wait)),
                    ],
                )
            }
            Event::AllLimited(wait) => fill(lang.all_limited, &[("wait", &format_wait(*wait))]),
            Event::Retrying { name, reason, wait } => {
                format!("  ⏳ [{}] {} — {}", name, reason, format_wait(*wait))
            }
            Event::NewImages(count) => fill(lang.new_images, &[("count", count)]),
            Event::Saved {
                index,
                total,
                width,
                height,
                id,
            } => format!("  ✅ [{index}/{total}] {width}x{height} — {id}"),
            Event::WrongSize { id, width, height } => {
                format!(
                    "  ⚠️ {} — {}",
                    id,
                    fill(lang.wrong_size, &[("width", width), ("height", height)])
                )
            }
            Event::ImageFailed { id, error } => format!("  ⚠️ {id} — {error}"),
            Event::FileFailed { path, error } => format!("  ⚠️ {}: {}", path.display(), error),
            Event::CreditsFailed(error) => format!("  ⚠️ credits.json: {error}"),
            Event::PingFailed { source, error } => format!("  ⚠️ {} — {error}", source.name()),
            Event::FolderDone { count, folder } => fill(
                lang.folder_done,
                &[("count", count), ("folder", &folder.display())],
            ),
            Event::Done { total, folder } => fill(
                lang.done,
                &[("count", total), ("folder", &folder.display())],
            ),
            Event::Trimmed(count) => fill(lang.trimmed, &[("count", count)]),
            Event::Stopped => lang.stopped.to_string(),
            Event::NoSource => lang.no_source.to_string(),
            Event::Failed(error) => format!("❌ {error}"),
        }
    }
}
