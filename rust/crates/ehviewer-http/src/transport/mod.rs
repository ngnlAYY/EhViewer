//! The transport: sends request plans and returns typed responses.

mod chain;
mod location;
mod request;
mod routes;

use std::sync::Arc;
use std::sync::{PoisonError, RwLock};
use std::time::Duration;

use ehviewer_net::engine_decision::{self, OriginalImage};
use ehviewer_net::exchange::Plan;
use ehviewer_net::http_defaults::Timeouts;
use reqwest::header::{HeaderMap, LOCATION};
use url::Url;

use chain::Exchanged;

use crate::api::{ApiKey, ApiRequest};
use crate::config::Config;
use crate::credentials::Credentials;
use crate::error::Error;
use crate::headers::Headers;
use crate::jar::CookieJar;
use crate::response::{Download, Head, Response};

/// Where the desktop `User-Agent` choice comes from.
enum DesktopSite {
    Fixed(bool),
    Following(Arc<dyn Fn() -> bool + Send + Sync>),
}

/// Sends [`Plan`]s.
///
/// A plan's `follow_redirects` selects between the client that follows
/// redirects and the one that does not. Both clients speak HTTP/1.1 and
/// HTTP/2 over rustls, decode `gzip`, `deflate` and `br` bodies, and resolve
/// names with the system resolver, which looks up both IPv4 and IPv6
/// addresses. The same clients serve every task; a `Transport` is cheap to
/// share behind an `Arc`.
///
/// Trust comes from the platform's verifier plus [`Config::extra_roots`]. On
/// Android the platform verifier must be initialized first; see the crate
/// README.
pub struct Transport {
    client: reqwest::Client,
    transfer_client: reqwest::Client,
    jar: Arc<dyn CookieJar>,
    routes: Vec<(String, Url)>,
    chrome_version: String,
    desktop_site: RwLock<DesktopSite>,
    timeouts: Timeouts,
    transfer_timeouts: Timeouts,
    body_limit: usize,
}

impl Transport {
    /// Builds the clients of `config`, with `jar` as the cookie store.
    ///
    /// # Errors
    /// [`Error::Client`] when the TLS configuration or a root certificate is
    /// rejected.
    pub fn new(config: Config, jar: Arc<dyn CookieJar>) -> Result<Self, Error> {
        Ok(Self {
            client: build_client(config.timeouts, &config.extra_roots)?,
            transfer_client: build_client(config.transfer_timeouts, &config.extra_roots)?,
            jar,
            routes: routes::parse(&config.routes)?,
            chrome_version: config.chrome_version,
            desktop_site: RwLock::new(DesktopSite::Fixed(config.desktop_site)),
            timeouts: config.timeouts,
            transfer_timeouts: config.transfer_timeouts,
            body_limit: config.body_limit,
        })
    }

    /// Reads the desktop `User-Agent` choice from `source` for every request
    /// that follows, so the choice is always the one stored now.
    pub fn follow_desktop_site(&self, source: Arc<dyn Fn() -> bool + Send + Sync>) {
        *self
            .desktop_site
            .write()
            .unwrap_or_else(PoisonError::into_inner) = DesktopSite::Following(source);
    }

    fn desktop_site(&self) -> bool {
        let source = match &*self
            .desktop_site
            .read()
            .unwrap_or_else(PoisonError::into_inner)
        {
            DesktopSite::Fixed(value) => return *value,
            DesktopSite::Following(source) => Arc::clone(source),
        };
        source()
    }

    /// Sends the plan and reads the response body, whatever the status.
    ///
    /// # Errors
    /// Request failures, [`Error::Timeout`] when the whole exchange runs past
    /// the request timeout, [`Error::BodyTooLarge`], and
    /// [`Error::Cookie`].
    pub async fn send(
        &self,
        plan: &Plan,
        credentials: Option<&Credentials>,
    ) -> Result<Response, Error> {
        self.read_page(plan, credentials, None, false).await
    }

    /// Sends the plan and returns the response head, whatever the status; the
    /// body is not read, so its size and content cannot fail the request.
    ///
    /// # Errors
    /// Request failures, [`Error::Timeout`] when the response head takes longer
    /// than the request timeout, and [`Error::Cookie`].
    pub async fn send_head(
        &self,
        plan: &Plan,
        credentials: Option<&Credentials>,
    ) -> Result<Head, Error> {
        self.within(async {
            let Exchanged { response, url } = self
                .chain(&self.client, plan, credentials, None, None)
                .await?;
            Ok(Head {
                status: response.status().as_u16(),
                url,
                headers: headers_of(response.headers()),
            })
        })
        .await
    }

    /// Sends the plan for a page to parse: like [`Transport::send`], and a
    /// response whose final URL starts with the forums' login bounce is an
    /// error before its body is read.
    ///
    /// The status is the caller's to judge. A plan with `attempts` above 1 is
    /// sent again by the caller when the whole fetch-and-parse fails.
    ///
    /// # Errors
    /// Those of [`Transport::send`], and [`Error::NotLoggedIn`].
    pub async fn fetch(
        &self,
        plan: &Plan,
        credentials: Option<&Credentials>,
    ) -> Result<Response, Error> {
        self.read_page(plan, credentials, None, true).await
    }

    /// Sends the JSON request for a page to parse: like [`Transport::fetch`],
    /// with the request's JSON object as the body.
    ///
    /// # Errors
    /// Those of [`Transport::fetch`], and [`Error::MissingCredentials`] when
    /// the request is keyed and `key` is `None`.
    pub async fn fetch_api(
        &self,
        request: &ApiRequest,
        key: Option<&ApiKey>,
    ) -> Result<Response, Error> {
        let body = request.body(key)?;
        self.read_page(&request.plan(), None, Some(&body), true)
            .await
    }

    /// Sends the original-image plan, which does not follow redirects, and
    /// returns the `Location` of the response.
    ///
    /// # Errors
    /// [`Error::InsufficientGp`] when the `Location` is the login bounce,
    /// [`Error::MissingLocation`] with the response when there is none, and
    /// those of [`Transport::send`].
    pub async fn original_image_location(&self, plan: &Plan) -> Result<String, Error> {
        self.within(async {
            let Exchanged { response, url } =
                self.chain(&self.client, plan, None, None, None).await?;
            let location = response
                .headers()
                .get(LOCATION)
                .map(|value| String::from_utf8_lossy(value.as_bytes()).into_owned());
            let segment = location.as_deref().map(location::first_segment);
            match (
                engine_decision::original_image(location.as_deref(), segment.as_deref()),
                location,
            ) {
                (OriginalImage::Location, Some(location)) => Ok(location),
                (OriginalImage::InsufficientGp, _) => Err(Error::InsufficientGp),
                _ => Err(Error::MissingLocation(Box::new(
                    self.read(response, url).await?,
                ))),
            }
        })
        .await
    }

    /// Sends the plan for a large transfer and returns the response whose body
    /// the caller drains.
    ///
    /// The transfer timeouts apply, which are none: the caller's own
    /// watchdogs time the transfer out.
    ///
    /// # Errors
    /// Request failures before the response head, and [`Error::Cookie`].
    pub async fn stream(
        &self,
        plan: &Plan,
        credentials: Option<&Credentials>,
    ) -> Result<Download, Error> {
        let per_request = self
            .transfer_timeouts
            .request_millis
            .map(Duration::from_millis);
        let Exchanged { response, url } = self
            .chain(&self.transfer_client, plan, credentials, None, per_request)
            .await?;
        Ok(Download::new(
            response.status().as_u16(),
            url,
            headers_of(response.headers()),
            response,
        ))
    }

    async fn read_page(
        &self,
        plan: &Plan,
        credentials: Option<&Credentials>,
        json: Option<&[u8]>,
        check_login: bool,
    ) -> Result<Response, Error> {
        self.within(async {
            let Exchanged { response, url } = self
                .chain(&self.client, plan, credentials, json, None)
                .await?;
            let segment = location::first_segment(url.as_str());
            if check_login
                && engine_decision::response(Some(&segment))
                    == engine_decision::Response::NotLoggedIn
            {
                return Err(Error::NotLoggedIn);
            }
            self.read(response, url).await
        })
        .await
    }

    /// Runs `exchange` within the request timeout.
    async fn within<T>(
        &self,
        exchange: impl Future<Output = Result<T, Error>>,
    ) -> Result<T, Error> {
        match self.timeouts.request_millis {
            Some(millis) => tokio::time::timeout(Duration::from_millis(millis), exchange)
                .await
                .map_err(|_| Error::Timeout)?,
            None => exchange.await,
        }
    }

    async fn read(&self, mut response: reqwest::Response, url: Url) -> Result<Response, Error> {
        let status = response.status().as_u16();
        let headers = headers_of(response.headers());
        let capacity = response
            .content_length()
            .and_then(|len| usize::try_from(len).ok())
            .map_or(0, |len| len.min(self.body_limit));
        let mut body = Vec::with_capacity(capacity);
        while let Some(chunk) = response.chunk().await.map_err(Error::from_reqwest)? {
            if body.len() + chunk.len() > self.body_limit {
                return Err(Error::BodyTooLarge {
                    limit: self.body_limit,
                });
            }
            body.extend_from_slice(&chunk);
        }
        Ok(Response::new(status, url, headers, body))
    }
}

fn build_client(timeouts: Timeouts, extra_roots: &[Vec<u8>]) -> Result<reqwest::Client, Error> {
    let roots = extra_roots
        .iter()
        .map(|der| reqwest::Certificate::from_der(der))
        .collect::<Result<Vec<_>, _>>()
        .map_err(client_error)?;
    let mut builder = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .referer(false)
        .http1_title_case_headers()
        .tls_certs_merge(roots);
    if let Some(millis) = timeouts.connect_millis {
        builder = builder.connect_timeout(Duration::from_millis(millis));
    }
    if let Some(millis) = timeouts.socket_millis {
        builder = builder.read_timeout(Duration::from_millis(millis));
    }
    builder.build().map_err(client_error)
}

fn client_error(error: reqwest::Error) -> Error {
    Error::Client(error.without_url().to_string())
}

fn headers_of(map: &HeaderMap) -> Headers {
    Headers::from_pairs(
        map.iter()
            .map(|(name, value)| {
                (
                    name.as_str().to_owned(),
                    String::from_utf8_lossy(value.as_bytes()).into_owned(),
                )
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests;
