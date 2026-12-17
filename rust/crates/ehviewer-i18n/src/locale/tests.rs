use super::Locale;
use crate::plural::Rule;
use crate::resources::DIRECTORIES;

const NONE: [&str; 0] = [];

#[test]
fn every_locale_has_its_directory_in_order() {
    assert_eq!(Locale::ALL.len(), DIRECTORIES.len());
    for (position, locale) in Locale::ALL.iter().enumerate() {
        assert_eq!(*locale as usize, position);
        assert_eq!(locale.directory(), DIRECTORIES[position]);
    }
}

#[test]
fn tags_select_their_language() {
    let cases = [
        ("en", Locale::Base),
        ("en-US", Locale::Base),
        ("en-GB", Locale::Base),
        ("de", Locale::De),
        ("de-DE", Locale::De),
        ("de-CH", Locale::De),
        ("es-419", Locale::Es),
        ("fr-CA", Locale::Fr),
        ("ja-JP", Locale::Ja),
        ("ko-KR", Locale::Ko),
        ("th-TH", Locale::Th),
        ("tr-TR", Locale::Tr),
        ("nb", Locale::NbNo),
        ("nb-NO", Locale::NbNo),
        ("no", Locale::NbNo),
        ("no-NO", Locale::NbNo),
    ];
    for (tag, expected) in cases {
        assert_eq!(Locale::from_tag(tag), Some(expected), "{tag}");
    }
}

#[test]
fn chinese_goes_by_script_then_region() {
    let cases = [
        ("zh", Locale::ZhCn),
        ("zh-CN", Locale::ZhCn),
        ("zh-SG", Locale::ZhCn),
        ("zh-Hans", Locale::ZhCn),
        ("zh-Hans-CN", Locale::ZhCn),
        ("zh-Hans-HK", Locale::ZhCn),
        ("zh-Hans-TW", Locale::ZhCn),
        ("zh-TW", Locale::ZhTw),
        ("zh-Hant", Locale::ZhTw),
        ("zh-Hant-TW", Locale::ZhTw),
        ("zh-Hant-CN", Locale::ZhTw),
        ("zh-HK", Locale::ZhHk),
        ("zh-MO", Locale::ZhHk),
        ("zh-Hant-HK", Locale::ZhHk),
        ("zh-Hant-MO", Locale::ZhHk),
        ("zh_TW", Locale::ZhTw),
        ("ZH-hant-hk", Locale::ZhHk),
        ("zh-u-nu-hanidec", Locale::ZhCn),
        ("zh-TW-u-ca-roc", Locale::ZhTw),
    ];
    for (tag, expected) in cases {
        assert_eq!(Locale::from_tag(tag), Some(expected), "{tag}");
    }
}

#[test]
fn other_tags_select_nothing() {
    for tag in [
        "", "x", "ru", "pt-BR", "nn", "fil", "und", "123", "e1", "toolong", "-",
    ] {
        assert_eq!(Locale::from_tag(tag), None, "{tag}");
    }
}

#[test]
fn a_locale_list_picks_its_first_served_tag() {
    assert_eq!(Locale::resolve(&["ru", "fr-CA", "de"]), Locale::Fr);
    assert_eq!(Locale::resolve(&["en-US", "fr"]), Locale::Base);
    assert_eq!(Locale::resolve(&["pt-BR", "zh-HK", "ja"]), Locale::ZhHk);
    assert_eq!(Locale::resolve(&["pt-BR", "ru"]), Locale::Base);
    assert_eq!(Locale::resolve(&NONE), Locale::Base);
    assert_eq!(Locale::resolve(&[String::from("ko")]), Locale::Ko);
}

#[test]
fn the_language_setting_names_a_tag_or_follows_the_device() {
    assert_eq!(Locale::for_setting("system", &["ja"]), Locale::Ja);
    assert_eq!(Locale::for_setting("system", &NONE), Locale::Base);
    assert_eq!(Locale::for_setting("zh-TW", &["de"]), Locale::ZhTw);
    assert_eq!(Locale::for_setting("nb-NO", &["de"]), Locale::NbNo);
    assert_eq!(Locale::for_setting("fr", &["de"]), Locale::Fr);
    assert_eq!(Locale::for_setting("ru", &["de"]), Locale::Base);
}

#[test]
fn fallback_chains_end_with_the_base() {
    for locale in Locale::ALL {
        let chain = locale.chain();
        assert_eq!(chain[0], locale);
        assert_eq!(chain.last(), Some(&Locale::Base));
    }
    assert_eq!(
        Locale::ZhHk.chain(),
        [Locale::ZhHk, Locale::ZhTw, Locale::Base]
    );
    assert_eq!(
        Locale::ZhTw.chain(),
        [Locale::ZhTw, Locale::ZhHk, Locale::Base]
    );
    assert_eq!(Locale::ZhCn.chain(), [Locale::ZhCn, Locale::Base]);
}

#[test]
fn languages_carry_their_plural_rule_and_decimal_separator() {
    let rules = [
        (Locale::Base, Rule::One),
        (Locale::De, Rule::One),
        (Locale::Es, Rule::Spanish),
        (Locale::Fr, Rule::French),
        (Locale::Ja, Rule::Other),
        (Locale::Ko, Rule::Other),
        (Locale::NbNo, Rule::One),
        (Locale::Th, Rule::Other),
        (Locale::Tr, Rule::One),
        (Locale::ZhCn, Rule::Other),
        (Locale::ZhHk, Rule::Other),
        (Locale::ZhTw, Rule::Other),
    ];
    for (locale, rule) in rules {
        assert_eq!(locale.plural_rule(), rule);
    }
    let commas = [Locale::De, Locale::Es, Locale::Fr, Locale::NbNo, Locale::Tr];
    for locale in Locale::ALL {
        let expected = if commas.contains(&locale) { ',' } else { '.' };
        assert_eq!(locale.decimal_separator(), expected, "{locale:?}");
    }
}

#[test]
fn each_locale_names_its_configuration_tag_and_the_tag_selects_it() {
    let tags: Vec<&str> = Locale::ALL.iter().map(|locale| locale.tag()).collect();
    assert_eq!(
        tags,
        [
            "en-US", "de", "es", "fr", "ja", "ko", "nb-NO", "th", "tr", "zh-CN", "zh-HK", "zh-TW"
        ]
    );
    for locale in Locale::ALL {
        assert_eq!(Locale::from_tag(locale.tag()), Some(locale));
    }
}
