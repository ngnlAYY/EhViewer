//! Host routes: the origin a host's requests are sent to.

use url::Url;

use super::Transport;
use super::location::parse_url;
use crate::config::Route;
use crate::error::Error;

/// Parses the origins of `routes`, keeping each host as written in lower case.
pub(super) fn parse(routes: &[Route]) -> Result<Vec<(String, Url)>, Error> {
    routes
        .iter()
        .map(|route| Ok((route.host.to_ascii_lowercase(), parse_url(&route.origin)?)))
        .collect()
}

impl Transport {
    /// The URL a request for `url` is sent to: `url` itself, or its path and
    /// query on the origin its host is routed to.
    pub(super) fn routed(&self, url: &Url) -> Url {
        let Some((_, origin)) = self
            .routes
            .iter()
            .find(|(host, _)| url.host_str() == Some(host.as_str()))
        else {
            return url.clone();
        };
        let mut wire = origin.clone();
        wire.set_path(url.path());
        wire.set_query(url.query());
        wire
    }
}
