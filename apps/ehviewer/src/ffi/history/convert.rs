//! The history screen's view data as the records of the surface.

use ehviewer_i18n::{Arg, Catalog, Str};
use ehviewer_screens::history::{Body, Dialog, EmptyHint, HistoryModel, Notice, Row};

use super::super::gallery_list::{GalleryItem, ListLayout, actions_snapshot, gallery_item};
use super::super::list_search::{SuggestionRow, SuggestionSource};
use super::records::{HistoryBar, HistoryBody, HistoryDialog, HistorySnapshot};
use ehviewer_screens::gallery_list::{Suggestion, SuggestionKind};

fn text(catalog: Catalog, key: Str) -> String {
    catalog.text(key).to_owned()
}

fn format(catalog: Catalog, key: Str, argument: Arg<'_>) -> String {
    catalog.format(key, &[argument]).unwrap_or_default()
}

fn suggestion(row: &Suggestion) -> SuggestionRow {
    SuggestionRow {
        source: match row.kind {
            SuggestionKind::History => SuggestionSource::History,
            _ => SuggestionSource::Tag,
        },
        keyword: row.keyword.clone(),
        hint: row.hint.clone(),
    }
}

fn item(model: &HistoryModel, row: &Row, japanese_title: bool) -> GalleryItem {
    let pages = row.pages.map(|pages| match pages.read {
        Some(read) => format!("{read}/{}P", pages.total),
        None => format!("{}P", pages.total),
    });
    let badge = row.pages.map(|pages| pages.total.to_string());
    gallery_item(
        &row.gallery,
        japanese_title,
        model.downloaded(row.gallery.gallery_id),
        pages,
        badge,
    )
}

fn dialog(catalog: Catalog, dialog: &Dialog) -> HistoryDialog {
    match dialog {
        Dialog::ConfirmClear => HistoryDialog::ConfirmClear {
            message: text(catalog, Str::ClearAllHistory),
            confirm: text(catalog, Str::ClearAll),
        },
        Dialog::DeleteSearch { keyword } => HistoryDialog::DeleteSearch {
            message: format(catalog, Str::DeleteSearchHistory, Arg::Text(keyword)),
            confirm: text(catalog, Str::Delete),
        },
    }
}

/// The snapshot of `model` in the texts of `catalog`.
pub(super) fn snapshot(model: &HistoryModel, catalog: Catalog) -> HistorySnapshot {
    let view = model.view();
    let display = model.display();
    let title = text(catalog, Str::History);
    HistorySnapshot {
        search_hint: format(catalog, Str::SearchBarHint, Arg::Text(&title)),
        title,
        body: match &view.body {
            Body::Loading => HistoryBody::Spinner,
            Body::Failed(failure) => HistoryBody::Failed {
                message: failure.message().to_owned(),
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
        items: view
            .rows
            .iter()
            .map(|row| item(model, row, display.japanese_title))
            .collect(),
        loading_more: view.loading_more,
        layout: ListLayout {
            grid: false,
            thumb_columns: 1,
            wide_columns: display.wide_columns,
            thumb_size: u32::try_from(display.thumb_size).unwrap_or_default(),
        },
        animate_items: view.animate_items,
        bar: HistoryBar {
            expanded: view.search_bar.expanded,
            text: view.search_text,
            suggestions: view.search_bar.suggestions.iter().map(suggestion).collect(),
            image_search_offered: view.search_bar.image_search_offered,
        },
        dialog: view.dialog.as_ref().map(|asked| dialog(catalog, asked)),
        notice: view.notice.as_ref().map(|shown| match shown {
            Notice::Failed(failure) => failure.message().to_owned(),
        }),
        actions: actions_snapshot(catalog, &view.actions),
    }
}
