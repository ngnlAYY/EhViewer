//! The HTTP transport: executes the request plans of [`ehviewer_net`].
//!
//! A [`Transport`] sends a [`Plan`](ehviewer_net::exchange::Plan) with the
//! application's client behaviour and returns a typed [`Response`]:
//! - Every request gets the default headers of
//!   [`ehviewer_net::http_defaults`], and page reads its request timeout.
//! - The cookie store supplies the `Cookie` header of each request URL and
//!   receives every `Set-Cookie` of every response, redirects included.
//! - A plan that follows redirects follows up to 20 `GET` redirects and never
//!   leaves `https`; the others return the first response.
//! - Pages are read as bytes, and the decisions of
//!   [`ehviewer_net::engine_decision`] map the login bounce and the
//!   original-image `Location` rule to an [`Error`].
//! - Large transfers are a [`Download`], a byte stream outside the request
//!   timeout; [`pace`] reads one with a connect clock and a minimum speed.
//! - JSON API requests are an [`ApiRequest`], signed with an [`ApiKey`].
//! - A [`Route`] sends one host's requests to another origin, such as a
//!   loopback server, without changing what the request carries.
//! - [`trust`] refuses a chain that no system root of the platform's store
//!   vouches for.
//!
//! The sign-in fields of a plan are filled from [`Credentials`], which never
//! prints its values.

pub mod api;
pub mod config;
pub mod credentials;
pub mod error;
pub mod headers;
pub mod jar;
pub mod pace;
pub mod proxy;
pub mod response;
pub mod transport;
pub mod trust;

pub use api::{ApiKey, ApiRequest};
pub use config::{Config, Route};
pub use credentials::Credentials;
pub use error::Error;
pub use headers::Headers;
pub use jar::{CookieJar, CookieManager, ManagedJar, MemoryJar};
pub use proxy::ProxySource;
pub use response::{Download, Response};
pub use transport::Transport;
pub use trust::TrustStore;
