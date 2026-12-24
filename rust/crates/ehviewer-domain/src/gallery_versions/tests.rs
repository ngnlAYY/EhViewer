use super::{
    CurrentVersion, Replacement, VersionFact, VersionKey, api_fact, detail_fact, replacement,
};
use crate::contracts::GalleryVersionSummary;
use crate::download::DownloadState;

fn key(gallery_id: i64, token: &str) -> VersionKey {
    VersionKey {
        gallery_id,
        token: token.to_owned(),
    }
}

fn linked(gallery_id: i64, token: &str) -> GalleryVersionSummary {
    GalleryVersionSummary {
        gallery_id,
        token: token.to_owned(),
        title: String::new(),
        posted: String::new(),
    }
}

#[test]
fn a_newer_version_is_another_gallery_with_a_usable_token() {
    assert_eq!(VersionKey::newer(5, 9, "aa28F4"), Some(key(9, "aa28F4")));
    assert_eq!(VersionKey::newer(5, 3, "a"), Some(key(3, "a")));
    for (gallery_id, token) in [
        (5, "aa"),
        (0, "aa"),
        (-1, "aa"),
        (9, ""),
        (9, "a b"),
        (9, "a/b"),
        (9, "é"),
    ] {
        assert_eq!(
            VersionKey::newer(5, gallery_id, token),
            None,
            "{gallery_id} {token:?}"
        );
    }
}

#[test]
fn an_api_answer_says_latest_replaced_or_nothing() {
    assert_eq!(
        api_fact(5, &CurrentVersion::Absent),
        Some(VersionFact::Latest { gallery_id: 5 })
    );
    assert_eq!(
        api_fact(5, &CurrentVersion::Newer(key(9, "aa"))),
        Some(VersionFact::Replaced {
            gallery_id: 5,
            newest: key(9, "aa"),
        })
    );
    assert_eq!(api_fact(5, &CurrentVersion::Unreadable), None);
}

#[test]
fn a_detail_page_lists_the_largest_valid_version_above_the_gallery() {
    let versions = [
        linked(8, "bb"),
        linked(12, ""),
        linked(3, "cc"),
        linked(9, "aa"),
        linked(5, "dd"),
        linked(11, "not a token"),
        linked(7, "ee"),
    ];
    assert_eq!(
        detail_fact(5, &versions),
        Some(VersionFact::Listed {
            gallery_id: 5,
            newest: key(9, "aa"),
        })
    );
}

#[test]
fn a_detail_page_without_a_later_version_says_nothing() {
    assert_eq!(detail_fact(5, &[]), None);
    assert_eq!(
        detail_fact(5, &[linked(3, "aa"), linked(5, "bb"), linked(9, "")]),
        None
    );
}

#[test]
fn a_replacement_deletes_only_after_the_newer_download_finished() {
    for (state, expected) in [
        (Some(DownloadState::Finished), Replacement::Delete),
        (Some(DownloadState::Failed), Replacement::Drop),
        (None, Replacement::Drop),
        (Some(DownloadState::Invalid), Replacement::Wait),
        (Some(DownloadState::None), Replacement::Wait),
        (Some(DownloadState::Waiting), Replacement::Wait),
        (Some(DownloadState::Downloading), Replacement::Wait),
    ] {
        assert_eq!(replacement(state), expected, "{state:?}");
    }
}
