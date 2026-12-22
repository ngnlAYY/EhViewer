//! The site engine: every operation the application performs against the
//! gallery site, from request to typed result.
//!
//! An [`Engine`] builds the request plan of an operation
//! ([`ehviewer_net`]), sends it with the cookies and defaults of the HTTP
//! transport ([`ehviewer_http`]), applies the decisions on the response, parses
//! the body with the page parsers and returns the domain page or an [`Error`].
//!
//! - A page that lands on the forums' login bounce is
//!   [`Failure::NeedLogin`](ehviewer_domain::session::Failure::NeedLogin).
//! - A body that fails to parse is classified by
//!   [`ehviewer_domain::session::classify_failure`] from the response's host,
//!   `cf-mitigated` header, emptiness and status: a Cloudflare challenge, an
//!   empty response (an IP ban, or the Sad Panda on `exhentai.org`), a business
//!   [`Failure`](ehviewer_domain::session::Failure), an HTTP status or a parse
//!   failure.
//! - Operations that wait (favorites added one by one, archive retries,
//!   metadata waves) sleep the planned intervals.
//!
//! An [`Engine`] is a cheap, cloneable handle; its operations are async, and
//! clones share the transport with its connections and cookie jar, the
//! parse-error sink and the source of the desktop `User-Agent` choice.

pub mod account;
pub mod catalog;
pub mod engine;
pub mod error;
pub mod favorites;
pub mod feedback;
pub mod reader;
pub mod transfers;

pub use engine::{Engine, ParseErrorSink};
pub use error::{Error, status_text};
