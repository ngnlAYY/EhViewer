use super::{ListLoad, ListPagingEffect, ListPagingPlan, ListPagingRequest, build_envelope};
use crate::contracts::RustError;
use std::fmt::Write as _;

use ListLoad::{Append, Prepend, Refresh};
use ListPagingEffect::{GoToPage, IndexAfter, IndexBefore, LoadLinkedPage, LoadNumberedPage};

const fn linked(load: ListLoad, keyed: bool) -> ListPagingRequest {
    ListPagingRequest {
        version: 1,
        load,
        keyed,
        numbered: false,
    }
}

const fn numbered(load: ListLoad, keyed: bool) -> ListPagingRequest {
    ListPagingRequest {
        numbered: true,
        ..linked(load, keyed)
    }
}

fn effects(request: &ListPagingRequest) -> Vec<ListPagingEffect> {
    let envelope = build_envelope(request);
    assert_eq!(
        (envelope.version, envelope.module.as_str()),
        (1, "listPaging")
    );
    let ListPagingPlan { effects } = envelope.payload.expect("a plan");
    effects
}

fn rejected(request: &ListPagingRequest) -> bool {
    let envelope = build_envelope(request);
    envelope.payload.is_none()
        && envelope.error == Some(RustError::Error("Invalid list paging request".to_owned()))
}

#[test]
fn a_toplist_goes_to_the_page_its_key_numbers() {
    for load in [Refresh, Prepend, Append] {
        assert_eq!(
            effects(&numbered(load, true)),
            vec![GoToPage, LoadNumberedPage],
            "{load:?}"
        );
    }
}

#[test]
fn a_toplists_first_load_stays_on_the_querys_page() {
    assert_eq!(effects(&numbered(Refresh, false)), vec![LoadNumberedPage]);
}

#[test]
fn a_linked_list_moves_before_or_after_the_key() {
    assert_eq!(
        effects(&linked(Prepend, true)),
        vec![IndexBefore, LoadLinkedPage]
    );
    assert_eq!(
        effects(&linked(Append, true)),
        vec![IndexAfter, LoadLinkedPage]
    );
    // A reload with a key starts before it, as a load before it does.
    assert_eq!(
        effects(&linked(Refresh, true)),
        vec![IndexBefore, LoadLinkedPage]
    );
}

#[test]
fn a_linked_lists_first_load_loads_the_query_as_it_is() {
    assert_eq!(effects(&linked(Refresh, false)), vec![LoadLinkedPage]);
}

#[test]
fn a_load_before_or_after_a_page_needs_a_key() {
    for load in [Prepend, Append] {
        assert!(rejected(&linked(load, false)), "{load:?}");
        assert!(rejected(&numbered(load, false)), "{load:?}");
    }
}

#[test]
fn another_version_is_rejected() {
    assert!(rejected(&ListPagingRequest {
        version: 2,
        ..linked(Refresh, false)
    }));
    assert!(rejected(&ListPagingRequest {
        version: 0,
        ..numbered(Append, true)
    }));
}

#[test]
fn flags_left_out_read_as_false() {
    let request: ListPagingRequest =
        serde_cbor::from_slice(&serde_cbor::to_vec(&linked(Refresh, false)).expect("encodes"))
            .expect("decodes");
    assert_eq!(request, linked(Refresh, false));
    let encoded = serde_cbor::to_vec(&linked(Refresh, false)).expect("encodes");
    assert!(
        !encoded.windows(5).any(|window| window == b"keyed"),
        "false flags are left out"
    );
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// The requests the Kotlin paging and bridge tests send.
fn wire_cases() -> Vec<(&'static str, ListPagingRequest)> {
    vec![
        ("firstNumbered", numbered(Refresh, false)),
        ("refreshNumbered", numbered(Refresh, true)),
        ("prependNumbered", numbered(Prepend, true)),
        ("appendNumbered", numbered(Append, true)),
        ("first", linked(Refresh, false)),
        ("refreshKeyed", linked(Refresh, true)),
        ("prepend", linked(Prepend, true)),
        ("append", linked(Append, true)),
        (
            "badVersion",
            ListPagingRequest {
                version: 2,
                ..linked(Refresh, false)
            },
        ),
        ("keylessPrepend", linked(Prepend, false)),
        ("keylessAppend", linked(Append, false)),
        ("keylessNumbered", numbered(Append, false)),
    ]
}

#[test]
fn the_wire_table_is_the_rust_answer_to_each_kotlin_request() {
    let mut table = String::new();
    for (name, request) in wire_cases() {
        let request_cbor = serde_cbor::to_vec(&request).expect("encodes");
        assert_eq!(
            serde_cbor::from_slice::<ListPagingRequest>(&request_cbor).expect("decodes"),
            request
        );
        let response = serde_cbor::to_vec(&build_envelope(&request)).expect("encodes");
        let _ = writeln!(table, "{name}\t{}\t{}", hex(&request_cbor), hex(&response));
    }
    let committed = include_str!("../../../test_data/list_paging_wire.tsv");
    if table != committed {
        eprintln!("{table}");
    }
    assert!(
        table == committed,
        "the wire table differs; the expected one is above"
    );
}
