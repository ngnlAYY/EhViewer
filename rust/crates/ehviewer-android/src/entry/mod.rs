//! The entry points of the application: the intents the platform delivers to
//! its activities, read as typed [`Entry` values](Entry) and queued for the
//! screens.
//!
//! The rules run on every target and are tested on the host; the platform
//! calls are `cfg(target_os = "android")`.
//!
//! An intent's facts ([`Received`]) become an [`Entry`], which waits in
//! [`Entries`] for the screens. The site URL grammars the shell reads are
//! [`SiteLinks`]. The Java classes `MainActivity` and `ShortcutsActivity` only
//! forward their intents to the registered native methods.
//!
//! **Sources.** The launch intent of the main activity and every later new
//! intent are entries, except the launcher's start intent and a restored
//! activity's intent. App shortcuts come only through `ShortcutsActivity`
//! ([`Received::activity_entry`]), which is not exported, so no other
//! application starts or stops the downloads.
//!
//! **Archives.** A `file` or `content` view intent opens in the reader by the
//! path or the URI text. The read access of a `content` URI is the one the
//! sender's intent grants; no persistable grant is taken.

#[cfg(target_os = "android")]
mod native;
#[cfg(target_os = "android")]
mod read;

mod queue;
mod received;
mod shortcut;

use ehviewer_screen_rules::shell::intent::Intent;

pub use ehviewer_net::gallery::site_links::SiteLinks;
pub use queue::{CAPACITY, Entries};
pub use received::{Data, Received};
pub use shortcut::Shortcut;

#[cfg(target_os = "android")]
pub use native::{apply_shortcuts, entries, install};

/// What an intent asks the application to do.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Entry {
    /// An intent the shell opens: an archive, a site link, a keyword or image
    /// search, or the download notification.
    Shell(Intent),
    /// An app shortcut.
    Shortcut(Shortcut),
}

#[cfg(test)]
mod tests;
