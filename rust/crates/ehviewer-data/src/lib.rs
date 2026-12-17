//! The data services of the application around the site engine.
//!
//! A [`Data`] holds the site engine, the `EhDatabase` writer and the settings
//! file, and performs the steps the application takes around engine calls:
//!
//! - lists and favorites pages: stored filters applied before and after the
//!   metadata fill, the metadata fill decision, the language shown when no
//!   metadata is fetched, and the local favorite overlay
//!   ([`listing`]);
//! - the gallery detail: tags, language and local favorite state, filtered
//!   comments, the event pane notice and the bounded cache of loaded pages
//!   ([`detail`]);
//! - the history and the local favorites ([`library`]);
//! - favorite changes across the local and cloud stores, and the typed stream
//!   of favorite status changes ([`favorites`]);
//! - the stored filters and the quick searches ([`filters`],
//!   [`quick_searches`]), the recorded searches ([`search_history`]) and the
//!   state screens remember ([`remembered`]);
//! - the daily event check ([`dawn`]);
//! - the session: sign-in, guest mode, sign-out and the profile, serialized by
//!   a [`session::SessionController`] over the platform's [`session::SessionStore`],
//!   and the site's settings page ([`session`]).
//!
//! Settings are read through the typed accessors of [`settings::Settings`].

pub mod cache;
pub mod clock;
mod data;
pub mod dawn;
pub mod detail;
pub mod error;
pub mod favorites;
pub mod filters;
pub mod library;
pub mod listing;
pub mod quick_searches;
pub mod remembered;
pub mod search_history;
pub mod session;
pub mod settings;

pub use data::Data;
pub use error::Error;
pub use library::HistoryPage;
