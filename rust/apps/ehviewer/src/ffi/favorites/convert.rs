//! The favorites screen's view data as the records of the surface.

use ehviewer_domain::catalog_state::seek_days;
use ehviewer_i18n::{Arg, Catalog, Str};
use ehviewer_screens::favorites::{Dialog, FabAction, FavoritesModel, Name, Notice, Title};

use super::super::access::text;
use super::super::gallery_list::convert::{actions_snapshot, item, layout, list_body, list_footer};
use super::super::list_search::convert::{account, bar_snapshot, delete_search};
use super::super::rows::Held;
use super::super::version_check;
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
    let Some(keyword) = &title.keyword else {
        return name;
    };
    catalog
        .format(
            Str::FavoritesTitle2,
            &[Arg::Text(&name), Arg::Text(keyword)],
        )
        .unwrap_or(name)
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
        FabAction::CheckVersions => FavoritesFab::CheckVersions,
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
        Dialog::DeleteSearch { keyword } => {
            let (message, confirm) = delete_search(catalog, keyword);
            FavoritesDialog::DeleteSearch { message, confirm }
        }
    }
}

pub(super) fn snapshot(
    model: &FavoritesModel,
    catalog: Catalog,
    now_millis: i64,
    held: Held,
) -> FavoritesSnapshot {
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
        let mut shown = item(model.downloaded(gid), read, row, display);
        shown.newer = version_check::mark(catalog, model.has_newer(gid));
        FavoritesItem {
            item: shown,
            note: row.gallery.favorite_note.clone(),
            checked: model.is_selected(gid),
        }
    });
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
        items,
        patch,
        refreshing: view.refreshing,
        scroll_resets: view.position.scroll_resets,
        search_bar_resets: view.position.search_bar_resets,
        selecting: view.selecting,
        fabs: view.fab.actions.iter().copied().map(fab).collect(),
        fabs_hidden: view.fab.hidden,
        fabs_expanded: view.fab.expanded,
        check_versions: text(catalog, Str::CheckNewerVersions),
        check: view
            .check
            .map(|progress| version_check::snapshot(catalog, progress)),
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
        account: account(catalog, model.account_view()),
        notice: view.notice.as_ref().map(|shown| match shown {
            Notice::Failed(failure) => failure.text(catalog),
            Notice::VersionCheck(outcome) => version_check::notice(catalog, outcome),
        }),
        actions: actions_snapshot(catalog, &view.actions),
    }
}
