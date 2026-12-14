use super::{
    Decision, DecisionKind, DecisionRequest, FAVORITE_ADD_INTERVAL_MILLIS, Outcome, build_envelope,
};
use crate::gallery::GallerySite;
use ehviewer_domain::contracts::RustError;
use std::fmt::Write as _;

fn request(kind: DecisionKind) -> DecisionRequest {
    DecisionRequest {
        version: 1,
        kind,
        first_segment: None,
        location: None,
        location_first_segment: None,
        user_id: None,
        site: None,
        category: None,
    }
}

fn decide(request: &DecisionRequest) -> Decision {
    let envelope = build_envelope(request);
    assert_eq!(
        (envelope.version, envelope.module.as_str()),
        (1, "engineDecision")
    );
    let decision = envelope.payload.expect("a decision");
    assert_eq!(decision.kind, request.kind);
    decision
}

fn outcome(request: &DecisionRequest) -> Option<Outcome> {
    decide(request).outcome
}

#[test]
fn responses_on_the_login_bounce_are_not_logged_in() {
    let response = |first_segment| DecisionRequest {
        first_segment,
        ..request(DecisionKind::Response)
    };
    assert_eq!(
        outcome(&response(Some("bounce_login.php".to_owned()))),
        Some(Outcome::NotLoggedIn)
    );
    for first_segment in [
        None,
        Some(String::new()),
        Some("g".to_owned()),
        Some("Bounce_login.php".to_owned()),
        Some("bounce_login.php5".to_owned()),
    ] {
        assert_eq!(outcome(&response(first_segment)), Some(Outcome::Parse));
    }
}

#[test]
fn the_original_image_location_decides_the_result() {
    let image = |location: Option<&str>, location_first_segment| DecisionRequest {
        location: location.map(str::to_owned),
        location_first_segment,
        ..request(DecisionKind::OriginalImage)
    };
    assert_eq!(outcome(&image(None, None)), Some(Outcome::MissingLocation));
    assert_eq!(
        outcome(&image(None, Some("bounce_login.php".to_owned()))),
        Some(Outcome::MissingLocation)
    );
    assert_eq!(
        outcome(&image(
            Some("https://forums.e-hentai.org/bounce_login.php?b=d"),
            Some("bounce_login.php".to_owned())
        )),
        Some(Outcome::InsufficientGp)
    );
    assert_eq!(
        outcome(&image(
            Some("https://x.hath.network/h/a/b.jpg"),
            Some("h".to_owned())
        )),
        Some(Outcome::Location)
    );
    assert_eq!(outcome(&image(Some(""), None)), Some(Outcome::Location));
}

#[test]
fn the_torrent_key_needs_a_member_id() {
    let decision = decide(&DecisionRequest {
        user_id: Some("1234567".to_owned()),
        ..request(DecisionKind::TorrentKey)
    });
    assert_eq!(
        (decision.outcome, decision.text.as_deref()),
        (Some(Outcome::Fetch), Some("1234567x"))
    );
    let skipped = decide(&request(DecisionKind::TorrentKey));
    assert_eq!((skipped.outcome, skipped.text), (Some(Outcome::Skip), None));
}

#[test]
fn only_exhentai_archive_lists_read_the_funds() {
    let archive = |site| DecisionRequest {
        site: Some(site),
        ..request(DecisionKind::ArchiveList)
    };
    assert_eq!(
        outcome(&archive(GallerySite::ExHentai)),
        Some(Outcome::Fetch)
    );
    assert_eq!(outcome(&archive(GallerySite::Public)), Some(Outcome::Skip));
}

#[test]
fn favorite_categories_are_minus_one_or_zero_to_nine() {
    let category = |category| DecisionRequest {
        category: Some(category),
        ..request(DecisionKind::FavoriteCategory)
    };
    for valid in [-1, 0, 5, 9] {
        let decision = decide(&category(valid));
        assert_eq!(
            (decision.outcome, decision.text),
            (Some(Outcome::Valid), None)
        );
    }
    for invalid in [-2, 10, i32::MIN, i32::MAX] {
        let decision = decide(&category(invalid));
        assert_eq!(decision.outcome, Some(Outcome::Invalid));
        assert_eq!(decision.text, Some(format!("Invalid dstCat: {invalid}")));
    }
}

#[test]
fn favorites_added_one_by_one_start_a_second_apart() {
    let decision = decide(&request(DecisionKind::FavoritePacing));
    assert_eq!(FAVORITE_ADD_INTERVAL_MILLIS, 1000);
    assert_eq!(
        (decision.outcome, decision.text, decision.millis),
        (None, None, Some(1000))
    );
}

#[test]
fn invalid_requests_are_refused() {
    for request in [
        DecisionRequest {
            version: 2,
            ..request(DecisionKind::FavoritePacing)
        },
        request(DecisionKind::ArchiveList),
        request(DecisionKind::FavoriteCategory),
    ] {
        let envelope = build_envelope(&request);
        assert_eq!(envelope.payload, None);
        assert_eq!(
            envelope.error,
            Some(RustError::Error(
                "Invalid engine decision request".to_owned()
            ))
        );
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// The requests the Kotlin tests send, by name. The Kotlin fake native call
/// answers each with this table's response, so both sides encode alike.
fn wire_cases() -> Vec<(&'static str, DecisionRequest)> {
    vec![
        (
            "response",
            DecisionRequest {
                first_segment: Some("g".to_owned()),
                ..request(DecisionKind::Response)
            },
        ),
        ("responseRoot", request(DecisionKind::Response)),
        (
            "responseBounce",
            DecisionRequest {
                first_segment: Some("bounce_login.php".to_owned()),
                ..request(DecisionKind::Response)
            },
        ),
        (
            "originalImage",
            DecisionRequest {
                location: Some("https://x.hath.network/h/a/b.jpg".to_owned()),
                location_first_segment: Some("h".to_owned()),
                ..request(DecisionKind::OriginalImage)
            },
        ),
        (
            "originalImageBounce",
            DecisionRequest {
                location: Some("https://forums.e-hentai.org/bounce_login.php?b=d".to_owned()),
                location_first_segment: Some("bounce_login.php".to_owned()),
                ..request(DecisionKind::OriginalImage)
            },
        ),
        ("originalImageMissing", request(DecisionKind::OriginalImage)),
        (
            "torrentKey",
            DecisionRequest {
                user_id: Some("1234567".to_owned()),
                ..request(DecisionKind::TorrentKey)
            },
        ),
        ("torrentKeySignedOut", request(DecisionKind::TorrentKey)),
        (
            "archiveList",
            DecisionRequest {
                site: Some(GallerySite::Public),
                ..request(DecisionKind::ArchiveList)
            },
        ),
        (
            "archiveListEx",
            DecisionRequest {
                site: Some(GallerySite::ExHentai),
                ..request(DecisionKind::ArchiveList)
            },
        ),
        (
            "favoriteCategory",
            DecisionRequest {
                category: Some(3),
                ..request(DecisionKind::FavoriteCategory)
            },
        ),
        (
            "favoriteCategoryRemove",
            DecisionRequest {
                category: Some(-1),
                ..request(DecisionKind::FavoriteCategory)
            },
        ),
        (
            "favoriteCategoryInvalid",
            DecisionRequest {
                category: Some(10),
                ..request(DecisionKind::FavoriteCategory)
            },
        ),
        ("favoritePacing", request(DecisionKind::FavoritePacing)),
    ]
}

#[test]
fn the_wire_table_is_the_rust_answer_to_each_kotlin_request() {
    let mut table = String::new();
    for (name, request) in wire_cases() {
        let request_cbor = serde_cbor::to_vec(&request).expect("encodes");
        assert_eq!(
            serde_cbor::from_slice::<DecisionRequest>(&request_cbor).expect("decodes"),
            request
        );
        let response = serde_cbor::to_vec(&build_envelope(&request)).expect("encodes");
        let _ = writeln!(table, "{name}\t{}\t{}", hex(&request_cbor), hex(&response));
    }
    let committed = include_str!("../../test_data/engine_decision_wire.tsv");
    if table != committed {
        eprintln!("{table}");
    }
    assert!(
        table == committed,
        "the wire table differs; the expected one is above"
    );
}
