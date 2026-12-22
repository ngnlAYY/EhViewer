//! The transport: sends request plans and returns typed responses.

mod chain;
mod location;
mod request;
mod routes;

use std::sync::{Arc, PoisonError, RwLock};
use std::time::Duration;

use ehviewer_net::engine_decision::{self, OriginalImage};
use ehviewer_net::exchange::Plan;
use ehviewer_net::http_defaults::{Timeouts, user_agent};
use reqwest::header::{HeaderValue, LOCATION};
use url::Url;

use chain::Exchanged;

use crate::api::{ApiKey, ApiRequest};
use crate::config::Config;
use crate::credentials::Credentials;
use crate::error::Error;
use crate::headers::Headers;
use crate::jar::CookieJar;
use crate::proxy::ProxySource;
use crate::response::{Download, Head, Response};

/// Where the desktop `User-Agent` choice comes from.
type DesktopSite = Arc<dyn Fn() -> bool + Send + Sync>;

/// Sends [`Plan`]s.
///
/// The client speaks HTTP/1.1 and HTTP/2 over rustls, decodes `gzip`,
/// `deflate` and `br` bodies, and resolves names with the system resolver,
/// which looks up both IPv4 and IPv6 addresses. Page reads and transfers share
/// its connections; redirects are followed here, for the plans that ask for it.
/// A `Transport` is cheap to share behind an `Arc`.
///
/// Trust comes from the platform's verifier plus [`Config::extra_roots`]. On
/// Android the platform verifier must be initialized first; see the crate
/// README.
pub struct Transport {
    client: reqwest::Client,
    jar: Arc<dyn CookieJar>,
    routes: Vec<(String, Url)>,
    /// The mobile and the desktop `User-Agent`; `None` when the Chrome
    /// version cannot be sent in a header.
    user_agents: [Option<HeaderValue>; 2],
    desktop_site: RwLock<DesktopSite>,
    request_timeout: Option<Duration>,
    transfer_timeout: Option<Duration>,
    body_limit: usize,
}

impl Transport {
    /// Builds the client of `config`, with `jar` as the cookie store.
    ///
    /// # Errors
    /// [`Error::Client`] when the TLS configuration or a root certificate is
    /// rejected.
    pub fn new(config: Config, jar: Arc<dyn CookieJar>) -> Result<Self, Error> {
        let Config {
            timeouts,
            transfer_timeout,
            extra_roots,
            routes,
            chrome_version,
            desktop_site,
            body_limit,
            proxy,
        } = config;
        Ok(Self {
            client: build_client(timeouts, &extra_roots, proxy)?,
            jar,
            routes: routes::parse(&routes)?,
            user_agents: [false, true].map(|desktop| {
                HeaderValue::from_bytes(user_agent(&chrome_version, desktop).as_bytes()).ok()
            }),
            desktop_site: RwLock::new(Arc::new(move || desktop_site)),
            request_timeout: timeouts.request_millis.map(Duration::from_millis),
            transfer_timeout,
            body_limit,
        })
    }

    /// Reads the desktop `User-Agent` choice from `source` for every request
    /// that follows, so the choice is always the one stored now.
    pub fn follow_desktop_site(&self, source: Arc<dyn Fn() -> bool + Send + Sync>) {
        *self
            .desktop_site
            .write()
            .unwrap_or_else(PoisonError::into_inner) = source;
    }

    fn user_agent(&self) -> Option<&HeaderValue> {
        let source = Arc::clone(
            &self
                .desktop_site
                .read()
                .unwrap_or_else(PoisonError::into_inner),
        );
        self.user_agents[usize::from(source())].as_ref()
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
            let Exchanged { mut response, url } = self.chain(plan, credentials, None, None).await?;
            Ok(Head {
                status: response.status().as_u16(),
                url,
                headers: Headers::new(std::mem::take(response.headers_mut())),
            })
        })
        .await
    }

    /// Sends the plan for a page to parse: like [`Transport::send`], and an
    /// answer from the forums' login bounce, or a redirect to it that is not
    /// followed, is an error before its body is read.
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
        self.read_page(&request.plan(), None, Some(body), true)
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
            let Exchanged { response, url } = self.chain(plan, None, None, None).await?;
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
    /// The transfer timeout applies to each request, which is none for the
    /// application: the caller's own watchdogs time the transfer out.
    ///
    /// # Errors
    /// Request failures before the response head, and [`Error::Cookie`].
    pub async fn stream(
        &self,
        plan: &Plan,
        credentials: Option<&Credentials>,
    ) -> Result<Download, Error> {
        let Exchanged { response, url } = self
            .chain(plan, credentials, None, self.transfer_timeout)
            .await?;
        Ok(Download::new(url, response))
    }

    async fn read_page(
        &self,
        plan: &Plan,
        credentials: Option<&Credentials>,
        json: Option<Vec<u8>>,
        check_login: bool,
    ) -> Result<Response, Error> {
        self.within(async {
            let Exchanged { response, url } = self.chain(plan, credentials, json, None).await?;
            let bounced = |reference: &str| {
                engine_decision::response(Some(&location::first_segment(reference)))
                    == engine_decision::Response::NotLoggedIn
            };
            let next = response
                .headers()
                .get(LOCATION)
                .filter(|_| response.status().is_redirection())
                .and_then(|location| location.to_str().ok());
            if check_login && (bounced(url.as_str()) || next.is_some_and(bounced)) {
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
        match self.request_timeout {
            Some(limit) => tokio::time::timeout(limit, exchange)
                .await
                .map_err(|_| Error::Timeout)?,
            None => exchange.await,
        }
    }

    async fn read(&self, response: reqwest::Response, url: Url) -> Result<Response, Error> {
        let mut download = Download::new(url, response);
        let body = download.collect(self.body_limit).await?;
        Ok(Response::new(
            download.status,
            download.url,
            download.headers,
            body,
        ))
    }
}

fn build_client(
    timeouts: Timeouts,
    extra_roots: &[Vec<u8>],
    proxy: Option<Arc<dyn ProxySource>>,
) -> Result<reqwest::Client, Error> {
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
    if let Some(source) = proxy {
        builder = builder.proxy(reqwest::Proxy::custom(move |url| source.proxy_for(url)));
    }
    builder.build().map_err(client_error)
}

fn client_error(error: reqwest::Error) -> Error {
    Error::Client(error.without_url().to_string())
}

#[cfg(test)]
mod tests;
