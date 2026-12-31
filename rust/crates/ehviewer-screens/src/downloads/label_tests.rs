use ehviewer_domain::download::DownloadState;

use super::tests::{host, ids, model, pumped};
use super::{Dialog, Group, LABEL_PREFIX, Rejection, Title};
use crate::env::{DefaultLabel, FilterMode};
use crate::navigator::{Command, Model};
use crate::search_bar::{Searching as _, Suggestion, SuggestionKind};
use crate::testing::{DownloadCall as Call, download_item as item};

fn group(name: &str, count: usize, selected: bool) -> Group {
    Group {
        name: name.to_owned(),
        shown: name.to_owned(),
        count,
        selected,
    }
}

#[tokio::test(start_paused = true)]
async fn the_sheet_counts_the_labels() {
    let host = host();
    let model = model(&host);
    let sheet = model.view().sheet;
    assert!(sheet.editable);
    assert_eq!(sheet.total, 4);
    assert_eq!(sheet.ungrouped, 1);
    assert!(sheet.all_selected);
    assert!(!sheet.ungrouped_selected);
    assert_eq!(sheet.groups, [group("a", 2, false), group("b", 1, false)]);
}

#[tokio::test(start_paused = true)]
async fn a_group_of_the_sheet_filters_and_remembers_itself() {
    let host = host();
    let mut model = model(&host);
    model.select_group(Some("a"));
    assert_eq!(ids(&model), [1, 2]);
    assert_eq!(model.view().title, Title::Group("a".to_owned()));
    assert!(model.view().sheet.groups[0].selected);
    model.select_group(None);
    assert_eq!(ids(&model), [3]);
    assert_eq!(model.view().title, Title::Ungrouped(FilterMode::Custom));
    assert!(model.view().sheet.ungrouped_selected);
    model.select_group(Some(""));
    assert_eq!(ids(&model), [1, 2, 3, 4]);
    assert_eq!(
        host.downloads.calls(),
        [
            Call::Recent(Some("a".to_owned())),
            Call::Recent(None),
            Call::Recent(Some(String::new()))
        ]
    );
    assert_eq!(
        pumped(&mut model).await,
        [
            Command::CloseSideSheet,
            Command::CloseSideSheet,
            Command::CloseSideSheet
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn artists_group_the_list_and_translate() {
    let host = host();
    host.downloads.edit(|items| {
        items[0].artists = vec!["bob".to_owned(), "alice".to_owned(), "bob".to_owned()];
        items[1].artists = vec!["alice".to_owned()];
        items[2].artists = vec![];
        items[3].artists = vec!["carol".to_owned()];
    });
    host.downloads
        .configure(|options| options.grouping = FilterMode::Artist);
    *host.lists.translation.lock().unwrap() = Some(("artist".to_owned(), "Alice!".to_owned()));
    let mut model = model(&host);
    let sheet = model.view().sheet;
    assert!(!sheet.editable);
    assert_eq!(sheet.ungrouped, 1);
    assert_eq!(
        sheet
            .groups
            .iter()
            .map(|group| group.count)
            .collect::<Vec<_>>(),
        [2, 1, 1]
    );
    assert_eq!(sheet.groups[0].name, "alice");
    assert_eq!(sheet.groups[0].shown, "Alice!");
    model.select_group(Some("alice"));
    assert_eq!(ids(&model), [1, 2]);
    assert_eq!(model.view().title, Title::Group("Alice!".to_owned()));
    model.select_group(None);
    assert_eq!(ids(&model), [3]);
    assert_eq!(model.view().title, Title::Ungrouped(FilterMode::Artist));
    *host.lists.translation.lock().unwrap() = None;
    model.on_translations();
    assert_eq!(model.view().sheet.groups[0].shown, "alice");
}

#[tokio::test(start_paused = true)]
async fn the_grouping_menu_switches_between_labels_and_artists() {
    let host = host();
    let mut model = model(&host);
    model.grouping_picked(FilterMode::Artist);
    assert_eq!(host.downloads.calls(), [] as [_; 0]);
    model.select_group(Some("a"));
    model.choose_grouping();
    assert_eq!(model.view().dialog, Some(Dialog::Grouping));
    model.grouping_picked(FilterMode::Artist);
    assert_eq!(model.view().dialog, None);
    assert_eq!(model.view().title, Title::All);
    assert_eq!(model.view().sheet.groups.len(), 0);
    assert_eq!(
        host.downloads.calls()[1..],
        [
            Call::Grouping(FilterMode::Artist),
            Call::Recent(Some(String::new()))
        ]
    );
    assert_eq!(ids(&model), [1, 2, 3, 4]);
}

#[tokio::test(start_paused = true)]
async fn a_new_label_is_checked_before_it_is_added() {
    let host = host();
    let mut model = model(&host);
    model.set_reserved_label("Default");
    model.label_text("ignored");
    model.confirm_label();
    model.new_label();
    let rejection = |model: &super::DownloadsModel| match model.view().dialog {
        Some(Dialog::LabelName { rejection, .. }) => rejection,
        other => panic!("no label dialog: {other:?}"),
    };
    model.confirm_label();
    assert_eq!(rejection(&model), Some(Rejection::Blank));
    model.label_text("  ");
    assert_eq!(rejection(&model), None);
    model.confirm_label();
    assert_eq!(rejection(&model), Some(Rejection::Blank));
    model.label_text("Default");
    model.confirm_label();
    assert_eq!(rejection(&model), Some(Rejection::Reserved));
    model.label_text("a");
    model.confirm_label();
    assert_eq!(rejection(&model), Some(Rejection::Duplicate));
    model.label_text("c");
    model.confirm_label();
    assert_eq!(model.view().dialog, None);
    assert_eq!(host.downloads.label_names(), ["a", "b", "c"]);
    assert_eq!(model.view().sheet.groups.len(), 3);
}

#[tokio::test(start_paused = true)]
async fn renaming_follows_the_shown_label() {
    let host = host();
    let mut model = model(&host);
    model.select_group(Some("a"));
    model.rename_label("a");
    assert_eq!(
        model.view().dialog,
        Some(Dialog::LabelName {
            renaming: Some("a".to_owned()),
            text: "a".to_owned(),
            rejection: None
        })
    );
    model.confirm_label();
    assert_eq!(
        model.view().dialog,
        Some(Dialog::LabelName {
            renaming: Some("a".to_owned()),
            text: "a".to_owned(),
            rejection: Some(Rejection::Duplicate)
        })
    );
    model.label_text("z");
    model.confirm_label();
    assert_eq!(model.view().title, Title::Group("z".to_owned()));
    assert_eq!(ids(&model), [1, 2]);
    assert_eq!(host.downloads.label_names(), ["z", "b"]);
    assert_eq!(host.downloads.current().recent_label, Some("z".to_owned()));

    model.rename_label("b");
    model.label_text("y");
    model.confirm_label();
    assert_eq!(model.view().title, Title::Group("z".to_owned()));
}

#[tokio::test(start_paused = true)]
async fn a_failed_label_change_says_so() {
    let host = host();
    let mut model = model(&host);
    model.new_label();
    model.label_text("c");
    *host.downloads.failure.lock().unwrap() = Some(crate::env::Failure::new("offline"));
    model.confirm_label();
    assert!(model.view().notice.is_some());
    model.dismiss_notice();
    model.delete_label("a");
    model.confirm_delete_label();
    assert!(model.view().notice.is_some());
    model.dismiss_notice();
    model.move_label(0, 1);
    assert!(model.view().notice.is_some());
}

#[tokio::test(start_paused = true)]
async fn deleting_a_label_asks_and_leaves_the_shown_group() {
    let host = host();
    let mut model = model(&host);
    model.confirm_delete_label();
    model.select_group(Some("a"));
    model.delete_label("a");
    assert_eq!(
        model.view().dialog,
        Some(Dialog::DeleteLabel("a".to_owned()))
    );
    model.confirm_delete_label();
    assert_eq!(host.downloads.calls()[1], Call::DeleteLabel("a".to_owned()));
    assert_eq!(model.view().title, Title::All);
    assert_eq!(ids(&model), [1, 2, 3, 4]);
    assert_eq!(model.view().sheet.ungrouped, 3);

    model.select_group(None);
    model.delete_label("b");
    model.confirm_delete_label();
    assert_eq!(ids(&model), [1, 2, 3, 4]);
}

#[tokio::test(start_paused = true)]
async fn labels_are_dragged_into_place() {
    let host = host();
    let mut model = model(&host);
    model.move_label(0, 1);
    assert_eq!(host.downloads.label_names(), ["b", "a"]);
    assert_eq!(model.view().sheet.groups[0].name, "b");
}

#[tokio::test(start_paused = true)]
async fn the_default_label_is_asked_for_in_a_menu() {
    let host = host();
    let mut model = model(&host);
    model.default_label_picked(0);
    model.choose_default_label();
    assert_eq!(
        model.view().dialog,
        Some(Dialog::DefaultLabel {
            labels: vec!["a".to_owned(), "b".to_owned()],
            selected: 0
        })
    );
    model.default_label_picked(9);
    assert!(model.view().dialog.is_some());
    model.default_label_picked(3);
    assert_eq!(model.view().dialog, None);
    assert_eq!(
        host.downloads.current().default_label,
        DefaultLabel::Label("b".to_owned())
    );
    model.choose_default_label();
    let Some(Dialog::DefaultLabel { selected, .. }) = model.view().dialog else {
        panic!("no default dialog");
    };
    assert_eq!(selected, 3);
    model.default_label_picked(1);
    assert_eq!(
        host.downloads.current().default_label,
        DefaultLabel::Ungrouped
    );
    model.choose_default_label();
    model.default_label_picked(0);
    assert_eq!(host.downloads.current().default_label, DefaultLabel::Ask);
    model.choose_default_label();
    let Some(Dialog::DefaultLabel { selected, .. }) = model.view().dialog else {
        panic!("no default dialog");
    };
    assert_eq!(selected, 0);
}

#[tokio::test(start_paused = true)]
async fn the_search_bar_suggests_labels_and_filters_by_keyword() {
    let host = host();
    host.downloads.set_labels(&["Action", "Fiction", "other"]);
    let mut model = model(&host);
    assert!(model.drawer_wanted());
    model.long_press(1);
    model.set_search_expanded(true);
    assert!(model.view().search.bar.expanded);
    assert!(!model.drawer_wanted());
    assert!(model.view().fab.hidden);
    assert!(!model.view().selecting);
    model.search_text_changed("plain");
    pumped(&mut model).await;
    assert_eq!(model.view().search.bar.suggestions, [] as [_; 0]);
    model.search_text_changed(LABEL_PREFIX);
    pumped(&mut model).await;
    assert_eq!(model.view().search.bar.suggestions, [] as [_; 0]);
    model.search_text_changed("label:CTIO");
    pumped(&mut model).await;
    let label = |name: &str| Suggestion {
        kind: SuggestionKind::Label,
        keyword: format!("{LABEL_PREFIX}{name}"),
        hint: None,
    };
    assert_eq!(
        model.view().search.bar.suggestions,
        [label("Action"), label("Fiction")]
    );
    model.search_submitted("gallery 3");
    assert_eq!(ids(&model), [3]);
    assert!(!model.view().search.bar.expanded);
    assert!(!model.view().fab.hidden);
    model.set_search_expanded(true);
    model.search_text_changed("label:CTIO");
    pumped(&mut model).await;
    model.suggestion_tapped(0);
    assert!(!model.view().search.bar.expanded);
    assert_eq!(model.view().search.text, "label:Action");
    assert_eq!(model.view().title, Title::Group("Action".to_owned()));
    assert_eq!(
        host.downloads.current().recent_label,
        Some("Action".to_owned())
    );
}

#[tokio::test(start_paused = true)]
async fn dialogs_of_another_kind_are_not_answered() {
    let host = host();
    host.downloads
        .fill(vec![item(1, DownloadState::Finished, None)]);
    let mut model = model(&host);
    model.reset_progress();
    model.grouping_picked(FilterMode::Artist);
    model.move_to(0);
    model.sort_picked(0, false);
    model.state_picked(0);
    model.default_label_picked(0);
    model.confirm_remove(true);
    model.confirm_delete_label();
    model.confirm_label();
    model.label_text("x");
    assert_eq!(host.downloads.calls(), [] as [_; 0]);
}

#[tokio::test(start_paused = true)]
async fn the_sheet_revision_moves_only_with_the_sheet() {
    let host = host();
    let mut model = model(&host);
    let held = model.sheet_revision();
    model.on_resume();
    assert_eq!(model.sheet_revision(), held);
    model.select_group(Some("a"));
    assert!(model.sheet_revision() > held);
    assert_eq!(model.sheet_revision(), model.row_changes().revision());
}
