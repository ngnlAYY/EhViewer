//! The port a platform implements.

use std::fmt;
use std::fs::File;
use std::io;
use std::path::PathBuf;

use crate::event::Ticket;
use crate::gallery::NewImage;
use crate::language::AppLanguage;
use crate::request::{Permission, Request, Uri};

/// How a request that was accepted went on.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Outcome {
    /// The effect was performed.
    Done,
    /// The effect waits for the user; the answer arrives as an
    /// [`Event`](crate::event::Event) with this ticket.
    Started(Ticket),
}

/// Why a request was not performed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// The host has no such facility, or the platform's API level lacks it.
    Unsupported,
    /// No app can take it: no browser, no share target, no settings screen.
    NoHandler,
    /// The user has not allowed it yet; the platform opened the screen where
    /// the user does, and the request can be made again afterwards.
    Denied,
    /// The platform refused or failed; the details are logged, never carried.
    Failed,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Unsupported => "the host does not support this effect",
            Self::NoHandler => "no application can handle this effect",
            Self::Denied => "the user has not allowed this effect",
            Self::Failed => "the platform could not perform this effect",
        })
    }
}

impl std::error::Error for Error {}

/// The result of an effect.
pub type Result<T> = std::result::Result<T, Error>;

/// Which system bars are visible, as the window's insets report.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Visible {
    /// The status bar is visible.
    pub status: bool,
    /// The navigation bar is visible.
    pub navigation: bool,
}

/// The platform effects the screens request.
///
/// Every method may be called from any thread. A request that needs the user
/// returns [`Outcome::Started`]; its answer arrives on the
/// [`Events`](crate::event::Events) of the host.
pub trait Effects: Send + Sync {
    /// Performs `request`.
    ///
    /// # Errors
    /// [`Error::Unsupported`] when the host cannot, [`Error::NoHandler`] when
    /// no app takes it, [`Error::Failed`] when the platform fails.
    fn perform(&self, request: Request) -> Result<Outcome>;

    /// Whether a biometric or the device credential can authenticate the
    /// user.
    fn authentication_supported(&self) -> bool;

    /// The text of the clipboard's first item when it can be a link.
    fn clipboard_url(&self) -> Option<String>;

    /// Whether the active network is metered.
    fn metered_network(&self) -> bool;

    /// Whether a host the application's links name is not verified for it:
    /// `None` when the platform keeps no verification state.
    fn app_links_unverified(&self) -> Option<bool>;

    /// The application's language.
    fn app_language(&self) -> AppLanguage;

    /// Which system bars the window shows; `None` without a window.
    fn bars_visible(&self) -> Option<Visible>;

    /// Whether `permission` is granted.
    fn permission_granted(&self, permission: Permission) -> bool;

    /// Whether the application may hand a package to the system installer,
    /// which the user allows on a settings screen of their own.
    fn may_install_packages(&self) -> bool;

    /// The shared pictures directory, when the storage is available.
    fn pictures_directory(&self) -> Option<PathBuf>;

    /// Adds an image to the media store and returns its address.
    ///
    /// # Errors
    /// [`Error::Unsupported`] without a media store, [`Error::Failed`] when
    /// the store refuses.
    fn insert_image(&self, image: &NewImage) -> Result<Uri>;

    /// The name the provider of the document `uri` shows it by; `None` when
    /// it names none or the host has no providers.
    fn display_name(&self, uri: &Uri) -> Option<String>;

    /// Opens the document `source` for reading.
    ///
    /// # Errors
    /// The failure to open it.
    fn open_for_read(&self, source: &Uri) -> io::Result<File>;

    /// Opens the document `target` for writing, replacing its content.
    ///
    /// # Errors
    /// The failure to open it.
    fn open_for_write(&self, target: &Uri) -> io::Result<File>;

    /// Removes the document `target`.
    ///
    /// # Errors
    /// The failure to remove it.
    fn delete_document(&self, target: &Uri) -> io::Result<()>;

    /// Makes a written image visible to other applications.
    ///
    /// # Errors
    /// [`Error::Unsupported`] without a media store, [`Error::Failed`] when
    /// the store refuses.
    fn publish_image(&self, image: &Uri) -> Result<()>;

    /// Removes an image from the media store.
    ///
    /// # Errors
    /// [`Error::Unsupported`] without a media store, [`Error::Failed`] when
    /// the store refuses.
    fn delete_image(&self, image: &Uri) -> Result<()>;
}

/// A host without any platform effect.
#[derive(Clone, Copy, Debug, Default)]
pub struct Unsupported;

impl Effects for Unsupported {
    fn perform(&self, _request: Request) -> Result<Outcome> {
        Err(Error::Unsupported)
    }

    fn authentication_supported(&self) -> bool {
        false
    }

    fn clipboard_url(&self) -> Option<String> {
        None
    }

    fn metered_network(&self) -> bool {
        false
    }

    fn app_links_unverified(&self) -> Option<bool> {
        None
    }

    fn app_language(&self) -> AppLanguage {
        AppLanguage::System
    }

    fn bars_visible(&self) -> Option<Visible> {
        None
    }

    fn permission_granted(&self, _permission: Permission) -> bool {
        false
    }

    fn may_install_packages(&self) -> bool {
        false
    }

    fn pictures_directory(&self) -> Option<PathBuf> {
        None
    }

    fn insert_image(&self, _image: &NewImage) -> Result<Uri> {
        Err(Error::Unsupported)
    }

    fn display_name(&self, _uri: &Uri) -> Option<String> {
        None
    }

    fn open_for_read(&self, _source: &Uri) -> io::Result<File> {
        Err(io::Error::from(io::ErrorKind::Unsupported))
    }

    fn open_for_write(&self, _target: &Uri) -> io::Result<File> {
        Err(io::Error::from(io::ErrorKind::Unsupported))
    }

    fn delete_document(&self, _target: &Uri) -> io::Result<()> {
        Err(io::Error::from(io::ErrorKind::Unsupported))
    }

    fn publish_image(&self, _image: &Uri) -> Result<()> {
        Err(Error::Unsupported)
    }

    fn delete_image(&self, _image: &Uri) -> Result<()> {
        Err(Error::Unsupported)
    }
}

#[cfg(test)]
mod tests;
