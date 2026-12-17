//! The update server: the endpoint and the JSON responses it serves.

use std::fmt;
use std::time::Duration;

use ehviewer_engine::Engine;
use ehviewer_http::Credentials;
use ehviewer_net::exchange::{Method, Plan};
use ehviewer_net::http_defaults::CLIENT_TIMEOUTS;
use ehviewer_net::updater::MAX_JSON;
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};

use crate::Error;
use crate::check::Responses;

const GITHUB_API: &str = "https://api.github.com/repos";
const WORKFLOW: &str = "ci.yml";

/// Where the releases and builds are published: the repository's API URL and
/// an optional bearer token.
#[derive(Clone, Eq, PartialEq)]
pub struct Endpoint {
    api: String,
    token: Option<String>,
}

impl Endpoint {
    /// The GitHub API of `repository` (`owner/name`).
    #[must_use]
    pub fn github(repository: &str) -> Self {
        Self::at(format!("{GITHUB_API}/{repository}"))
    }

    /// The API of a repository at `api`, such as
    /// `https://api.github.com/repos/owner/name`.
    #[must_use]
    pub fn at(api: impl Into<String>) -> Self {
        Self {
            api: api.into().trim_end_matches('/').to_owned(),
            token: None,
        }
    }

    /// The endpoint with a bearer token that every request to the API's host
    /// carries.
    #[must_use]
    pub fn with_token(mut self, token: impl Into<String>) -> Self {
        self.token = Some(token.into());
        self
    }

    fn workflow_url(&self, branch: &str) -> String {
        format!(
            "{}/actions/workflows/{WORKFLOW}/runs?branch={}&event=push&status=success&per_page=1",
            self.api,
            utf8_percent_encode(branch, NON_ALPHANUMERIC)
        )
    }

    fn comparison_url(&self, current: &str, latest: &str) -> String {
        format!(
            "{}/compare/{}...{}",
            self.api,
            utf8_percent_encode(current, NON_ALPHANUMERIC),
            utf8_percent_encode(latest, NON_ALPHANUMERIC)
        )
    }

    /// The credentials a request carries.
    pub(crate) fn credentials(&self) -> Option<Credentials> {
        self.token.clone().map(Credentials::bearer)
    }
}

impl fmt::Debug for Endpoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Endpoint")
            .field("api", &self.api)
            .field("token", &self.token.as_ref().map(|_| "<redacted>"))
            .finish()
    }
}

/// A `GET` plan of `url` that follows redirects.
pub(crate) fn get(url: &str, accept: Option<&str>) -> Plan {
    Plan {
        method: Method::Get,
        url: url.to_owned(),
        referer: None,
        origin: None,
        form: Vec::new(),
        follow_redirects: true,
        attempts: 1,
        accept: accept.map(str::to_owned),
    }
}

/// The responses of the server of `endpoint`, read through `engine`.
pub(crate) struct Server<'a> {
    pub(crate) engine: &'a Engine,
    pub(crate) endpoint: &'a Endpoint,
}

impl Server<'_> {
    /// The text of the successful response at `url`, at most
    /// [`MAX_JSON`] bytes, within the client's request timeout.
    async fn json(&self, url: &str) -> Result<String, Error> {
        let read = async {
            let credentials = self.endpoint.credentials();
            let mut download = self
                .engine
                .transport()
                .stream(&get(url, None), credentials.as_ref())
                .await?;
            if !(200..300).contains(&download.status) {
                return Err(Error::Status(download.status));
            }
            let mut body = Vec::new();
            while let Some(chunk) = download.chunk().await? {
                if body.len() + chunk.len() > MAX_JSON {
                    return Err(Error::TooLarge);
                }
                body.extend_from_slice(&chunk);
            }
            Ok(String::from_utf8_lossy(&body).into_owned())
        };
        match CLIENT_TIMEOUTS.request_millis {
            Some(millis) => tokio::time::timeout(Duration::from_millis(millis), read)
                .await
                .map_err(|_| Error::Http(ehviewer_http::Error::Timeout))?,
            None => read.await,
        }
    }
}

impl Responses for Server<'_> {
    async fn repository(&self) -> Result<String, Error> {
        self.json(&self.endpoint.api).await
    }

    async fn workflow(&self, branch: &str) -> Result<String, Error> {
        self.json(&self.endpoint.workflow_url(branch)).await
    }

    async fn artifacts(&self, url: &str) -> Result<String, Error> {
        self.json(url).await
    }

    async fn comparison(&self, current: &str, latest: &str) -> Result<String, Error> {
        self.json(&self.endpoint.comparison_url(current, latest))
            .await
    }

    async fn release(&self) -> Result<String, Error> {
        self.json(&format!("{}/releases/latest", self.endpoint.api))
            .await
    }
}

#[cfg(test)]
mod tests;
