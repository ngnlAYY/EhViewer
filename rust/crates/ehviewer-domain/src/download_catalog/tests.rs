use super::{
    DownloadCatalogEntry, DownloadFilter, DownloadFilterMode, DownloadSort, DownloadSortField,
    DownloadSortOrder, compare_downloads, download_matcher,
};

fn sorted(
    entries: &[DownloadCatalogEntry<'_>],
    sort: DownloadSort,
    prefer_japanese: bool,
) -> Vec<i64> {
    let mut entries = entries.to_vec();
    entries.sort_by(|left, right| compare_downloads(left, right, sort, prefer_japanese));
    entries.iter().map(|entry| entry.gallery_id).collect()
}

fn visible(entries: &[DownloadCatalogEntry<'_>], filter: DownloadFilter<'_>) -> Vec<i64> {
    let matches = download_matcher(filter);
    entries
        .iter()
        .filter(|entry| matches(entry))
        .map(|entry| entry.gallery_id)
        .collect()
}

fn entry(
    gallery_id: i64,
    pages: i32,
    time: i64,
    label: Option<&'static str>,
) -> DownloadCatalogEntry<'static> {
    DownloadCatalogEntry {
        gallery_id,
        title: None,
        title_jpn: None,
        time,
        pages,
        label,
        state: 0,
        artists: &[],
        simple_tags: &[],
    }
}

#[test]
fn sorts_pages_with_time_descending_ties_and_optional_label_groups() {
    let entries = [
        entry(1, 10, 100, Some("b")),
        entry(2, 10, 200, Some("a")),
        entry(3, 5, 300, None),
        entry(4, 10, 300, Some("a")),
    ];
    let mut sort = DownloadSort {
        field: DownloadSortField::Pages,
        order: DownloadSortOrder::Ascending,
        group: false,
    };
    assert_eq!(sorted(&entries, sort, false), vec![3, 4, 2, 1]);

    sort.group = true;
    assert_eq!(sorted(&entries, sort, false), vec![3, 4, 2, 1]);
}

#[test]
fn title_sort_uses_the_selected_fallback_and_utf16_order() {
    let mut first = entry(1, 1, 1, None);
    first.title = Some("z");
    first.title_jpn = Some("あ");
    let mut second = entry(2, 1, 1, None);
    second.title = Some("a");
    let entries = [first, second];
    let sort = DownloadSort {
        field: DownloadSortField::Title,
        order: DownloadSortOrder::Ascending,
        group: false,
    };
    assert_eq!(sorted(&entries, sort, false), vec![2, 1]);
    assert_eq!(sorted(&entries, sort, true), vec![2, 1]);
}

#[test]
fn filters_custom_artist_state_and_keyword_without_reordering() {
    let artists = ["alice".to_owned()];
    let tags = ["language:Example".to_owned()];
    let mut first = entry(1, 1, 1, Some("saved"));
    first.state = 3;
    first.title = Some("Example Title");
    first.artists = &artists;
    let mut second = entry(2, 1, 1, None);
    second.state = 4;
    second.simple_tags = &tags;
    let entries = [first, second];

    let custom = DownloadFilter {
        mode: DownloadFilterMode::Custom,
        label: Some("saved"),
        state: 3,
        keyword: "EXAMPLE",
    };
    assert_eq!(visible(&entries, custom), vec![1]);

    let artist = DownloadFilter {
        mode: DownloadFilterMode::Artist,
        label: None,
        state: -1,
        keyword: "example",
    };
    assert_eq!(visible(&entries, artist), vec![2]);
}

#[test]
fn filters_match_the_artist_label_and_the_japanese_title() {
    let artists = ["alice".to_owned(), "bob".to_owned()];
    let mut first = entry(1, 1, 1, None);
    first.artists = &artists;
    first.title_jpn = Some("あいう");
    let second = entry(2, 1, 1, None);
    let entries = [first, second];
    let filter = |label, keyword| DownloadFilter {
        mode: DownloadFilterMode::Artist,
        label,
        state: -1,
        keyword,
    };
    assert_eq!(visible(&entries, filter(Some("bob"), "")), vec![1]);
    assert_eq!(
        visible(&entries, filter(Some("carol"), "")),
        Vec::<i64>::new()
    );
    assert_eq!(visible(&entries, filter(Some(""), "あ")), vec![1]);
    // A row without any title or tag is hidden even by the empty search.
    assert_eq!(visible(&entries, filter(Some(""), "")), vec![1]);
}

#[test]
fn sort_flags_round_trip_through_every_field_order_and_group() {
    let fields = [
        (DownloadSortField::GalleryId, 0),
        (DownloadSortField::Title, 1),
        (DownloadSortField::Time, 2),
        (DownloadSortField::Pages, 4),
    ];
    let orders = [
        (DownloadSortOrder::Ascending, 0),
        (DownloadSortOrder::Descending, 1),
    ];
    for (field, field_code) in fields {
        for (order, order_code) in orders {
            for group in [false, true] {
                let sort = DownloadSort {
                    field,
                    order,
                    group,
                };
                let flag = sort.encode();
                assert_eq!(
                    flag,
                    (i32::from(group) << 4) | (field_code << 1) | order_code
                );
                assert_eq!(DownloadSort::decode(flag), sort);
            }
        }
    }
    let time_descending = DownloadSort {
        field: DownloadSortField::Time,
        order: DownloadSortOrder::Descending,
        group: false,
    };
    assert_eq!(time_descending.encode(), 5);
}

#[test]
fn decoding_defaults_unknown_fields_to_time() {
    for flag in (-70..70).chain([i32::MIN, i32::MAX]) {
        let code = (flag & 0xf) >> 1;
        let field = match code {
            0 => DownloadSortField::GalleryId,
            1 => DownloadSortField::Title,
            4 => DownloadSortField::Pages,
            _ => DownloadSortField::Time,
        };
        let order = if flag & 1 == 1 {
            DownloadSortOrder::Descending
        } else {
            DownloadSortOrder::Ascending
        };
        assert_eq!(
            DownloadSort::decode(flag),
            DownloadSort {
                field,
                order,
                group: flag >> 4 == 1
            },
            "{flag}"
        );
    }
}

#[test]
fn a_grouping_has_a_stored_flag_and_a_saved_name() {
    for (mode, flag, saved) in [
        (DownloadFilterMode::Custom, 0, "\"Custom\""),
        (DownloadFilterMode::Artist, 1, "\"Artist\""),
    ] {
        assert_eq!(mode.flag(), flag);
        assert_eq!(DownloadFilterMode::from_flag(flag), Some(mode));
        assert_eq!(serde_json::to_string(&mode).unwrap(), saved);
        assert_eq!(
            serde_json::from_str::<DownloadFilterMode>(saved).unwrap(),
            mode
        );
    }
    assert_eq!(DownloadFilterMode::from_flag(2), None);
    assert_eq!(DownloadFilterMode::from_flag(-1), None);
    assert_eq!(DownloadFilterMode::DEFAULT, DownloadFilterMode::Artist);
}
