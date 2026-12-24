//! The data services of the application around the site engine.
//!
//! A [`Data`] holds the site engine, the `EhDatabase` writer and the settings
//! file, and performs the steps the application takes around engine calls.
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
pub mod versions;

pub use data::Data;
pub use error::Error;
pub use library::HistoryPage;
