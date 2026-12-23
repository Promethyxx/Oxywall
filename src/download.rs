use crate::config::{SizeFilter, config_dir};
use crate::lang::{Lang, fill};
use crate::limits::{self, Limits, Usage, Waits, format_wait};
use crate::sources::{Image, Source, blocks_source, http_error};
use anyhow::Result;
use eframe::egui;
use reqwest::{Client, RequestBuilder, Response, StatusCode, header};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use tokio::fs::{OpenOptions, create_dir_all};
use tokio::io::AsyncWriteExt;
use tokio::time::{Duration, sleep};

pub(crate) const MAX_PAGES: u32 = 3;
const MAX_PER_SOURCE: usize = 50;
const MAX_RETRIES: u32 = 2;
const MAX_RETRY_WAIT: u64 = 30;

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
    log: &'a dyn Fn(String),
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
            (self.log)(format!(
                "  ⏳ [{}] {} — {}",
                name,
                reason,
                format_wait(wait)
            ));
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
        let body = resp.bytes().await.map_err(reqwest::Error::without_url)?;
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
    let name = name.trim_matches('.');
    if name.is_empty() {
        "theme".to_string()
    } else {
        name.to_string()
    }
}

fn fit_to_size(bytes: &[u8], width: u32, height: u32, lang: &Lang) -> Result<Vec<u8>> {
    let decoded = image::load_from_memory(bytes)?;
    if decoded.width() < width || decoded.height() < height {
        anyhow::bail!(fill(lang.too_small, &[&decoded.width(), &decoded.height()]));
    }
    if (decoded.width(), decoded.height()) == (width, height)
        && image::guess_format(bytes)? == image::ImageFormat::Jpeg
    {
        return Ok(bytes.to_vec());
    }
    let resized = decoded
        .resize_to_fill(width, height, image::imageops::FilterType::Lanczos3)
        .to_rgb8();
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 95).encode_image(&resized)?;
    Ok(out)
}

async fn download_image(
    client: &Client,
    img: &Image,
    folder: &Path,
    filter: &SizeFilter,
    lang: &Lang,
    retry: &Retry<'_>,
) -> Result<(u32, u32)> {
    let resp = retry.send(client.get(&img.url), &img.id, || true).await?;
    if !resp.status().is_success() {
        anyhow::bail!("HTTP {}", resp.status());
    }
    let bytes = resp.bytes().await.map_err(reqwest::Error::without_url)?;
    let (width, height) = if img.width == 0 {
        let (w, h) = image::ImageReader::new(std::io::Cursor::new(&bytes))
            .with_guessed_format()?
            .into_dimensions()?;
        filter
            .pick(w, h)
            .ok_or_else(|| anyhow::anyhow!(fill(lang.too_small, &[&w, &h])))?
    } else {
        (img.width, img.height)
    };
    let path = folder.join(format!("{}_{}x{}.jpg", img.id, width, height));
    if img.resize_locally {
        let fitted = fit_to_size(&bytes, width, height, lang)?;
        tokio::fs::write(path, fitted).await?;
    } else {
        tokio::fs::write(path, &bytes).await?;
    }
    Ok((width, height))
}

pub(crate) struct Job {
    pub(crate) queries: Vec<String>,
    pub(crate) keys: Vec<(Source, String)>,
    pub(crate) filter: SizeFilter,
    pub(crate) output_dir: PathBuf,
    pub(crate) cancel: Arc<AtomicBool>,
    pub(crate) lang: &'static Lang,
    pub(crate) limits: Limits,
    pub(crate) waits: Waits,
}

async fn download_job(client: &Client, job: Job, log: &dyn Fn(String)) -> Result<()> {
    let lang = job.lang;
    create_dir_all(&job.output_dir).await?;
    let log_file = log_path(&job.output_dir);
    let mut already = load_log(&log_file).await?;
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
        log,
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
            log(lang.stopped.to_string());
            break;
        }
        if keys.is_empty() {
            log(lang.no_source.to_string());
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
        let label = task.map_or(daily_label.as_str(), |q| lang.theme_name(q));
        log(fill(lang.searching, &[&(index + 1), &tasks.len(), &label]));

        let mut images = Vec::new();
        let mut blocked = Vec::new();
        let mut waits = Vec::new();
        for (source, key) in active.iter().copied() {
            let result = search(client, *source, query, key, &job.filter, &mut quota, &retry).await;
            match result {
                Ok(Search::Limited(wait)) => {
                    waits.push(wait);
                    if announced.insert(source.name()) {
                        let unit = if source.window() == 60 {
                            lang.per_minute
                        } else {
                            lang.per_hour
                        };
                        let limit = format!(
                            "{}{}",
                            quota.limits.get(source.id(), source.default_limit()),
                            unit
                        );
                        log(fill(
                            lang.limit_reached,
                            &[&source.name(), &limit, &format_wait(wait)],
                        ));
                    }
                }
                Ok(Search::Found(found, scanned)) => {
                    announced.remove(source.name());
                    set_wait(&quota.waits, *source, None);
                    log(fill(
                        lang.results,
                        &[&source.name(), &found.len(), &scanned],
                    ));
                    images.extend(found);
                }
                Err(e) => {
                    log(format!("  ❌ [{}] {}", source.name(), e));
                    if blocks_source(&e) {
                        log(fill(lang.disabled, &[&source.name()]));
                        blocked.push(*source);
                    }
                }
            }
        }
        if waits.len() == active.len() && task.is_some() {
            let wait = waits.iter().copied().min().unwrap_or_default();
            log(fill(lang.all_limited, &[&format_wait(wait)]));
            break;
        }
        keys.retain(|(source, _)| !blocked.contains(source));

        let mut seen = HashSet::new();
        images.retain(|img| !already.contains(&img.id) && seen.insert(img.id.clone()));
        log(fill(lang.new_images, &[&images.len()]));
        if images.is_empty() {
            continue;
        }

        let folder = job
            .output_dir
            .join(folder_name(task.map_or("daily", String::as_str)));
        create_dir_all(&folder).await?;
        let mut downloaded = 0;
        for img in &images {
            if job.cancel.load(Ordering::Relaxed) {
                break;
            }
            match download_image(client, img, &folder, &job.filter, lang, &retry).await {
                Ok((width, height)) => {
                    let size = format!("{}x{}", width, height);
                    save_log(&log_file, &img.id).await?;
                    already.insert(img.id.clone());
                    downloaded += 1;
                    log(format!(
                        "  ✅ [{}/{}] {} — {}",
                        downloaded,
                        images.len(),
                        size,
                        img.id
                    ));
                }
                Err(e) => log(format!("  ⚠️ {} — {}", img.id, e)),
            }
            sleep(Duration::from_millis(100)).await;
        }
        total += downloaded;
        log(fill(lang.folder_done, &[&downloaded, &folder.display()]));
    }

    log(fill(lang.done, &[&total, &job.output_dir.display()]));
    Ok(())
}

fn http_client() -> Result<Client> {
    let builder = Client::builder()
        .timeout(Duration::from_secs(60))
        .user_agent(format!(
            "Oxywall/{} (+https://github.com/Promethyxx/Oxywall)",
            crate::APP_VERSION
        ));
    #[cfg(target_os = "android")]
    let builder = builder.tls_backend_preconfigured(crate::android::tls_config()?);
    Ok(builder.build()?)
}

pub(crate) fn run_download(log_tx: mpsc::Sender<String>, job: Job, ctx: egui::Context) {
    let log = move |msg: String| {
        let _ = log_tx.send(msg);
        ctx.request_repaint();
    };
    let result = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(anyhow::Error::from)
        .and_then(|rt| {
            rt.block_on(async {
                let client = http_client()?;
                download_job(&client, job, &log).await
            })
        });
    if let Err(e) = result {
        log(format!("❌ {}", e));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Language;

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

    #[test]
    fn fit_to_size_rejects_images_that_are_too_small() -> Result<()> {
        let bytes = encode(100, 100, image::ImageFormat::Jpeg)?;
        let lang = Language::En.text();
        assert!(fit_to_size(&bytes, 200, 100, lang).is_err());
        assert!(fit_to_size(&bytes, 100, 200, lang).is_err());
        Ok(())
    }

    #[test]
    fn fit_to_size_keeps_exact_jpegs_untouched() -> Result<()> {
        let bytes = encode(64, 36, image::ImageFormat::Jpeg)?;
        let fitted = fit_to_size(&bytes, 64, 36, Language::En.text())?;
        assert_eq!(fitted, bytes);
        Ok(())
    }

    #[test]
    fn fit_to_size_crops_to_the_exact_size() -> Result<()> {
        let bytes = encode(128, 128, image::ImageFormat::Jpeg)?;
        let fitted = fit_to_size(&bytes, 64, 36, Language::En.text())?;
        let decoded = image::load_from_memory(&fitted)?;
        assert_eq!((decoded.width(), decoded.height()), (64, 36));
        assert_eq!(image::guess_format(&fitted)?, image::ImageFormat::Jpeg);
        Ok(())
    }

    #[test]
    fn fit_to_size_reencodes_png_as_jpeg_even_at_the_right_size() -> Result<()> {
        let bytes = encode(64, 36, image::ImageFormat::Png)?;
        let fitted = fit_to_size(&bytes, 64, 36, Language::En.text())?;
        assert_eq!(image::guess_format(&fitted)?, image::ImageFormat::Jpeg);
        Ok(())
    }

    #[test]
    fn fit_to_size_rejects_garbage() {
        assert!(fit_to_size(b"not an image", 10, 10, Language::En.text()).is_err());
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

    fn picture(url: String, resize_locally: bool) -> Image {
        Image {
            id: "test_1".to_string(),
            url,
            width: 64,
            height: 36,
            resize_locally,
        }
    }

    #[tokio::test]
    async fn an_image_is_saved_as_received_or_resized() -> Result<()> {
        let dir = temp_dir("download_image");
        let bytes = encode(128, 128, image::ImageFormat::Png)?;
        let url = serve("200 OK", bytes.clone())?;
        let client = http_client()?;
        let lang = Language::En.text();

        let cancel = AtomicBool::new(false);
        let retry = Retry {
            log: &|_| {},
            cancel: &cancel,
        };

        let filter = SizeFilter {
            targets: vec![(64, 36)],
            exact_only: false,
        };
        let saved = dir.join("test_1_64x36.jpg");
        download_image(
            &client,
            &picture(url.clone(), false),
            &dir,
            &filter,
            lang,
            &retry,
        )
        .await?;
        let raw = saved.clone();
        assert_eq!(std::fs::read(&raw)?, bytes);

        let unknown = Image {
            width: 0,
            height: 0,
            ..picture(url, true)
        };
        let chosen = download_image(&client, &unknown, &dir, &filter, lang, &retry).await?;
        assert_eq!(chosen, (64, 36));
        let fitted = saved;
        let size = image::load_from_memory(&std::fs::read(&fitted)?)?;
        assert_eq!((size.width(), size.height()), (64, 36));

        let gone = serve("404 Not Found", Vec::new())?;
        std::fs::remove_file(&fitted)?;
        assert!(
            download_image(&client, &picture(gone, false), &dir, &filter, lang, &retry)
                .await
                .is_err()
        );
        assert!(!fitted.exists());
        std::fs::remove_dir_all(dir).ok();
        Ok(())
    }

    async fn retried(status: &'static str) -> Result<(u16, usize, u32)> {
        let url = serve(status, Vec::new())?;
        let lines = std::sync::Mutex::new(Vec::new());
        let log = |line: String| {
            if let Ok(mut lines) = lines.lock() {
                lines.push(line);
            }
        };
        let cancel = AtomicBool::new(false);
        let retry = Retry {
            log: &log,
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

    async fn messages(queries: &[&str], cancel: bool) -> Result<Vec<String>> {
        let dir = temp_dir(if cancel { "job_cancel" } else { "job_empty" });
        let job = Job {
            queries: queries.iter().map(|q| q.to_string()).collect(),
            keys: Vec::new(),
            filter: SizeFilter {
                targets: vec![(64, 36)],
                exact_only: false,
            },
            output_dir: dir.clone(),
            cancel: Arc::new(AtomicBool::new(cancel)),
            lang: Language::En.text(),
            limits: Limits::default(),
            waits: Waits::default(),
        };
        let lines = std::sync::Mutex::new(Vec::new());
        download_job(&http_client()?, job, &|line| {
            if let Ok(mut lines) = lines.lock() {
                lines.push(line);
            }
        })
        .await?;
        std::fs::remove_dir_all(dir).ok();
        Ok(lines.into_inner().unwrap_or_default())
    }

    #[tokio::test]
    async fn a_job_stops_without_sources_or_when_cancelled() -> Result<()> {
        let lang = Language::En.text();
        let lines = messages(&["nature"], false).await?;
        assert!(lines.iter().any(|l| l == lang.no_source));
        let lines = messages(&["nature"], true).await?;
        assert!(lines.iter().any(|l| l == lang.stopped));
        Ok(())
    }
}
