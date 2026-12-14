use super::{Action, Effect, plan};

use Action::{
    ChooserMissing, CopyImageProvided, CopyTapped, DocumentNamed, DocumentPicked, ImageInserted,
    ImageNamed, ImageWritten, PermissionAnswered, PicturesDirectoryPrepared, SaveTapped,
    SaveToFailed, SaveToTapped, ShareImageProvided, ShareTapped,
};
use Effect::{
    CopyToClipboard, DeleteImage, InsertImage, NameImage, PickDocument, PreparePicturesDirectory,
    ProvideImage, PublishImage, RequestStoragePermission, Share, ShowCannotSave, ShowCopied,
    ShowNoActivity, ShowPermissionDenied, ShowSaved, WriteDocument, WriteImage,
};

const fn shared(provided: bool, gallery: bool) -> Action {
    ShareImageProvided { provided, gallery }
}

const fn copied(provided: bool, announce: bool) -> Action {
    CopyImageProvided { provided, announce }
}

const fn named(named: bool, scoped: bool) -> Action {
    ImageNamed { named, scoped }
}

const fn written(written: bool, scoped: bool) -> Action {
    ImageWritten { written, scoped }
}

#[test]
fn a_share_copies_the_page_and_opens_the_chooser() {
    assert_eq!(plan(ShareTapped), vec![ProvideImage]);
    assert_eq!(
        plan(shared(true, false)),
        vec![Share { gallery_url: false }]
    );
    assert_eq!(plan(shared(true, true)), vec![Share { gallery_url: true }]);
    assert_eq!(plan(shared(false, true)), vec![ShowCannotSave]);
    assert_eq!(plan(shared(false, false)), vec![ShowCannotSave]);
    assert_eq!(plan(ChooserMissing), vec![ShowNoActivity]);
}

#[test]
fn a_copy_fills_the_clipboard_and_says_so_only_before_android_13() {
    assert_eq!(plan(CopyTapped), vec![ProvideImage]);
    assert_eq!(plan(copied(true, false)), vec![CopyToClipboard]);
    assert_eq!(plan(copied(true, true)), vec![CopyToClipboard, ShowCopied]);
    assert_eq!(plan(copied(false, true)), vec![ShowCannotSave]);
    assert_eq!(plan(copied(false, false)), vec![ShowCannotSave]);
}

#[test]
fn a_save_on_android_10_adds_a_pending_image_and_publishes_it() {
    assert_eq!(plan(SaveTapped { scoped: true }), vec![NameImage]);
    assert_eq!(plan(named(true, true)), vec![InsertImage { pending: true }]);
    assert_eq!(plan(ImageInserted { inserted: true }), vec![WriteImage]);
    assert_eq!(plan(written(true, true)), vec![PublishImage, ShowSaved]);
}

#[test]
fn a_save_before_android_10_asks_for_access_and_prepares_the_directory() {
    assert_eq!(
        plan(SaveTapped { scoped: false }),
        vec![RequestStoragePermission]
    );
    assert_eq!(plan(PermissionAnswered { granted: true }), vec![NameImage]);
    assert_eq!(
        plan(PermissionAnswered { granted: false }),
        vec![ShowPermissionDenied]
    );
    assert_eq!(plan(named(true, false)), vec![PreparePicturesDirectory]);
    assert_eq!(
        plan(PicturesDirectoryPrepared { ready: true }),
        vec![InsertImage { pending: false }]
    );
    assert_eq!(
        plan(PicturesDirectoryPrepared { ready: false }),
        vec![ShowCannotSave]
    );
    assert_eq!(plan(written(true, false)), vec![ShowSaved]);
}

#[test]
fn an_unnamed_unadded_or_unwritten_image_cannot_be_saved() {
    assert_eq!(plan(named(false, true)), vec![ShowCannotSave]);
    assert_eq!(plan(named(false, false)), vec![ShowCannotSave]);
    assert_eq!(
        plan(ImageInserted { inserted: false }),
        vec![ShowCannotSave]
    );
    // A page that could not be written still says it was saved after saying
    // it cannot be.
    for unwritten in [written(false, true), written(false, false)] {
        assert_eq!(
            plan(unwritten),
            vec![DeleteImage, ShowCannotSave, ShowSaved]
        );
    }
}

#[test]
fn a_save_to_a_document_picks_it_and_writes_the_page() {
    assert_eq!(plan(SaveToTapped), vec![NameImage]);
    assert_eq!(plan(DocumentNamed { named: true }), vec![PickDocument]);
    assert_eq!(plan(DocumentNamed { named: false }), vec![ShowCannotSave]);
    assert_eq!(
        plan(DocumentPicked { picked: true }),
        vec![WriteDocument, ShowSaved]
    );
    assert_eq!(plan(DocumentPicked { picked: false }), vec![]);
    assert_eq!(plan(SaveToFailed), vec![ShowNoActivity]);
}
