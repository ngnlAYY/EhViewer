use super::{
    AddDialog, AddError, Draft, FilterGroup, FilterMode, FilterScreenAction, FilterScreenEffect,
    FilterScreenPlan, FilterScreenRequest, FilterState, Phase, ShownFilter, StoredFilter,
    build_envelope,
};
use crate::contracts::RustError;
use serde_bytes::ByteBuf;
use std::fmt::Write as _;

use FilterMode::{Commenter, Tag, Title, Uploader};
use FilterScreenAction::{
    AddDismissed, AddSubmitted, AddTapped, DeleteConfirmed, DeleteTapped, FilterForgotten,
    FilterRemembered, FilterTriggered, FiltersLoaded, Launched, Start, ToggleTapped,
};
use FilterScreenEffect::{
    CloseAddDialog, ConfirmDelete, ForgetFilter, LoadFilters, OpenAddDialog, RememberFilter,
    TriggerFilter,
};

/// The id the store gives the next filter.
const NEW_ID: i64 = 6;
const NEW_TEXT: &str = "new tag";

fn stored(id: i64, mode: FilterMode, text: &str, enable: bool) -> StoredFilter {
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

fn sample_groups() -> Vec<FilterGroup> {
    vec![
        FilterGroup {
            mode: Title,
            filters: vec![
                shown(1, "sample title", true),
                shown(3, "another title", false),
            ],
        },
        FilterGroup {
            mode: Uploader,
            filters: vec![shown(5, "uploader", true)],
        },
        FilterGroup {
            mode: Tag,
            filters: vec![shown(2, "female:example", true)],
        },
        FilterGroup {
            mode: Commenter,
            filters: vec![shown(4, "commenter", true)],
        },
    ]
}

fn request(action: FilterScreenAction, state: Option<&ByteBuf>) -> FilterScreenRequest {
    FilterScreenRequest {
        version: 1,
        state: state.cloned(),
        action,
        filters: Vec::new(),
        mode: None,
        text: None,
        text_blank: false,
        id: None,
        enable: false,
    }
}

fn loaded(state: &ByteBuf, filters: Vec<StoredFilter>) -> FilterScreenRequest {
    FilterScreenRequest {
        filters,
        ..request(FiltersLoaded, Some(state))
    }
}

fn submit(state: &ByteBuf, mode: FilterMode, text: &str) -> FilterScreenRequest {
    FilterScreenRequest {
        mode: Some(mode),
        text: Some(text.to_owned()),
        text_blank: text.chars().all(char::is_whitespace),
        ..request(AddSubmitted, Some(state))
    }
}

fn remembered(state: &ByteBuf, id: Option<i64>) -> FilterScreenRequest {
    FilterScreenRequest {
        id,
        ..request(FilterRemembered, Some(state))
    }
}

fn named(action: FilterScreenAction, state: &ByteBuf, id: i64) -> FilterScreenRequest {
    FilterScreenRequest {
        id: Some(id),
        ..request(action, Some(state))
    }
}

fn triggered(state: &ByteBuf, id: i64, enable: bool) -> FilterScreenRequest {
    FilterScreenRequest {
        enable,
        ..named(FilterTriggered, state, id)
    }
}

fn answer(request: &FilterScreenRequest) -> FilterScreenPlan {
    let envelope = build_envelope(request);
    assert_eq!(
        (envelope.version, envelope.module.as_str()),
        (1, "filterScreen")
    );
    envelope.payload.expect("a plan")
}

fn rejection(request: &FilterScreenRequest) -> RustError {
    let envelope = build_envelope(request);
    assert!(envelope.payload.is_none());
    envelope.error.expect("an error")
}

fn start() -> FilterScreenPlan {
    answer(&request(Start, None))
}

/// The state once the store's filters are loading.
fn loading() -> ByteBuf {
    answer(&request(Launched, Some(&start().state))).state
}

/// The state once the sample loaded.
fn listed() -> ByteBuf {
    answer(&loaded(&loading(), sample())).state
}

/// The state once the add dialog opened on the sample.
fn adding_dialog() -> ByteBuf {
    answer(&request(AddTapped, Some(&listed()))).state
}

fn encoded(state: &FilterState) -> ByteBuf {
    ByteBuf::from(serde_cbor::to_vec(state).expect("encodes"))
}

#[test]
fn a_new_screen_loads_the_store_once_launched() {
    let fresh = start();
    assert!(fresh.effects.is_empty());
    assert!(!fresh.view.loaded && fresh.view.groups.is_empty() && !fresh.view.show_tip);
    let launched = answer(&request(Launched, Some(&fresh.state)));
    assert_eq!(launched.effects, vec![LoadFilters]);
    assert!(!launched.view.loaded);
}

#[test]
fn the_list_groups_filters_by_mode_in_the_store_order() {
    let list = answer(&loaded(&loading(), sample()));
    assert!(list.effects.is_empty());
    assert!(list.view.loaded && !list.view.show_tip);
    assert_eq!(list.view.groups, sample_groups());
    let empty = answer(&loaded(&loading(), Vec::new()));
    assert!(empty.view.loaded && empty.view.show_tip && empty.view.groups.is_empty());
}

#[test]
fn the_add_dialog_refuses_blank_and_stored_texts_then_closes() {
    let opened = answer(&request(AddTapped, Some(&listed())));
    assert_eq!(
        (opened.effects, opened.view.add_error),
        (vec![OpenAddDialog], None)
    );
    // The open dialog hides the button behind its scrim; another tap does nothing.
    assert!(
        answer(&request(AddTapped, Some(&opened.state)))
            .effects
            .is_empty()
    );
    let blank = answer(&submit(&opened.state, Title, "  "));
    assert_eq!(
        (blank.effects, blank.view.add_error),
        (vec![], Some(AddError::Empty))
    );
    let existing = answer(&submit(&blank.state, Title, "sample title"));
    assert_eq!(
        (existing.effects, existing.view.add_error),
        (vec![RememberFilter], None)
    );
    // A second submission while the first is stored changes nothing.
    let again = answer(&submit(&existing.state, Tag, NEW_TEXT));
    assert_eq!(
        (again.effects.as_slice(), &again.state),
        (&[][..], &existing.state)
    );
    let refused = answer(&remembered(&existing.state, None));
    assert_eq!(
        (refused.effects, refused.view.add_error),
        (vec![], Some(AddError::Exists))
    );
    let stored = answer(&submit(&refused.state, Tag, NEW_TEXT));
    assert_eq!(
        (stored.effects, stored.view.add_error),
        (vec![RememberFilter], None)
    );
    let added = answer(&remembered(&stored.state, Some(NEW_ID)));
    assert_eq!(
        (added.effects, added.view.add_error),
        (vec![CloseAddDialog], None)
    );
    let mut groups = sample_groups();
    groups[2].filters.push(shown(NEW_ID, NEW_TEXT, true));
    assert_eq!(added.view.groups, groups);
    // The dialog closed, so the button opens a new one.
    let reopened = answer(&request(AddTapped, Some(&added.state)));
    assert_eq!(reopened.effects, vec![OpenAddDialog]);
}

#[test]
fn a_dismissed_dialog_keeps_its_add_in_flight() {
    let dialog = adding_dialog();
    let dismissed = answer(&request(AddDismissed, Some(&dialog)));
    assert_eq!(dismissed.view, answer(&loaded(&loading(), sample())).view);
    let submitted = answer(&submit(&dialog, Tag, NEW_TEXT)).state;
    let gone = answer(&request(AddDismissed, Some(&submitted))).state;
    let added = answer(&remembered(&gone, Some(NEW_ID)));
    assert!(added.effects.is_empty());
    assert_eq!(added.view.groups[2].filters.len(), 2);
    let refused = answer(&remembered(&gone, None));
    assert_eq!((refused.effects, refused.view.add_error), (vec![], None));
    // A new dialog neither submits nor closes while the old add is in flight.
    let reopened = answer(&request(AddTapped, Some(&gone))).state;
    assert!(answer(&submit(&reopened, Tag, NEW_TEXT)).effects.is_empty());
    let ended = answer(&remembered(&reopened, Some(NEW_ID)));
    assert!(ended.effects.is_empty());
    assert_eq!(
        answer(&submit(&ended.state, Tag, "later")).effects,
        vec![RememberFilter]
    );
}

#[test]
fn a_filter_stored_before_the_list_loaded_joins_it_once() {
    let early = loading();
    let dialog = answer(&request(AddTapped, Some(&early))).state;
    let submitted = answer(&submit(&dialog, Tag, NEW_TEXT)).state;
    let added = answer(&remembered(&submitted, Some(NEW_ID)));
    assert_eq!(added.effects, vec![CloseAddDialog]);
    assert!(!added.view.loaded && added.view.groups.is_empty());
    let mut groups = sample_groups();
    groups[2].filters.push(shown(NEW_ID, NEW_TEXT, true));
    assert_eq!(answer(&loaded(&added.state, sample())).view.groups, groups);
    let mut with_it = sample();
    with_it.push(stored(NEW_ID, Tag, NEW_TEXT, true));
    assert_eq!(answer(&loaded(&added.state, with_it)).view.groups, groups);
}

#[test]
fn a_toggle_stores_the_flipped_filter() {
    let list = listed();
    let tapped = answer(&named(ToggleTapped, &list, 3));
    assert_eq!(
        (tapped.effects, &tapped.state),
        (vec![TriggerFilter], &list)
    );
    let flipped = answer(&triggered(&list, 3, true));
    assert!(flipped.effects.is_empty());
    assert_eq!(
        flipped.view.groups[0].filters[1],
        shown(3, "another title", true)
    );
    let back = answer(&triggered(&flipped.state, 3, false));
    assert_eq!(back.view, answer(&loaded(&loading(), sample())).view);
}

#[test]
fn a_deletion_asks_first() {
    let list = listed();
    let tapped = answer(&named(DeleteTapped, &list, 1));
    assert_eq!(
        (tapped.effects, &tapped.state),
        (vec![ConfirmDelete], &list)
    );
    let confirmed = answer(&named(DeleteConfirmed, &list, 1));
    assert_eq!(
        (confirmed.effects, &confirmed.state),
        (vec![ForgetFilter], &list)
    );
    let forgotten = answer(&named(FilterForgotten, &list, 1));
    let mut groups = sample_groups();
    groups[0].filters.remove(0);
    assert_eq!(forgotten.view.groups, groups);
    // Deleting the last filter shows the tip.
    let mut only_one = answer(&loaded(&loading(), vec![stored(1, Title, "only", true)])).state;
    only_one = answer(&named(FilterForgotten, &only_one, 1)).state;
    let view = answer(&request(AddDismissed, Some(&only_one))).view;
    assert!(view.loaded && view.show_tip && view.groups.is_empty());
}

#[test]
fn actions_out_of_their_phase_change_nothing() {
    let fresh = start().state;
    let early = loading();
    let list = listed();
    let cases = [
        loaded(&fresh, sample()),
        request(Launched, Some(&early)),
        request(Launched, Some(&list)),
        loaded(&list, sample()),
        named(ToggleTapped, &early, 1),
        named(DeleteTapped, &early, 1),
        named(ToggleTapped, &list, 99),
        named(DeleteTapped, &list, 99),
        named(DeleteConfirmed, &list, 99),
        named(FilterForgotten, &list, 99),
        triggered(&list, 99, true),
        submit(&list, Tag, NEW_TEXT),
        remembered(&list, Some(NEW_ID)),
        remembered(&adding_dialog(), None),
        request(AddDismissed, Some(&list)),
    ];
    for request in cases {
        let unchanged = answer(&request);
        assert!(unchanged.effects.is_empty(), "{request:?}");
        assert_eq!(
            Some(&unchanged.state),
            request.state.as_ref(),
            "{request:?}"
        );
    }
}

#[test]
fn malformed_requests_are_rejected() {
    let invalid = RustError::Error("Invalid filter screen request".to_owned());
    let early = loading();
    let list = listed();
    let twice = vec![stored(1, Title, "a", true), stored(1, Tag, "b", true)];
    let cases = [
        FilterScreenRequest {
            version: 2,
            ..request(Start, None)
        },
        request(Start, Some(&list)),
        request(Launched, None),
        loaded(&early, twice),
        FilterScreenRequest {
            filters: sample(),
            ..request(Launched, Some(&early))
        },
        FilterScreenRequest {
            mode: None,
            ..submit(&list, Tag, NEW_TEXT)
        },
        FilterScreenRequest {
            text: None,
            ..submit(&list, Tag, NEW_TEXT)
        },
        FilterScreenRequest {
            text_blank: true,
            ..request(AddTapped, Some(&list))
        },
        request(ToggleTapped, Some(&list)),
        named(Launched, &list, 1),
        FilterScreenRequest {
            enable: true,
            ..named(ToggleTapped, &list, 1)
        },
    ];
    for request in cases {
        assert_eq!(rejection(&request), invalid, "{request:?}");
    }
}

#[test]
fn malformed_states_are_rejected() {
    let bad_state = RustError::Error("Invalid filter screen state".to_owned());
    let state = |filters: Vec<StoredFilter>, dialog: Option<AddDialog>, adding: Option<Draft>| {
        encoded(&FilterState {
            phase: Phase::Loaded,
            filters,
            dialog,
            adding,
        })
    };
    let submitted = |error| {
        Some(AddDialog {
            error,
            submitted: true,
        })
    };
    let draft = Some(Draft {
        mode: Tag,
        text: NEW_TEXT.to_owned(),
    });
    let twice = vec![stored(1, Title, "a", true), stored(1, Tag, "b", true)];
    let states = [
        ByteBuf::from(vec![0xff]),
        ByteBuf::from(vec![0xa0]),
        state(twice, None, None),
        state(sample(), submitted(None), None),
        state(sample(), submitted(Some(AddError::Exists)), draft),
    ];
    for state in states {
        assert_eq!(
            rejection(&request(Launched, Some(&state))),
            bad_state,
            "{state:?}"
        );
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// A step after `start`, as the Kotlin tests send it.
#[derive(Clone)]
enum Step {
    Do(FilterScreenAction),
    Loaded(Vec<StoredFilter>),
    Submit(FilterMode, &'static str),
    Remembered(Option<i64>),
    Named(FilterScreenAction, i64),
    Triggered(i64, bool),
}

/// The sequences the Kotlin controller tests send.
fn chains() -> Vec<(&'static str, Vec<Step>)> {
    use Step::{Do, Loaded, Named, Remembered, Submit, Triggered};
    let load = vec![Do(Launched), Loaded(sample())];
    let chain = |steps: Vec<Step>| [load.clone(), steps].concat();
    vec![
        ("load", load.clone()),
        ("empty", vec![Do(Launched), Loaded(Vec::new())]),
        (
            "add",
            chain(vec![
                Do(AddTapped),
                Submit(Title, "  "),
                Submit(Title, "sample title"),
                Remembered(None),
                Submit(Tag, NEW_TEXT),
                Remembered(Some(NEW_ID)),
            ]),
        ),
        (
            "dismiss",
            chain(vec![
                Do(AddTapped),
                Submit(Tag, NEW_TEXT),
                Do(AddDismissed),
                Remembered(Some(NEW_ID)),
            ]),
        ),
        (
            "toggle",
            chain(vec![Named(ToggleTapped, 3), Triggered(3, true)]),
        ),
        (
            "delete",
            chain(vec![
                Named(DeleteTapped, 1),
                Named(DeleteConfirmed, 1),
                Named(FilterForgotten, 1),
            ]),
        ),
        (
            "early",
            vec![
                Do(Launched),
                Do(AddTapped),
                Submit(Tag, NEW_TEXT),
                Remembered(Some(NEW_ID)),
                Loaded(sample()),
            ],
        ),
    ]
}

fn wire_cases() -> Vec<(String, FilterScreenRequest)> {
    let mut cases = vec![("start".to_owned(), request(Start, None))];
    let fresh = start().state;
    for (name, steps) in chains() {
        let mut state = fresh.clone();
        for (index, step) in steps.into_iter().enumerate() {
            let next = match step {
                Step::Do(action) => request(action, Some(&state)),
                Step::Loaded(filters) => loaded(&state, filters),
                Step::Submit(mode, text) => submit(&state, mode, text),
                Step::Remembered(id) => remembered(&state, id),
                Step::Named(action, id) => named(action, &state, id),
                Step::Triggered(id, enable) => triggered(&state, id, enable),
            };
            state = answer(&next).state;
            cases.push((format!("{name}{}", index + 1), next));
        }
    }
    cases.push((
        "badVersion".to_owned(),
        FilterScreenRequest {
            version: 2,
            ..request(Start, None)
        },
    ));
    cases.push((
        "badState".to_owned(),
        request(Launched, Some(&ByteBuf::from(vec![0xff]))),
    ));
    cases
}

#[test]
fn the_wire_table_is_the_rust_answer_to_each_kotlin_request() {
    let mut table = String::new();
    let mut seen = Vec::new();
    for (name, request) in wire_cases() {
        let request_cbor = serde_cbor::to_vec(&request).expect("encodes");
        assert_eq!(
            serde_cbor::from_slice::<FilterScreenRequest>(&request_cbor).expect("decodes"),
            request
        );
        // Kotlin finds an answer by its request, so each request appears once.
        if seen.contains(&request_cbor) {
            continue;
        }
        let response = serde_cbor::to_vec(&build_envelope(&request)).expect("encodes");
        let _ = writeln!(table, "{name}\t{}\t{}", hex(&request_cbor), hex(&response));
        seen.push(request_cbor);
    }
    let committed = include_str!("../../../test_data/filter_screen_wire.tsv");
    if table != committed {
        eprintln!("{table}");
    }
    assert!(
        table == committed,
        "the wire table differs; the expected one is above"
    );
}
