//! The network fetch through the engine's transport.

use std::time::Duration;

use ehviewer_engine::Engine;
use ehviewer_net::exchange::{Method, Plan};

use crate::error::Error;

/// A response read to its end.
#[derive(Debug)]
pub(crate) struct Fetched {
    pub(crate) status: u16,
    pub(crate) body: Vec<u8>,
}

/// Fetches `url` with the site's cookies and the client's headers, following
/// redirects.
///
/// The whole exchange runs within `timeout`; a body over `limit` bytes is an
/// error. The status is the caller's to judge.
pub(crate) async fn get(
    engine: &Engine,
    url: &str,
    timeout: Option<Duration>,
    limit: usize,
) -> Result<Fetched, Error> {
    let plan = Plan {
        method: Method::Get,
        url: url.to_owned(),
        referer: None,
        origin: None,
        form: Vec::new(),
        follow_redirects: true,
        attempts: 1,
        accept: None,
    };
    let exchange = async {
        let mut download = engine.transport().stream(&plan, None).await?;
        let mut body = Vec::new();
        let _ = body.try_reserve_exact(reserved(download.content_length(), limit));
        while let Some(chunk) = download.chunk().await? {
            if body.len() + chunk.len() > limit {
                return Err(Error::TooLarge { limit });
            }
            body.extend_from_slice(&chunk);
        }
        Ok(Fetched {
            status: download.status,
            body,
        })
    };
    match timeout {
        Some(timeout) => tokio::time::timeout(timeout, exchange)
            .await
            .map_err(|_| Error::Http(ehviewer_http::Error::Timeout))?,
        None => exchange.await,
    }
}

/// The bytes to reserve for a body of the announced length, at most `limit`.
fn reserved(announced: Option<u64>, limit: usize) -> usize {
    announced.map_or(0, |length| {
        usize::try_from(length).map_or(limit, |length| length.min(limit))
    })
}

#[cfg(test)]
mod tests;
