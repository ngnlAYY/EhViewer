use super::{
    EhScreenAction, EhScreenEffect, EhScreenEffectKind, EhScreenPlan, EhScreenRequest,
    FavSlotSummary, FavSlotSummaryKind, build_envelope, effect,
};
use crate::contracts::RustError;
use std::fmt::Write as _;

use EhScreenAction::{
    AccountTapped, FavSlotPicked, FavSlotShown, FavSlotTapped, IgneousCleared, NewsTimePicked,
    NewsTimeTapped, SignOutConfirmed,
};
use EhScreenEffectKind::{
    ClearIgneous, ConfirmSignOut, PickFavSlot, PickNewsTime, SignOut, StoreFavSlot, StoreNewsTime,
};

/// 08:30:15, the news time the Kotlin tests store.
const NEWS_TIME: i32 = 8 * 3600 + 30 * 60 + 15;

fn request(action: EhScreenAction) -> EhScreenRequest {
    EhScreenRequest {
        version: 1,
        action,
        slot: None,
        signed_in: false,
        igneous: false,
        index: None,
        second_of_day: None,
        hour: None,
        minute: None,
    }
}

fn with_slot(action: EhScreenAction, slot: i32, signed_in: bool) -> EhScreenRequest {
    EhScreenRequest {
        slot: Some(slot),
        signed_in,
        ..request(action)
    }
}

fn account(igneous: bool) -> EhScreenRequest {
    EhScreenRequest {
        igneous,
        ..request(AccountTapped)
    }
}

fn picked(index: i32) -> EhScreenRequest {
    EhScreenRequest {
        index: Some(index),
        ..request(FavSlotPicked)
    }
}

fn news_tapped(second_of_day: i32) -> EhScreenRequest {
    EhScreenRequest {
        second_of_day: Some(second_of_day),
        ..request(NewsTimeTapped)
    }
}

fn news_picked(hour: i32, minute: i32) -> EhScreenRequest {
    EhScreenRequest {
        hour: Some(hour),
        minute: Some(minute),
        ..request(NewsTimePicked)
    }
}

fn answer(request: &EhScreenRequest) -> EhScreenPlan {
    let envelope = build_envelope(request);
    assert_eq!(
        (envelope.version, envelope.module.as_str()),
        (1, "ehScreen")
    );
    envelope.payload.expect("a plan")
}

fn only_effect(request: &EhScreenRequest) -> EhScreenEffect {
    let plan = answer(request);
    assert_eq!(plan.fav_slot, None);
    assert_eq!(plan.effects.len(), 1, "{request:?}");
    plan.effects[0]
}

fn rejected(request: &EhScreenRequest) -> bool {
    let envelope = build_envelope(request);
    envelope.payload.is_none()
        && envelope.error == Some(RustError::Error("Invalid EH screen request".to_owned()))
}

#[test]
fn the_summary_names_local_favourites_a_cloud_slot_or_warns() {
    let summary = |slot| answer(&with_slot(FavSlotShown, slot, false));
    let says = |kind, slot| EhScreenPlan {
        fav_slot: Some(FavSlotSummary { kind, slot }),
        effects: Vec::new(),
    };
    assert_eq!(summary(-1), says(FavSlotSummaryKind::Local, None));
    assert_eq!(summary(0), says(FavSlotSummaryKind::Slot, Some(0)));
    assert_eq!(summary(9), says(FavSlotSummaryKind::Slot, Some(9)));
    // "Disabled" (the default, -2) shows the warning, as the original did.
    for slot in [-2, 10, i32::MIN, i32::MAX] {
        assert_eq!(
            summary(slot),
            says(FavSlotSummaryKind::Warning, None),
            "{slot}"
        );
    }
}

#[test]
fn the_account_row_asks_and_offers_to_clear_igneous_when_set() {
    for igneous in [true, false] {
        assert_eq!(
            only_effect(&account(igneous)),
            EhScreenEffect {
                clear_igneous: igneous,
                ..effect(ConfirmSignOut)
            }
        );
    }
    assert_eq!(only_effect(&request(SignOutConfirmed)), effect(SignOut));
    assert_eq!(only_effect(&request(IgneousCleared)), effect(ClearIgneous));
}

#[test]
fn the_favourites_picker_lists_the_cloud_slots_when_signed_in() {
    let pick = |favorites, selected| EhScreenEffect {
        favorites: Some(favorites),
        selected: Some(selected),
        ..effect(PickFavSlot)
    };
    assert_eq!(
        only_effect(&with_slot(FavSlotTapped, -2, true)),
        pick(10, 0)
    );
    assert_eq!(
        only_effect(&with_slot(FavSlotTapped, -1, false)),
        pick(0, 1)
    );
    // A slot the list does not have checks no row; Kotlin's addition wraps.
    assert_eq!(
        only_effect(&with_slot(FavSlotTapped, 9, false)),
        pick(0, 11)
    );
    assert_eq!(
        only_effect(&with_slot(FavSlotTapped, i32::MAX, true)),
        pick(10, i32::MIN + 1)
    );
    let store = |slot| EhScreenEffect {
        slot: Some(slot),
        ..effect(StoreFavSlot)
    };
    assert_eq!(only_effect(&picked(0)), store(-2));
    assert_eq!(only_effect(&picked(1)), store(-1));
    assert_eq!(only_effect(&picked(11)), store(9));
    assert!(rejected(&picked(12)));
    assert!(rejected(&picked(-1)));
}

#[test]
fn the_news_time_picks_hours_and_minutes_and_drops_the_seconds() {
    let pick = |hour, minute| EhScreenEffect {
        hour: Some(hour),
        minute: Some(minute),
        ..effect(PickNewsTime)
    };
    assert_eq!(only_effect(&news_tapped(NEWS_TIME)), pick(8, 30));
    assert_eq!(only_effect(&news_tapped(0)), pick(0, 0));
    assert_eq!(only_effect(&news_tapped(86_399)), pick(23, 59));
    assert!(rejected(&news_tapped(86_400)));
    assert!(rejected(&news_tapped(-1)));
    let store = |second| EhScreenEffect {
        second_of_day: Some(second),
        ..effect(StoreNewsTime)
    };
    assert_eq!(only_effect(&news_picked(8, 30)), store(30_600));
    assert_eq!(only_effect(&news_picked(0, 0)), store(0));
    assert_eq!(only_effect(&news_picked(23, 59)), store(86_340));
    for (hour, minute) in [(24, 0), (-1, 0), (0, 60), (0, -1)] {
        assert!(rejected(&news_picked(hour, minute)), "{hour}:{minute}");
    }
}

#[test]
fn requests_with_another_version_or_other_fields_are_rejected() {
    let cases = [
        EhScreenRequest {
            version: 2,
            ..request(SignOutConfirmed)
        },
        request(FavSlotShown),
        request(FavSlotTapped),
        request(FavSlotPicked),
        request(NewsTimeTapped),
        with_slot(AccountTapped, 1, false),
        with_slot(FavSlotShown, 1, true),
        EhScreenRequest {
            igneous: true,
            ..request(SignOutConfirmed)
        },
        EhScreenRequest {
            hour: Some(8),
            ..request(NewsTimePicked)
        },
        EhScreenRequest {
            index: Some(1),
            ..with_slot(FavSlotTapped, 1, true)
        },
    ];
    for request in cases {
        assert!(rejected(&request), "{request:?}");
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// The requests the Kotlin controller and bridge tests send.
fn wire_cases() -> Vec<(&'static str, EhScreenRequest)> {
    vec![
        ("favShownLocal", with_slot(FavSlotShown, -1, false)),
        ("favShownSlot", with_slot(FavSlotShown, 3, false)),
        ("favShownWarning", with_slot(FavSlotShown, -2, false)),
        ("account", account(true)),
        ("accountWithoutIgneous", account(false)),
        ("signOut", request(SignOutConfirmed)),
        ("igneous", request(IgneousCleared)),
        ("favTapped", with_slot(FavSlotTapped, -2, true)),
        ("favTappedSignedOut", with_slot(FavSlotTapped, -1, false)),
        ("favPicked", picked(5)),
        ("favPickedLocal", picked(1)),
        ("newsTapped", news_tapped(NEWS_TIME)),
        ("newsPicked", news_picked(8, 30)),
        (
            "badVersion",
            EhScreenRequest {
                version: 2,
                ..request(SignOutConfirmed)
            },
        ),
        ("badIndex", picked(12)),
        ("badTime", news_picked(24, 0)),
    ]
}

#[test]
fn the_wire_table_is_the_rust_answer_to_each_kotlin_request() {
    let mut table = String::new();
    for (name, request) in wire_cases() {
        let request_cbor = serde_cbor::to_vec(&request).expect("encodes");
        assert_eq!(
            serde_cbor::from_slice::<EhScreenRequest>(&request_cbor).expect("decodes"),
            request
        );
        let response = serde_cbor::to_vec(&build_envelope(&request)).expect("encodes");
        let _ = writeln!(table, "{name}\t{}\t{}", hex(&request_cbor), hex(&response));
    }
    let committed = include_str!("../../../test_data/eh_screen_wire.tsv");
    if table != committed {
        eprintln!("{table}");
    }
    assert!(
        table == committed,
        "the wire table differs; the expected one is above"
    );
}
