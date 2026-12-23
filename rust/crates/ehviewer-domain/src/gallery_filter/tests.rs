use super::*;
use std::borrow::Cow;

fn filter(mode: Mode, text: &str, enabled: bool) -> Filter {
    Filter {
        mode,
        text: text.to_owned(),
        enabled,
    }
}

fn gallery<'a>(
    title: Option<&'a str>,
    uploader: Option<&'a str>,
    tags: Option<&'a [String]>,
) -> GalleryView<'a> {
    GalleryView {
        title,
        uploader,
        tags,
    }
}

fn tag(tag: &str) -> [String; 1] {
    [tag.to_owned()]
}

fn comment(score: i32, uploader: bool, commenter: Option<&str>) -> CommentView<'_> {
    CommentView {
        score,
        uploader,
        commenter,
    }
}

#[test]
fn before_enrichment_owns_title_uploader_and_needs_tags() {
    let filters = [
        filter(Mode::Title, "needle", true),
        filter(Mode::Uploader, "blocked", true),
        filter(Mode::Tag, "tag", true),
        filter(Mode::Comment, "ignored", true),
    ];
    let keep: Vec<bool> = [
        gallery(Some("A NEEDLE title"), None, None),
        gallery(None, Some("blocked"), None),
        gallery(Some("kept"), None, None),
    ]
    .into_iter()
    .map(|gallery| keep_before_enrichment(&filters, gallery))
    .collect();

    assert_eq!(keep, [false, false, true]);
    assert!(needs_tags(&filters));
}

#[test]
fn before_enrichment_preserves_empty_and_unicode_ignore_case_quirks() {
    assert!(contains_ignore_case("anything", ""));
    assert!(contains_ignore_case("Final ς", "Σ"));
    assert!(contains_ignore_case("İ", "i"));
    assert!(!contains_ignore_case("ß", "s"));
    assert!(!contains_ignore_case("short", "a longer pattern"));

    assert!(!keep_before_enrichment(
        &[filter(Mode::Title, "", true)],
        gallery(None, None, None)
    ));
}

#[test]
fn after_enrichment_rechecks_uploader_and_preserves_tag_semantics() {
    assert!(matches_tag("female:tag", "female:tag"));
    assert!(!matches_tag("female:tag", "male:tag"));
    assert!(matches_tag("female:tag", "tag"));
    assert!(matches_tag("tag", "female:tag"));
    assert_eq!(tag_namespace(":tag"), Some(""));
    assert_eq!(tag_namespace("tag"), None);

    let filters = [
        filter(Mode::Uploader, "blocked", true),
        filter(Mode::Tag, "FEMALE:TAG", true),
        filter(Mode::TagNamespace, "GROUP", true),
        filter(Mode::Title, "ignored", true),
    ];
    let keep: Vec<bool> = [
        gallery(None, Some("blocked"), None),
        gallery(None, None, Some(&tag("female:tag"))),
        gallery(None, None, Some(&tag("group:other"))),
        gallery(None, None, Some(&tag("GROUP:other"))),
        gallery(None, None, Some(&tag("other:tag"))),
    ]
    .into_iter()
    .map(|gallery| keep_after_enrichment(&filters, gallery))
    .collect();

    assert_eq!(keep, [false, false, false, true, true]);
    assert!(needs_tags(&filters));
}

#[test]
fn comment_keeps_uploader_then_applies_threshold_commenter_and_content() {
    let filters = [
        filter(Mode::Commenter, "alice", true),
        filter(Mode::Comment, "icu", true),
        filter(Mode::Comment, "disabled", false),
        filter(Mode::Title, "not-comment", true),
    ];
    let comments = [
        comment(-100, true, Some("alice")),
        comment(10, false, Some("nobody")),
        comment(11, false, Some("alice")),
        comment(11, false, Some("bob")),
        comment(11, false, None),
    ];
    let mut evaluated = Vec::new();
    let keep: Vec<bool> = comments
        .into_iter()
        .enumerate()
        .map(|(index, comment)| {
            keep_comment(&filters, comment, 10, |text| {
                evaluated.push((index, text.to_owned()));
                index == 3
            })
        })
        .collect();

    assert_eq!(keep, [true, false, false, false, true]);
    assert_eq!(evaluated, [(3, "icu".to_owned()), (4, "icu".to_owned())]);
}

#[test]
fn content_matching_stops_at_the_first_match_and_runs_in_source_order() {
    let filters = [
        filter(Mode::Comment, "first", true),
        filter(Mode::Comment, "second", true),
        filter(Mode::Comment, "third", true),
    ];
    let comment = comment(1, false, Some("user"));
    let mut seen = Vec::new();
    assert!(!keep_comment(&filters, comment, 0, |text| {
        seen.push(text.to_owned());
        text == "second"
    }));
    assert_eq!(seen, ["first", "second"]);

    assert!(keep_comment(&filters, comment, 0, |_| false));
}

#[test]
fn commenter_empty_text_matches_an_absent_commenter() {
    assert!(!keep_comment(
        &[filter(Mode::Commenter, "", true)],
        comment(1, false, None),
        0,
        |_| false
    ));
}

#[test]
fn disabled_filters_and_empty_batches_keep_every_subject() {
    let disabled = [
        filter(Mode::Title, "drop", false),
        filter(Mode::Tag, "tag", false),
    ];
    assert!(keep_before_enrichment(
        &disabled,
        gallery(Some("drop"), None, None)
    ));
    assert!(!needs_tags(&disabled));
    assert!(!needs_tags(&[]));
    assert!(keep_after_enrichment(&[], gallery(None, None, None)));
}

#[test]
fn tag_filters_need_tags_for_tag_and_namespace_modes() {
    assert!(needs_tags(&[filter(Mode::Tag, "tag", true)]));
    assert!(needs_tags(&[filter(Mode::TagNamespace, "group", true)]));
    assert!(!needs_tags(&[filter(Mode::Title, "title", true)]));
}

#[test]
fn stored_mode_numbers_map_to_modes_and_others_are_invalid() {
    let modes: Vec<Mode> = (0..6).map(|n| Mode::try_from(n).unwrap()).collect();
    assert_eq!(
        modes,
        [
            Mode::Title,
            Mode::Uploader,
            Mode::Tag,
            Mode::TagNamespace,
            Mode::Commenter,
            Mode::Comment,
        ]
    );
    for (index, mode) in (0..).zip(Mode::ALL) {
        assert_eq!(mode as i32, index);
        assert_eq!(Mode::try_from(index), Ok(mode));
    }
    assert_eq!(Mode::try_from(99), Err(InvalidInput));
    assert_eq!(Mode::try_from(-1), Err(InvalidInput));
}

#[test]
fn a_lower_case_tag_filter_is_borrowed() {
    assert!(matches!(lowercased("female:tag"), Cow::Borrowed(_)));
    assert_eq!(lowercased("Female:ΣΑΣ"), "female:σας");
}
