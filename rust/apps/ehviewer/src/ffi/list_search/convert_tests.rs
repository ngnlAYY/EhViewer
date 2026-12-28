//! The records of the search for the states the host tests of the screen do not reach.

use ehviewer_i18n::Catalog;
use ehviewer_screen_rules::image_limits::{Summary, View};
use ehviewer_screens::account_button::Answer;
use ehviewer_screens::gallery_list::{
    AdvancedFlag, CategoryChip, Dialog, NameRejection, Notice, SearchFilter, Title,
};

use super::convert::{dialog, filter, limits, notice};
use super::records::{AdvancedOption, LimitsBody, LimitsSummary, SearchDialog};

fn english() -> Catalog {
    Catalog::for_tags(&["en"])
}

fn search_filter(page_from: i32, page_to: i32) -> SearchFilter {
    SearchFilter {
        categories: vec![
            CategoryChip {
                category: 2,
                selected: true,
            },
            CategoryChip {
                category: 3,
                selected: true,
            },
        ],
        language: -1,
        rating_index: 0,
        page_from,
        page_to,
        flags: AdvancedFlag::ALL.to_vec(),
    }
}

#[test]
fn an_option_and_its_flag_correspond_for_every_switch() {
    for flag in AdvancedFlag::ALL {
        let option = filter(english(), &search_filter(0, 0))
            .advanced
            .into_iter()
            .find(|choice| AdvancedFlag::from(choice.option) == flag)
            .map(|choice| choice.option);
        assert!(option.is_some());
    }
    assert_eq!(
        AdvancedFlag::from(AdvancedOption::ShowExpunged),
        AdvancedFlag::ShowExpunged
    );
}

#[test]
fn the_page_chip_reads_open_ended_ranges_and_a_chip_of_no_category_is_left_out() {
    let texts: Vec<String> = [(5, 0), (0, 9), (5, 9), (0, 0)]
        .into_iter()
        .map(|(from, to)| filter(english(), &search_filter(from, to)).pages_text)
        .collect();
    assert_eq!(texts, ["5+ P", "9- P", "5 - 9 P", "Pages"]);
    let snapshot = filter(english(), &search_filter(0, 0));
    assert_eq!(snapshot.categories.len(), 1);
    assert!(snapshot.advanced.iter().all(|choice| choice.selected));
    assert_eq!(snapshot.languages.items.len(), 15);
}

#[test]
fn a_quick_search_starts_with_the_title_in_the_applications_language() {
    for (title, expected) in [
        (Title::Homepage, "Homepage"),
        (Title::Subscription, "Subscription"),
        (Title::Keyword("cats".to_owned()), "cats"),
    ] {
        let shown = dialog(
            english(),
            &Dialog::QuickSearchName {
                initial: title,
                save_progress: false,
                rejection: None,
            },
        );
        assert!(matches!(
            shown,
            Some(SearchDialog::QuickName { initial, .. }) if initial == expected
        ));
    }
}

#[test]
fn the_dialogs_of_the_search_name_their_questions_and_the_page_dialogs_are_the_lists() {
    let taken = dialog(
        english(),
        &Dialog::QuickSearchName {
            initial: Title::None,
            save_progress: false,
            rejection: Some(NameRejection::Taken),
        },
    );
    assert!(matches!(
        taken,
        Some(SearchDialog::QuickName { error: Some(_), .. })
    ));
    assert!(dialog(english(), &Dialog::Date).is_none());
}

#[test]
fn restricted_and_normal_limits_have_their_own_summary() {
    let view = |summary| {
        Answer::Loaded(View {
            meter: false,
            summary,
            current: 0,
            maximum: 0,
            gp: 1,
            credit: 2,
            reset_cost: None,
        })
    };
    let summaries: Vec<LimitsSummary> = [Summary::Restricted, Summary::Normal]
        .into_iter()
        .filter_map(|summary| match limits(english(), &view(summary), false) {
            LimitsBody::Loaded { summary, .. } => Some(summary),
            _ => None,
        })
        .collect();
    assert!(matches!(
        summaries.as_slice(),
        [
            LimitsSummary::Restricted { .. },
            LimitsSummary::Normal { .. }
        ]
    ));
}

#[test]
fn a_notice_names_its_reason() {
    use ehviewer_screens::search_bar::{SearchBar, Suggestion, SuggestionKind};

    assert_ne!(notice(english(), &Notice::ImageSearchNotQuickSearch), "");
    assert!(notice(english(), &Notice::DuplicateQuickSearch("dup".to_owned())).contains("\"dup\""));
    let long = format!("{}尾", "长".repeat(39));
    let whole = notice(english(), &Notice::DuplicateQuickSearch(long.clone()));
    assert!(whole.contains(&format!("\"{long}\"")));
    let cut = notice(
        english(),
        &Notice::DuplicateQuickSearch(format!("{long} and more")),
    );
    assert!(cut.contains(&format!("\"{long}…\"")));
    let bar = super::convert::bar_snapshot(
        english(),
        SearchBar {
            expanded: true,
            suggestions: vec![
                Suggestion {
                    kind: SuggestionKind::OpenGallery,
                    keyword: "ignored".to_owned(),
                    hint: None,
                },
                Suggestion {
                    kind: SuggestionKind::History,
                    keyword: "hist".to_owned(),
                    hint: None,
                },
                Suggestion {
                    kind: SuggestionKind::Tag,
                    keyword: "artist:a".to_owned(),
                    hint: Some("A".to_owned()),
                },
                Suggestion {
                    kind: SuggestionKind::Label,
                    keyword: "label:Keep".to_owned(),
                    hint: None,
                },
            ],
        },
        "txt".to_owned(),
    );
    assert_eq!(bar.suggestions.len(), 4);
}
