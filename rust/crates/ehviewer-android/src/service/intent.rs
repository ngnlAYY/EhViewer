//! The intents the service and its notifications exchange with the platform.

use std::collections::VecDeque;

use ehviewer_download::notification::Intent;
use ehviewer_download::service::Command;

/// The class of the Android service, in the application package.
pub const SERVICE_CLASS: &str = "moe.tarsin.ehviewer.rust.DownloadService";

/// The class of the activity that shows the downloads.
pub const ACTIVITY_CLASS: &str = "moe.tarsin.ehviewer.rust.MainActivity";

/// The action of the intent that opens the downloads screen.
pub const OPEN_DOWNLOADS_ACTION: &str = "moe.tarsin.ehviewer.rust.OPEN_DOWNLOADS";

/// The extra of the open-downloads intent that asks to clear the
/// notification of ended downloads, a `boolean`. It is absent when false.
pub const CLEAR_EXTRA: &str = "clear";

/// What an intent delivered to the service asks for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Request {
    /// Runs the commands queued by [`Controller::start`](super::Controller::start).
    Queued,
    /// Stops every download.
    StopAll,
    /// Forgets the downloads the notification of ended downloads counts.
    Clear,
}

impl Request {
    /// The action of the intent that carries this request.
    #[must_use]
    pub const fn action(self) -> &'static str {
        match self {
            Self::Queued => "moe.tarsin.ehviewer.rust.download.RUN",
            Self::StopAll => "moe.tarsin.ehviewer.rust.download.STOP_ALL",
            Self::Clear => "moe.tarsin.ehviewer.rust.download.CLEAR",
        }
    }

    /// The request an intent action carries; `None` for an unknown action.
    #[must_use]
    pub fn from_action(action: &str) -> Option<Self> {
        [Self::Queued, Self::StopAll, Self::Clear]
            .into_iter()
            .find(|request| request.action() == action)
    }

    /// The commands this request runs, taking the queued ones for
    /// [`Request::Queued`].
    pub fn commands<T: From<Command>>(self, queue: &mut VecDeque<T>) -> Vec<T> {
        match self {
            Self::Queued => queue.drain(..).collect(),
            Self::StopAll => vec![Command::StopAll.into()],
            Self::Clear => vec![Command::Clear.into()],
        }
    }
}

/// The downloads screen an open-downloads intent asks for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OpenDownloads {
    /// Whether to clear the notification of ended downloads.
    pub clear: bool,
}

impl OpenDownloads {
    /// The request code of the pending intent. The platform tells pending
    /// intents apart by it and not by their extras, so the one that clears
    /// needs a code of its own.
    #[must_use]
    pub const fn request_code(self) -> i32 {
        if self.clear { 1 } else { 0 }
    }
}

/// Where a pending intent of a notification goes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Target {
    /// The service, with a request.
    Service(Request),
    /// The activity, to show the downloads.
    Activity(OpenDownloads),
}

/// The target of a notification intent.
#[must_use]
pub const fn target(intent: Intent) -> Target {
    match intent {
        Intent::StopAll => Target::Service(Request::StopAll),
        Intent::Clear => Target::Service(Request::Clear),
        Intent::OpenDownloads { clear } => Target::Activity(OpenDownloads { clear }),
    }
}
