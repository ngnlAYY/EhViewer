//! The network fetch through the engine's transport.

use std::time::Duration;

use ehviewer_engine::Engine;
use ehviewer_net::exchange::Plan;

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
    let plan = Plan::get(url, None);
    let exchange = async {
        let mut download = engine.transport().stream(&plan, None).await?;
        let body = download.collect(limit).await.map_err(|error| match error {
            ehviewer_http::Error::BodyTooLarge { limit } => Error::TooLarge { limit },
            other => other.into(),
        })?;
        Ok::<_, Error>(Fetched {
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
