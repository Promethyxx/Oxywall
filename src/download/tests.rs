use super::file::{download_image, folder_name};
use super::history::{load_log, load_rejected, log_path, save_log, save_rejected};
use super::retry::{Retry, unless_cancelled};
use super::*;
use crate::config::SizeFilter;
use crate::limits::{Limits, Waits};
use crate::sources::{Image, read_body};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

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
    assert!(name.len() <= 200 && name.chars().all(|c| c == '山'));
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
        max_bytes: 0,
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
async fn cancelling_interrupts_the_wait_before_a_retry() -> Result<()> {
    let url = serve("503 Service Unavailable\r\nRetry-After: 20", Vec::new())?;
    let cancel = AtomicBool::new(false);
    let emit = |_| cancel.store(true, std::sync::atomic::Ordering::Relaxed);
    let retry = Retry {
        emit: &emit,
        cancel: &cancel,
    };
    let started = std::time::Instant::now();
    let request = retry.send(http_client()?.get(url), "test", || true);
    assert!(unless_cancelled(&cancel, request).await.is_none());
    assert!(started.elapsed().as_secs() < 5);
    Ok(())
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
