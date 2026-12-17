//! The cards of the download list.

use std::collections::HashMap;

use ehviewer_domain::download::DownloadState;
use ehviewer_thumbnail::request::Request;

use super::view::{Button, Card, Status};
use crate::env::DownloadItem;

/// A byte count as text: whole bytes below 1 KiB, else one decimal and a
/// binary unit, rounded half up.
#[must_use]
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    reason = "the count is shown with one decimal"
)]
pub fn byte_count(bytes: i64) -> String {
    const UNITS: [char; 6] = ['K', 'M', 'G', 'T', 'P', 'E'];
    let mut value = bytes as f64;
    let mut unit = None;
    while value >= 1024.0 && unit.is_none_or(|unit| unit + 1 < UNITS.len()) {
        unit = Some(unit.map_or(0, |unit| unit + 1));
        value /= 1024.0;
    }
    match unit {
        None => format!("{bytes} B"),
        Some(unit) => {
            let tenths = (value * 10.0).round() as i64;
            format!("{}.{} {}iB", tenths / 10, tenths % 10, UNITS[unit])
        }
    }
}

/// The card of `item`; `read` is the page the reader stopped at, when
/// progress shows.
pub(super) fn card(
    item: &DownloadItem,
    japanese_title: bool,
    ex_hentai: bool,
    checked: bool,
    reads: &HashMap<i64, i32>,
) -> Card {
    let gallery = item.summary();
    Card {
        thumbnail: Request::gallery(&gallery.thumbnail_key, ex_hentai, None),
        title: item.title(japanese_title).to_owned(),
        state: item.state,
        status: status(item, reads),
        button: match item.state {
            DownloadState::Waiting | DownloadState::Downloading => Button::Stop,
            DownloadState::Finished => Button::Done,
            _ => Button::Start,
        },
        checked,
        gallery,
    }
}

fn status(item: &DownloadItem, reads: &HashMap<i64, i32>) -> Status {
    match item.state {
        DownloadState::Invalid => Status::Invalid,
        DownloadState::None => Status::NotStarted,
        DownloadState::Waiting => Status::Waiting,
        DownloadState::Failed => Status::Failed {
            legacy: item.legacy,
        },
        DownloadState::Finished => Status::Finished {
            pages: item.gallery.pages,
            read: reads
                .get(&item.gid())
                .copied()
                .filter(|page| *page > 0)
                .map(|page| page + 1),
        },
        DownloadState::Downloading if item.total <= 0 || item.finished < 0 => Status::Preparing,
        DownloadState::Downloading => Status::Transferring {
            finished: item.finished,
            total: item.total,
            speed: format!("{}/S", byte_count(item.speed.max(0))),
        },
    }
}
