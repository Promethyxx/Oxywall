use anyhow::Result;
use reqwest::StatusCode;

#[derive(Debug)]
pub struct HttpError {
    pub status: StatusCode,
    pub detail: String,
}

impl std::fmt::Display for HttpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "HTTP {} {}", self.status, self.detail)
    }
}

impl std::error::Error for HttpError {}

pub const MAX_JSON_BYTES: usize = 20_000_000;

/// The body of `resp`, refused when it is larger than `max` bytes.
pub async fn read_body(mut resp: reqwest::Response, max: usize) -> Result<Vec<u8>> {
    let mut body = Vec::new();
    while let Some(chunk) = resp.chunk().await.map_err(reqwest::Error::without_url)? {
        if body.len().saturating_add(chunk.len()) > max {
            anyhow::bail!("response larger than {} MB", max / 1_000_000);
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

pub async fn http_error(resp: reqwest::Response) -> anyhow::Error {
    let status = resp.status();
    let body = read_body(resp, MAX_JSON_BYTES).await.unwrap_or_default();
    let body = String::from_utf8_lossy(&body);
    let detail: String = body.trim().chars().take(200).collect();
    HttpError { status, detail }.into()
}

pub(super) fn api_error(status: u16, detail: impl Into<String>) -> anyhow::Error {
    HttpError {
        status: StatusCode::from_u16(status).unwrap_or(StatusCode::BAD_REQUEST),
        detail: detail.into(),
    }
    .into()
}

pub fn blocks_source(error: &anyhow::Error) -> bool {
    error
        .downcast_ref::<HttpError>()
        .is_some_and(|e| matches!(e.status.as_u16(), 401 | 403 | 429))
}
