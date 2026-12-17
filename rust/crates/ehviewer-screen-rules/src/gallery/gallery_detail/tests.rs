use super::{Action, Effect, Fetch, Viewer, update};

use Action::{BrowserPicked, ClearConfirmed, RefreshPicked, RetryTapped, SharePicked};
use Effect::{
    AskDocument, AskTags, CacheDetail, ClearCache, ClearError, ConfirmClear, DeleteDocument,
    ExportArchive, FetchDetail, ForgetCached, OfferReadFrom, OpenBrowser, OpenReader,
    PreloadPreviews, RecordHistory, RecordListed, RememberLink, SayCleared, SayDownloadFirst,
    SayExportFailed, SayExported, SaySignInFirst, SayVoteFailed, SayVoted, ShareLink, ShowDetail,
    ShowError, ShowListed, VoteTags,
};

const fn load(shown: bool, failed: bool, cached: bool) -> Action {
    Action::LoadAsked {
        shown,
        failed,
        cached,
    }
}

const fn failed_fetch(listed: bool) -> Action {
    Action::DetailFetched(Fetch::Failed { listed })
}

const fn picked(chosen: bool, dirname: bool) -> Action {
    Action::DocumentPicked { chosen, dirname }
}

#[test]
fn the_page_loads_only_while_nothing_shows() {
    assert_eq!(update(load(false, false, false)), vec![FetchDetail]);
    assert_eq!(
        update(load(false, false, true)),
        vec![RecordHistory, ShowDetail]
    );
    for shows in [
        load(true, false, false),
        load(true, false, true),
        load(false, true, false),
        load(false, true, true),
        load(true, true, true),
    ] {
        assert_eq!(update(shows), Vec::new(), "{shows:?}");
    }
}

#[test]
fn a_fetched_page_is_cached_recorded_and_shown() {
    assert_eq!(
        update(Action::DetailFetched(Fetch::Page)),
        vec![CacheDetail, RecordHistory, ShowDetail]
    );
}

#[test]
fn a_failed_load_records_the_listed_gallery_and_shows_the_error() {
    assert_eq!(update(failed_fetch(true)), vec![RecordListed, ShowError]);
    assert_eq!(update(failed_fetch(false)), vec![ShowError]);
    assert_eq!(update(RetryTapped), vec![ClearError]);
}

#[test]
fn a_shown_detail_preloads_its_previews_when_asked() {
    assert_eq!(
        update(Action::DetailShown { preload: true }),
        vec![PreloadPreviews]
    );
    assert_eq!(update(Action::DetailShown { preload: false }), Vec::new());
}

#[test]
fn share_and_the_browser_need_no_page() {
    assert_eq!(update(SharePicked), vec![ShareLink, RememberLink]);
    assert_eq!(update(BrowserPicked), vec![OpenBrowser]);
}

#[test]
fn adding_tags_asks_a_guest_to_sign_in_and_votes_the_rest() {
    assert_eq!(update(Action::AddTagPicked(Viewer::Pending)), Vec::new());
    assert_eq!(
        update(Action::AddTagPicked(Viewer::Loaded { guest: true })),
        vec![SaySignInFirst]
    );
    assert_eq!(
        update(Action::AddTagPicked(Viewer::Loaded { guest: false })),
        vec![AskTags]
    );
    assert_eq!(update(Action::TagsChosen { empty: false }), vec![VoteTags]);
    assert_eq!(update(Action::TagsChosen { empty: true }), Vec::new());
    assert_eq!(
        update(Action::TagsVoted { failed: false }),
        vec![CacheDetail, ShowDetail, SayVoted]
    );
    assert_eq!(
        update(Action::TagsVoted { failed: true }),
        vec![SayVoteFailed]
    );
}

#[test]
fn refresh_forgets_the_cached_page() {
    assert_eq!(
        update(RefreshPicked),
        vec![ForgetCached, ShowListed, ClearError]
    );
}

#[test]
fn clearing_the_cache_needs_the_page_and_a_confirmation() {
    assert_eq!(
        update(Action::ClearCachePicked { loaded: false }),
        Vec::new()
    );
    assert_eq!(
        update(Action::ClearCachePicked { loaded: true }),
        vec![ConfirmClear]
    );
    assert_eq!(update(ClearConfirmed), vec![ClearCache, SayCleared]);
}

#[test]
fn an_export_needs_a_finished_download_and_a_document() {
    assert_eq!(
        update(Action::ExportPicked { finished: false }),
        vec![SayDownloadFirst]
    );
    assert_eq!(
        update(Action::ExportPicked { finished: true }),
        vec![AskDocument]
    );
    assert_eq!(update(picked(true, true)), vec![ExportArchive]);
    for skipped in [
        picked(true, false),
        picked(false, true),
        picked(false, false),
    ] {
        assert_eq!(update(skipped), Vec::new(), "{skipped:?}");
    }
    assert_eq!(
        update(Action::ExportFinished { failed: false }),
        vec![SayExported]
    );
    assert_eq!(
        update(Action::ExportFinished { failed: true }),
        vec![DeleteDocument, SayExportFailed]
    );
}

#[test]
fn a_linked_page_offers_to_read_from_it() {
    assert_eq!(
        update(Action::ContentShown { linked: true }),
        vec![OfferReadFrom]
    );
    assert_eq!(update(Action::ContentShown { linked: false }), Vec::new());
    assert_eq!(
        update(Action::ReadFromAnswered { read: true }),
        vec![OpenReader]
    );
    assert_eq!(update(Action::ReadFromAnswered { read: false }), Vec::new());
}
