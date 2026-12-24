//! The cards of the download list.

use std::collections::{HashMap, HashSet};

use ehviewer_domain::download::DownloadState;
use ehviewer_thumbnail::request::Request;

use super::view::{Button, Card, Status};
use crate::env::DownloadItem;

/// The card of `item`; `reads` holds the page the reader stopped at of each
/// gallery, when progress shows, and `newer` the galleries that have a newer
/// version.
pub(super) fn card(
    item: &DownloadItem,
    japanese_title: bool,
    ex_hentai: bool,
    checked: bool,
    reads: &HashMap<i64, i32>,
    newer: &HashSet<i64>,
) -> Card {
    let gallery = item.summary();
    let read = reads
        .get(&item.gid())
        .copied()
        .filter(|page| *page > 0)
        .map(|page| page + 1);
    Card {
        thumbnail: Request::gallery(&gallery.thumbnail_key, ex_hentai, None),
        title: item.title(japanese_title).to_owned(),
        state: item.state,
        status: status(item),
        read,
        button: match item.state {
            DownloadState::Waiting | DownloadState::Downloading => Button::Stop,
            DownloadState::Finished => Button::Done,
            _ => Button::Start,
        },
        checked,
        newer: newer.contains(&item.gid()),
        gallery,
    }
}

fn status(item: &DownloadItem) -> Status {
    match item.state {
        DownloadState::Invalid => Status::Invalid,
        DownloadState::None => Status::NotStarted,
        DownloadState::Waiting => Status::Waiting,
        DownloadState::Failed => Status::Failed {
            legacy: item.legacy,
        },
        DownloadState::Finished => Status::Finished {
            pages: item.gallery.pages,
        },
        DownloadState::Downloading if item.total <= 0 || item.finished < 0 => Status::Preparing,
        DownloadState::Downloading => Status::Transferring {
            finished: item.finished,
            total: item.total,
            speed: item.speed.max(0),
        },
    }
}
