use super::Event;
use super::file::{WrongSize, download_image, folder_name};
use super::history::{load_log, load_rejected, log_path, save_log, save_rejected};
use super::quota::{Quota, set_wait};
use super::retry::{Retry, unless_cancelled};
use super::search::{Search, search};
use crate::config::{SizeFilter, config_dir};
use crate::library;
use crate::limits::{Limits, Usage, Waits};
use crate::sources::{Image, Source, blocks_source};
use anyhow::Result;
use futures_util::stream::{self, StreamExt};
use reqwest::Client;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::fs::create_dir_all;
use tokio::time::{Duration, sleep};

/// Pictures downloaded at the same time.
const PARALLEL_DOWNLOADS: usize = 3;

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
    let mut run = Run::new(client, &job, emit).await?;
    run.all().await;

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
        total: run.total,
        folder: job.output_dir.clone(),
    });
    Ok(())
}

/// `None` stands for the daily pictures, fetched once without search words.
type Task<'a> = Option<&'a str>;

fn tasks<'a>(keys: &[(Source, String)], queries: &'a [String]) -> Vec<Task<'a>> {
    let mut tasks = Vec::new();
    let daily = keys.iter().any(|(source, _)| source.is_daily());
    if daily {
        tasks.push(None);
    }
    if keys.is_empty() || keys.iter().any(|(source, _)| !source.is_daily()) {
        tasks.extend(queries.iter().map(|query| Some(query.as_str())));
    }
    tasks
}

/// What a run keeps from one task to the next.
pub(super) struct Run<'a> {
    client: &'a Client,
    job: &'a Job,
    retry: Retry<'a>,
    quota: Quota,
    /// The sources still usable, with their key.
    keys: Vec<(Source, String)>,
    history: PathBuf,
    already: HashSet<String>,
    rejected_file: PathBuf,
    rejected: HashMap<String, (u32, u32)>,
    /// Sources whose limit has been reported.
    announced: HashSet<Source>,
    total: usize,
}

impl<'a> Run<'a> {
    pub(super) async fn new(
        client: &'a Client,
        job: &'a Job,
        emit: &'a dyn Fn(Event),
    ) -> Result<Self> {
        let history = log_path(&job.output_dir);
        let already = load_log(&history).await?;
        let _ = create_dir_all(config_dir()).await;
        let rejected_file = config_dir().join("rejected.txt");
        let rejected = load_rejected(&rejected_file).await;
        let usage_path = config_dir().join("usage.json");
        Ok(Self {
            client,
            job,
            retry: Retry {
                emit,
                cancel: &job.cancel,
            },
            quota: Quota {
                limits: job.limits.clone(),
                usage: Usage::load(&usage_path),
                path: usage_path,
                waits: job.waits.clone(),
            },
            keys: job.keys.clone(),
            history,
            already,
            rejected_file,
            rejected,
            announced: HashSet::new(),
            total: 0,
        })
    }

    fn emit(&self, event: Event) {
        (self.retry.emit)(event);
    }

    fn cancelled(&self) -> bool {
        self.job.cancel.load(Ordering::Relaxed)
    }

    async fn all(&mut self) {
        let job = self.job;
        let daily = self
            .keys
            .iter()
            .filter(|(source, _)| source.is_daily())
            .map(|(source, _)| source.name())
            .collect::<Vec<_>>()
            .join(", ");
        let tasks = tasks(&self.keys, &job.queries);

        for (index, &task) in tasks.iter().enumerate() {
            if self.cancelled() {
                return;
            }
            if self.keys.is_empty() {
                self.emit(Event::NoSource);
                return;
            }
            let active: Vec<(Source, String)> = self
                .keys
                .iter()
                .filter(|(source, _)| source.is_daily() == task.is_none())
                .cloned()
                .collect();
            if active.is_empty() {
                continue;
            }
            self.emit(Event::Searching {
                index: index + 1,
                total: tasks.len(),
                query: task.map(str::to_string),
                daily: daily.clone(),
            });
            let Some(images) = self.search_all(&active, task).await else {
                return;
            };
            let images = self.unseen(images);
            self.emit(Event::NewImages(images.len()));
            if !images.is_empty() {
                self.save_all(task, &images).await;
            }
        }
    }

    /// What the sources found, or `None` when the run has to end.
    async fn search_all(
        &mut self,
        active: &[(Source, String)],
        task: Task<'_>,
    ) -> Option<Vec<Image>> {
        let mut images = Vec::new();
        let mut waits = Vec::new();
        for (source, key) in active {
            let source = *source;
            let request = search(
                self.client,
                source,
                task.unwrap_or_default(),
                key,
                &self.job.filter,
                &mut self.quota,
                &self.retry,
            );
            match unless_cancelled(&self.job.cancel, request).await? {
                Ok(Search::Limited(wait)) => {
                    waits.push(wait);
                    self.limit_reached(source, wait);
                }
                Ok(Search::Found(found, scanned)) => {
                    self.announced.remove(&source);
                    set_wait(&self.quota.waits, source, None);
                    self.emit(Event::Results {
                        source,
                        valid: found.len(),
                        scanned,
                    });
                    images.extend(found);
                }
                Err(e) => self.source_failed(source, &e),
            }
        }
        if self.cancelled() {
            return None;
        }
        // The daily pictures being limited says nothing about the searches.
        if waits.len() == active.len() && task.is_some() {
            let wait = waits.iter().copied().min().unwrap_or_default();
            self.emit(Event::AllLimited(wait));
            return None;
        }
        Some(images)
    }

    fn limit_reached(&mut self, source: Source, wait: u64) {
        if self.announced.insert(source) {
            let limit = self.quota.limits.get(source.id(), source.default_limit());
            self.emit(Event::LimitReached {
                source,
                limit,
                wait,
            });
        }
    }

    fn source_failed(&mut self, source: Source, error: &anyhow::Error) {
        self.emit(Event::SourceFailed {
            source,
            error: error.to_string(),
        });
        if blocks_source(error) {
            self.emit(Event::SourceDisabled(source));
            self.keys.retain(|(other, _)| *other != source);
        }
    }

    /// Leaves out the pictures already downloaded, of a refused size or found twice.
    fn unseen(&self, mut images: Vec<Image>) -> Vec<Image> {
        let mut seen = HashSet::new();
        images.retain(|img| {
            !self.already.contains(&img.id)
                && self
                    .rejected
                    .get(&img.id)
                    .is_none_or(|&(w, h)| self.job.filter.pick(w, h).is_some())
                && seen.insert(img.id.clone())
        });
        images
    }

    pub(super) async fn save_all(&mut self, task: Option<&str>, images: &[Image]) {
        let folder = self
            .job
            .output_dir
            .join(folder_name(task.unwrap_or("daily")));
        if let Err(e) = create_dir_all(&folder).await {
            self.file_failed(folder, &e);
            return;
        }
        let (client, job, retry) = (self.client, self.job, self.retry);
        let target = folder.as_path();
        // Writing a picture never awaits, so cancelling cannot leave one half saved.
        let mut downloads = stream::iter(images)
            .map(|img| async move {
                let download = download_image(client, img, target, &job.filter, &retry);
                let result = unless_cancelled(&job.cancel, download).await;
                sleep(Duration::from_millis(100)).await;
                (img, result)
            })
            .buffer_unordered(PARALLEL_DOWNLOADS);
        let mut downloaded = 0;
        // Drained even when cancelled, so that every picture written is remembered.
        while let Some((img, result)) = downloads.next().await {
            match result {
                None => {}
                Some(Ok((width, height))) => {
                    self.remember(img).await;
                    downloaded += 1;
                    self.emit(Event::Saved {
                        index: downloaded,
                        total: images.len(),
                        width,
                        height,
                        id: img.id.clone(),
                    });
                }
                Some(Err(e)) => self.refused(img, &e).await,
            }
        }
        drop(downloads);
        self.total += downloaded;
        self.emit(Event::FolderDone {
            count: downloaded,
            folder,
        });
    }

    async fn remember(&mut self, img: &Image) {
        self.ping(img).await;
        if let Err(e) = save_log(&self.history, &img.id).await {
            self.file_failed(self.history.clone(), &e);
        }
        self.already.insert(img.id.clone());
    }

    async fn ping(&mut self, img: &Image) {
        let Some((source, url)) = &img.ping else {
            return;
        };
        let source = *source;
        let Some((_, key)) = self.keys.iter().find(|(other, _)| *other == source) else {
            return;
        };
        let request = source.ping(self.client, url, key);
        // Counted against the quota, but sent even when it is used up.
        let _ = self.quota.acquire(source);
        let ping = self.retry.send(request, source.name(), || false);
        if let Some(Err(e)) = unless_cancelled(&self.job.cancel, ping).await {
            self.emit(Event::PingFailed {
                source,
                error: e.to_string(),
            });
        }
    }

    async fn refused(&mut self, img: &Image, error: &anyhow::Error) {
        let Some(&WrongSize { size }) = error.downcast_ref::<WrongSize>() else {
            self.emit(Event::ImageFailed {
                id: img.id.clone(),
                error: error.to_string(),
            });
            return;
        };
        self.emit(Event::WrongSize {
            id: img.id.clone(),
            width: size.0,
            height: size.1,
        });
        self.rejected.insert(img.id.clone(), size);
        if let Err(e) = save_rejected(&self.rejected_file, &img.id, size).await {
            self.file_failed(self.rejected_file.clone(), &e);
        }
    }

    fn file_failed(&self, path: PathBuf, error: &dyn std::fmt::Display) {
        self.emit(Event::FileFailed {
            path,
            error: error.to_string(),
        });
    }
}
