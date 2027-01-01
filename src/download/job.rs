use super::Event;
use super::file::{WrongSize, download_image, folder_name};
use super::history::{load_log, load_rejected, log_path, save_log, save_rejected};
use super::quota::{Quota, set_wait};
use super::retry::{Retry, unless_cancelled};
use super::search::{Search, search};
use crate::config::{SizeFilter, config_dir};
use crate::library;
use crate::limits::{Limits, Usage, Waits};
use crate::sources::{Source, blocks_source};
use anyhow::Result;
use reqwest::{Client, header};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::fs::create_dir_all;
use tokio::time::{Duration, sleep};

pub(crate) struct Job {
    pub(crate) queries: Vec<String>,
    pub(crate) keys: Vec<(Source, String)>,
    pub(crate) filter: SizeFilter,
    pub(crate) output_dir: PathBuf,
    pub(crate) cancel: Arc<AtomicBool>,
    pub(crate) limits: Limits,
    pub(crate) waits: Waits,
    /// Bytes the downloaded pictures may take; 0 for no limit.
    pub(crate) max_bytes: u64,
}

pub(super) async fn download_job(client: &Client, job: Job, emit: &dyn Fn(Event)) -> Result<()> {
    create_dir_all(&job.output_dir).await?;
    let log_file = log_path(&job.output_dir);
    let mut already = load_log(&log_file).await?;
    let rejected_file = config_dir().join("rejected.txt");
    let _ = create_dir_all(config_dir()).await;
    let mut rejected = load_rejected(&rejected_file).await;
    let mut keys = job.keys;
    let mut total = 0usize;
    let usage_path = config_dir().join("usage.json");
    let mut quota = Quota {
        limits: job.limits,
        usage: Usage::load(&usage_path),
        path: usage_path,
        waits: job.waits,
    };
    let mut announced = HashSet::new();
    let retry = Retry {
        emit,
        cancel: &job.cancel,
    };

    // `None` stands for the daily pictures, fetched once without search words.
    let daily: Vec<&str> = keys
        .iter()
        .filter(|(source, _)| source.is_daily())
        .map(|(source, _)| source.name())
        .collect();
    let daily_label = daily.join(", ");
    let mut tasks: Vec<Option<&String>> = Vec::new();
    if !daily.is_empty() {
        tasks.push(None);
    }
    if keys.is_empty() || keys.iter().any(|(source, _)| !source.is_daily()) {
        tasks.extend(job.queries.iter().map(Some));
    }

    for (index, &task) in tasks.iter().enumerate() {
        if job.cancel.load(Ordering::Relaxed) {
            break;
        }
        if keys.is_empty() {
            emit(Event::NoSource);
            break;
        }
        let active: Vec<&(Source, String)> = keys
            .iter()
            .filter(|(source, _)| source.is_daily() == task.is_none())
            .collect();
        if active.is_empty() {
            continue;
        }
        let query = task.map_or("", String::as_str);
        emit(Event::Searching {
            index: index + 1,
            total: tasks.len(),
            query: task.cloned(),
            daily: daily_label.clone(),
        });

        let mut images = Vec::new();
        let mut blocked = Vec::new();
        let mut waits = Vec::new();
        for (source, key) in active.iter().copied() {
            let request = search(client, *source, query, key, &job.filter, &mut quota, &retry);
            let Some(result) = unless_cancelled(&job.cancel, request).await else {
                break;
            };
            match result {
                Ok(Search::Limited(wait)) => {
                    waits.push(wait);
                    if announced.insert(source.name()) {
                        emit(Event::LimitReached {
                            source: *source,
                            limit: quota.limits.get(source.id(), source.default_limit()),
                            wait,
                        });
                    }
                }
                Ok(Search::Found(found, scanned)) => {
                    announced.remove(source.name());
                    set_wait(&quota.waits, *source, None);
                    emit(Event::Results {
                        source: *source,
                        valid: found.len(),
                        scanned,
                    });
                    images.extend(found);
                }
                Err(e) => {
                    emit(Event::SourceFailed {
                        source: *source,
                        error: e.to_string(),
                    });
                    if blocks_source(&e) {
                        emit(Event::SourceDisabled(*source));
                        blocked.push(*source);
                    }
                }
            }
        }
        if job.cancel.load(Ordering::Relaxed) {
            break;
        }
        if waits.len() == active.len() && task.is_some() {
            let wait = waits.iter().copied().min().unwrap_or_default();
            emit(Event::AllLimited(wait));
            break;
        }
        keys.retain(|(source, _)| !blocked.contains(source));

        let mut seen = HashSet::new();
        images.retain(|img| {
            !already.contains(&img.id)
                && rejected
                    .get(&img.id)
                    .is_none_or(|&(w, h)| job.filter.pick(w, h).is_some())
                && seen.insert(img.id.clone())
        });
        emit(Event::NewImages(images.len()));
        if images.is_empty() {
            continue;
        }

        let folder = job
            .output_dir
            .join(folder_name(task.map_or("daily", String::as_str)));
        if let Err(e) = create_dir_all(&folder).await {
            emit(Event::FileFailed {
                path: folder,
                error: e.to_string(),
            });
            continue;
        }
        let mut downloaded = 0;
        for img in &images {
            if job.cancel.load(Ordering::Relaxed) {
                break;
            }
            // Writing the picture never awaits, so cancelling cannot leave it half saved.
            let download = download_image(client, img, &folder, &job.filter, &retry);
            let Some(result) = unless_cancelled(&job.cancel, download).await else {
                break;
            };
            match result {
                Ok((width, height)) => {
                    let unsplash = keys.iter().find(|(source, _)| *source == Source::Unsplash);
                    if let Some(((_, key), url)) = unsplash.zip(img.ping.as_deref()) {
                        // Counted against the quota, but sent even when it is used up.
                        let _ = quota.acquire(Source::Unsplash);
                        let request = client
                            .get(url)
                            .header(header::AUTHORIZATION, format!("Client-ID {key}"));
                        let ping = retry.send(request, "Unsplash", || false);
                        if let Some(Err(e)) = unless_cancelled(&job.cancel, ping).await {
                            emit(Event::PingFailed(e.to_string()));
                        }
                    }
                    if let Err(e) = save_log(&log_file, &img.id).await {
                        emit(Event::FileFailed {
                            path: log_file.clone(),
                            error: e.to_string(),
                        });
                    }
                    already.insert(img.id.clone());
                    downloaded += 1;
                    emit(Event::Saved {
                        index: downloaded,
                        total: images.len(),
                        width,
                        height,
                        id: img.id.clone(),
                    });
                }
                Err(e) => {
                    let wrong = e.downcast_ref::<WrongSize>();
                    emit(match wrong {
                        Some(&WrongSize {
                            size: (width, height),
                        }) => Event::WrongSize {
                            id: img.id.clone(),
                            width,
                            height,
                        },
                        None => Event::ImageFailed {
                            id: img.id.clone(),
                            error: e.to_string(),
                        },
                    });
                    if let Some(wrong) = wrong {
                        rejected.insert(img.id.clone(), wrong.size);
                        if let Err(e) = save_rejected(&rejected_file, &img.id, wrong.size).await {
                            emit(Event::FileFailed {
                                path: rejected_file.clone(),
                                error: e.to_string(),
                            });
                        }
                    }
                }
            }
            sleep(Duration::from_millis(100)).await;
        }
        total += downloaded;
        emit(Event::FolderDone {
            count: downloaded,
            folder,
        });
    }

    if job.cancel.load(Ordering::Relaxed) {
        emit(Event::Stopped);
    }

    if job.max_bytes > 0 {
        let deleted = library::trim(&job.output_dir, job.max_bytes);
        if deleted > 0 {
            emit(Event::Trimmed(deleted));
        }
    }
    emit(Event::Done {
        total,
        folder: job.output_dir,
    });
    Ok(())
}
