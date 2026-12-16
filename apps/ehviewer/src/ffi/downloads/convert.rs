//! The downloads screen's view data as the records of the surface.

use ehviewer_domain::download::DownloadState;
use ehviewer_download::sort_mode::{SortField, SortMode, SortOrder};
use ehviewer_i18n::{Arg, Catalog, Str};
use ehviewer_screens::downloads::{
    Body, Button, Card, Dialog, DownloadsModel, Fab, FabAction, Group, LABEL_PREFIX, Layout,
    Notice, Rejection, Sheet, Status, Title, View,
};
use ehviewer_screens::env::FilterMode;

use super::super::appearance::CategoryColor;
use super::super::gallery_list::ListLayout;
use super::super::images::ThumbnailKey;
use super::records::{
    DownloadsBody, DownloadsButton, DownloadsCard, DownloadsDialog, DownloadsFab,
    DownloadsFabAction, DownloadsGroupKind, DownloadsGroupRow, DownloadsMenu, DownloadsProgress,
    DownloadsSearch, DownloadsSheet, DownloadsSnapshot,
};

/// The stored favorite slot of a gallery that is not a favorite.
const NOT_FAVORITED: i32 = -2;

fn text(catalog: Catalog, key: Str) -> String {
    catalog.text(key).to_owned()
}

fn with_text(catalog: Catalog, key: Str, argument: &str) -> String {
    catalog
        .format(key, &[Arg::Text(argument)])
        .unwrap_or_else(|_| argument.to_owned())
}

/// The name the downloads without a group go by.
fn ungrouped_name(catalog: Catalog, mode: FilterMode) -> String {
    text(
        catalog,
        match mode {
            FilterMode::Custom => Str::DefaultDownloadLabelName,
            FilterMode::Artist => Str::UnknownArtists,
        },
    )
}

fn title(catalog: Catalog, title: &Title) -> String {
    let group = match title {
        Title::All => text(catalog, Str::DownloadAll),
        Title::Ungrouped(mode) => ungrouped_name(catalog, *mode),
        Title::Group(name) => name.clone(),
    };
    with_text(catalog, Str::SceneDownloadTitle, &group)
}

fn status(catalog: Catalog, status: &Status) -> (String, DownloadsProgress) {
    let idle = |key: Str| (text(catalog, key), DownloadsProgress::Idle);
    match status {
        Status::Invalid => (String::new(), DownloadsProgress::Idle),
        Status::NotStarted => idle(Str::DownloadStateNone),
        Status::Waiting => idle(Str::DownloadStateWait),
        Status::Failed { legacy } if *legacy <= 0 => idle(Str::DownloadStateFailed),
        Status::Failed { legacy } => (
            catalog
                .format(Str::DownloadStateFailed2, &[Arg::Int(i64::from(*legacy))])
                .unwrap_or_default(),
            DownloadsProgress::Idle,
        ),
        Status::Finished { pages, read } => (
            read.map_or_else(|| format!("{pages}P"), |read| format!("{read}/{pages}P")),
            DownloadsProgress::Idle,
        ),
        Status::Preparing => (String::new(), DownloadsProgress::Preparing),
        Status::Transferring {
            finished,
            total,
            speed,
        } => {
            #[allow(
                clippy::cast_precision_loss,
                reason = "page counts are far below the float's exact range"
            )]
            let fraction = (*finished as f32 / *total as f32).clamp(0.0, 1.0);
            (
                String::new(),
                DownloadsProgress::Running {
                    counts: format!("{finished}/{total}"),
                    speed: speed.clone(),
                    fraction,
                },
            )
        }
    }
}

fn badge_pages(card: &Card) -> Option<String> {
    let pages = card.gallery.page_count;
    if pages <= 0 {
        return None;
    }
    Some(match card.status {
        Status::Finished {
            read: Some(read), ..
        } => format!("{read}/{pages}"),
        _ => pages.to_string(),
    })
}

fn card(catalog: Catalog, card: &Card) -> DownloadsCard {
    let gallery = &card.gallery;
    let (status, progress) = status(catalog, &card.status);
    DownloadsCard {
        gid: gallery.gallery_id,
        title: card.title.clone(),
        uploader: gallery.uploader.clone().unwrap_or_default(),
        disowned: gallery.disowned,
        rating: gallery.rating,
        badge: CategoryColor::of(gallery.category),
        favorite: gallery.favorite_slot != NOT_FAVORITED,
        thumbnail: ThumbnailKey {
            key: gallery.thumbnail_key.clone(),
            gid: gallery.gallery_id,
        },
        status,
        progress,
        badge_pages: badge_pages(card),
        button: match card.button {
            Button::Start => DownloadsButton::Start,
            Button::Stop => DownloadsButton::Stop,
            Button::Done => DownloadsButton::Done,
        },
        checked: card.checked,
    }
}

fn fab(view: &Fab) -> DownloadsFab {
    DownloadsFab {
        hidden: view.hidden,
        expanded: view.expanded,
        actions: view
            .actions
            .iter()
            .map(|action| match action {
                FabAction::Shuffle => DownloadsFabAction::Shuffle,
                FabAction::Sort => DownloadsFabAction::Sort,
                FabAction::Filter => DownloadsFabAction::Filter,
                FabAction::SelectAll => DownloadsFabAction::SelectAll,
                FabAction::Start => DownloadsFabAction::Start,
                FabAction::Stop => DownloadsFabAction::Stop,
                FabAction::Delete => DownloadsFabAction::Delete,
                FabAction::Move => DownloadsFabAction::Move,
            })
            .collect(),
    }
}

fn counted(name: &str, count: usize) -> String {
    format!("{name} [{count}]")
}

fn group(group: &Group) -> DownloadsGroupRow {
    DownloadsGroupRow {
        kind: DownloadsGroupKind::Named,
        name: group.name.clone(),
        text: counted(&group.shown, group.count),
        selected: group.selected,
    }
}

fn sheet(catalog: Catalog, mode: FilterMode, sheet: &Sheet) -> DownloadsSheet {
    let mut rows = vec![
        DownloadsGroupRow {
            kind: DownloadsGroupKind::All,
            name: String::new(),
            text: counted(&text(catalog, Str::DownloadAll), sheet.total),
            selected: sheet.all_selected,
        },
        DownloadsGroupRow {
            kind: DownloadsGroupKind::Ungrouped,
            name: String::new(),
            text: counted(&ungrouped_name(catalog, mode), sheet.ungrouped),
            selected: sheet.ungrouped_selected,
        },
    ];
    rows.extend(sheet.groups.iter().map(group));
    DownloadsSheet {
        title: text(catalog, Str::DownloadLabels),
        editable: sheet.editable,
        rows,
    }
}

const fn sort_key(mode: SortMode) -> Str {
    match (mode.field, mode.order) {
        (SortField::Time, SortOrder::Descending) => Str::AddedTimeDesc,
        (SortField::Time, SortOrder::Ascending) => Str::AddedTimeAsc,
        (SortField::GalleryId, SortOrder::Descending) => Str::UploadedTimeDesc,
        (SortField::GalleryId, SortOrder::Ascending) => Str::UploadedTimeAsc,
        (SortField::Title, SortOrder::Ascending) => Str::TitleAsc,
        (SortField::Title, SortOrder::Descending) => Str::TitleDesc,
        (SortField::Pages, SortOrder::Ascending) => Str::PageCountAsc,
        (SortField::Pages, SortOrder::Descending) => Str::PageCountDesc,
    }
}

fn state_key(state: Option<DownloadState>) -> Str {
    match state {
        None => Str::DownloadAll,
        Some(DownloadState::None | DownloadState::Invalid) => Str::DownloadStateNone,
        Some(DownloadState::Waiting) => Str::DownloadStateWait,
        Some(DownloadState::Downloading) => Str::DownloadStateDownloading,
        Some(DownloadState::Finished) => Str::DownloadStateFinish,
        Some(DownloadState::Failed) => Str::DownloadStateFailed,
    }
}

fn index(position: usize) -> u32 {
    u32::try_from(position).unwrap_or(u32::MAX)
}

fn dialog(catalog: Catalog, dialog: &Dialog) -> DownloadsDialog {
    match dialog {
        Dialog::Sort {
            modes,
            selected,
            group,
        } => DownloadsDialog::Sort {
            title: text(catalog, Str::SortBy),
            rows: modes
                .iter()
                .map(|mode| text(catalog, sort_key(*mode)))
                .collect(),
            selected: selected.map(index),
            group_text: text(catalog, Str::GroupByDownloadLabel),
            group: *group,
        },
        Dialog::State { states, selected } => DownloadsDialog::State {
            title: text(catalog, Str::DownloadFilter),
            rows: states
                .iter()
                .map(|state| text(catalog, state_key(*state)))
                .collect(),
            selected: index(*selected),
        },
        Dialog::Grouping { .. } => DownloadsDialog::Grouping {
            title: text(catalog, Str::SelectGroupingMode),
            rows: vec![
                text(catalog, Str::SelectGroupingModeCustom),
                text(catalog, Str::SelectGroupingModeArtist),
            ],
        },
        Dialog::RemoveSelected {
            count,
            remove_files,
        } => DownloadsDialog::Remove {
            title: text(catalog, Str::DownloadRemoveDialogTitle),
            message: catalog
                .format(
                    Str::DownloadRemoveDialogMessage2,
                    &[Arg::Int(i64::try_from(*count).unwrap_or(i64::MAX))],
                )
                .unwrap_or_default(),
            files_text: text(catalog, Str::DownloadRemoveDialogCheckText),
            files: *remove_files,
        },
        Dialog::MoveSelected { labels, .. } => DownloadsDialog::Move {
            title: text(catalog, Str::DownloadMoveDialogTitle),
            rows: std::iter::once(text(catalog, Str::DefaultDownloadLabelName))
                .chain(labels.iter().cloned())
                .collect(),
        },
        Dialog::LabelName {
            renaming,
            text: typed,
            rejection,
        } => DownloadsDialog::LabelName {
            title: text(
                catalog,
                if renaming.is_some() {
                    Str::RenameLabelTitle
                } else {
                    Str::NewLabelTitle
                },
            ),
            hint: text(catalog, Str::DownloadLabels),
            text: typed.clone(),
            error: rejection.map(|rejection| {
                text(
                    catalog,
                    match rejection {
                        Rejection::Blank => Str::LabelTextIsEmpty,
                        Rejection::Reserved => Str::LabelTextIsInvalid,
                        Rejection::Duplicate => Str::LabelTextExist,
                    },
                )
            }),
        },
        Dialog::DeleteLabel(label) => DownloadsDialog::DeleteLabel {
            message: with_text(catalog, Str::DeleteLabel, label),
            confirm_text: text(catalog, Str::Delete),
        },
        Dialog::DefaultLabel { labels, selected } => DownloadsDialog::DefaultLabel {
            title: text(catalog, Str::DefaultDownloadLabel),
            rows: [Str::LetMeSelect, Str::DefaultDownloadLabelName]
                .into_iter()
                .map(|key| text(catalog, key))
                .chain(labels.iter().cloned())
                .collect(),
            selected: index(*selected),
        },
        Dialog::ResetProgress => DownloadsDialog::ResetProgress {
            message: text(catalog, Str::ResetReadingProgressMessage),
        },
    }
}

fn notice(catalog: Catalog, notice: &Notice) -> String {
    match notice {
        Notice::Failed(failure) | Notice::Fatal(failure) => failure.text(catalog),
    }
}

/// The snapshot of `model` in the texts of `catalog`.
pub(super) fn snapshot(model: &DownloadsModel, catalog: Catalog) -> DownloadsSnapshot {
    let view: View = model.view();
    let display = model.display();
    let title = title(catalog, &view.title);
    let mode = if view.sheet.editable {
        FilterMode::Custom
    } else {
        FilterMode::Artist
    };
    DownloadsSnapshot {
        search_hint: with_text(catalog, Str::SearchBarHint, &title),
        title,
        layout: ListLayout {
            grid: view.layout == Layout::Grid,
            thumb_columns: u32::try_from(display.thumb_columns).unwrap_or(1).max(1),
            wide_columns: display.wide_columns,
            thumb_size: u32::try_from(display.thumb_size).unwrap_or_default(),
        },
        body: match view.body {
            Body::Restoring => DownloadsBody::Restoring,
            Body::Empty => DownloadsBody::Empty {
                message: text(catalog, Str::NoDownloadInfo),
            },
            Body::Cards => DownloadsBody::Cards,
        },
        cards: view
            .cards
            .iter()
            .map(|shown| card(catalog, shown))
            .collect(),
        selecting: view.selecting,
        fab: fab(&view.fab),
        menu: DownloadsMenu {
            labels: text(catalog, Str::DownloadLabels),
            start_all: text(catalog, Str::DownloadStartAll),
            stop_all: text(catalog, Str::DownloadStopAll),
            reset_progress: text(catalog, Str::DownloadResetReadingProgress),
            start_all_reversed: text(catalog, Str::DownloadStartAllReversed),
        },
        search: DownloadsSearch {
            expanded: view.search.expanded,
            text: view.search.text.clone(),
            suggestions: view
                .search
                .suggestions
                .iter()
                .map(|label| format!("{LABEL_PREFIX}{label}"))
                .collect(),
        },
        sheet: sheet(catalog, mode, &view.sheet),
        dialog: view.dialog.as_ref().map(|asked| dialog(catalog, asked)),
        notice: view.notice.as_ref().map(|shown| notice(catalog, shown)),
    }
}
