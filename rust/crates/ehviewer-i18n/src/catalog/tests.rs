use crate::{Arg, Catalog, Category, FormatError, Locale, Plural, Str};

const NONE: [&str; 0] = [];

#[test]
fn a_catalog_is_chosen_from_tags_or_the_setting() {
    assert_eq!(Catalog::new(Locale::Fr).locale(), Locale::Fr);
    assert_eq!(Catalog::for_tags(&["ru", "ja-JP"]).locale(), Locale::Ja);
    assert_eq!(Catalog::for_setting("system", &["tr"]).locale(), Locale::Tr);
    assert_eq!(Catalog::for_setting("zh-HK", &NONE).locale(), Locale::ZhHk);
}

#[test]
fn a_missing_string_falls_back_through_the_chain_to_the_base() {
    let hong_kong = Catalog::new(Locale::ZhHk);
    let taiwan = Catalog::new(Locale::ZhTw);
    let mainland = Catalog::new(Locale::ZhCn);
    let base = Catalog::new(Locale::Base);
    assert!(!hong_kong.is_localized(Str::FavoriteNote));
    assert_eq!(
        hong_kong.text(Str::FavoriteNote),
        taiwan.text(Str::FavoriteNote)
    );
    assert_eq!(taiwan.text(Str::FavoriteNote), "收藏備註");
    assert_eq!(mainland.text(Str::ErrorIpBanned), "IP 被封禁");
    assert!(!hong_kong.is_localized(Str::ErrorIpBanned));
    assert_eq!(hong_kong.text(Str::ErrorIpBanned), "IP banned");
    assert_eq!(
        Catalog::new(Locale::Tr).text(Str::Refresh),
        base.text(Str::Refresh)
    );
    assert!(!Catalog::new(Locale::Tr).is_localized(Str::Refresh));
    assert_eq!(Catalog::new(Locale::Tr).text(Str::Homepage), "Ana sayfa");
    assert_eq!(hong_kong.text(Str::Homepage), "主頁");
    assert_eq!(taiwan.text(Str::Homepage), "首頁");
    assert_eq!(mainland.text(Str::Homepage), "主页");
}

#[test]
fn format_fills_placeholders_for_the_locale() {
    let rating = [Arg::Text("GOOD"), Arg::Float(4.5), Arg::Int(12)];
    assert_eq!(
        Catalog::new(Locale::Base)
            .format(Str::RatingText, &rating)
            .as_deref(),
        Ok("GOOD (4.50, 12)")
    );
    assert_eq!(
        Catalog::new(Locale::De)
            .format(Str::RatingText, &rating)
            .as_deref(),
        Ok("GOOD (4,50, 12)")
    );
    assert_eq!(
        Catalog::new(Locale::Ja)
            .format(Str::RatingText, &rating)
            .as_deref(),
        Ok("GOOD (4.50 - 12)")
    );
    assert_eq!(
        Catalog::new(Locale::Base)
            .format(Str::GoToHint, &[Arg::Int(3), Arg::Int(10)])
            .as_deref(),
        Ok("Page 3, total 10 pages")
    );
    assert_eq!(
        Catalog::new(Locale::Base)
            .format(Str::FavoredTimes, &[Arg::Int(5)])
            .as_deref(),
        Ok("\u{2665} 5")
    );
    assert_eq!(
        Catalog::new(Locale::Base).format(Str::GoToHint, &[Arg::Int(3)]),
        Err(FormatError::Missing { index: 2 })
    );
}

#[test]
fn a_bare_number_takes_the_separator_of_the_locale() {
    assert_eq!(Catalog::new(Locale::Base).one_decimal(1.25), "1.3");
    assert_eq!(Catalog::new(Locale::De).one_decimal(1.25), "1,3");
}

#[test]
fn byte_counts_are_binary_with_one_decimal_of_the_locale() {
    let base = Catalog::new(Locale::Base);
    assert_eq!(base.byte_count(0), "0 B");
    assert_eq!(base.byte_count(1023), "1023 B");
    assert_eq!(base.byte_count(1024), "1.0 KiB");
    assert_eq!(base.byte_count(1280), "1.3 KiB");
    assert_eq!(base.byte_count(5 * 1024 * 1024 * 1024), "5.0 GiB");
    assert_eq!(base.byte_count(i64::MAX), "8.0 EiB");
    assert_eq!(Catalog::new(Locale::De).byte_count(1_572_864), "1,5 MiB");
}

#[test]
fn plurals_select_by_the_locale_rule_and_fall_to_other() {
    let count = |catalog: &Catalog, key, n: u64| {
        catalog
            .plural(key, n, &[Arg::Int(i64::try_from(n).expect("small"))])
            .expect("formats")
    };
    let base = Catalog::new(Locale::Base);
    assert_eq!(count(&base, Plural::PageCount, 1), "1 page");
    assert_eq!(count(&base, Plural::PageCount, 0), "0 pages");
    assert_eq!(count(&base, Plural::PageCount, 12), "12 pages");
    assert_eq!(count(&base, Plural::SomeMinutesAgo, 1), "A minute ago");
    assert_eq!(count(&base, Plural::SomeMinutesAgo, 3), "3 minutes ago");
    let french = Catalog::new(Locale::Fr);
    assert_eq!(count(&french, Plural::SomeMinutesAgo, 0), "Il y a 0 minute");
    assert_eq!(count(&french, Plural::SomeMinutesAgo, 1), "Il y a 1 minute");
    assert_eq!(
        count(&french, Plural::SomeMinutesAgo, 2),
        "Il y a 2 minutes"
    );
    assert_eq!(french.category(1_000_000), Category::Many);
    assert_eq!(
        count(&french, Plural::SomeMinutesAgo, 1_000_000),
        "Il y a 1000000 minutes",
        "no many item: other"
    );
    let japanese = Catalog::new(Locale::Ja);
    assert_eq!(count(&japanese, Plural::PageCount, 1), "1 ページ");
    assert_eq!(count(&japanese, Plural::PageCount, 7), "7 ページ");
    assert_eq!(japanese.plural_text(Plural::Day, 1), "日");
}

#[test]
fn a_plural_a_locale_lacks_comes_from_the_base_with_the_locale_rule() {
    for locale in [Locale::De, Locale::Tr] {
        let catalog = Catalog::new(locale);
        assert!(!catalog.is_plural_localized(Plural::PageCount));
        assert_eq!(catalog.plural_text(Plural::PageCount, 1), "%d page");
        assert_eq!(catalog.plural_text(Plural::PageCount, 2), "%d pages");
    }
    assert!(Catalog::new(Locale::Fr).is_plural_localized(Plural::PageCount));
}

#[test]
fn a_plural_with_the_wrong_arguments_is_an_error() {
    let base = Catalog::new(Locale::Base);
    assert_eq!(
        base.plural(Plural::PageCount, 2, &[]),
        Err(FormatError::Missing { index: 1 })
    );
    assert_eq!(base.plural(Plural::Day, 2, &[]).as_deref(), Ok("days"));
}
