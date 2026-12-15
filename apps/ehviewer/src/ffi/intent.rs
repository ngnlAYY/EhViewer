//! The intents the activity hands to the shell as typed values.

use ehviewer_domain::screen::shell::intent::{Intent, Shared, Uri};

/// An intent the activity received, classified by what the shell reads of it.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum ShellIntent {
    /// The launcher's start intent.
    Main,
    /// A view intent on a `file` URI: the reader opens the path.
    ViewFile {
        /// The file path.
        path: String,
    },
    /// A view intent on a `content` URI: the reader opens the text.
    ViewContent {
        /// The URI text.
        text: String,
    },
    /// A view intent on any other URI: the shell reads it as a site URL.
    ViewUrl {
        /// The URI text.
        text: String,
    },
    /// A view intent without data.
    ViewNothing,
    /// A send intent with text, a keyword or a URL.
    SendText {
        /// The text; `None` when the extra is missing.
        text: Option<String>,
    },
    /// A send intent with an image.
    SendImage {
        /// The stream's URI text; `None` when the extra is missing.
        stream: Option<String>,
    },
    /// A send intent of any other type.
    SendOther,
    /// The download notification's intent.
    StartDownloadScene {
        /// The download service is cleared before the downloads open.
        clear_download_service: bool,
    },
    /// An intent with any other action.
    Other,
}

impl From<ShellIntent> for Intent {
    fn from(intent: ShellIntent) -> Self {
        match intent {
            ShellIntent::Main => Self::Main,
            ShellIntent::ViewFile { path } => Self::View(Some(Uri::File { path })),
            ShellIntent::ViewContent { text } => Self::View(Some(Uri::Content { text })),
            ShellIntent::ViewUrl { text } => Self::View(Some(Uri::Other { text })),
            ShellIntent::ViewNothing => Self::View(None),
            ShellIntent::SendText { text } => Self::Send(Shared::Text(text)),
            ShellIntent::SendImage { stream } => Self::Send(Shared::Image(stream)),
            ShellIntent::SendOther => Self::Send(Shared::Other),
            ShellIntent::StartDownloadScene {
                clear_download_service,
            } => Self::StartDownloadScene {
                clear_download_service,
            },
            ShellIntent::Other => Self::Other,
        }
    }
}
