use super::{
    PageActionsAction, PageActionsEffect, PageActionsEffectKind, PageActionsPlan,
    PageActionsRequest, build_envelope,
};
use crate::contracts::RustError;
use std::fmt::Write as _;

use PageActionsAction::{
    ChooserMissing, CopyImageProvided, CopyTapped, DocumentNamed, DocumentPicked, ImageInserted,
    ImageNamed, ImageWritten, PermissionAnswered, PicturesDirectoryPrepared, SaveTapped,
    SaveToFailed, SaveToTapped, ShareImageProvided, ShareTapped,
};
use PageActionsEffectKind::{
    CopyToClipboard, DeleteImage, InsertImage, NameImage, PickDocument, PreparePicturesDirectory,
    ProvideImage, PublishImage, RequestStoragePermission, Share, ShowCannotSave, ShowCopied,
    ShowNoActivity, ShowPermissionDenied, ShowSaved, WriteDocument, WriteImage,
};

const fn request(action: PageActionsAction) -> PageActionsRequest {
    PageActionsRequest {
        version: 1,
        action,
        provided: false,
        gallery: false,
        announce: false,
        scoped: false,
        granted: false,
        named: false,
        ready: false,
        inserted: false,
        written: false,
        picked: false,
    }
}

const fn scoped(action: PageActionsAction) -> PageActionsRequest {
    PageActionsRequest {
        scoped: true,
        ..request(action)
    }
}

const fn shared(provided: bool, gallery: bool) -> PageActionsRequest {
    PageActionsRequest {
        provided,
        gallery,
        ..request(ShareImageProvided)
    }
}

const fn copied(provided: bool, announce: bool) -> PageActionsRequest {
    PageActionsRequest {
        provided,
        announce,
        ..request(CopyImageProvided)
    }
}

fn plan(request: &PageActionsRequest) -> Vec<PageActionsEffect> {
    let envelope = build_envelope(request);
    assert_eq!(
        (envelope.version, envelope.module.as_str()),
        (1, "pageActions")
    );
    let PageActionsPlan { effects } = envelope.payload.expect("a plan");
    effects
}

fn kinds(request: &PageActionsRequest) -> Vec<PageActionsEffectKind> {
    plan(request).iter().map(|effect| effect.kind).collect()
}

fn rejected(request: &PageActionsRequest) -> bool {
    let envelope = build_envelope(request);
    envelope.payload.is_none()
        && envelope.error == Some(RustError::Error("Invalid page actions request".to_owned()))
}

#[test]
fn a_share_copies_the_page_and_opens_the_chooser() {
    assert_eq!(kinds(&request(ShareTapped)), vec![ProvideImage]);
    let share = plan(&shared(true, false));
    assert_eq!(
        (share.len(), share[0].kind, share[0].gallery_url),
        (1, Share, false)
    );
    assert!(plan(&shared(true, true))[0].gallery_url);
    assert_eq!(kinds(&shared(false, true)), vec![ShowCannotSave]);
    assert_eq!(kinds(&request(ChooserMissing)), vec![ShowNoActivity]);
}

#[test]
fn a_copy_fills_the_clipboard_and_says_so_only_before_android_13() {
    assert_eq!(kinds(&request(CopyTapped)), vec![ProvideImage]);
    assert_eq!(kinds(&copied(true, false)), vec![CopyToClipboard]);
    assert_eq!(
        kinds(&copied(true, true)),
        vec![CopyToClipboard, ShowCopied]
    );
    assert_eq!(kinds(&copied(false, true)), vec![ShowCannotSave]);
}

#[test]
fn a_save_on_android_10_adds_a_pending_image_and_publishes_it() {
    assert_eq!(kinds(&scoped(SaveTapped)), vec![NameImage]);
    let named = PageActionsRequest {
        named: true,
        ..scoped(ImageNamed)
    };
    let insert = plan(&named);
    assert_eq!((insert[0].kind, insert[0].pending), (InsertImage, true));
    let inserted = PageActionsRequest {
        inserted: true,
        ..scoped(ImageInserted)
    };
    assert_eq!(kinds(&inserted), vec![WriteImage]);
    let written = PageActionsRequest {
        written: true,
        ..scoped(ImageWritten)
    };
    assert_eq!(kinds(&written), vec![PublishImage, ShowSaved]);
}

#[test]
fn a_save_before_android_10_asks_for_access_and_prepares_the_directory() {
    assert_eq!(kinds(&request(SaveTapped)), vec![RequestStoragePermission]);
    let granted = PageActionsRequest {
        granted: true,
        ..request(PermissionAnswered)
    };
    assert_eq!(kinds(&granted), vec![NameImage]);
    assert_eq!(
        kinds(&request(PermissionAnswered)),
        vec![ShowPermissionDenied]
    );
    let named = PageActionsRequest {
        named: true,
        ..request(ImageNamed)
    };
    assert_eq!(kinds(&named), vec![PreparePicturesDirectory]);
    let ready = PageActionsRequest {
        ready: true,
        ..request(PicturesDirectoryPrepared)
    };
    let insert = plan(&ready);
    assert_eq!((insert[0].kind, insert[0].pending), (InsertImage, false));
    assert_eq!(
        kinds(&request(PicturesDirectoryPrepared)),
        vec![ShowCannotSave]
    );
    let written = PageActionsRequest {
        written: true,
        ..request(ImageWritten)
    };
    assert_eq!(kinds(&written), vec![ShowSaved]);
}

#[test]
fn an_unnamed_unadded_or_unwritten_image_cannot_be_saved() {
    assert_eq!(kinds(&scoped(ImageNamed)), vec![ShowCannotSave]);
    assert_eq!(kinds(&scoped(ImageInserted)), vec![ShowCannotSave]);
    // As the original, a page that could not be written still says it was
    // saved after saying it cannot be.
    for unwritten in [scoped(ImageWritten), request(ImageWritten)] {
        assert_eq!(
            kinds(&unwritten),
            vec![DeleteImage, ShowCannotSave, ShowSaved]
        );
    }
}

#[test]
fn a_save_to_a_document_picks_it_and_writes_the_page() {
    assert_eq!(kinds(&request(SaveToTapped)), vec![NameImage]);
    let named = PageActionsRequest {
        named: true,
        ..request(DocumentNamed)
    };
    assert_eq!(kinds(&named), vec![PickDocument]);
    assert_eq!(kinds(&request(DocumentNamed)), vec![ShowCannotSave]);
    let picked = PageActionsRequest {
        picked: true,
        ..request(DocumentPicked)
    };
    assert_eq!(kinds(&picked), vec![WriteDocument, ShowSaved]);
    assert_eq!(kinds(&request(DocumentPicked)), vec![]);
    assert_eq!(kinds(&request(SaveToFailed)), vec![ShowNoActivity]);
}

#[test]
fn malformed_requests_are_rejected() {
    assert!(rejected(&PageActionsRequest {
        version: 2,
        ..request(ShareTapped)
    }));
    let misplaced = [
        PageActionsRequest {
            provided: true,
            ..request(ShareTapped)
        },
        PageActionsRequest {
            gallery: true,
            ..copied(true, false)
        },
        PageActionsRequest {
            announce: true,
            ..shared(true, false)
        },
        scoped(CopyTapped),
        PageActionsRequest {
            granted: true,
            ..scoped(SaveTapped)
        },
        PageActionsRequest {
            named: true,
            ..request(SaveToTapped)
        },
        PageActionsRequest {
            ready: true,
            ..scoped(ImageNamed)
        },
        PageActionsRequest {
            inserted: true,
            ..request(ImageWritten)
        },
        PageActionsRequest {
            written: true,
            ..request(ImageInserted)
        },
        PageActionsRequest {
            picked: true,
            ..request(SaveToFailed)
        },
    ];
    for request in &misplaced {
        assert!(rejected(request), "{request:?}");
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// The requests the Kotlin controller and bridge tests send.
fn wire_cases() -> Vec<(&'static str, PageActionsRequest)> {
    let mut cases = share_and_copy_cases();
    cases.extend(save_cases());
    cases.extend(save_to_cases());
    cases
}

/// The share and copy items' requests.
fn share_and_copy_cases() -> Vec<(&'static str, PageActionsRequest)> {
    vec![
        ("shareTapped", request(ShareTapped)),
        ("shared", shared(true, false)),
        ("sharedGallery", shared(true, true)),
        ("shareNotProvided", shared(false, false)),
        ("chooserMissing", request(ChooserMissing)),
        ("copyTapped", request(CopyTapped)),
        ("copied", copied(true, false)),
        ("copiedAnnounced", copied(true, true)),
        ("copyNotProvided", copied(false, false)),
    ]
}

/// The save item's requests.
fn save_cases() -> Vec<(&'static str, PageActionsRequest)> {
    vec![
        ("saveTapped", request(SaveTapped)),
        ("saveTappedScoped", scoped(SaveTapped)),
        (
            "granted",
            PageActionsRequest {
                granted: true,
                ..request(PermissionAnswered)
            },
        ),
        ("denied", request(PermissionAnswered)),
        (
            "named",
            PageActionsRequest {
                named: true,
                ..request(ImageNamed)
            },
        ),
        (
            "namedScoped",
            PageActionsRequest {
                named: true,
                ..scoped(ImageNamed)
            },
        ),
        ("notNamed", request(ImageNamed)),
        ("notNamedScoped", scoped(ImageNamed)),
        (
            "prepared",
            PageActionsRequest {
                ready: true,
                ..request(PicturesDirectoryPrepared)
            },
        ),
        ("notPrepared", request(PicturesDirectoryPrepared)),
        (
            "inserted",
            PageActionsRequest {
                inserted: true,
                ..request(ImageInserted)
            },
        ),
        (
            "insertedScoped",
            PageActionsRequest {
                inserted: true,
                ..scoped(ImageInserted)
            },
        ),
        ("notInserted", request(ImageInserted)),
        ("notInsertedScoped", scoped(ImageInserted)),
        (
            "written",
            PageActionsRequest {
                written: true,
                ..request(ImageWritten)
            },
        ),
        (
            "writtenScoped",
            PageActionsRequest {
                written: true,
                ..scoped(ImageWritten)
            },
        ),
        ("notWritten", request(ImageWritten)),
        ("notWrittenScoped", scoped(ImageWritten)),
    ]
}

/// The save-to item's requests and two the bridge rejects.
fn save_to_cases() -> Vec<(&'static str, PageActionsRequest)> {
    vec![
        ("saveToTapped", request(SaveToTapped)),
        (
            "documentNamed",
            PageActionsRequest {
                named: true,
                ..request(DocumentNamed)
            },
        ),
        ("documentNotNamed", request(DocumentNamed)),
        (
            "picked",
            PageActionsRequest {
                picked: true,
                ..request(DocumentPicked)
            },
        ),
        ("dismissed", request(DocumentPicked)),
        ("saveToFailed", request(SaveToFailed)),
        (
            "badVersion",
            PageActionsRequest {
                version: 2,
                ..request(ShareTapped)
            },
        ),
        ("badFlag", scoped(CopyTapped)),
    ]
}

#[test]
fn the_wire_table_is_the_rust_answer_to_each_kotlin_request() {
    let mut table = String::new();
    for (name, request) in wire_cases() {
        let request_cbor = serde_cbor::to_vec(&request).expect("encodes");
        assert_eq!(
            serde_cbor::from_slice::<PageActionsRequest>(&request_cbor).expect("decodes"),
            request
        );
        let response = serde_cbor::to_vec(&build_envelope(&request)).expect("encodes");
        let _ = writeln!(table, "{name}\t{}\t{}", hex(&request_cbor), hex(&response));
    }
    let committed = include_str!("../../../test_data/page_actions_wire.tsv");
    if table != committed {
        eprintln!("{table}");
    }
    assert!(
        table == committed,
        "the wire table differs; the expected one is above"
    );
}
