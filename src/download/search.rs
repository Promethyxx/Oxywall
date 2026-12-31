use super::quota::{Quota, set_wait};
use super::retry::{Retry, retry_after};
use crate::config::SizeFilter;
use crate::sources::{Image, MAX_JSON_BYTES, Source, http_error, read_body};
use anyhow::Result;
use reqwest::{Client, StatusCode};
use tokio::time::{Duration, sleep};

pub(crate) const MAX_PAGES: u32 = 3;
const MAX_PER_SOURCE: usize = 50;

pub(super) enum Search {
    Found(Vec<Image>, usize),
    Limited(u64),
}

pub(super) async fn search(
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
