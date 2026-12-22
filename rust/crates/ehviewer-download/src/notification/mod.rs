//! The content of the download notifications, as data.
//!
//! A [`Notifier`] follows the manager's events and says which notification to
//! post, show in the foreground or cancel. It builds no platform object: the
//! platform adapter renders each [`Notification`] with its own resources,
//! formats the quantities of a [`Text`], and posts at most one notification
//! per [`POST_INTERVAL`] and slot, the latest one winning.
//!
//! - `downloading`: the notification of the running download, shown in the
//!   foreground.
//! - `summary`: the notification of the downloads that ended, which counts
//!   finished and failed ones.
//! - `fatal`: the notification of a failure the user must act on.

mod downloading;
mod fatal;
mod summary;

use crate::event::Event;
use crate::item::Item;

use summary::Summary;

/// The least time between two posts of one slot.
pub const POST_INTERVAL: std::time::Duration = std::time::Duration::from_secs(1);

/// The notification channel of the downloads.
pub const CHANNEL: Channel = Channel {
    id_suffix: "download",
    importance: Importance::Low,
    name: Text::DownloadService,
};

/// A notification channel. Its identifier is the package name, a dot and
/// `id_suffix`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Channel {
    /// The part of the identifier after the package name.
    pub id_suffix: &'static str,
    /// How much the channel interrupts the user.
    pub importance: Importance,
    /// The name the user sees.
    pub name: Text,
}

/// How much a channel interrupts the user.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Importance {
    /// No sound.
    Low,
}

/// The three notifications the downloads have.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Slot {
    /// The running download.
    Downloading,
    /// The downloads that ended.
    Downloaded,
    /// A failure the user must act on.
    Fatal,
}

impl Slot {
    /// The notification identifier of the slot.
    #[must_use]
    pub const fn id(self) -> i32 {
        match self {
            Self::Downloading => 1,
            Self::Downloaded => 2,
            Self::Fatal => 3,
        }
    }
}

/// A text the adapter renders from its resources.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Text {
    /// The name of the download service.
    DownloadService,
    /// The action that stops every download.
    StopAll,
    /// The title of the notification of ended downloads.
    DownloadsDone,
    /// The speed alone; `bytes_per_second` is not negative.
    Speed {
        /// The transfer speed.
        bytes_per_second: i64,
    },
    /// The speed and the remaining time.
    SpeedRemaining {
        /// The transfer speed; not negative.
        bytes_per_second: i64,
        /// The remaining time in milliseconds; not negative.
        remaining_milliseconds: i64,
    },
    /// One download finished.
    LineSucceeded(String),
    /// One download failed.
    LineFailed(String),
    /// Several downloads finished and none failed.
    AllSucceeded(usize),
    /// Several downloads failed and none finished.
    AllFailed(usize),
    /// Some downloads finished and some failed.
    Mixed {
        /// The downloads that finished.
        finished: usize,
        /// The downloads that failed.
        failed: usize,
    },
    /// No more is known.
    Unknown,
    /// The address is banned.
    IpBanned,
    /// The funds do not cover original images.
    InsufficientFunds,
    /// The image quota is exhausted.
    QuotaExceeded,
    /// What the quota notification explains.
    QuotaExceededText,
    /// A text that is shown as it is: a title or a message of the site.
    Verbatim(String),
}

/// How the notification looks beyond its title and text.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Style {
    /// The plain content.
    Plain,
    /// The text expands to its full length.
    BigText(Text),
    /// A list of lines under a title.
    Inbox {
        /// The title of the expanded notification.
        title: Text,
        /// The lines, in order.
        lines: Vec<Text>,
    },
}

/// The progress bar of a notification.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Progress {
    /// The value that fills the bar.
    pub max: i32,
    /// The current value.
    pub current: i32,
    /// Whether the bar only shows that something happens.
    pub indeterminate: bool,
}

/// What the notification is for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Category {
    /// A running operation.
    Progress,
    /// A failure.
    Error,
    /// None of these.
    None,
}

/// The icon of a notification.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Icon {
    /// The system's download arrow.
    Downloading,
    /// The system's finished-download mark.
    Downloaded,
    /// A warning triangle.
    Warning,
}

/// What a tap on a notification or one of its actions does.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Intent {
    /// Stops every download.
    StopAll,
    /// Clears what the notification of ended downloads counts.
    Clear,
    /// Opens the downloads screen, at one gallery when it is given. With
    /// `clear`, what the notification of ended downloads counts is cleared too.
    OpenDownloads {
        /// The gallery to show.
        gallery_id: Option<i64>,
        /// Whether to clear the notification of ended downloads.
        clear: bool,
    },
}

/// One action button of a notification.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Action {
    /// The button's text.
    pub text: Text,
    /// What it does.
    pub intent: Intent,
}

/// One notification.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Notification {
    /// Which of the three notifications it is.
    pub slot: Slot,
    /// The icon.
    pub icon: Icon,
    /// The title.
    pub title: Option<Text>,
    /// The text under the title.
    pub text: Option<Text>,
    /// The small text beside the title.
    pub sub_text: Option<String>,
    /// The progress bar.
    pub progress: Option<Progress>,
    /// The expanded form.
    pub style: Style,
    /// The action buttons.
    pub actions: Vec<Action>,
    /// What a tap does.
    pub content: Option<Intent>,
    /// What dismissing the notification does.
    pub delete: Option<Intent>,
    /// Whether the user cannot dismiss it.
    pub ongoing: bool,
    /// Whether a tap dismisses it.
    pub auto_cancel: bool,
    /// Whether the time of posting is shown, taken when it is posted.
    pub show_time: bool,
    /// The number the notification shows (the downloads that ended).
    pub number: Option<usize>,
    /// What the notification is for.
    pub category: Category,
}

/// What the platform does with a notification.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Operation {
    /// Posts the notification when the user allows notifications.
    Notify(Notification),
    /// Shows the notification as the foreground service's.
    Foreground(Notification),
    /// Removes the notification of the slot.
    Cancel(Slot),
}

/// Turns the manager's events into notification operations.
#[derive(Debug)]
pub struct Notifier {
    downloading: Notification,
    summary: Summary,
    fatal: Notification,
}

impl Default for Notifier {
    fn default() -> Self {
        Self::new()
    }
}

impl Notifier {
    /// A notifier with nothing to report.
    #[must_use]
    pub fn new() -> Self {
        Self {
            downloading: downloading::initial(),
            summary: Summary::default(),
            fatal: fatal::initial(),
        }
    }

    /// The notification the foreground service starts with: the service's
    /// name and an indeterminate bar.
    #[must_use]
    pub fn created(&mut self) -> Operation {
        downloading::waiting(&mut self.downloading);
        Operation::Foreground(self.downloading.clone())
    }

    /// The operations `event` asks for; `prefer_japanese` selects the title
    /// shown for a download.
    pub fn handle(&mut self, event: &Event, prefer_japanese: bool) -> Vec<Operation> {
        match event {
            Event::Fatal(fatal) => {
                fatal::update(&mut self.fatal, fatal);
                vec![Operation::Notify(self.fatal.clone())]
            }
            Event::Started(item) => {
                downloading::started(&mut self.downloading, item, prefer_japanese);
                vec![Operation::Foreground(self.downloading.clone())]
            }
            Event::Progress(item) => {
                downloading::progress(&mut self.downloading, item, prefer_japanese);
                vec![Operation::Foreground(self.downloading.clone())]
            }
            Event::Finished(item) => self.ended(item, prefer_japanese),
            Event::Cancelled(_) => vec![Operation::Cancel(Slot::Downloading)],
            Event::Changed(_) | Event::Removed(_) => Vec::new(),
        }
    }

    fn ended(&mut self, item: &Item, prefer_japanese: bool) -> Vec<Operation> {
        let notification = self.summary.record(item, prefer_japanese);
        vec![
            Operation::Cancel(Slot::Downloading),
            Operation::Notify(notification),
        ]
    }

    /// Forgets the downloads the notification of ended downloads counts.
    pub fn clear(&mut self) {
        self.summary = Summary::default();
    }

    /// The downloads the notification of ended downloads counts.
    #[cfg(test)]
    pub(crate) fn summary(&self) -> &Summary {
        &self.summary
    }
}

#[cfg(test)]
mod tests;
