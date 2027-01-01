use super::Event;
use anyhow::Result;
use reqwest::{RequestBuilder, Response, StatusCode, header};
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::time::{Duration, sleep};

const MAX_RETRIES: u32 = 2;
const MAX_RETRY_WAIT: u64 = 30;

pub(super) fn retry_after(resp: &Response) -> Option<u64> {
    let value = resp.headers().get(header::RETRY_AFTER)?;
    value.to_str().ok()?.trim().parse().ok()
}

fn is_transient(status: StatusCode) -> bool {
    matches!(status.as_u16(), 429 | 500 | 502 | 503 | 504)
}

const CANCEL_POLL: Duration = Duration::from_millis(50);

/// The output of `future`, or `None` once cancelled, which drops it where it waits.
pub(super) async fn unless_cancelled<T>(
    cancel: &AtomicBool,
    future: impl Future<Output = T>,
) -> Option<T> {
    let cancelled = async {
        while !cancel.load(Ordering::Relaxed) {
            sleep(CANCEL_POLL).await;
        }
    };
    tokio::select! {
        biased;
        () = cancelled => None,
        output = future => Some(output),
    }
}

#[derive(Clone, Copy)]
pub(super) struct Retry<'a> {
    pub(super) emit: &'a dyn Fn(Event),
    pub(super) cancel: &'a AtomicBool,
}

impl Retry<'_> {
    /// Sends the request again after a transient failure, as long as `allowed` agrees.
    pub(super) async fn send(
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
