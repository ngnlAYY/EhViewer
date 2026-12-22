//! The notification of an event pane.

/// The identifier and the name of the notification channel.
pub const CHANNEL_ID: &str = "DailyCheckNotification";

/// `NotificationManagerCompat.IMPORTANCE_LOW`, the importance of the channel.
pub const CHANNEL_IMPORTANCE: i32 = 2;

/// The identifier the notification is posted under; a new notice replaces the
/// previous one. It is none of the download notifications' identifiers, which
/// would replace or remove the notice.
pub const NOTIFICATION_ID: i32 = 4;

/// An event pane ready to post. The notification closes when tapped, shows the
/// whole text in the big-text style and opens `link` when it has one.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Notice<T> {
    /// The text of the pane with its markup read by the platform.
    pub text: T,
    /// The target of the first link in the text.
    pub link: Option<String>,
}
