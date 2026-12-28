//! The download manager.
//!
//! A [`Library`] holds the download list and labels, in memory and in the
//! database. A [`Manager`] runs the queue over it: one download at a time,
//! each driven through the spider's queens, with progress, events, archives
//! and the data a foreground service and its notifications need. A download of
//! a newer version of a gallery takes the pages it can from the downloads of the
//! earlier ones ([`update`]).

pub mod archive;
pub mod error;
pub mod event;
pub mod item;
pub mod library;
pub mod location;
pub mod notification;
pub mod queue;
pub mod service;
pub mod settings;
pub mod sort_mode;
pub mod update;

#[cfg(test)]
mod testing;

pub use ehviewer_domain::download_catalog::DownloadFilterMode as FilterMode;
pub use error::Error;
pub use event::Event;
pub use item::Item;
pub use library::Library;
pub use location::{HostLocation, Location};
pub use notification::Notifier;
pub use queue::{Manager, Pacing, SiteSource};
pub use service::Service;
pub use settings::Settings;
pub use sort_mode::SortMode;
pub use update::StoredVersions;
