mod event;
mod file;
mod history;
mod job;
mod quota;
mod retry;
mod search;
#[cfg(test)]
mod tests;

pub(crate) use event::Event;
pub(crate) use job::Job;
pub(crate) use search::MAX_PAGES;

use anyhow::Result;
use job::download_job;
use reqwest::Client;
use tokio::time::Duration;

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
    let builder = builder.tls_backend_preconfigured(crate::platform::android::tls_config()?);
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
