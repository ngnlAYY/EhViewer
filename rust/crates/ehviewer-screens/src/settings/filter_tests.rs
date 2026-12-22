use ehviewer_domain::settings::catalog;
use ehviewer_locks::Locked;
use ehviewer_screen_rules::filter::{AddError, Mode};

use super::filter::{AddDialog, Confirm, FilterModel, Notice};
use super::support::context;
use crate::env::Failure;
use crate::navigator::{Answer, Model, Saved};
use crate::testing::{FilterCall, Host, settle};

async fn opened(host: &std::sync::Arc<Host>) -> FilterModel {
    let mut model = FilterModel::new(&context(host));
    settle().await;
    model.pump();
    model
}

fn texts(model: &FilterModel) -> Vec<(Mode, Vec<String>)> {
    model
        .view()
        .groups
        .into_iter()
        .map(|group| {
            (
                group.mode,
                group
                    .filters
                    .into_iter()
                    .map(|filter| filter.text)
                    .collect(),
            )
        })
        .collect()
}

#[tokio::test(start_paused = true)]
async fn the_filters_load_grouped_by_mode_and_an_empty_store_shows_the_tip() {
    let host = Host::new();
    let mut model = FilterModel::new(&context(&host));
    assert!(!model.view().loaded);
    settle().await;
    model.pump();
    let view = model.view();
    assert!(view.loaded && view.show_tip && view.groups.is_empty());
    assert!(view.animate_items);
    assert_eq!(model.saved(), Saved::Blank);
    model.answered(0, Answer::Done);

    let host = Host::new();
    host.filters.put(1, Mode::Tag, "female:x", true);
    host.filters.put(2, Mode::Title, "one", false);
    host.filters.put(3, Mode::Title, "two", true);
    host.configuration.put_flag(catalog::ANIMATE_ITEMS, false);
    let model = opened(&host).await;
    assert_eq!(
        texts(&model),
        [
            (Mode::Title, vec!["one".to_owned(), "two".to_owned()]),
            (Mode::Tag, vec!["female:x".to_owned()]),
        ]
    );
    assert!(!model.view().animate_items);
    assert_eq!(host.filters.calls(), [FilterCall::Load]);
}

#[tokio::test(start_paused = true)]
async fn a_failed_load_is_reported_and_the_list_stays_hidden() {
    let host = Host::new();
    *host.filters.failure.locked() = Some(Failure::new("disk"));
    let mut model = opened(&host).await;
    let view = model.view();
    assert!(!view.loaded);
    assert_eq!(view.notice, Some(Notice::Failed(Failure::new("disk"))));
    model.dismiss_notice();
    assert_eq!(model.view().notice, None);
}

#[tokio::test(start_paused = true)]
async fn the_add_dialog_refuses_blank_and_stored_texts_then_stores_and_closes() {
    let host = Host::new();
    host.filters.put(1, Mode::Title, "known", true);
    let mut model = opened(&host).await;
    assert_eq!(model.view().add, None);
    model.add_tapped();
    assert_eq!(model.view().add, Some(AddDialog { error: None }));

    model.submit_add(Mode::Title, "  ".to_owned());
    assert_eq!(
        model.view().add,
        Some(AddDialog {
            error: Some(AddError::Empty)
        })
    );
    model.submit_add(Mode::Title, "known".to_owned());
    settle().await;
    model.pump();
    assert_eq!(
        model.view().add,
        Some(AddDialog {
            error: Some(AddError::Exists)
        })
    );

    model.submit_add(Mode::Uploader, "someone".to_owned());
    settle().await;
    model.pump();
    assert_eq!(model.view().add, None);
    assert_eq!(
        texts(&model),
        [
            (Mode::Title, vec!["known".to_owned()]),
            (Mode::Uploader, vec!["someone".to_owned()]),
        ]
    );
    assert_eq!(
        host.filters.calls()[1..],
        [
            FilterCall::Add(Mode::Title, "known".to_owned()),
            FilterCall::Add(Mode::Uploader, "someone".to_owned()),
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn a_failed_add_keeps_the_dialog_for_another_try() {
    let host = Host::new();
    let mut model = opened(&host).await;
    model.add_tapped();
    *host.filters.failure.locked() = Some(Failure::new("full"));
    model.submit_add(Mode::Tag, "a:b".to_owned());
    settle().await;
    model.pump();
    let view = model.view();
    assert_eq!(view.add, Some(AddDialog { error: None }));
    assert_eq!(view.notice, Some(Notice::Failed(Failure::new("full"))));

    model.submit_add(Mode::Tag, "a:b".to_owned());
    settle().await;
    model.pump();
    assert_eq!(model.view().add, None);
    model.add_tapped();
    model.dismiss_add();
    assert_eq!(model.view().add, None);
}

#[tokio::test(start_paused = true)]
async fn a_tap_flips_a_filter_and_a_failure_changes_nothing() {
    let host = Host::new();
    host.filters.put(1, Mode::Comment, "text", true);
    let mut model = opened(&host).await;
    model.toggle(1);
    settle().await;
    model.pump();
    assert!(!model.view().groups[0].filters[0].enable);

    *host.filters.failure.locked() = Some(Failure::new("busy"));
    model.toggle(1);
    settle().await;
    model.pump();
    assert!(!model.view().groups[0].filters[0].enable);
    assert!(matches!(model.view().notice, Some(Notice::Failed(_))));
    model.toggle(9);
    assert_eq!(host.filters.calls().len(), 3);
}

#[tokio::test(start_paused = true)]
async fn a_deletion_asks_first_and_names_the_filter() {
    let host = Host::new();
    host.filters.put(4, Mode::Commenter, "rude", true);
    let mut model = opened(&host).await;
    model.confirm_delete();
    model.delete(9);
    assert_eq!(model.view().confirm, None);

    model.delete(4);
    assert_eq!(
        model.view().confirm,
        Some(Confirm {
            id: 4,
            text: "rude".to_owned()
        })
    );
    model.cancel_delete();
    assert_eq!(model.view().confirm, None);
    assert_eq!(host.filters.calls(), [FilterCall::Load]);

    model.delete(4);
    model.confirm_delete();
    assert_eq!(model.view().confirm, None);
    settle().await;
    model.pump();
    assert!(model.view().show_tip);
    assert_eq!(host.filters.calls()[1], FilterCall::Delete(4));

    host.filters.put(5, Mode::Tag, "x:y", true);
    *host.filters.failure.locked() = Some(Failure::new("locked"));
    let mut model = opened(&host).await;
    assert!(!model.view().loaded);
    model.pump();
}

#[tokio::test(start_paused = true)]
async fn the_help_dialog_keeps_only_whether_it_shows() {
    let host = Host::new();
    let mut model = opened(&host).await;
    assert!(!model.view().help);
    model.show_help();
    assert!(model.view().help);
    model.dismiss_help();
    assert!(!model.view().help);
}

#[tokio::test(start_paused = true)]
async fn a_store_that_lists_an_id_twice_is_reported() {
    let host = Host::new();
    host.filters.put(1, Mode::Title, "a", true);
    host.filters.put(1, Mode::Title, "b", true);
    let model = opened(&host).await;
    assert!(!model.view().loaded);
    assert!(matches!(model.view().notice, Some(Notice::Failed(_))));
}
