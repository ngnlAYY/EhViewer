//! The download manager.
//!
//! A [`Library`] holds the download list and labels, in memory and in the
//! database. A [`Manager`] runs the queue over it: one download at a time,
//! each driven through the spider's queens, with progress, events, archives
//! and the data a foreground service and its notifications need.
//!
//! - [`library`]: [`Library`], the list, labels, ordering and metadata.
//! - [`item`]: [`Item`], one download.
//! - [`queue`]: [`Manager`], the commands, the worker and the progress.
//! - [`event`]: [`Event`], the typed stream of what happens.
//! - [`archive`]: CBZ archives and export.
//! - [`notification`]: the content of the notifications, as data.
//! - [`service`]: the commands and keep-alive decisions of the service.
//! - [`settings`], [`sort_mode`], [`filter_mode`]: what the settings select.
//! - [`location`]: where the download directories live.

pub mod archive;
pub mod clock;
pub mod error;
pub mod event;
pub mod filter_mode;
pub mod item;
pub mod library;
pub mod location;
pub mod notification;
pub mod queue;
pub mod service;
pub mod settings;
pub mod sort_mode;

mod locks;
#[cfg(test)]
mod testing;

pub use clock::{Clock, SystemClock};
pub use error::Error;
pub use event::Event;
pub use filter_mode::FilterMode;
pub use item::Item;
pub use library::Library;
pub use location::{HostLocation, Location};
pub use notification::Notifier;
pub use queue::{Manager, Pacing, SiteSource};
pub use service::Service;
pub use settings::Settings;
pub use sort_mode::SortMode;
