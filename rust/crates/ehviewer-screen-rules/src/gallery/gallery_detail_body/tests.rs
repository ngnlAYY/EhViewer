use super::{Action, Effect, Page, update};
use ehviewer_domain::gallery_rules::{CATEGORY_DOUJINSHI, CATEGORY_PRIVATE, CATEGORY_UNKNOWN};

use Action::{FilterConfirmed, RatingChosen};
use Effect::{
    AskRating, ConfirmFilterUploader, ConfirmRemoveDownload, KeepRating, ListCategory,
    ListUploader, OpenReader, RateGallery, RememberFilter, SayFilterAdded, SayRateFailed, SayRated,
    SaySignInFirst, ShowInfo, ShowRating, StartDownload,
};

const fn read(loaded: bool, downloaded: bool) -> Action {
    Action::ReadTapped { loaded, downloaded }
}

const fn category(category: i32) -> Action {
    Action::CategoryTapped { category }
}

fn uploader(uploader: Option<&str>) -> Action {
    Action::UploaderTapped {
        uploader: uploader.map(str::to_owned),
    }
}

fn block(uploader: Option<&str>) -> Action {
    Action::BlockUploaderTapped {
        uploader: uploader.map(str::to_owned),
    }
}

#[test]
fn read_needs_the_page_or_a_download() {
    assert_eq!(update(&read(true, false)), vec![OpenReader]);
    assert_eq!(update(&read(false, true)), vec![OpenReader]);
    assert_eq!(update(&read(true, true)), vec![OpenReader]);
    assert_eq!(update(&read(false, false)), [] as [_; 0]);
}

#[test]
fn download_starts_updates_or_removes_once_the_page_is_loaded() {
    for outdated in [false, true] {
        assert_eq!(
            update(&Action::DownloadTapped(Page::Loaded {
                downloaded: false,
                outdated,
            })),
            vec![StartDownload]
        );
    }
    assert_eq!(
        update(&Action::DownloadTapped(Page::Loaded {
            downloaded: true,
            outdated: true,
        })),
        vec![StartDownload]
    );
    assert_eq!(
        update(&Action::DownloadTapped(Page::Loaded {
            downloaded: true,
            outdated: false,
        })),
        vec![ConfirmRemoveDownload]
    );
    assert_eq!(update(&Action::DownloadTapped(Page::Pending)), [] as [_; 0]);
}

#[test]
fn the_category_chip_lists_only_a_listed_category() {
    assert_eq!(update(&category(CATEGORY_DOUJINSHI)), vec![ListCategory]);
    for unlisted in [-1, CATEGORY_PRIVATE, CATEGORY_UNKNOWN] {
        assert!(update(&category(unlisted)).is_empty(), "{unlisted}");
    }
}

#[test]
fn the_uploader_chip_and_filter_need_a_named_uploader() {
    assert_eq!(update(&uploader(Some("alice"))), vec![ListUploader]);
    assert_eq!(update(&block(Some("alice"))), vec![ConfirmFilterUploader]);
    for unnamed in [None, Some(""), Some("(Disowned)")] {
        assert!(update(&uploader(unnamed)).is_empty(), "{unnamed:?}");
        assert!(update(&block(unnamed)).is_empty(), "{unnamed:?}");
    }
    assert_eq!(
        update(&FilterConfirmed),
        vec![RememberFilter, SayFilterAdded]
    );
}

#[test]
fn the_information_sheet_needs_the_page() {
    assert_eq!(update(&Action::InfoTapped { loaded: true }), vec![ShowInfo]);
    assert_eq!(update(&Action::InfoTapped { loaded: false }), [] as [_; 0]);
}

#[test]
fn rating_asks_a_guest_to_sign_in_and_keeps_the_sites_answer() {
    assert_eq!(
        update(&Action::RateTapped { guest: true }),
        vec![SaySignInFirst]
    );
    assert_eq!(
        update(&Action::RateTapped { guest: false }),
        vec![AskRating]
    );
    assert_eq!(update(&RatingChosen), vec![RateGallery]);
    assert_eq!(
        update(&Action::RateFinished { failed: false }),
        vec![KeepRating, ShowRating, SayRated]
    );
    assert_eq!(
        update(&Action::RateFinished { failed: true }),
        vec![SayRateFailed]
    );
}
