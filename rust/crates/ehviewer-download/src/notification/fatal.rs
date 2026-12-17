//! The notification of a failure the user must act on.

use ehviewer_spider::Fatal;

use super::{Category, Icon, Notification, Slot, Style, Text};

/// The notification before any failure.
pub(super) fn initial() -> Notification {
    Notification {
        slot: Slot::Fatal,
        icon: Icon::Warning,
        title: None,
        text: None,
        sub_text: None,
        progress: None,
        style: Style::Plain,
        actions: Vec::new(),
        content: None,
        delete: None,
        ongoing: false,
        auto_cancel: true,
        show_time: false,
        number: None,
        category: Category::Error,
    }
}

/// The title and text of `fatal`.
pub(super) fn update(notification: &mut Notification, fatal: &Fatal) {
    let (title, text) = match fatal {
        Fatal::IpBanned(message) => (Text::IpBanned, Text::Verbatim(message.clone())),
        Fatal::InsufficientGp => (Text::InsufficientFunds, Text::Verbatim(fatal.to_string())),
        Fatal::QuotaExceeded => (Text::QuotaExceeded, Text::QuotaExceededText),
    };
    notification.show_time = true;
    notification.title = Some(title);
    notification.style = Style::BigText(text.clone());
    notification.text = Some(text);
}
