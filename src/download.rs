mod event;

pub(crate) use event::Event;

use crate::config::{SizeFilter, config_dir, write_atomic};
use crate::credits;
use crate::limits::{self, Limits, Usage, Waits};
use crate::picture::inspect;
use crate::sources::{Image, MAX_JSON_BYTES, Source, blocks_source, http_error, read_body};
use anyhow::Result;
use reqwest::{Client, RequestBuilder, Response, StatusCode, header};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::fs::{OpenOptions, create_dir_all};
use tokio::io::AsyncWriteExt;
use tokio::time::{Duration, sleep};

pub(crate) const MAX_PAGES: u32 = 3;
const MAX_PER_SOURCE: usize = 50;
const MAX_RETRIES: u32 = 2;
const MAX_RETRY_WAIT: u64 = 30;
/// File systems limit names to 255 bytes.
const MAX_FOLDER_BYTES: usize = 200;
const MAX_IMAGE_BYTES: usize = 100_000_000;

#[cfg(not(target_os = "android"))]
fn log_path(output_dir: &Path) -> PathBuf {
    output_dir.join("downloaded.txt")
}

#[cfg(target_os = "android")]
fn log_path(output_dir: &Path) -> PathBuf {
    let dir = config_dir();
    let path = dir.join("downloaded.txt");
    let _ = std::fs::create_dir_all(&dir);
    if !path.exists() {
        let _ = std::fs::copy(output_dir.join("downloaded.txt"), &path);
    }
    path
}

async fn load_log(log_file: &Path) -> Result<HashSet<String>> {
    if !log_file.exists() {
        return Ok(HashSet::new());
    }
    let content = tokio::fs::read_to_string(log_file).await?;
    let ids: HashSet<String> = content
        .lines()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    Ok(ids)
}

async fn save_log(log_file: &Path, id: &str) -> Result<()> {
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_file)
        .await?;
    file.write_all(format!("{}\n", id).as_bytes()).await?;
    Ok(())
}

/// Images found to have another size than announced, with their real one.
async fn load_rejected(path: &Path) -> HashMap<String, (u32, u32)> {
    let content = tokio::fs::read_to_string(path).await.unwrap_or_default();
    content
        .lines()
        .filter_map(|line| {
            let mut parts = line.rsplitn(3, '\t');
            let height = parts.next()?.parse().ok()?;
            let width = parts.next()?.parse().ok()?;
            Some((parts.next()?.to_string(), (width, height)))
        })
        .collect()
}

async fn save_rejected(path: &Path, id: &str, (width, height): (u32, u32)) -> Result<()> {
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .await?;
    file.write_all(format!("{id}\t{width}\t{height}\n").as_bytes())
        .await?;
    file.flush().await?;
    Ok(())
}

#[derive(Debug)]
struct WrongSize {
    size: (u32, u32),
}

impl std::fmt::Display for WrongSize {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (width, height) = self.size;
        write!(f, "wrong size: {width}x{height}")
    }
}

impl std::error::Error for WrongSize {}

struct Quota {
    limits: Limits,
    usage: Usage,
    path: PathBuf,
    waits: Waits,
}

impl Quota {
    fn acquire(&mut self, source: Source) -> Result<(), u64> {
        let limit = self.limits.get(source.id(), source.default_limit());
        self.usage
            .acquire(source.name(), limit, source.window(), limits::now())?;
        let _ = self.usage.save(&self.path);
        Ok(())
    }
}

fn retry_after(resp: &Response) -> Option<u64> {
    let value = resp.headers().get(header::RETRY_AFTER)?;
    value.to_str().ok()?.trim().parse().ok()
}

fn is_transient(status: StatusCode) -> bool {
    matches!(status.as_u16(), 429 | 500 | 502 | 503 | 504)
}

struct Retry<'a> {
    emit: &'a dyn Fn(Event),
    cancel: &'a AtomicBool,
}

impl Retry<'_> {
    /// Sends the request again after a transient failure, as long as `allowed` agrees.
    async fn send(
        &self,
        request: RequestBuilder,
        name: &str,
        mut allowed: impl FnMut() -> bool,
    ) -> Result<Response> {
        let mut attempt = 0;
        loop {
            let next = request.try_clone();
            let Some(current) = next else {
                return Ok(request.send().await.map_err(reqwest::Error::without_url)?);
            };
            let result = current.send().await;
            let backoff = 2u64 << attempt;
            let (wait, reason) = match &result {
                Ok(resp) if is_transient(resp.status()) => (
                    retry_after(resp).unwrap_or(backoff),
                    format!("HTTP {}", resp.status().as_u16()),
                ),
                Err(e) if e.is_timeout() || e.is_connect() => (backoff, "network".to_string()),
                _ => return Ok(result.map_err(reqwest::Error::without_url)?),
            };
            if attempt >= MAX_RETRIES
                || wait > MAX_RETRY_WAIT
                || self.cancel.load(Ordering::Relaxed)
                || !allowed()
            {
                return Ok(result.map_err(reqwest::Error::without_url)?);
            }
            (self.emit)(Event::Retrying {
                name: name.to_string(),
                reason,
                wait,
            });
            sleep(Duration::from_secs(wait)).await;
            attempt += 1;
        }
    }
}

fn set_wait(waits: &Waits, source: Source, wait: Option<u64>) {
    if let Ok(mut waits) = waits.lock() {
        match wait {
            Some(wait) => waits.insert(source.name(), limits::now() + wait),
            None => waits.remove(source.name()),
        };
    }
}

enum Search {
    Found(Vec<Image>, usize),
    Limited(u64),
}

async fn search(
    client: &Client,
    source: Source,
    query: &str,
    key: &str,
    filter: &SizeFilter,
    quota: &mut Quota,
    retry: &Retry<'_>,
) -> Result<Search> {
    let mut found = Vec::new();
    let mut scanned = 0;

    for page in 1..=MAX_PAGES {
        if let Err(wait) = quota.acquire(source) {
            set_wait(&quota.waits, source, Some(wait));
            if page == 1 {
                return Ok(Search::Limited(wait));
            }
            break;
        }
        let request = source.request(client, query, page, key, filter)?;
        let resp = retry
            .send(request, source.name(), || quota.acquire(source).is_ok())
            .await?;
        if resp.status() == StatusCode::TOO_MANY_REQUESTS {
            set_wait(&quota.waits, source, retry_after(&resp));
        }
        if !resp.status().is_success() {
            if scanned == 0 {
                return Err(http_error(resp).await);
            }
            break;
        }
        let body = read_body(resp, MAX_JSON_BYTES).await?;
        let (images, count, more) = source.parse(&body, filter, page)?;
        scanned += count;
        found.extend(images);
        if !more || found.len() >= MAX_PER_SOURCE {
            break;
        }
        sleep(Duration::from_millis(200)).await;
    }

    found.truncate(MAX_PER_SOURCE);
    Ok(Search::Found(found, scanned))
}

fn folder_name(query: &str) -> String {
    let name: String = query
        .chars()
        .map(|c| {
            if c.is_control() || " <>:\"/\\|?*".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let mut end = name.len().min(MAX_FOLDER_BYTES);
    while !name.is_char_boundary(end) {
        end -= 1;
    }
    let name = name.get(..end).unwrap_or_default().trim_matches('.');
    if name.is_empty() {
        "theme".to_string()
    } else {
        name.to_string()
    }
}

async fn download_image(
    client: &Client,
    img: &Image,
    folder: &Path,
    filter: &SizeFilter,
    retry: &Retry<'_>,
) -> Result<(u32, u32)> {
    let resp = retry.send(client.get(&img.url), &img.id, || true).await?;
    if !resp.status().is_success() {
        anyhow::bail!("HTTP {}", resp.status());
    }
    let bytes = read_body(resp, MAX_IMAGE_BYTES).await?;
    let (extension, (w, h)) = inspect(&bytes, (img.width, img.height))?;
    let (width, height) = filter.pick(w, h).ok_or(WrongSize { size: (w, h) })?;
    let path = folder.join(format!("{}_{}x{}.{}", img.id, width, height, extension));
    write_atomic(&path, &bytes)?;
    let file_name = path.file_name().unwrap_or_default().to_string_lossy();
    if let Err(e) = credits::record(folder, &file_name, &img.credit) {
        (retry.emit)(Event::CreditsFailed(e.to_string()));
    }
    Ok((width, height))
}

pub(crate) struct Job {
    pub(crate) queries: Vec<String>,
    pub(crate) keys: Vec<(Source, String)>,
    pub(crate) filter: SizeFilter,
    pub(crate) output_dir: PathBuf,
    pub(crate) cancel: Arc<AtomicBool>,
    pub(crate) limits: Limits,
    pub(crate) waits: Waits,
}

async fn download_job(client: &Client, job: Job, emit: &dyn Fn(Event)) -> Result<()> {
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
            emit(Event::Stopped);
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
            let result = search(client, *source, query, key, &job.filter, &mut quota, &retry).await;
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
            match download_image(client, img, &folder, &job.filter, &retry).await {
                Ok((width, height)) => {
                    let unsplash = keys.iter().find(|(source, _)| *source == Source::Unsplash);
                    if let Some(((_, key), url)) = unsplash.zip(img.ping.as_deref()) {
                        // Counted against the quota, but sent even when it is used up.
                        let _ = quota.acquire(Source::Unsplash);
                        let request = client
                            .get(url)
                            .header(header::AUTHORIZATION, format!("Client-ID {key}"));
                        if let Err(e) = retry.send(request, "Unsplash", || false).await {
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

    emit(Event::Done {
        total,
        folder: job.output_dir,
    });
    Ok(())
}

fn http_client() -> Result<Client> {
    let builder = Client::builder()
        .timeout(Duration::from_secs(60))
        // The tests serve their pictures over plain HTTP.
        .https_only(!cfg!(test))
        .user_agent(format!(
            "Oxywall/{} (+https://github.com/Promethyxx/Oxywall)",
            crate::APP_VERSION
        ));
    #[cfg(target_os = "android")]
    let builder = builder.tls_backend_preconfigured(crate::android::tls_config()?);
    Ok(builder.build()?)
}

pub(crate) fn run_download(job: Job, emit: impl Fn(Event)) {
    let result = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(anyhow::Error::from)
        .and_then(|rt| {
            rt.block_on(async {
                let client = http_client()?;
                download_job(&client, job, &emit).await
            })
        });
    if let Err(e) = result {
        emit(Event::Failed(e.to_string()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("oxywall_{}_{}", name, std::process::id()));
        std::fs::create_dir_all(&dir).ok();
        dir
    }

    fn encode(width: u32, height: u32, format: image::ImageFormat) -> anyhow::Result<Vec<u8>> {
        let img = image::DynamicImage::new_rgb8(width, height);
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, format)?;
        Ok(out.into_inner())
    }

    #[test]
    fn folder_name_keeps_plain_queries() {
        assert_eq!(folder_name("nature_landscape"), "nature_landscape");
        assert_eq!(folder_name("café 山"), "café_山");
    }

    #[test]
    fn folder_name_replaces_forbidden_characters() {
        assert_eq!(folder_name("a b"), "a_b");
        assert_eq!(folder_name("a/b\\c"), "a_b_c");
        assert_eq!(folder_name("a<b>c:d\"e|f?g*h"), "a_b_c_d_e_f_g_h");
        assert_eq!(folder_name("a\tb\nc"), "a_b_c");
    }

    #[test]
    fn folder_name_trims_dots_and_never_returns_empty() {
        assert_eq!(folder_name("..hidden.."), "hidden");
        assert_eq!(folder_name(".."), "theme");
        assert_eq!(folder_name(""), "theme");
    }

    #[test]
    fn folder_name_fits_the_file_system() {
        let name = folder_name(&"山".repeat(100));
        assert!(name.len() <= MAX_FOLDER_BYTES && name.chars().all(|c| c == '山'));
    }

    #[test]
    fn folder_name_cannot_escape_the_output_dir() {
        assert!(!folder_name("../../etc").contains('/'));
        assert!(!folder_name("..\\..\\x").contains('\\'));
    }

    #[cfg(not(target_os = "android"))]
    #[test]
    fn log_lives_in_the_output_dir_on_desktop() {
        let dir = Path::new("wallpapers");
        assert_eq!(log_path(dir), dir.join("downloaded.txt"));
    }

    #[tokio::test]
    async fn log_round_trips_ids() -> Result<()> {
        let dir = temp_dir("log");
        let file = dir.join("downloaded.txt");
        assert!(load_log(&file).await?.is_empty());
        save_log(&file, "a1").await?;
        save_log(&file, "b2").await?;
        save_log(&file, "a1").await?;
        let ids = load_log(&file).await?;
        assert_eq!(ids.len(), 2);
        assert!(ids.contains("a1") && ids.contains("b2"));
        std::fs::remove_dir_all(dir).ok();
        Ok(())
    }

    #[tokio::test]
    async fn log_ignores_blank_lines_and_padding() -> Result<()> {
        let dir = temp_dir("log_blank");
        let file = dir.join("downloaded.txt");
        tokio::fs::write(&file, "  a1  \n\n   \nb2\n").await?;
        let ids = load_log(&file).await?;
        assert_eq!(ids.len(), 2);
        assert!(ids.contains("a1") && ids.contains("b2"));
        std::fs::remove_dir_all(dir).ok();
        Ok(())
    }

    #[tokio::test]
    async fn rejected_images_keep_their_real_size() -> Result<()> {
        let dir = temp_dir("rejected");
        let file = dir.join("rejected.txt");
        assert!(load_rejected(&file).await.is_empty());
        save_rejected(&file, "nasa_a b", (10, 20)).await?;
        assert_eq!(load_rejected(&file).await.get("nasa_a b"), Some(&(10, 20)));
        std::fs::remove_dir_all(dir).ok();
        Ok(())
    }

    fn serve(status: &'static str, body: Vec<u8>) -> std::io::Result<String> {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
        let url = format!("http://{}/image", listener.local_addr()?);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { break };
                let mut request = [0; 4096];
                let _ = stream.read(&mut request);
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(&body);
            }
        });
        Ok(url)
    }

    fn picture(url: String) -> Image {
        Image {
            id: "test_1".to_string(),
            url,
            width: 64,
            height: 36,
            credit: Default::default(),
            ping: None,
        }
    }

    #[tokio::test]
    async fn an_image_is_saved_as_received_when_its_size_is_selected() -> Result<()> {
        let dir = temp_dir("download_image");
        let bytes = encode(64, 36, image::ImageFormat::Png)?;
        let url = serve("200 OK", bytes.clone())?;
        let client = http_client()?;
        let cancel = AtomicBool::new(false);
        let retry = Retry {
            emit: &|_| {},
            cancel: &cancel,
        };

        let filter = SizeFilter {
            targets: vec![(64, 36)],
        };
        let saved = dir.join("test_1_64x36.png");
        download_image(&client, &picture(url.clone()), &dir, &filter, &retry).await?;
        assert_eq!(std::fs::read(&saved)?, bytes);
        std::fs::remove_file(&saved)?;
        assert!(dir.join("credits.json").exists());

        let other = SizeFilter {
            targets: vec![(32, 18)],
        };
        assert!(
            download_image(&client, &picture(url), &dir, &other, &retry)
                .await
                .is_err()
        );

        let gone = serve("404 Not Found", Vec::new())?;
        assert!(
            download_image(&client, &picture(gone), &dir, &filter, &retry)
                .await
                .is_err()
        );
        assert!(!saved.exists());
        std::fs::remove_dir_all(dir).ok();
        Ok(())
    }

    async fn retried(status: &'static str) -> Result<(u16, usize, u32)> {
        let url = serve(status, Vec::new())?;
        let lines = std::sync::Mutex::new(Vec::new());
        let emit = |event: Event| {
            if let Ok(mut lines) = lines.lock() {
                lines.push(event);
            }
        };
        let cancel = AtomicBool::new(false);
        let retry = Retry {
            emit: &emit,
            cancel: &cancel,
        };
        let mut asked = 0;
        let resp = retry
            .send(http_client()?.get(url), "test", || {
                asked += 1;
                true
            })
            .await?;
        let logged = lines.lock().map(|l| l.len()).unwrap_or_default();
        Ok((resp.status().as_u16(), logged, asked))
    }

    #[tokio::test]
    async fn transient_errors_are_retried_a_limited_number_of_times() -> Result<()> {
        assert_eq!(
            retried("429 Too Many Requests\r\nRetry-After: 0").await?,
            (429, 2, 2)
        );
        assert_eq!(
            retried("429 Too Many Requests\r\nRetry-After: 3600").await?,
            (429, 0, 0)
        );
        assert_eq!(retried("404 Not Found").await?, (404, 0, 0));
        Ok(())
    }

    async fn events(queries: &[&str], cancel: bool) -> Result<Vec<Event>> {
        let dir = temp_dir(if cancel { "job_cancel" } else { "job_empty" });
        let job = Job {
            queries: queries.iter().map(|q| q.to_string()).collect(),
            keys: Vec::new(),
            filter: SizeFilter {
                targets: vec![(64, 36)],
            },
            output_dir: dir.clone(),
            cancel: Arc::new(AtomicBool::new(cancel)),
            limits: Limits::default(),
            waits: Waits::default(),
        };
        let lines = std::sync::Mutex::new(Vec::new());
        download_job(&http_client()?, job, &|event| {
            if let Ok(mut lines) = lines.lock() {
                lines.push(event);
            }
        })
        .await?;
        std::fs::remove_dir_all(dir).ok();
        Ok(lines.into_inner().unwrap_or_default())
    }

    #[tokio::test]
    async fn an_oversized_body_is_refused() -> Result<()> {
        let url = serve("200 OK", vec![0; 32])?;
        let response = http_client()?.get(url).send().await?;
        assert!(read_body(response, 16).await.is_err());
        Ok(())
    }

    #[tokio::test]
    async fn a_job_stops_without_sources_or_when_cancelled() -> Result<()> {
        let lines = events(&["nature"], false).await?;
        assert!(lines.contains(&Event::NoSource));
        let lines = events(&["nature"], true).await?;
        assert!(lines.contains(&Event::Stopped));
        Ok(())
    }
}
