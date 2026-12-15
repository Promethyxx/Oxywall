use crate::config::{SizeFilter, config_dir};
use crate::lang::{Lang, fill};
use crate::limits::{self, Limits, Usage, format_wait};
use crate::sources::{Image, Source, blocks_source, http_error};
use anyhow::Result;
use eframe::egui;
use reqwest::Client;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use tokio::fs::{OpenOptions, create_dir_all};
use tokio::io::AsyncWriteExt;
use tokio::time::{Duration, sleep};

pub(crate) const MAX_PAGES: u32 = 3;
const MAX_PER_SOURCE: usize = 50;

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
) -> Result<Search> {
    let mut found = Vec::new();
    let mut scanned = 0;

    for page in 1..=MAX_PAGES {
        if let Err(wait) = quota.acquire(source) {
            if page == 1 {
                return Ok(Search::Limited(wait));
            }
            break;
        }
        let resp = source
            .request(client, query, page, key, filter)?
            .send()
            .await
            .map_err(reqwest::Error::without_url)?;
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

async fn download_image(client: &Client, img: &Image, path: &Path, lang: &Lang) -> Result<()> {
    let resp = client
        .get(&img.url)
        .send()
        .await
        .map_err(reqwest::Error::without_url)?;
    if !resp.status().is_success() {
        anyhow::bail!("HTTP {}", resp.status());
    }
    let bytes = resp.bytes().await.map_err(reqwest::Error::without_url)?;
    if img.resize_locally {
        let fitted = fit_to_size(&bytes, img.width, img.height, lang)?;
        tokio::fs::write(path, fitted).await?;
    } else {
        tokio::fs::write(path, &bytes).await?;
    }
    Ok(())
}

pub(crate) struct Job {
    pub(crate) queries: Vec<String>,
    pub(crate) keys: Vec<(Source, String)>,
    pub(crate) filter: SizeFilter,
    pub(crate) output_dir: PathBuf,
    pub(crate) cancel: Arc<AtomicBool>,
    pub(crate) lang: &'static Lang,
    pub(crate) limits: Limits,
}

async fn download_job(client: &Client, job: Job, log: &dyn Fn(String)) -> Result<()> {
    let lang = job.lang;
    create_dir_all(&job.output_dir).await?;
    let log_file = job.output_dir.join("downloaded.txt");
    let mut already = load_log(&log_file).await?;
    let mut keys = job.keys;
    let mut total = 0usize;
    let usage_path = config_dir().join("usage.json");
    let mut quota = Quota {
        limits: job.limits,
        usage: Usage::load(&usage_path),
        path: usage_path,
    };
    let mut announced = HashSet::new();

    for (index, query) in job.queries.iter().enumerate() {
        if job.cancel.load(Ordering::Relaxed) {
            log(lang.stopped.to_string());
            break;
        }
        if keys.is_empty() {
            log(lang.no_source.to_string());
            break;
        }
        log(fill(
            lang.searching,
            &[&(index + 1), &job.queries.len(), &lang.theme_name(query)],
        ));

        let mut images = Vec::new();
        let mut blocked = Vec::new();
        let mut waits = Vec::new();
        for (source, key) in &keys {
            match search(client, *source, query, key, &job.filter, &mut quota).await {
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
        if waits.len() == keys.len() {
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

        let folder = job.output_dir.join(folder_name(query));
        create_dir_all(&folder).await?;
        let mut downloaded = 0;
        for img in &images {
            if job.cancel.load(Ordering::Relaxed) {
                break;
            }
            let size = format!("{}x{}", img.width, img.height);
            let path = folder.join(format!("{}_{}.jpg", img.id, size));
            match download_image(client, img, &path, lang).await {
                Ok(()) => {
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
