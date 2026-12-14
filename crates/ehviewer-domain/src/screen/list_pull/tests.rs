use super::{PullAction, PullEffect, PullPlan, PullRequest, build_envelope};
use crate::contracts::RustError;
use std::fmt::Write as _;

use PullAction::{PullShown, Pulled};
use PullEffect::{AwaitLoads, HideRefreshing, OfferPull, Reload, RetryFailed, ShowRefreshing};

const fn request(action: PullAction) -> PullRequest {
    PullRequest {
        version: 1,
        action,
        settled: false,
        at_start: false,
    }
}

const fn settled() -> PullRequest {
    PullRequest {
        settled: true,
        ..request(PullShown)
    }
}

const fn at_start() -> PullRequest {
    PullRequest {
        at_start: true,
        ..request(Pulled)
    }
}

fn effects(request: &PullRequest) -> Vec<PullEffect> {
    let envelope = build_envelope(request);
    assert_eq!(
        (envelope.version, envelope.module.as_str()),
        (1, "listPull")
    );
    let PullPlan { effects } = envelope.payload.expect("a plan");
    effects
}

fn rejected(request: &PullRequest) -> bool {
    let envelope = build_envelope(request);
    envelope.payload.is_none()
        && envelope.error == Some(RustError::Error("Invalid list pull request".to_owned()))
}

#[test]
fn a_pull_is_offered_only_once_the_reload_settles() {
    assert_eq!(effects(&settled()), vec![OfferPull]);
    assert_eq!(effects(&request(PullShown)), Vec::new());
}

#[test]
fn a_pull_at_the_start_reloads_the_list() {
    assert_eq!(
        effects(&at_start()),
        vec![ShowRefreshing, Reload, AwaitLoads, HideRefreshing]
    );
}

#[test]
fn a_pull_elsewhere_loads_again_what_failed() {
    assert_eq!(
        effects(&request(Pulled)),
        vec![ShowRefreshing, RetryFailed, AwaitLoads, HideRefreshing]
    );
}

#[test]
fn a_request_carries_only_the_facts_its_step_reads() {
    assert!(rejected(&PullRequest {
        version: 2,
        ..settled()
    }));
    assert!(rejected(&PullRequest {
        at_start: true,
        ..settled()
    }));
    assert!(rejected(&PullRequest {
        settled: true,
        ..at_start()
    }));
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// The requests the Kotlin pull and bridge tests send.
fn wire_cases() -> Vec<(&'static str, PullRequest)> {
    vec![
        ("shownSettled", settled()),
        ("shownLoading", request(PullShown)),
        ("pulledAtStart", at_start()),
        ("pulled", request(Pulled)),
        (
            "badVersion",
            PullRequest {
                version: 2,
                ..settled()
            },
        ),
        (
            "badFact",
            PullRequest {
                settled: true,
                ..at_start()
            },
        ),
    ]
}

#[test]
fn the_wire_table_is_the_rust_answer_to_each_kotlin_request() {
    let mut table = String::new();
    for (name, request) in wire_cases() {
        let request_cbor = serde_cbor::to_vec(&request).expect("encodes");
        assert_eq!(
            serde_cbor::from_slice::<PullRequest>(&request_cbor).expect("decodes"),
            request
        );
        let response = serde_cbor::to_vec(&build_envelope(&request)).expect("encodes");
        let _ = writeln!(table, "{name}\t{}\t{}", hex(&request_cbor), hex(&response));
    }
    let committed = include_str!("../../../test_data/list_pull_wire.tsv");
    if table != committed {
        eprintln!("{table}");
    }
    assert!(
        table == committed,
        "the wire table differs; the expected one is above"
    );
}
