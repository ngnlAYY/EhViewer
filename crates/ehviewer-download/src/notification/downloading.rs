//! The notification of the running download.

use super::{Action, Category, Icon, Intent, Notification, Progress, Slot, Style, Text};
use crate::item::Item;

/// The notification before anything runs.
pub(super) fn initial() -> Notification {
    Notification {
        slot: Slot::Downloading,
        icon: Icon::Downloading,
        title: None,
        text: None,
        sub_text: None,
        progress: None,
        style: Style::Plain,
        actions: vec![Action {
            text: Text::StopAll,
            intent: Intent::StopAll,
        }],
        content: None,
        delete: None,
        ongoing: true,
        auto_cancel: false,
        show_time: false,
        number: None,
        category: Category::Progress,
    }
}

const INDETERMINATE: Progress = Progress {
    max: 0,
    current: 0,
    indeterminate: true,
};

/// The service's name and an indeterminate bar.
pub(super) fn waiting(notification: &mut Notification) {
    notification.title = Some(Text::DownloadService);
    notification.text = None;
    notification.sub_text = None;
    notification.progress = Some(INDETERMINATE);
}

/// A download started: its title, an indeterminate bar, a tap that opens it.
pub(super) fn started(notification: &mut Notification, item: &Item, prefer_japanese: bool) {
    notification.title = Some(Text::Verbatim(item.title(prefer_japanese).to_owned()));
    notification.text = None;
    notification.sub_text = None;
    notification.progress = Some(INDETERMINATE);
    notification.content = Some(Intent::OpenDownloads {
        gallery_id: Some(item.gid()),
        clear: false,
    });
}

/// The speed, the remaining time and the pages stored.
pub(super) fn progress(notification: &mut Notification, item: &Item, prefer_japanese: bool) {
    let bytes_per_second = item.speed.max(0);
    let text = if item.remaining >= 0 {
        Text::SpeedRemaining {
            bytes_per_second,
            remaining_milliseconds: item.remaining,
        }
    } else {
        Text::Speed { bytes_per_second }
    };
    notification.title = Some(Text::Verbatim(item.title(prefer_japanese).to_owned()));
    notification.style = Style::BigText(text.clone());
    notification.text = Some(text);
    notification.sub_text = (item.total != -1 && item.finished != -1)
        .then(|| format!("{}/{}", item.finished, item.total));
    notification.progress = Some(Progress {
        max: item.total,
        current: item.finished,
        indeterminate: false,
    });
}
