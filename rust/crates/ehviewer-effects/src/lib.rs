//! The platform effects the screens request, independent of the UI toolkit.
//!
//! - `request` names each effect: copy, share, open a URL or a settings
//!   screen, pick a document, a directory or an image, ask a permission,
//!   authenticate, and change the window.
//! - `port` is the [`Effects`](port::Effects) trait a platform implements,
//!   with its [`Outcome`](port::Outcome) and [`Error`](port::Error); a host
//!   without a facility answers [`Error::Unsupported`](port::Error::Unsupported).
//! - `event` carries what comes back later: the picked document, the
//!   permission answer and the authentication result, each tagged with the
//!   [`Ticket`](event::Ticket) the request returned.
//! - `sdk`, `share`, `settings`, `window`, `language`, `clipboard`,
//!   `mime` and `gallery` are the rules the platform implementations share.
//! - `recorder` is a recording implementation for the tests of callers, behind
//!   the `testing` feature.

pub mod clipboard;
pub mod event;
pub mod gallery;
pub mod language;
pub mod mime;
pub mod port;
#[cfg(any(test, feature = "testing"))]
pub mod recorder;
pub mod request;
pub mod sdk;
pub mod settings;
pub mod share;
pub mod window;
