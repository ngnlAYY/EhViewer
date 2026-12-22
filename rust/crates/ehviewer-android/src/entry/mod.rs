//! The entry points of the application: the intents the platform delivers to
//! its activities, read as typed [`Entry` values](Entry) and queued for the
//! screens.
//!
//! The rules run on every target and are tested on the host; the platform
//! calls are `cfg(target_os = "android")`.
//!
//! - `received`: [`Received`], the facts of one intent, and the rules that
//!   turn them into an [`Entry`].
//! - [`SiteLinks`], the site URL grammars the shell reads, from `ehviewer-net`.
//! - `shortcut`: [`Shortcut`], the actions of the app shortcuts.
//! - `queue`: [`Entries`], the entries that wait for the screens, and the
//!   shortcuts among them that start their download commands.
//! - `read` and `native` reach the platform through JNI: the Java classes
//!   `MainActivity` and `ShortcutsActivity` only forward their intents
//!   to the registered native methods.
//!
//! **Sources.** The launch intent of the main activity and every later new
//! intent are entries, except the launcher's start intent and a restored
//! activity's intent. A shortcut starts `ShortcutsActivity`, which hands its
//! intent to Rust and finishes; when Rust is not running yet, it keeps the
//! intent, starts the main activity and hands the intent over once that has
//! installed Rust. `ShortcutsActivity` is not exported, and the exported main
//! activity's intents make no shortcut, so no other application starts or
//! stops the downloads.
//!
//! **Shortcuts.** A shortcut entry opens no screen: its download command goes
//! to the controller of the download service as soon as one exists
//! ([`apply_shortcuts`](Entries::apply_shortcuts)).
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
