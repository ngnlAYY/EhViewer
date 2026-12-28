use std::collections::BTreeMap;

use super::{
    Comparison, CurrentVersion, Depth, FullReason, Replacement, Reuse, VersionFact, VersionKey,
    api_fact, detail_fact, replacement, reuse,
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

fn tokens(tokens: &[(usize, &str)]) -> BTreeMap<usize, String> {
    tokens
        .iter()
        .map(|&(page, token)| (page, token.to_owned()))
        .collect()
}

/// The verdict on three pages whose stored ones are `a` and `b`, and how often
/// a token was looked up.
fn judged(
    newer: &[(usize, &str)],
    stored_known: bool,
    read_all: bool,
    depth: Depth,
) -> (Option<Reuse>, usize) {
    let newer = tokens(newer);
    let comparison = Comparison {
        pages: 3,
        newer: &newer,
        stored_known,
        read_all,
    };
    let mut asked = 0;
    let verdict = reuse(&comparison, depth, |token| {
        asked += 1;
        matches!(token, "a" | "b")
    });
    (verdict, asked)
}

const fn incremental(shared: usize, exact: bool) -> Reuse {
    Reuse::Incremental {
        shared,
        pages: 3,
        exact,
    }
}

const NOTHING_SHARED: Option<Reuse> = Some(Reuse::Full {
    pages: 3,
    reason: FullReason::NothingShared,
});

#[test]
fn a_quick_judgement_stops_at_the_first_page_in_common() {
    let newer = [(0, "x"), (1, "a"), (2, "b")];
    assert_eq!(
        judged(&newer, false, false, Depth::Quick),
        (Some(incremental(1, false)), 2)
    );
    assert_eq!(
        judged(&newer, true, false, Depth::Exact),
        (Some(incremental(2, true)), 3)
    );
}

#[test]
fn nothing_shared_is_said_only_after_every_page_was_compared() {
    let none = [(0, "x"), (1, "y"), (2, "z")];
    for depth in [Depth::Quick, Depth::Exact] {
        assert_eq!(judged(&none, true, false, depth).0, NOTHING_SHARED);
        // A stored page without a known token may be one of them.
        assert_eq!(judged(&none, false, false, depth).0, None);
        assert_eq!(judged(&none, false, true, depth).0, None);
        // So may a page of the newer version without one.
        assert_eq!(judged(&none[..2], true, true, depth).0, None);
    }
}

#[test]
fn an_exact_judgement_asks_for_more_until_nothing_more_can_be_read() {
    let part = [(0, "a"), (1, "x")];
    assert_eq!(judged(&part, true, false, Depth::Exact).0, None);
    assert_eq!(
        judged(&part, true, true, Depth::Exact).0,
        Some(incremental(1, false))
    );
    let both = [(0, "a"), (1, "b"), (2, "a")];
    assert_eq!(
        judged(&both, false, false, Depth::Exact).0,
        Some(incremental(3, true))
    );
}

#[test]
fn pages_past_the_count_and_galleries_without_pages_are_not_judged() {
    let past = [(0, "x"), (1, "y"), (2, "z"), (3, "a")];
    assert_eq!(judged(&past, true, true, Depth::Exact).0, NOTHING_SHARED);
    let newer = tokens(&past);
    let comparison = Comparison {
        pages: 0,
        newer: &newer,
        stored_known: true,
        read_all: true,
    };
    assert_eq!(reuse(&comparison, Depth::Exact, |_| true), None);
}
