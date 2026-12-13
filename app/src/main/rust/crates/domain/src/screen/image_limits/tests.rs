use super::{
    Funds, ImageLimitsAction, ImageLimitsEffectKind, ImageLimitsPlan, ImageLimitsRequest,
    ImageLimitsView, Limits, LimitsSummary, build_envelope,
};
use crate::contracts::RustError;
use std::fmt::Write as _;

use ImageLimitsAction::{Fetched, GuestTapped, RefreshStarted, ResetTapped, Tapped};
use ImageLimitsEffectKind::{
    ClearLimits, ConfirmSignIn, FetchLimits, RefreshLimits, ResetLimits, ShowLimits, SignOut,
};

const fn request(action: ImageLimitsAction) -> ImageLimitsRequest {
    ImageLimitsRequest {
        version: 1,
        action,
        failed: false,
        limits: None,
        funds: None,
    }
}

const fn refresh(failed: bool) -> ImageLimitsRequest {
    ImageLimitsRequest {
        failed,
        ..request(RefreshStarted)
    }
}

const fn fetched(current: i32, maximum: i32, reset_cost: i32) -> ImageLimitsRequest {
    ImageLimitsRequest {
        limits: Some(Limits {
            current,
            maximum,
            reset_cost,
        }),
        funds: Some(Funds {
            gp: 1_200,
            credit: 30,
        }),
        ..request(Fetched)
    }
}

fn answer(request: &ImageLimitsRequest) -> ImageLimitsPlan {
    let envelope = build_envelope(request);
    assert_eq!(
        (envelope.version, envelope.module.as_str()),
        (1, "imageLimits")
    );
    envelope.payload.expect("a plan")
}

fn view(request: &ImageLimitsRequest) -> ImageLimitsView {
    let plan = answer(request);
    assert!(plan.effects.is_empty());
    plan.view.expect("a view")
}

fn rejected(request: &ImageLimitsRequest) -> bool {
    let envelope = build_envelope(request);
    envelope.payload.is_none()
        && envelope.error == Some(RustError::Error("Invalid image limits request".to_owned()))
}

#[test]
fn a_signed_in_click_refreshes_and_shows_the_limits() {
    let plan = answer(&request(Tapped));
    assert_eq!(plan.effects, vec![RefreshLimits, ShowLimits]);
    assert!(plan.view.is_none());
}

#[test]
fn a_refresh_drops_only_a_failure() {
    assert_eq!(
        answer(&refresh(true)).effects,
        vec![ClearLimits, FetchLimits]
    );
    assert_eq!(answer(&refresh(false)).effects, vec![FetchLimits]);
}

#[test]
fn the_dialog_reads_the_maximum_and_the_reset_cost() {
    assert_eq!(
        view(&fetched(120, 5_000, 40)),
        ImageLimitsView {
            meter: true,
            summary: LimitsSummary::Count,
            current: 120,
            maximum: 5_000,
            gp: 1_200,
            credit: 30,
            reset_cost: Some(40),
        }
    );
    let restricted = view(&fetched(0, -1, 0));
    assert_eq!(
        (restricted.meter, restricted.summary, restricted.reset_cost),
        (false, LimitsSummary::Restricted, None)
    );
    let normal = view(&fetched(0, 0, -5));
    assert_eq!(
        (normal.meter, normal.summary, normal.reset_cost),
        (false, LimitsSummary::Normal, None)
    );
    // Any other maximum counts, with a meter only when it is positive.
    let odd = view(&fetched(3, -2, 0));
    assert_eq!((odd.meter, odd.summary), (false, LimitsSummary::Count));
}

#[test]
fn the_reset_drops_resets_and_refreshes() {
    assert_eq!(
        answer(&request(ResetTapped)).effects,
        vec![ClearLimits, ResetLimits, RefreshLimits]
    );
}

#[test]
fn a_guest_is_asked_to_sign_in_and_signed_out() {
    assert_eq!(
        answer(&request(GuestTapped)).effects,
        vec![ConfirmSignIn, SignOut]
    );
}

#[test]
fn malformed_requests_are_rejected() {
    assert!(rejected(&ImageLimitsRequest {
        version: 2,
        ..request(Tapped)
    }));
    assert!(rejected(&ImageLimitsRequest {
        failed: true,
        ..request(Tapped)
    }));
    assert!(rejected(&ImageLimitsRequest {
        limits: None,
        ..fetched(1, 2, 3)
    }));
    assert!(rejected(&ImageLimitsRequest {
        funds: None,
        ..fetched(1, 2, 3)
    }));
    assert!(rejected(&ImageLimitsRequest {
        funds: fetched(1, 2, 3).funds,
        ..request(ResetTapped)
    }));
    assert!(rejected(&ImageLimitsRequest {
        limits: fetched(1, 2, 3).limits,
        ..request(RefreshStarted)
    }));
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// The requests the Kotlin controller and bridge tests send.
fn wire_cases() -> Vec<(&'static str, ImageLimitsRequest)> {
    vec![
        ("tapped", request(Tapped)),
        ("guestTapped", request(GuestTapped)),
        ("refresh", refresh(false)),
        ("refreshFailed", refresh(true)),
        ("counted", fetched(120, 5_000, 40)),
        ("restricted", fetched(0, -1, 0)),
        ("normal", fetched(0, 0, 0)),
        ("reset", request(ResetTapped)),
        (
            "badVersion",
            ImageLimitsRequest {
                version: 2,
                ..request(Tapped)
            },
        ),
        (
            "badFlag",
            ImageLimitsRequest {
                failed: true,
                ..request(Tapped)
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
            serde_cbor::from_slice::<ImageLimitsRequest>(&request_cbor).expect("decodes"),
            request
        );
        let response = serde_cbor::to_vec(&build_envelope(&request)).expect("encodes");
        let _ = writeln!(table, "{name}\t{}\t{}", hex(&request_cbor), hex(&response));
    }
    let committed = include_str!("../../../test_data/image_limits_wire.tsv");
    if table != committed {
        eprintln!("{table}");
    }
    assert!(
        table == committed,
        "the wire table differs; the expected one is above"
    );
}
