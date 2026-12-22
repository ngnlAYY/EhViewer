//! The gallery list's view data as the records of the surface.

use ehviewer_domain::catalog_state::seek_days;
use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_domain::entry_actions::{LOCAL_FAVORITED, NOT_FAVORITED};
use ehviewer_domain::gallery_rules::{category_name, suitable_title};
use ehviewer_i18n::{Arg, Catalog, Str};
use ehviewer_screens::env::{ListDisplay, LoadError};
use ehviewer_screens::gallery_actions::{self, Choice, NOTE_LIMIT, Sheet};
use ehviewer_screens::gallery_list::{Body, Dialog, Fab, Footer, GalleryListModel, Row, Title};

use super::super::access::{narrow, text};
use super::super::appearance::CategoryColor;
use super::super::images::ThumbnailKey;
use super::super::rows::Held;
use super::records::{
    ActionRow, ActionSheet, ActionsSnapshot, ChoiceRow, GalleryAction, GalleryItem,
    GalleryListSnapshot, ListBody, ListDialog, ListFab, ListFooter, ListLayout, ToplistChoice,
    ToplistSheet,
};
use ehviewer_screens::gallery_list::{Mode, PageRejection};

pub(super) fn title_text(catalog: Catalog, title: &Title) -> String {
    match title {
        Title::WhatsHot => text(catalog, Str::WhatsHot),
        Title::AllTime => text(catalog, Str::ToplistAlltime),
        Title::PastYear => text(catalog, Str::ToplistPastyear),
        Title::PastMonth => text(catalog, Str::ToplistPastmonth),
        Title::Yesterday => text(catalog, Str::ToplistYesterday),
        Title::Tag(text) | Title::Uploader(text) | Title::Keyword(text) => text.clone(),
        Title::AppName => text(catalog, Str::AppName),
        Title::Homepage => text(catalog, Str::Homepage),
        Title::Subscription => text(catalog, Str::Subscription),
        Title::Category(category) => category_name(*category).to_owned(),
        Title::None => String::new(),
    }
}

pub(in crate::ffi) fn error_text(catalog: Catalog, error: &LoadError, empty: String) -> String {
    match error {
        LoadError::NoHits => empty,
        LoadError::Failed(failure) => failure.text(catalog),
    }
}

/// The rows of a label question: the default group, then `labels`.
pub(in crate::ffi) fn label_rows(catalog: Catalog, labels: &[String]) -> Vec<String> {
    std::iter::once(text(catalog, Str::DefaultDownloadLabelName))
        .chain(labels.iter().cloned())
        .collect()
}

fn choice(catalog: Catalog, choice: Choice) -> ActionRow {
    let (action, key) = match choice {
        Choice::Read => (GalleryAction::Read, Str::Read),
        Choice::Download => (GalleryAction::Download, Str::Download),
        Choice::DeleteDownload => (GalleryAction::DeleteDownload, Str::DeleteDownloads),
        Choice::Favorite => (GalleryAction::Favorite, Str::AddToFavourites),
        Choice::Unfavorite => (GalleryAction::Unfavorite, Str::RemoveFromFavourites),
        Choice::Move => (GalleryAction::Move, Str::DownloadMoveDialogTitle),
    };
    ActionRow {
        action,
        label: text(catalog, key),
    }
}

pub(in crate::ffi) fn sheet(catalog: Catalog, sheet: &Sheet) -> ActionSheet {
    match sheet {
        Sheet::Actions { title, actions } => ActionSheet::Menu {
            title: title.clone(),
            rows: actions
                .iter()
                .map(|action| choice(catalog, *action))
                .collect(),
        },
        Sheet::DownloadLabel { labels: names } => ActionSheet::DownloadLabel {
            title: text(catalog, Str::Download),
            rows: label_rows(catalog, names),
            remember_text: text(catalog, Str::RememberDownloadLabel),
        },
        Sheet::FavoriteSlot {
            names,
            remove_row,
            current,
            note,
        } => {
            let mut rows = Vec::new();
            if *remove_row {
                rows.push(ChoiceRow {
                    label: text(catalog, Str::RemoveFromFavourites),
                    selected: false,
                });
            }
            rows.push(ChoiceRow {
                label: text(catalog, Str::LocalFavorites),
                selected: *current == LOCAL_FAVORITED,
            });
            rows.extend(names.iter().enumerate().map(|(index, name)| ChoiceRow {
                label: name.clone(),
                selected: usize::try_from(*current).is_ok_and(|slot| slot == index),
            }));
            ActionSheet::FavoriteSlot {
                title: text(catalog, Str::AddFavoritesDialogTitle),
                rows,
                removal: *remove_row,
                note_hint: text(catalog, Str::FavoriteNote),
                note: note.clone(),
                note_limit: narrow(NOTE_LIMIT),
            }
        }
        Sheet::ConfirmRemove {
            title,
            remove_files,
        } => ActionSheet::ConfirmRemove {
            title: text(catalog, Str::DownloadRemoveDialogTitle),
            message: match catalog.format(Str::DownloadRemoveDialogMessage, &[Arg::Text(title)]) {
                Ok(message) => message,
                Err(_) => title.clone(),
            },
            files_text: text(catalog, Str::DownloadRemoveDialogCheckText),
            files: *remove_files,
        },
        Sheet::MoveLabel { labels: names } => ActionSheet::MoveLabel {
            title: text(catalog, Str::DownloadMoveDialogTitle),
            rows: label_rows(catalog, names),
        },
    }
}

pub(in crate::ffi) fn notice(catalog: Catalog, notice: &gallery_actions::Notice) -> String {
    use gallery_actions::Notice;
    let key = match notice {
        Notice::Added => Str::AddedToDownloadList,
        Notice::Favorited => Str::AddToFavoriteSuccess,
        Notice::FavoriteFailed => Str::AddToFavoriteFailure,
        Notice::Unfavorited => Str::RemoveFromFavoriteSuccess,
        Notice::UnfavoriteFailed => Str::RemoveFromFavoriteFailure,
        Notice::Failed(failure) => return failure.text(catalog),
    };
    text(catalog, key)
}

/// The dialog in the texts of `catalog`; a date dialog offers the days
/// `seek_days` gives at `now_millis`.
pub(super) fn dialog(catalog: Catalog, dialog: &Dialog, now_millis: i64) -> Option<ListDialog> {
    match dialog {
        Dialog::Page {
            current,
            pages,
            rejection,
        } => Some(ListDialog::Page {
            title: text(catalog, Str::GoTo),
            hint: catalog
                .format(
                    Str::GoToHint,
                    &[Arg::Int(i64::from(*current)), Arg::Int(i64::from(*pages))],
                )
                .unwrap_or_default(),
            error: rejection.map(|rejection| match rejection {
                PageRejection::InvalidNumber => text(catalog, Str::ErrorInvalidNumber),
                PageRejection::OutOfRange => text(catalog, Str::ErrorOutOfRange),
            }),
        }),
        Dialog::Date => {
            let days = seek_days(now_millis);
            Some(ListDialog::Date {
                title: text(catalog, Str::GoTo),
                first_day: *days.start(),
                last_day: *days.end(),
            })
        }
        _ => None,
    }
}

/// The gallery action sheet as the records of the surface.
pub(in crate::ffi) fn actions_snapshot(
    catalog: Catalog,
    view: &gallery_actions::View,
) -> ActionsSnapshot {
    ActionsSnapshot {
        sheet: view.sheet.as_ref().map(|asked| sheet(catalog, asked)),
        notice: view.notice.as_ref().map(|shown| notice(catalog, shown)),
    }
}

/// One row as the records of the surface show it; `read` is the page the
/// reader stopped at, counted from one, which leads the page count.
pub(in crate::ffi) fn item(
    downloaded: bool,
    read: Option<i32>,
    row: &Row,
    display: ListDisplay,
) -> GalleryItem {
    let gallery = &row.gallery;
    let pages = (display.show_pages && gallery.page_count > 0).then_some(gallery.page_count);
    let count = |total: i32| match read {
        Some(read) => format!("{read}/{total}"),
        None => total.to_string(),
    };
    gallery_item(
        gallery,
        display.japanese_title,
        downloaded,
        pages.map(|total| format!("{}P", count(total))),
        pages.map(count),
    )
}

/// One gallery as a row of a list: `pages` is the page count the list with
/// details shows and `badge_pages` the thumbnail grid's.
pub(in crate::ffi) fn gallery_item(
    gallery: &GalleryItemSummary,
    japanese_title: bool,
    downloaded: bool,
    pages: Option<String>,
    badge_pages: Option<String>,
) -> GalleryItem {
    #[allow(
        clippy::cast_precision_loss,
        reason = "thumbnail sizes are a few hundred pixels"
    )]
    let ratio = if gallery.thumbnail_height > 0 {
        gallery.thumbnail_width as f32 / gallery.thumbnail_height as f32
    } else {
        0.0
    };
    GalleryItem {
        gid: gallery.gallery_id,
        title: suitable_title(
            Some(&gallery.title),
            gallery.title_japanese.as_deref(),
            japanese_title,
        )
        .to_owned(),
        uploader: gallery.uploader.clone().unwrap_or_default(),
        disowned: gallery.disowned,
        rating: gallery.rating,
        badge: CategoryColor::of(gallery.category),
        favorite: gallery.favorite_slot != NOT_FAVORITED,
        favorite_text: gallery.favorite_name.clone(),
        downloaded,
        language: gallery.language.clone(),
        pages,
        badge_pages,
        posted: gallery.posted.clone(),
        thumbnail: thumbnail(gallery),
        thumbnail_ratio: ratio,
    }
}

/// What names the cover of `gallery` to the image loader.
pub(in crate::ffi) fn thumbnail(gallery: &GalleryItemSummary) -> ThumbnailKey {
    ThumbnailKey {
        key: gallery.thumbnail_key.clone(),
        gid: gallery.gallery_id,
    }
}

/// How the list lays out its rows under `display`.
pub(in crate::ffi) fn layout(display: ListDisplay) -> ListLayout {
    ListLayout {
        grid: display.grid,
        thumb_columns: u32::try_from(display.thumb_columns).unwrap_or(1).max(1),
        wide_columns: display.wide_columns,
        thumb_size: u32::try_from(display.thumb_size).unwrap_or_default(),
    }
}

/// What fills the list's area; `empty` is what an empty list says.
pub(in crate::ffi) fn list_body(body: &Body, empty: String, catalog: Catalog) -> ListBody {
    match body {
        Body::Spinner => ListBody::Spinner,
        Body::Failed(error) => ListBody::Failed {
            message: error_text(catalog, error, empty),
        },
        Body::Empty => ListBody::Empty { message: empty },
        Body::Rows => ListBody::Rows,
    }
}

/// What follows the last row.
pub(in crate::ffi) fn list_footer(footer: &Footer, catalog: Catalog) -> ListFooter {
    match footer {
        Footer::None => ListFooter::Nothing,
        Footer::Loading => ListFooter::Loading,
        Footer::Failed(error) => ListFooter::Failed {
            message: error_text(catalog, error, String::new()),
            retry_text: text(catalog, Str::ActionRetry),
        },
    }
}

/// The snapshot of `model` in the texts of `catalog`.
pub(super) fn snapshot(
    model: &GalleryListModel,
    catalog: Catalog,
    now_millis: i64,
    held: Held,
) -> GalleryListSnapshot {
    let view = model.view();
    let display = model.display();
    let rows = model.rows();
    let (patch, items) = held.patch(model.row_changes(), rows.len(), |index| {
        let row = &rows[index];
        let gid = row.gallery.gallery_id;
        let read = if display.show_progress {
            model.read_progress(gid)
        } else {
            None
        };
        item(model.downloaded(gid), read, row, display)
    });
    let empty = text(
        catalog,
        if view.mode == Mode::Subscription {
            Str::GalleryListEmptyHitSubscription
        } else {
            Str::GalleryListEmptyHit
        },
    );
    GalleryListSnapshot {
        title: title_text(catalog, &view.title),
        search_hint: text(
            catalog,
            match view.search_hint {
                ehviewer_screens::gallery_list::SearchHint::EHentai => {
                    Str::GalleryListSearchBarHintEHentai
                }
                ehviewer_screens::gallery_list::SearchHint::ExHentai => {
                    Str::GalleryListSearchBarHintExhentai
                }
            },
        ),
        layout: layout(display),
        body: list_body(&view.body, empty, catalog),
        footer: list_footer(&view.footer, catalog),
        items,
        patch,
        refreshing: view.refreshing,
        pull_offered: view.pull_offered,
        scroll_resets: view.scroll_resets,
        fabs: view
            .fabs
            .buttons
            .iter()
            .map(|fab| match fab {
                Fab::Shuffle => ListFab::Shuffle,
                Fab::Refresh => ListFab::Refresh,
                Fab::GoTo => ListFab::GoTo,
                Fab::LastPage => ListFab::LastPage,
            })
            .collect(),
        fabs_hidden: view.fabs.hidden,
        fabs_expanded: view.fabs.expanded,
        dialog: view
            .dialog
            .as_ref()
            .and_then(|asked| dialog(catalog, asked, now_millis)),
        toplists: view.toplists.as_ref().map(|entries| ToplistSheet {
            title: text(catalog, Str::Toplist),
            choices: entries
                .iter()
                .map(|entry| ToplistChoice {
                    keyword: entry.keyword.to_owned(),
                    title: title_text(catalog, &entry.title),
                    selected: entry.selected,
                })
                .collect(),
        }),
        actions: actions_snapshot(catalog, &view.actions),
    }
}
