//! The history screen's view data as the records of the surface.

use ehviewer_i18n::{Arg, Catalog, Str};
use ehviewer_screens::history::{Body, Dialog, EmptyHint, HistoryModel, Notice, Row};

use super::super::gallery_list::convert::layout;
use super::super::gallery_list::{GalleryItem, ListLayout, actions_snapshot, gallery_item};
use super::super::list_search::convert::{bar_snapshot, delete_search};
use super::super::rows::Held;
use super::super::version_check;
use super::records::{HistoryBody, HistoryDialog, HistorySnapshot};
use crate::ffi::access::{format_one, text};

fn item(model: &HistoryModel, catalog: Catalog, row: &Row, japanese_title: bool) -> GalleryItem {
    let pages = row.pages.map(|pages| match pages.read {
        Some(read) => format!("{read}/{}P", pages.total),
        None => format!("{}P", pages.total),
    });
    let badge = row.pages.map(|pages| pages.total.to_string());
    let mut item = gallery_item(
        &row.gallery,
        japanese_title,
        model.downloaded(row.gallery.gallery_id),
        pages,
        badge,
    );
    item.newer = version_check::mark(catalog, model.has_newer(row.gallery.gallery_id));
    item
}

fn dialog(catalog: Catalog, dialog: &Dialog) -> HistoryDialog {
    match dialog {
        Dialog::ConfirmClear => HistoryDialog::ConfirmClear {
            message: text(catalog, Str::ClearAllHistory),
            confirm: text(catalog, Str::ClearAll),
        },
        Dialog::DeleteSearch { keyword } => {
            let (message, confirm) = delete_search(catalog, keyword);
            HistoryDialog::DeleteSearch { message, confirm }
        }
    }
}

pub(super) fn snapshot(model: &HistoryModel, catalog: Catalog, held: Held) -> HistorySnapshot {
    let view = model.view();
    let display = model.display();
    let rows = model.rows();
    let (patch, items) = held.patch(model.row_changes(), rows.len(), |index| {
        item(model, catalog, &rows[index], display.japanese_title)
    });
    let title = text(catalog, Str::History);
    HistorySnapshot {
        search_hint: format_one(catalog, Str::SearchBarHint, Arg::Text(&title)),
        title,
        body: match &view.body {
            Body::Loading => HistoryBody::Spinner,
            Body::Failed(failure) => HistoryBody::Failed {
                message: failure.text(catalog),
            },
            Body::Empty(hint) => HistoryBody::Empty {
                message: text(
                    catalog,
                    match hint {
                        EmptyHint::NoHistory => Str::NoHistory,
                        EmptyHint::NoMatch => Str::GalleryListEmptyHit,
                    },
                ),
            },
            Body::Rows => HistoryBody::Rows,
        },
        items,
        patch,
        loading_more: view.loading_more,
        layout: ListLayout {
            grid: false,
            thumb_columns: 1,
            ..layout(display)
        },
        bar: bar_snapshot(catalog, view.search_bar, view.search_text),
        check_versions: text(catalog, Str::CheckNewerVersions),
        check: view
            .check
            .map(|progress| version_check::snapshot(catalog, progress)),
        dialog: view.dialog.as_ref().map(|asked| dialog(catalog, asked)),
        notice: view.notice.as_ref().map(|shown| match shown {
            Notice::Failed(failure) => failure.text(catalog),
            Notice::VersionCheck(outcome) => version_check::notice(catalog, outcome),
        }),
        actions: actions_snapshot(catalog, &view.actions),
    }
}
