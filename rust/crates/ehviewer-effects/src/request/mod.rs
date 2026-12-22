//! The effects a screen asks the platform to perform.

use std::path::PathBuf;

use ehviewer_domain::reader_options::Orientation;
use ehviewer_domain::system_bars::BarsEffect;

use crate::language::AppLanguage;
use crate::settings::Screen;
use crate::window::Brightness;

/// A document or content address the platform hands out.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct Uri(String);

impl Uri {
    /// The address `text`.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    /// The address as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A permission the application asks the user for.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Permission {
    /// Writing the shared storage (before Android 10).
    StorageWrite,
    /// Posting notifications (Android 13 and later).
    Notifications,
}

impl Permission {
    /// The platform's name of the permission.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::StorageWrite => "android.permission.WRITE_EXTERNAL_STORAGE",
            Self::Notifications => "android.permission.POST_NOTIFICATIONS",
        }
    }
}

/// One effect. A request that needs the user answers later: its
/// [`Outcome`](crate::port::Outcome) is a [`Ticket`](crate::event::Ticket)
/// and the answer is an [`Event`](crate::event::Event) with the same ticket.
#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    /// Put text on the clipboard; `sensitive` keeps it out of the system's
    /// clipboard preview where the platform supports that.
    CopyText {
        /// The text.
        text: String,
        /// Whether the text is a secret.
        sensitive: bool,
    },
    /// Put an image on the clipboard by its address.
    CopyImage(Uri),
    /// Open the chooser to share a text.
    ShareText(String),
    /// Open the chooser to share an image, with the gallery's address when
    /// the page belongs to one.
    ShareImage {
        /// The image.
        image: Uri,
        /// The gallery's address.
        gallery_url: Option<String>,
    },
    /// Open an address in the browser, as a custom tab where there is one.
    /// An empty address does nothing.
    OpenUrl(String),
    /// Queue a download of an address with the platform's download manager,
    /// which fetches it in the background and posts a notification when it is
    /// complete. The file is stored at `path` below the shared downloads
    /// directory.
    QueueDownload {
        /// The address to fetch.
        url: String,
        /// The relative path of the stored file.
        path: String,
    },
    /// Open an address with the application that handles its scheme and,
    /// when given, its media type, such as a magnet link or a zip; no such
    /// application is [`Error::NoHandler`](crate::port::Error::NoHandler).
    OpenWith {
        /// The address.
        url: String,
        /// The media type of what the address serves.
        mime: Option<String>,
    },
    /// Open a system settings screen.
    OpenSettings(Screen),
    /// Ask the user to choose a directory tree; answered by
    /// [`Event::Picked`](crate::event::Event::Picked).
    PickDirectory,
    /// Ask the user to create a document of `mime` named `name`; answered by
    /// [`Event::Picked`](crate::event::Event::Picked).
    CreateDocument {
        /// The suggested file name.
        name: String,
        /// The MIME type of the document.
        mime: String,
    },
    /// Ask the user to choose an existing document of `mime`; answered by
    /// [`Event::Picked`](crate::event::Event::Picked).
    OpenDocument {
        /// The MIME type, or a pattern such as `image/*`.
        mime: String,
    },
    /// Ask the user to choose an image from the media picker; answered by
    /// [`Event::Picked`](crate::event::Event::Picked).
    PickImage,
    /// Ask for a permission; answered by
    /// [`Event::PermissionAnswered`](crate::event::Event::PermissionAnswered),
    /// at once when it is already granted.
    RequestPermission(Permission),
    /// Ask the user to authenticate with a biometric or the device
    /// credential; answered by
    /// [`Event::Authenticated`](crate::event::Event::Authenticated).
    Authenticate {
        /// The prompt's title.
        title: String,
    },
    /// Hand the package file to the system installer. The platform asks the
    /// user to allow installing packages first when it must: it opens the
    /// screen where the user allows it and answers
    /// [`Error::Denied`](crate::port::Error::Denied), and the request is made
    /// again once [`may_install_packages`](crate::port::Effects::may_install_packages)
    /// says it is allowed.
    InstallPackage(PathBuf),
    /// Keep the screen on, or let it sleep.
    KeepScreenOn(bool),
    /// Force the orientation; the first hold remembers the orientation to
    /// restore.
    HoldOrientation(Orientation),
    /// Restore the orientation the first hold replaced.
    ReleaseOrientation,
    /// Set the window's brightness.
    SetBrightness(Brightness),
    /// Change the system bars.
    Bars(BarsEffect),
    /// Mark the window secure: hidden from screenshots and the recents.
    SetSecureScreen(bool),
    /// Send the application's task to the background, as Home does.
    MoveTaskToBack,
    /// Set the application's language.
    SetAppLanguage(AppLanguage),
}

#[cfg(test)]
mod tests;
