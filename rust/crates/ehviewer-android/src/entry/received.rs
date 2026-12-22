//! The facts of one intent and the entry they make.

use ehviewer_screen_rules::shell::intent::{Intent, Shared, Uri};

use super::{Entry, Shortcut};
use crate::service::OPEN_DOWNLOADS_ACTION;

const ACTION_VIEW: &str = "android.intent.action.VIEW";
const ACTION_SEND: &str = "android.intent.action.SEND";
const SCHEME_FILE: &str = "file";
const SCHEME_CONTENT: &str = "content";
const TEXT_PLAIN: &str = "text/plain";
const IMAGE_PREFIX: &str = "image/";

/// The data URI of an intent.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Data {
    /// The URI text.
    pub text: String,
    /// The scheme, when the URI has one.
    pub scheme: Option<String>,
    /// The decoded path, when the URI has one.
    pub path: Option<String>,
}

/// What an intent carries, as the platform reports it.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Received {
    /// The action.
    pub action: Option<String>,
    /// The data URI.
    pub data: Option<Data>,
    /// The MIME type.
    pub mime_type: Option<String>,
    /// The text extra of a send intent.
    pub text: Option<String>,
    /// The URI text of the stream extra of a send intent.
    pub stream: Option<String>,
    /// The clear extra of the open-downloads intent.
    pub clear: bool,
}

impl Received {
    /// The entry this intent makes; `None` for the launcher's start intent,
    /// an intent with any other action, and one that lacks what its action
    /// needs (no data, no text, no stream, a send type that is neither text
    /// nor an image).
    #[must_use]
    pub fn entry(&self) -> Option<Entry> {
        let action = self.action.as_deref()?;
        if let Some(shortcut) = Shortcut::from_action(action) {
            return Some(Entry::Shortcut(shortcut));
        }
        let intent = match action {
            ACTION_VIEW => Intent::View(Some(self.uri()?)),
            ACTION_SEND => Intent::Send(self.shared()?),
            OPEN_DOWNLOADS_ACTION => Intent::StartDownloadScene {
                clear_download_service: self.clear,
            },
            _ => return None,
        };
        Some(Entry::Shell(intent))
    }

    /// The entry this intent makes when the main activity receives it: the
    /// activity is exported, so no app shortcut comes from its intents, which
    /// any application can send.
    #[must_use]
    pub fn activity_entry(&self) -> Option<Entry> {
        self.entry()
            .filter(|entry| matches!(entry, Entry::Shell(_)))
    }

    fn uri(&self) -> Option<Uri> {
        let data = self.data.as_ref()?;
        Some(match data.scheme.as_deref() {
            Some(SCHEME_FILE) => Uri::File {
                path: data.path.clone()?,
            },
            Some(SCHEME_CONTENT) => Uri::Content {
                text: data.text.clone(),
            },
            _ => Uri::Other {
                text: data.text.clone(),
            },
        })
    }

    fn shared(&self) -> Option<Shared> {
        let mime = self.mime_type.as_deref()?;
        if mime == TEXT_PLAIN {
            self.text.clone().map(|text| Shared::Text(Some(text)))
        } else if mime.starts_with(IMAGE_PREFIX) {
            self.stream
                .clone()
                .map(|stream| Shared::Image(Some(stream)))
        } else {
            None
        }
    }
}
