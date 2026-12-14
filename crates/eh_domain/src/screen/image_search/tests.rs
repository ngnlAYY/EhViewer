use super::{
    ImageSearchScreenAction, ImageSearchScreenEffect, ImageSearchScreenEffectKind,
    ImageSearchScreenPlan, ImageSearchScreenRequest, ImageSearchScreenView, build_envelope,
};
use crate::contracts::RustError;
use serde_bytes::ByteBuf;
use std::fmt::Write as _;

use ImageSearchScreenAction::{ImagePicked, Restore, Search, SelectImage, Start};
use ImageSearchScreenEffectKind::{PickImage, SearchImage, ShowSelectImageFirst};

/// The picked image the Kotlin tests report.
const IMAGE: &str = "content://media/picker/0/com.android.providers.media.photopicker/media/42";

fn request(action: ImageSearchScreenAction, state: Option<&ByteBuf>) -> ImageSearchScreenRequest {
    ImageSearchScreenRequest {
        version: 1,
        state: state.cloned(),
        action,
        image: None,
    }
}

fn picked(state: &ByteBuf, image: Option<&str>) -> ImageSearchScreenRequest {
    ImageSearchScreenRequest {
        image: image.map(str::to_owned),
        ..request(ImagePicked, Some(state))
    }
}

fn answer(request: &ImageSearchScreenRequest) -> ImageSearchScreenPlan {
    let envelope = build_envelope(request);
    assert_eq!(
        (envelope.version, envelope.module.as_str()),
        (1, "imageSearchScreen")
    );
    envelope.payload.expect("a plan")
}

fn rejection(request: &ImageSearchScreenRequest) -> RustError {
    let envelope = build_envelope(request);
    assert!(envelope.payload.is_none());
    envelope.error.expect("an error")
}

fn start() -> ImageSearchScreenPlan {
    answer(&request(Start, None))
}

fn effect(kind: ImageSearchScreenEffectKind, image: Option<&str>) -> ImageSearchScreenEffect {
    ImageSearchScreenEffect {
        kind,
        image: image.map(str::to_owned),
    }
}

fn showing(image: Option<&str>) -> ImageSearchScreenView {
    ImageSearchScreenView {
        image: image.map(str::to_owned),
    }
}

#[test]
fn a_new_screen_has_no_image_and_a_search_asks_for_one() {
    let plan = start();
    assert_eq!(plan.view, showing(None));
    assert!(plan.effects.is_empty());
    let search = answer(&request(Search, Some(&plan.state)));
    assert_eq!(search.effects, vec![effect(ShowSelectImageFirst, None)]);
    assert_eq!(search.state, plan.state);
}

#[test]
fn the_select_button_opens_the_picker_and_keeps_what_it_returns() {
    let fresh = start().state;
    let select = answer(&request(SelectImage, Some(&fresh)));
    assert_eq!(select.effects, vec![effect(PickImage, None)]);
    assert_eq!(select.state, fresh);
    let chosen = answer(&picked(&fresh, Some(IMAGE)));
    assert_eq!(chosen.view, showing(Some(IMAGE)));
    assert!(chosen.effects.is_empty());
    let search = answer(&request(Search, Some(&chosen.state)));
    assert_eq!(search.effects, vec![effect(SearchImage, Some(IMAGE))]);
    // Closing the picker without a choice clears the image, as the original
    // assigned what the picker returned.
    let cleared = answer(&picked(&chosen.state, None));
    assert_eq!(cleared.view, showing(None));
}

#[test]
fn a_recreated_screen_keeps_its_image() {
    let chosen = answer(&picked(&start().state, Some(IMAGE)));
    let restored = answer(&request(Restore, Some(&chosen.state)));
    assert_eq!(restored.view, showing(Some(IMAGE)));
    assert!(restored.effects.is_empty());
}

#[test]
fn malformed_requests_and_states_are_rejected() {
    let invalid = RustError::Error("Invalid image search screen request".to_owned());
    let bad_state = RustError::Error("Invalid image search screen state".to_owned());
    let fresh = start().state;
    let cases = [
        (
            ImageSearchScreenRequest {
                version: 2,
                ..request(Start, None)
            },
            &invalid,
        ),
        (request(Start, Some(&fresh)), &invalid),
        (request(Search, None), &invalid),
        (
            ImageSearchScreenRequest {
                image: Some(IMAGE.to_owned()),
                ..request(Search, Some(&fresh))
            },
            &invalid,
        ),
        (
            request(Search, Some(&ByteBuf::from(vec![0xff]))),
            &bad_state,
        ),
    ];
    for (request, error) in cases {
        assert_eq!(&rejection(&request), error, "{request:?}");
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// A step after `start`, as the Kotlin tests send it.
#[derive(Clone, Copy)]
enum Step {
    Do(ImageSearchScreenAction),
    Picked(Option<&'static str>),
}

/// The sequences the Kotlin screen, controller and bridge tests send.
fn chains() -> Vec<(&'static str, Vec<Step>)> {
    use Step::{Do, Picked};
    vec![
        ("empty", vec![Do(Search), Do(SelectImage), Picked(None)]),
        (
            "picked",
            vec![
                Picked(Some(IMAGE)),
                Do(Search),
                Do(Restore),
                Do(SelectImage),
                Picked(None),
            ],
        ),
    ]
}

fn wire_cases() -> Vec<(String, ImageSearchScreenRequest)> {
    let mut cases = vec![("start".to_owned(), request(Start, None))];
    let fresh = start().state;
    for (name, steps) in chains() {
        let mut state = fresh.clone();
        for (index, step) in steps.into_iter().enumerate() {
            let next = match step {
                Step::Do(action) => request(action, Some(&state)),
                Step::Picked(image) => picked(&state, image),
            };
            state = answer(&next).state;
            cases.push((format!("{name}{}", index + 1), next));
        }
    }
    cases.push((
        "badVersion".to_owned(),
        ImageSearchScreenRequest {
            version: 2,
            ..request(Start, None)
        },
    ));
    cases.push((
        "badState".to_owned(),
        request(Search, Some(&ByteBuf::from(vec![0xff]))),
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
            serde_cbor::from_slice::<ImageSearchScreenRequest>(&request_cbor).expect("decodes"),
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
    let committed = include_str!("../../../test_data/image_search_screen_wire.tsv");
    if table != committed {
        eprintln!("{table}");
    }
    assert!(
        table == committed,
        "the wire table differs; the expected one is above"
    );
}
