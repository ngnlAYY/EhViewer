//! The downloads screen's view data as the records of the surface.

use ehviewer_domain::download::DownloadState;
use ehviewer_domain::entry_actions::NOT_FAVORITED;
use ehviewer_download::sort_mode::{SortField, SortMode, SortOrder};
use ehviewer_i18n::{Arg, Catalog, Str};
use ehviewer_screens::downloads::{
    Body, Button, Card, Dialog, DownloadsModel, Fab, FabAction, Group, Layout, Notice, Pill,
    Rejection, Sheet, Status, Title, View,
};
use ehviewer_screens::env::FilterMode;

use super::super::access::{narrow, text};
use super::super::appearance::CategoryColor;
use super::super::gallery_list::convert::{actions_snapshot, label_rows, layout};
use super::super::gallery_list::{ListLayout, thumbnail};
use super::super::list_search::convert::{bar_snapshot, delete_search};
use super::super::rows::Held;
use super::super::{update, version_check};
use super::records::{
    DownloadsBody, DownloadsButton, DownloadsCard, DownloadsDialog, DownloadsFab,
    DownloadsFabAction, DownloadsGroupKind, DownloadsGroupRow, DownloadsMenu, DownloadsPill,
    DownloadsPillKind, DownloadsProgress, DownloadsSheet, DownloadsSnapshot,
};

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

pub(super) fn status(
    catalog: Catalog,
    status: &Status,
    read: Option<i32>,
) -> (String, DownloadsProgress) {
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
        Status::Finished { pages } => (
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
                    speed: format!("{}/S", catalog.byte_count(*speed)),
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
    Some(
        card.read
            .map_or_else(|| pages.to_string(), |read| format!("{read}/{pages}")),
    )
}

fn card(catalog: Catalog, card: &Card) -> DownloadsCard {
    let gallery = &card.gallery;
    let (status, progress) = status(catalog, &card.status, card.read);
    DownloadsCard {
        gid: gallery.gallery_id,
        title: card.title.clone(),
        uploader: gallery.uploader.clone().unwrap_or_default(),
        disowned: gallery.disowned,
        rating: gallery.rating,
        badge: CategoryColor::of(gallery.category),
        favorite: gallery.favorite_slot != NOT_FAVORITED,
        thumbnail: thumbnail(gallery),
        status,
        progress,
        badge_pages: badge_pages(card),
        button: match card.button {
            Button::Start => DownloadsButton::Start,
            Button::Stop => DownloadsButton::Stop,
            Button::Done => DownloadsButton::Done,
        },
        checked: card.checked,
        newer: version_check::mark(catalog, card.newer.is_some()),
        update: card.newer.map(|pill| pill_snapshot(catalog, pill)),
    }
}

fn pill_snapshot(catalog: Catalog, pill: Pill) -> DownloadsPill {
    let (kind, key) = match pill {
        Pill::Available => (DownloadsPillKind::Available, Str::UpdateAvailable),
        Pill::Incremental => (DownloadsPillKind::Incremental, Str::UpdateIncremental),
        Pill::Full => (DownloadsPillKind::Full, Str::UpdateFull),
    };
    DownloadsPill {
        kind,
        text: text(catalog, key),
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

fn counted(count: usize) -> String {
    format!("[{count}]")
}

fn group(group: &Group) -> DownloadsGroupRow {
    DownloadsGroupRow {
        kind: DownloadsGroupKind::Named,
        name: group.name.clone(),
        label: group.shown.clone(),
        count: counted(group.count),
        selected: group.selected,
    }
}

fn sheet(catalog: Catalog, mode: FilterMode, sheet: &Sheet) -> DownloadsSheet {
    let mut rows = vec![
        DownloadsGroupRow {
            kind: DownloadsGroupKind::All,
            name: String::new(),
            label: text(catalog, Str::DownloadAll),
            count: counted(sheet.total),
            selected: sheet.all_selected,
        },
        DownloadsGroupRow {
            kind: DownloadsGroupKind::Ungrouped,
            name: String::new(),
            label: ungrouped_name(catalog, mode),
            count: counted(sheet.ungrouped),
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
            selected: selected.map(narrow),
            group_text: text(catalog, Str::GroupByDownloadLabel),
            group: *group,
        },
        Dialog::State { states, selected } => DownloadsDialog::State {
            title: text(catalog, Str::DownloadFilter),
            rows: states
                .iter()
                .map(|state| text(catalog, state_key(*state)))
                .collect(),
            selected: narrow(*selected),
        },
        Dialog::Grouping => DownloadsDialog::Grouping {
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
            rows: label_rows(catalog, labels),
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
            selected: narrow(*selected),
        },
        Dialog::ResetProgress => DownloadsDialog::ResetProgress {
            message: text(catalog, Str::ResetReadingProgressMessage),
        },
        Dialog::DeleteSearch { keyword } => {
            let (message, confirm) = delete_search(catalog, keyword);
            DownloadsDialog::DeleteSearch { message, confirm }
        }
    }
}

fn notice(catalog: Catalog, notice: &Notice) -> String {
    match notice {
        Notice::Failed(failure) | Notice::Fatal(failure) => failure.text(catalog),
        Notice::VersionCheck(outcome) => version_check::notice(catalog, outcome),
    }
}

pub(super) fn snapshot(model: &DownloadsModel, catalog: Catalog, held: Held) -> DownloadsSnapshot {
    let shown = model.cards();
    let (patch, cards) = held.patch(model.row_changes(), shown.len(), |index| {
        card(catalog, &shown[index])
    });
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
            ..layout(display)
        },
        body: match view.body {
            Body::Restoring => DownloadsBody::Restoring,
            Body::Empty => DownloadsBody::Empty {
                message: text(catalog, Str::NoDownloadInfo),
            },
            Body::Cards => DownloadsBody::Cards,
        },
        search_bar_resets: view.search_bar_resets,
        cards,
        patch,
        selecting: view.selecting,
        fab: fab(&view.fab),
        menu: DownloadsMenu {
            labels: text(catalog, Str::DownloadLabels),
            start_all: text(catalog, Str::DownloadStartAll),
            stop_all: text(catalog, Str::DownloadStopAll),
            reset_progress: text(catalog, Str::DownloadResetReadingProgress),
            start_all_reversed: text(catalog, Str::DownloadStartAllReversed),
            check_versions: text(catalog, Str::CheckNewerVersions),
        },
        bar: bar_snapshot(catalog, view.search.bar, view.search.text),
        sheet: held
            .lacks(model.row_changes(), model.sheet_revision())
            .then(|| sheet(catalog, mode, &view.sheet)),
        dialog: view.dialog.as_ref().map(|asked| dialog(catalog, asked)),
        check: view
            .check
            .map(|progress| version_check::snapshot(catalog, progress)),
        notice: view.notice.as_ref().map(|shown| notice(catalog, shown)),
        update: view
            .update
            .as_ref()
            .map(|shown| update::dialog(catalog, shown)),
        actions: Some(actions_snapshot(catalog, &view.actions)),
    }
}
