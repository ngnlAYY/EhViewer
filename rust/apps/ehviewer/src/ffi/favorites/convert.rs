//! The favorites screen's view data as the records of the surface.

use ehviewer_domain::catalog_state::seek_days;
use ehviewer_i18n::{Arg, Catalog, Str};
use ehviewer_screens::favorites::{Dialog, FabAction, FavoritesModel, Name, Notice, Title};

use super::super::access::text;
use super::super::gallery_list::convert::{actions_snapshot, item, layout, list_body, list_footer};
use super::super::list_search::convert::{account, bar_snapshot};
use super::records::{
    FavoritesDialog, FavoritesFab, FavoritesItem, FavoritesSheetRow, FavoritesSnapshot,
};

fn name_text(catalog: Catalog, name: &Name) -> String {
    match name {
        Name::Local => text(catalog, Str::LocalFavorites),
        Name::Cloud => text(catalog, Str::CloudFavorites),
        Name::Category(name) => name.clone(),
    }
}

fn title_text(catalog: Catalog, title: &Title) -> String {
    let name = name_text(catalog, &title.name);
    let key = if title.keyword.is_some() {
        Str::FavoritesTitle2
    } else {
        Str::FavoritesTitle
    };
    let mut args = vec![Arg::Text(&name)];
    if let Some(keyword) = &title.keyword {
        args.push(Arg::Text(keyword));
    }
    catalog.format(key, &args).unwrap_or(name)
}

fn fab(action: FabAction) -> FavoritesFab {
    match action {
        FabAction::Shuffle => FavoritesFab::Shuffle,
        FabAction::GoTo => FavoritesFab::GoTo,
        FabAction::Refresh => FavoritesFab::Refresh,
        FabAction::LastPage => FavoritesFab::LastPage,
        FabAction::SelectAll => FavoritesFab::SelectAll,
        FabAction::Download => FavoritesFab::Download,
        FabAction::Delete => FavoritesFab::Delete,
        FabAction::Move => FavoritesFab::Move,
    }
}

fn dialog(catalog: Catalog, dialog: &Dialog, now_millis: i64) -> FavoritesDialog {
    match dialog {
        Dialog::Date => {
            let days = seek_days(now_millis);
            FavoritesDialog::Date {
                title: text(catalog, Str::GoTo),
                first_day: *days.start(),
                last_day: *days.end(),
            }
        }
        Dialog::ConfirmDelete { count } => FavoritesDialog::ConfirmDelete {
            title: text(catalog, Str::DeleteFavoritesDialogTitle),
            message: catalog
                .format(
                    Str::DeleteFavoritesDialogMessage,
                    &[Arg::Int(i64::try_from(*count).unwrap_or(i64::MAX))],
                )
                .unwrap_or_default(),
        },
        Dialog::Move { destinations } => FavoritesDialog::Move {
            title: text(catalog, Str::MoveFavoritesDialogTitle),
            rows: destinations
                .iter()
                .map(|destination| name_text(catalog, &destination.name))
                .collect(),
        },
        Dialog::DeleteSearch { keyword } => FavoritesDialog::DeleteSearch {
            message: catalog
                .format(Str::DeleteSearchHistory, &[Arg::Text(keyword)])
                .unwrap_or_default(),
            confirm: text(catalog, Str::Delete),
        },
    }
}

/// The snapshot of `model` in the texts of `catalog`.
pub(super) fn snapshot(
    model: &FavoritesModel,
    catalog: Catalog,
    now_millis: i64,
) -> FavoritesSnapshot {
    let view = model.meta_view();
    let display = model.display();
    let hint_name = name_text(catalog, &view.search.hint);
    FavoritesSnapshot {
        title: title_text(catalog, &view.title),
        search_hint: catalog
            .format(Str::SearchBarHint, &[Arg::Text(&hint_name)])
            .unwrap_or(hint_name),
        bar: bar_snapshot(catalog, view.search.bar, view.search.text),
        layout: layout(display),
        body: list_body(&view.body, text(catalog, Str::GalleryListEmptyHit), catalog),
        footer: list_footer(&view.footer, catalog),
        items: model
            .rows()
            .iter()
            .map(|row| {
                let gid = row.gallery.gallery_id;
                FavoritesItem {
                    item: item(
                        model.downloaded_cached(gid),
                        if display.show_progress {
                            model.read_progress_cached(gid)
                        } else {
                            None
                        },
                        row,
                        display,
                    ),
                    note: row.gallery.favorite_note.clone(),
                    checked: model.is_selected(gid),
                }
            })
            .collect(),
        refreshing: view.refreshing,
        keep_on_refresh: view.position.keep_on_refresh,
        scroll_resets: view.position.scroll_resets,
        search_bar_resets: view.position.search_bar_resets,
        selecting: view.selecting,
        drawer_swipe: view.drawer_swipe,
        fabs: view.fab.actions.iter().copied().map(fab).collect(),
        fabs_hidden: view.fab.hidden,
        fabs_expanded: view.fab.expanded,
        sheet_title: text(catalog, Str::Collections),
        sheet: view
            .sheet
            .iter()
            .map(|row| FavoritesSheetRow {
                category: row.category.id(),
                name: name_text(catalog, &row.name),
                count: row.count.to_string(),
                selected: row.selected,
            })
            .collect(),
        dialog: view
            .dialog
            .as_ref()
            .map(|asked| dialog(catalog, asked, now_millis)),
        account: account(catalog, model.account().view()),
        notice: view.notice.as_ref().map(|shown| match shown {
            Notice::Failed(failure) => failure.text(catalog),
        }),
        actions: actions_snapshot(catalog, &view.actions),
    }
}
