//! Checks of the shipped resources: every locale, the keys and real entries.

use crate::template::{Placeholder, placeholders};
use crate::{Arg, ArgKind, Catalog, FormatError, Locale, ParseError, Plural, Span, Str};

const STRINGS: [(Locale, usize); 12] = [
    (Locale::Base, 563),
    (Locale::De, 286),
    (Locale::Es, 277),
    (Locale::Fr, 292),
    (Locale::Ja, 543),
    (Locale::Ko, 263),
    (Locale::NbNo, 179),
    (Locale::Th, 271),
    (Locale::Tr, 67),
    (Locale::ZhCn, 546),
    (Locale::ZhHk, 386),
    (Locale::ZhTw, 529),
];

/// The locales without a `plurals.xml`.
const WITHOUT_PLURALS: [Locale; 2] = [Locale::De, Locale::Tr];

fn text(locale: Locale, key: Str) -> &'static str {
    Catalog::new(locale).text(key)
}

#[test]
fn every_locale_defines_its_strings_and_plurals() {
    for (locale, expected) in STRINGS {
        let catalog = Catalog::new(locale);
        let strings = Str::ALL
            .iter()
            .filter(|key| catalog.is_localized(**key))
            .count();
        assert_eq!(strings, expected, "{locale:?}");
        let plurals = Plural::ALL
            .iter()
            .filter(|key| catalog.is_plural_localized(**key))
            .count();
        let expected = if WITHOUT_PLURALS.contains(&locale) {
            0
        } else {
            Plural::ALL.len()
        };
        assert_eq!(plurals, expected, "{locale:?}");
    }
}

#[test]
fn keys_cover_the_base_resources() {
    assert_eq!(Str::ALL.len(), 563);
    assert_eq!(Plural::ALL.len(), 8);
    assert_eq!(Str::AppName.name(), "app_name");
    assert_eq!(Str::ErrorGetPtokenError.name(), "error_get_ptoken_error");
    assert_eq!(Str::Error509.name(), "error_509");
    assert_eq!(Str::Star2.name(), "star_2");
    assert_eq!(Str::Rating10.name(), "rating10");
    assert_eq!(Plural::SomeMinutesAgo.name(), "some_minutes_ago");
    let mut names: Vec<&str> = Str::ALL.iter().map(|key| key.name()).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), Str::ALL.len());
    for (position, key) in Str::ALL.iter().enumerate() {
        assert_eq!(*key as usize, position);
    }
}

#[test]
fn only_the_base_defines_untranslatable_strings() {
    let fixed: Vec<Str> = Str::ALL
        .iter()
        .copied()
        .filter(|key| !key.is_translatable())
        .collect();
    assert_eq!(fixed.len(), 16);
    assert!(fixed.contains(&Str::AppName));
    assert!(fixed.contains(&Str::Doujinshi));
    assert!(fixed.contains(&Str::RatingNone));
    assert!(fixed.contains(&Str::SettingsAboutDeclaration));
    for locale in Locale::ALL.iter().filter(|locale| **locale != Locale::Base) {
        let catalog = Catalog::new(*locale);
        assert!(
            fixed.iter().all(|key| !catalog.is_localized(*key)),
            "{locale:?}"
        );
        assert_eq!(catalog.text(Str::AppName), "EhViewer");
    }
}

fn sample(kind: ArgKind) -> Arg<'static> {
    match kind {
        ArgKind::Text => Arg::Text("x"),
        ArgKind::Int => Arg::Int(7),
        ArgKind::Float => Arg::Float(4.5),
    }
}

#[test]
fn every_template_of_every_locale_takes_the_arguments_of_the_base() {
    for locale in Locale::ALL {
        let catalog = Catalog::new(locale);
        for key in Str::ALL {
            let found = placeholders(catalog.text(key)).or_else(|error| match error {
                ParseError::Truncated => Ok(Vec::new()),
                other => Err(other),
            });
            let expected: Vec<Placeholder> = key
                .arguments()
                .iter()
                .enumerate()
                .map(|(position, kind)| Placeholder {
                    index: position + 1,
                    kind: *kind,
                })
                .collect();
            assert_eq!(found, Ok(expected), "{locale:?} {}", key.name());
            let args: Vec<Arg<'_>> = key.arguments().iter().map(|kind| sample(*kind)).collect();
            let formatted = catalog.format(key, &args);
            if text(Locale::Base, key).ends_with('%') {
                assert_eq!(formatted, Err(FormatError::Template(ParseError::Truncated)));
            } else {
                assert!(formatted.is_ok(), "{locale:?} {}", key.name());
            }
        }
    }
}

#[test]
fn every_plural_item_of_every_locale_formats_with_its_count() {
    for locale in Locale::ALL {
        let catalog = Catalog::new(locale);
        for key in Plural::ALL {
            for count in [0, 1, 2, 3, 5, 11, 21, 100, 1_000_000] {
                let shown = catalog.plural(
                    key,
                    count,
                    &[Arg::Int(i64::try_from(count).expect("small"))],
                );
                assert!(shown.is_ok(), "{locale:?} {} {count}", key.name());
            }
        }
    }
}

#[test]
fn single_quote_and_double_quote_escapes_are_resolved() {
    assert_eq!(text(Locale::Base, Str::WhatsHot), "What's hot");
    assert_eq!(
        text(Locale::Base, Str::SignInFailedTip),
        "If this issue continues, try \"%s\"."
    );
    assert_eq!(
        text(Locale::Fr, Str::ClipboardGalleryUrlSnackMessage),
        "Un lien d'un galerie est détecté dans les presse-papiers."
    );
}

#[test]
fn newline_unicode_and_question_mark_escapes_are_resolved() {
    assert!(text(Locale::Base, Str::SettingsAboutAuthorSummary).starts_with("<del>Hippo"));
    assert!(
        text(Locale::Ja, Str::GalleryListEmptyHitSubscription)
            .starts_with("リストは空です。\n設定 -> EH")
    );
    assert_eq!(text(Locale::Base, Str::FavoredTimes), "\u{2665} %d");
    assert_eq!(
        text(Locale::NbNo, Str::FilterTheTag),
        "Blokker etiketten «%s»?"
    );
    assert_eq!(
        text(Locale::NbNo, Str::DeleteSearchHistory),
        "Slett «%s» fra søkehistorikk?"
    );
    let tip = text(Locale::Es, Str::FilterTip);
    assert_eq!(tip.matches("\n\n").count(), 4);
    assert!(!tip.contains('\\'));
}

#[test]
fn whitespace_collapses_and_trims() {
    assert_eq!(text(Locale::Base, Str::ImageLimitsSummary), "Used:");
    assert_eq!(text(Locale::Ja, Str::ImageLimitsSummary), "使用中:");
    assert_eq!(
        text(Locale::De, Str::SearchSf),
        "Standard-Filter deaktivieren für:"
    );
    assert_eq!(
        text(Locale::ZhTw, Str::StatDownloadDoneLineSucceeded),
        "%s 下載成功"
    );
    assert_eq!(text(Locale::Es, Str::ImageSaved), "Imagen guardada en %s");
    let turkish = text(Locale::Tr, Str::AppWaring);
    assert!(
        turkish.contains("üstleneceksiniz. \nKullanmaya"),
        "{turkish}"
    );
    assert_eq!(text(Locale::Base, Str::SearchSpSuffix), "");
}

#[test]
fn bare_double_quotes_toggle_quoting_and_disappear() {
    let tip = text(Locale::Es, Str::FilterTip);
    assert!(
        tip.ends_with("etiquetas como male, female, misc, entre otros."),
        "{tip}"
    );
    assert!(!tip.contains('"'));
}

#[test]
fn entities_resolve_before_the_text_is_compiled() {
    assert_eq!(
        text(Locale::Base, Str::GalleryListEmptyHitSubscription),
        "Subscribe to tags in Settings->EH->My tags"
    );
    assert_eq!(text(Locale::ZhHk, Str::ActionSaveTo), "儲存到…");
    assert_eq!(
        text(Locale::Base, Str::SettingsEhIdentityCookiesSigned),
        "Identity cookies can be used to sign in to this account.<br><b>KEEP IT SAFE</b>",
        "escaped markup stays text"
    );
    let author = text(Locale::Base, Str::SettingsAboutAuthorSummary);
    assert!(
        author.starts_with(
            "<del>Hippo &lt;ehviewersu$gmail.com&gt;</del><br><del>NekoInverter</del>"
        ),
        "{author}"
    );
    assert!(author.ends_with("<br>Foolbar"));
    assert!(
        Catalog::new(Locale::Base)
            .spans(Str::SettingsAboutAuthorSummary)
            .is_empty()
    );
}

#[test]
fn inline_markup_becomes_spans() {
    let spans = |locale, key| Catalog::new(locale).spans(key);
    assert_eq!(text(Locale::Base, Str::FormatBold), "Bold");
    assert_eq!(
        spans(Locale::Base, Str::FormatBold),
        [Span {
            name: "b",
            first: 0,
            last: 3
        }]
    );
    assert_eq!(
        spans(Locale::Base, Str::FormatItalic),
        [Span {
            name: "i",
            first: 0,
            last: 5
        }]
    );
    assert_eq!(
        spans(Locale::Base, Str::FormatUnderline),
        [Span {
            name: "u",
            first: 0,
            last: 8
        }]
    );
    assert_eq!(
        spans(Locale::Base, Str::FormatStrikethrough),
        [Span {
            name: "strike",
            first: 0,
            last: 12
        }]
    );
    assert_eq!(text(Locale::Ja, Str::FormatStrikethrough), "打ち消し線");
    assert_eq!(
        spans(Locale::Ja, Str::FormatStrikethrough),
        [Span {
            name: "strike",
            first: 0,
            last: 4
        }]
    );
    assert_eq!(text(Locale::ZhTw, Str::FormatUnderline), "底線");
    assert_eq!(
        spans(Locale::ZhTw, Str::FormatUnderline),
        [Span {
            name: "u",
            first: 0,
            last: 1
        }]
    );
    let marked: Vec<Str> = Str::ALL
        .iter()
        .copied()
        .filter(|key| !spans(Locale::Base, *key).is_empty())
        .collect();
    assert_eq!(
        marked,
        [
            Str::FormatBold,
            Str::FormatItalic,
            Str::FormatUnderline,
            Str::FormatStrikethrough
        ]
    );
}

#[test]
fn error_texts_of_the_site_are_in_the_catalog() {
    assert_eq!(
        text(Locale::Base, Str::ErrorGetPtokenError),
        "Get pToken error"
    );
    assert_eq!(text(Locale::Base, Str::ErrorTimeout), "Timeout");
    assert_eq!(text(Locale::Base, Str::ErrorParseError), "Parse error");
    assert_eq!(text(Locale::Base, Str::ErrorIpBanned), "IP banned");
    assert_eq!(text(Locale::Base, Str::Error509), "Image quota exhausted");
}
