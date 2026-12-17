use super::{Action, AddError, Effect, Error, Group, Mode, ShownFilter, State, StoredFilter};

use Action::{
    AddDismissed, AddFailed, AddSubmitted, AddTapped, DeleteConfirmed, DeleteTapped,
    FilterForgotten, FilterRemembered, FilterTriggered, FiltersLoaded, Launched, ToggleTapped,
};
use Effect::{
    CloseAddDialog, ConfirmDelete, ForgetFilter, LoadFilters, OpenAddDialog, RememberFilter,
    TriggerFilter,
};
use Mode::{Commenter, Tag, Title, Uploader};

/// The id the store gives the next filter.
const NEW_ID: i64 = 6;
const NEW_TEXT: &str = "new tag";

fn stored(id: i64, mode: Mode, text: &str, enable: bool) -> StoredFilter {
    StoredFilter {
        id,
        mode,
        text: text.to_owned(),
        enable,
    }
}

/// The store's filters, in its order, which mixes the modes.
fn sample() -> Vec<StoredFilter> {
    vec![
        stored(1, Title, "sample title", true),
        stored(2, Tag, "female:example", true),
        stored(3, Title, "another title", false),
        stored(4, Commenter, "commenter", true),
        stored(5, Uploader, "uploader", true),
    ]
}

fn shown(id: i64, text: &str, enable: bool) -> ShownFilter {
    ShownFilter {
        id,
        text: text.to_owned(),
        enable,
    }
}

fn sample_groups() -> Vec<Group> {
    vec![
        Group {
            mode: Title,
            filters: vec![
                shown(1, "sample title", true),
                shown(3, "another title", false),
            ],
        },
        Group {
            mode: Uploader,
            filters: vec![shown(5, "uploader", true)],
        },
        Group {
            mode: Tag,
            filters: vec![shown(2, "female:example", true)],
        },
        Group {
            mode: Commenter,
            filters: vec![shown(4, "commenter", true)],
        },
    ]
}

fn submit(mode: Mode, text: &str) -> Action {
    AddSubmitted {
        mode,
        text: text.to_owned(),
        blank: text.chars().all(char::is_whitespace),
    }
}

fn remembered(id: Option<i64>) -> Action {
    FilterRemembered { id }
}

/// Applies an action that cannot fail.
fn apply(state: &mut State, action: Action) -> Vec<Effect> {
    state.update(action).expect("the store's ids are unique")
}

/// The state once the store's filters are loading.
fn loading() -> State {
    let mut state = State::new();
    apply(&mut state, Launched);
    state
}

/// The state once the sample loaded.
fn listed() -> State {
    let mut state = loading();
    apply(&mut state, FiltersLoaded(sample()));
    state
}

/// The state once the add dialog opened on the sample.
fn adding_dialog() -> State {
    let mut state = listed();
    apply(&mut state, AddTapped);
    state
}

#[test]
fn a_default_screen_is_a_new_one() {
    assert_eq!(State::default(), State::new());
}

#[test]
fn a_new_screen_loads_the_store_once_launched() {
    let mut state = State::new();
    let view = state.view();
    assert!(!view.loaded && view.groups.is_empty() && !view.show_tip);
    assert_eq!(apply(&mut state, Launched), vec![LoadFilters]);
    assert!(!state.view().loaded);
}

#[test]
fn the_list_groups_filters_by_mode_in_the_store_order() {
    let mut state = loading();
    assert_eq!(apply(&mut state, FiltersLoaded(sample())), [] as [_; 0]);
    let view = state.view();
    assert!(view.loaded && !view.show_tip);
    assert_eq!(view.groups, sample_groups());
    let mut empty = loading();
    apply(&mut empty, FiltersLoaded(Vec::new()));
    let view = empty.view();
    assert!(view.loaded && view.show_tip && view.groups.is_empty());
}

#[test]
fn the_add_dialog_refuses_blank_and_stored_texts_then_closes() {
    let mut state = listed();
    assert_eq!(apply(&mut state, AddTapped), vec![OpenAddDialog]);
    assert_eq!(state.view().add_error, None);
    // The open dialog hides the button behind its scrim; another tap does nothing.
    assert_eq!(apply(&mut state, AddTapped), [] as [_; 0]);
    assert_eq!(apply(&mut state, submit(Title, "  ")), [] as [_; 0]);
    assert_eq!(state.view().add_error, Some(AddError::Empty));
    assert_eq!(
        apply(&mut state, submit(Title, "sample title")),
        vec![RememberFilter]
    );
    assert_eq!(state.view().add_error, None);
    // A second submission while the first is stored changes nothing.
    let in_flight = state.clone();
    assert_eq!(apply(&mut state, submit(Tag, NEW_TEXT)), [] as [_; 0]);
    assert_eq!(state, in_flight);
    assert_eq!(apply(&mut state, remembered(None)), [] as [_; 0]);
    assert_eq!(state.view().add_error, Some(AddError::Exists));
    assert_eq!(
        apply(&mut state, submit(Tag, NEW_TEXT)),
        vec![RememberFilter]
    );
    assert_eq!(state.view().add_error, None);
    assert_eq!(
        apply(&mut state, remembered(Some(NEW_ID))),
        vec![CloseAddDialog]
    );
    assert_eq!(state.view().add_error, None);
    let mut groups = sample_groups();
    groups[2].filters.push(shown(NEW_ID, NEW_TEXT, true));
    assert_eq!(state.view().groups, groups);
    // The dialog closed, so the button opens a new one.
    assert_eq!(apply(&mut state, AddTapped), vec![OpenAddDialog]);
}

#[test]
fn a_failed_store_leaves_the_dialog_open_for_another_submission() {
    let mut state = adding_dialog();
    assert_eq!(apply(&mut state, AddFailed), [] as [_; 0]);
    apply(&mut state, submit(Tag, NEW_TEXT));
    assert_eq!(apply(&mut state, AddFailed), [] as [_; 0]);
    assert_eq!(state.view().add_error, None);
    assert_eq!(
        apply(&mut state, submit(Tag, NEW_TEXT)),
        vec![RememberFilter]
    );
    apply(&mut state, AddDismissed);
    assert_eq!(apply(&mut state, AddFailed), [] as [_; 0]);
    assert_eq!(apply(&mut state, AddFailed), [] as [_; 0]);
    assert_eq!(state.view(), listed().view());
}

#[test]
fn a_dismissed_dialog_keeps_its_add_in_flight() {
    let mut state = adding_dialog();
    apply(&mut state, AddDismissed);
    assert_eq!(state.view(), listed().view());
    let mut state = adding_dialog();
    apply(&mut state, submit(Tag, NEW_TEXT));
    apply(&mut state, AddDismissed);
    let gone = state.clone();
    assert_eq!(apply(&mut state, remembered(Some(NEW_ID))), [] as [_; 0]);
    assert_eq!(state.view().groups[2].filters.len(), 2);
    let mut refused = gone.clone();
    assert_eq!(apply(&mut refused, remembered(None)), [] as [_; 0]);
    assert_eq!(refused.view().add_error, None);
    // A new dialog neither submits nor closes while the old add is in flight.
    let mut reopened = gone;
    apply(&mut reopened, AddTapped);
    assert_eq!(apply(&mut reopened, submit(Tag, NEW_TEXT)), [] as [_; 0]);
    assert_eq!(apply(&mut reopened, remembered(Some(NEW_ID))), [] as [_; 0]);
    assert_eq!(
        apply(&mut reopened, submit(Tag, "later")),
        vec![RememberFilter]
    );
}

#[test]
fn a_filter_stored_before_the_list_loaded_joins_it_once() {
    let mut early = loading();
    apply(&mut early, AddTapped);
    apply(&mut early, submit(Tag, NEW_TEXT));
    assert_eq!(
        apply(&mut early, remembered(Some(NEW_ID))),
        vec![CloseAddDialog]
    );
    let view = early.view();
    assert!(!view.loaded && view.groups.is_empty());
    let mut groups = sample_groups();
    groups[2].filters.push(shown(NEW_ID, NEW_TEXT, true));
    let mut without_it = early.clone();
    apply(&mut without_it, FiltersLoaded(sample()));
    assert_eq!(without_it.view().groups, groups);
    let mut with_it_listed = sample();
    with_it_listed.push(stored(NEW_ID, Tag, NEW_TEXT, true));
    apply(&mut early, FiltersLoaded(with_it_listed));
    assert_eq!(early.view().groups, groups);
}

#[test]
fn a_toggle_stores_the_flipped_filter() {
    let mut state = listed();
    let before = state.clone();
    assert_eq!(
        apply(&mut state, ToggleTapped { id: 3 }),
        vec![TriggerFilter]
    );
    assert_eq!(state, before);
    assert_eq!(
        apply(
            &mut state,
            FilterTriggered {
                id: 3,
                enable: true
            }
        ),
        [] as [_; 0]
    );
    assert_eq!(
        state.view().groups[0].filters[1],
        shown(3, "another title", true)
    );
    apply(
        &mut state,
        FilterTriggered {
            id: 3,
            enable: false,
        },
    );
    assert_eq!(state.view(), listed().view());
}

#[test]
fn a_deletion_asks_first() {
    let mut state = listed();
    let before = state.clone();
    assert_eq!(
        apply(&mut state, DeleteTapped { id: 1 }),
        vec![ConfirmDelete]
    );
    assert_eq!(state, before);
    assert_eq!(
        apply(&mut state, DeleteConfirmed { id: 1 }),
        vec![ForgetFilter]
    );
    assert_eq!(state, before);
    apply(&mut state, FilterForgotten { id: 1 });
    let mut groups = sample_groups();
    groups[0].filters.remove(0);
    assert_eq!(state.view().groups, groups);
    // Deleting the last filter shows the tip.
    let mut only_one = loading();
    apply(
        &mut only_one,
        FiltersLoaded(vec![stored(1, Title, "only", true)]),
    );
    apply(&mut only_one, FilterForgotten { id: 1 });
    let view = only_one.view();
    assert!(view.loaded && view.show_tip && view.groups.is_empty());
}

#[test]
fn actions_out_of_their_phase_change_nothing() {
    let fresh = State::new();
    let early = loading();
    let list = listed();
    let cases = [
        (fresh, FiltersLoaded(sample())),
        (early.clone(), Launched),
        (list.clone(), Launched),
        (list.clone(), FiltersLoaded(sample())),
        (early.clone(), ToggleTapped { id: 1 }),
        (early, DeleteTapped { id: 1 }),
        (list.clone(), ToggleTapped { id: 99 }),
        (list.clone(), DeleteTapped { id: 99 }),
        (list.clone(), DeleteConfirmed { id: 99 }),
        (list.clone(), FilterForgotten { id: 99 }),
        (
            list.clone(),
            FilterTriggered {
                id: 99,
                enable: true,
            },
        ),
        (list.clone(), submit(Tag, NEW_TEXT)),
        (list.clone(), remembered(Some(NEW_ID))),
        (adding_dialog(), remembered(None)),
        (list, AddDismissed),
    ];
    for (state, action) in cases {
        let mut after = state.clone();
        assert!(apply(&mut after, action.clone()).is_empty(), "{action:?}");
        assert_eq!(after, state, "{action:?}");
    }
}

#[test]
fn loaded_filters_with_a_repeated_id_are_refused() {
    let early = loading();
    let mut state = early.clone();
    let twice = vec![stored(1, Title, "a", true), stored(1, Tag, "b", true)];
    let error = state
        .update(FiltersLoaded(twice))
        .expect_err("a repeated id");
    assert_eq!(error, Error::DuplicateId(1));
    assert_eq!(error.to_string(), "the store listed filter 1 twice");
    assert_eq!(state, early);
}
