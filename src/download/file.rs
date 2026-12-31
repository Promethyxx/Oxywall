use super::Event;
use super::retry::Retry;
use crate::config::{SizeFilter, write_atomic};
use crate::credits;
use crate::picture::inspect;
use crate::sources::{Image, read_body};
use anyhow::Result;
use reqwest::Client;
use std::path::Path;

/// File systems limit names to 255 bytes.
const MAX_FOLDER_BYTES: usize = 200;
const MAX_IMAGE_BYTES: usize = 100_000_000;

#[derive(Debug)]
pub(super) struct WrongSize {
    pub(super) size: (u32, u32),
}

impl std::fmt::Display for WrongSize {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (width, height) = self.size;
        write!(f, "wrong size: {width}x{height}")
    }
}

impl std::error::Error for WrongSize {}

pub(super) fn folder_name(query: &str) -> String {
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

pub(super) async fn download_image(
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
