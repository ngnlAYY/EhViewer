use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_i18n::{Catalog, Locale};
use ehviewer_screens::env::{Failure, ListDisplay, LoadError};
use ehviewer_screens::gallery_actions::{Choice, Notice, Sheet};
use ehviewer_screens::gallery_list::{Dialog, PageRejection, Row, Title};
use ehviewer_thumbnail::request::Request;

use super::convert::{dialog, error_text, item, notice, sheet, title_text};
use super::records::{ActionSheet, ChoiceRow, GalleryAction, ListDialog};

const BASE: Catalog = Catalog::new(Locale::Base);

/// 2026-12-16T13:30:00Z.
const NOW: i64 = 1_797_427_800_000;

#[test]
fn every_title_has_its_text() {
    let texts: Vec<_> = [
        Title::WhatsHot,
        Title::AllTime,
        Title::PastYear,
        Title::PastMonth,
        Title::Yesterday,
        Title::Tag("tag".to_owned()),
        Title::Uploader("uploader:\"x\"".to_owned()),
        Title::Keyword("key".to_owned()),
        Title::AppName,
        Title::Homepage,
        Title::Subscription,
        Title::Category(2),
        Title::None,
    ]
    .iter()
    .map(|title| title_text(BASE, title))
    .collect();
    assert_eq!(
        texts,
        [
            "What's hot",
            "All-Time",
            "Past Year",
            "Past Month",
            "Yesterday",
            "tag",
            "uploader:\"x\"",
            "key",
            "EhViewer",
            "Homepage",
            "Subscription",
            "doujinshi",
            ""
        ]
    );
}

#[test]
fn a_failed_load_says_why_and_no_hits_says_what_the_list_says() {
    assert_eq!(
        error_text(BASE, &LoadError::NoHits, "empty".to_owned()),
        "empty"
    );
    assert_eq!(
        error_text(
            BASE,
            &LoadError::Failed(Failure::new("offline")),
            "empty".to_owned()
        ),
        "offline"
    );
}

#[test]
fn the_menu_rows_carry_their_actions_and_texts() {
    let all = [
        Choice::Read,
        Choice::Download,
        Choice::DeleteDownload,
        Choice::Favorite,
        Choice::Unfavorite,
        Choice::Move,
    ];
    let ActionSheet::Menu { title, rows } = sheet(
        BASE,
        &Sheet::Actions {
            title: "A".to_owned(),
            actions: all.to_vec(),
        },
    ) else {
        panic!("not a menu");
    };
    assert_eq!(title, "A");
    let seen: Vec<_> = rows
        .iter()
        .map(|row| (row.action, row.label.as_str()))
        .collect();
    assert_eq!(
        seen,
        [
            (GalleryAction::Read, "Read"),
            (GalleryAction::Download, "Download"),
            (GalleryAction::DeleteDownload, "Delete downloads"),
            (GalleryAction::Favorite, "Add to favourites"),
            (GalleryAction::Unfavorite, "Remove from favourites"),
            (GalleryAction::Move, "Move"),
        ]
    );
}

#[test]
fn the_label_questions_start_with_the_default_group() {
    let labels = vec!["one".to_owned(), "two".to_owned()];
    assert_eq!(
        sheet(
            BASE,
            &Sheet::DownloadLabel {
                labels: labels.clone()
            }
        ),
        ActionSheet::DownloadLabel {
            title: "Download".to_owned(),
            rows: vec!["Default".to_owned(), "one".to_owned(), "two".to_owned()],
            remember_text: "Remember download label".to_owned(),
        }
    );
    assert_eq!(
        sheet(BASE, &Sheet::MoveLabel { labels }),
        ActionSheet::MoveLabel {
            title: "Move".to_owned(),
            rows: vec!["Default".to_owned(), "one".to_owned(), "two".to_owned()],
        }
    );
}

fn row(label: &str, selected: bool) -> ChoiceRow {
    ChoiceRow {
        label: label.to_owned(),
        selected,
    }
}

#[test]
fn the_favorite_question_lists_the_removal_row_the_local_row_and_the_categories() {
    let names = vec!["Favorites 0".to_owned(), "Favorites 1".to_owned()];
    let asked = |remove_row, current, local| {
        let ActionSheet::FavoriteSlot {
            rows,
            removal,
            note,
            note_limit,
            ..
        } = sheet(
            BASE,
            &Sheet::FavoriteSlot {
                names: names.clone(),
                remove_row,
                current,
                local,
                note: "n".to_owned(),
            },
        )
        else {
            panic!("not the favorite question");
        };
        assert_eq!((note.as_str(), note_limit), ("n", 200));
        assert_eq!(removal, remove_row);
        rows
    };
    assert_eq!(
        asked(true, 1, false),
        [
            row("Remove from favourites", false),
            row("Local Favorites", false),
            row("Favorites 0", false),
            row("Favorites 1", true),
        ]
    );
    assert_eq!(
        asked(false, -1, true),
        [
            row("Local Favorites", true),
            row("Favorites 0", false),
            row("Favorites 1", false)
        ]
    );
    assert_eq!(asked(false, -2, false)[0], row("Local Favorites", false));
    // A cloud favorite that is local too marks both.
    let both = asked(false, 1, true);
    assert_eq!(
        (&both[0], &both[2]),
        (&row("Local Favorites", true), &row("Favorites 1", true))
    );
}

#[test]
fn the_removal_question_names_the_gallery_and_the_files_box() {
    let ActionSheet::ConfirmRemove {
        title,
        message,
        files_text,
        files,
    } = sheet(
        BASE,
        &Sheet::ConfirmRemove {
            title: "Title".to_owned(),
            remove_files: true,
        },
    )
    else {
        panic!("not the removal question");
    };
    assert_eq!(title, "Remove Download Item");
    assert_eq!(message, "Remove Title from download list ?");
    assert_ne!(files_text, "");
    assert!(files);
}

#[test]
fn the_question_about_the_earlier_download_names_it_and_both_answers() {
    let asked = Sheet::ReplaceEarlier {
        title: "100% %s".to_owned(),
    };
    assert_eq!(
        sheet(BASE, &asked),
        ActionSheet::ReplaceEarlier {
            title: "Delete the earlier version?".to_owned(),
            message: "Delete the download of “100% %s” and its files after this newer version has \
                      finished downloading?"
                .to_owned(),
            confirm: "Delete after download".to_owned(),
            keep: "Keep".to_owned(),
        }
    );
}

#[test]
fn every_notice_has_its_text() {
    let texts: Vec<_> = [
        Notice::Added,
        Notice::Favorited,
        Notice::FavoriteFailed,
        Notice::Unfavorited,
        Notice::UnfavoriteFailed,
        Notice::Failed(Failure::new("why")),
    ]
    .iter()
    .map(|shown| notice(BASE, shown))
    .collect();
    assert_eq!(
        texts,
        [
            "Added to download list",
            "Added to favorites",
            "Failed to add to favorites",
            "Removed from favorites",
            "Failed to remove from favorites",
            "why",
        ]
    );
}

#[test]
fn only_the_page_and_date_dialogs_are_shown_by_this_surface() {
    assert_eq!(
        dialog(
            BASE,
            &Dialog::Page {
                current: 2,
                pages: 200,
                rejection: Some(PageRejection::OutOfRange),
            },
            NOW
        ),
        Some(ListDialog::Page {
            title: "Go to".to_owned(),
            hint: "Page 2, total 200 pages".to_owned(),
            error: Some("Out of range".to_owned()),
        })
    );
    assert_eq!(
        dialog(BASE, &Dialog::Date, NOW),
        Some(ListDialog::Date {
            title: "Go to".to_owned(),
            first_day: 1_174_435_200_000,
            last_day: 1_797_292_800_000,
        })
    );
    assert_eq!(dialog(BASE, &Dialog::QuickSearchHelp, NOW), None);
}

fn listed(pages: i32) -> Row {
    Row {
        gallery: GalleryItemSummary {
            token: "token".to_owned(),
            thumbnail_key: "cover".to_owned(),
            category: 2,
            rating: 4.0,
            page_count: pages,
            ..GalleryItemSummary::sample(1)
        },
        thumbnail: Request::gallery("cover", false, None),
    }
}

#[test]
fn the_page_count_starts_with_the_page_read() {
    let display = ListDisplay::default();
    let unread = item(false, None, &listed(20), display);
    assert_eq!(unread.pages.as_deref(), Some("20P"));
    assert_eq!(unread.badge_pages.as_deref(), Some("20"));
    let read = item(false, Some(5), &listed(20), display);
    assert_eq!(read.pages.as_deref(), Some("5/20P"));
    assert_eq!(read.badge_pages.as_deref(), Some("5/20"));
    let hidden = ListDisplay {
        show_pages: false,
        ..display
    };
    assert_eq!(item(false, Some(5), &listed(20), hidden).pages, None);
    assert_eq!(item(false, Some(5), &listed(0), display).pages, None);
}
