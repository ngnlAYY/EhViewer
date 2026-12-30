//! The notification of the downloads that ended.

use std::collections::BTreeMap;

use super::{Category, Icon, Intent, Notification, Slot, Style, Text};
use crate::item::Item;
use ehviewer_domain::download::DownloadState;

/// The most lines of the list of ended downloads. A notification shows fewer,
/// and one that holds thousands of titles is too large to be posted.
const MAX_LINES: usize = 25;

/// The downloads that ended since the notification was cleared: each
/// gallery's title and whether it finished.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Summary {
    ended: BTreeMap<i64, (bool, String)>,
}

impl Summary {
    #[must_use]
    pub fn downloaded(&self) -> usize {
        self.ended.len()
    }

    #[must_use]
    pub fn finished(&self) -> usize {
        self.ended
            .values()
            .filter(|(finished, _)| *finished)
            .count()
    }

    #[must_use]
    pub fn failed(&self) -> usize {
        self.downloaded() - self.finished()
    }

    /// Counts the end of `item` and returns the notification that reports
    /// every download that ended. A download that ends again replaces its
    /// earlier end.
    pub(super) fn record(&mut self, item: &Item, prefer_japanese: bool) -> Notification {
        let finished = item.state == DownloadState::Finished;
        self.ended.insert(
            item.gid(),
            (finished, item.title(prefer_japanese).to_owned()),
        );
        self.notification()
    }

    fn notification(&self) -> Notification {
        let (finished, failed) = (self.finished(), self.failed());
        let (text, listed) = if finished != 0 && failed == 0 {
            if finished == 1 {
                (self.first(Text::LineSucceeded), false)
            } else {
                (Text::AllSucceeded(finished), true)
            }
        } else if finished == 0 && failed != 0 {
            if failed == 1 {
                (self.first(Text::LineFailed), false)
            } else {
                (Text::AllFailed(failed), true)
            }
        } else {
            (Text::Mixed { finished, failed }, true)
        };
        let style = if listed {
            Style::Inbox {
                title: Text::DownloadsDone,
                lines: self
                    .ended
                    .values()
                    .take(MAX_LINES)
                    .map(|(finished, title)| {
                        if *finished {
                            Text::LineSucceeded(title.clone())
                        } else {
                            Text::LineFailed(title.clone())
                        }
                    })
                    .collect(),
            }
        } else {
            Style::Plain
        };
        Notification {
            slot: Slot::Downloaded,
            icon: Icon::Downloaded,
            title: Some(Text::DownloadsDone),
            text: Some(text),
            sub_text: None,
            progress: None,
            style,
            actions: Vec::new(),
            content: Some(Intent::OpenDownloads { clear: true }),
            delete: Some(Intent::Clear),
            ongoing: false,
            auto_cancel: true,
            show_time: true,
            number: Some(self.downloaded()),
            category: Category::None,
        }
    }

    /// The line of the only download that ended.
    fn first(&self, line: fn(String) -> Text) -> Text {
        self.ended
            .values()
            .next()
            .map_or(Text::Unknown, |(_, title)| line(title.clone()))
    }
}
