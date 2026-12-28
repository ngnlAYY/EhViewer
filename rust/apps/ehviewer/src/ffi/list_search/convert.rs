//! The search of a gallery list as the records of the surface.

use std::borrow::Cow;

use ehviewer_domain::catalog_state::PageRangeError;
use ehviewer_domain::gallery_enrichment::{LANGUAGE_COUNT, language_tag};
use ehviewer_domain::gallery_rules::{
    CATEGORY_ARTIST_CG, CATEGORY_ASIAN_PORN, CATEGORY_COSPLAY, CATEGORY_DOUJINSHI,
    CATEGORY_GAME_CG, CATEGORY_IMAGE_SET, CATEGORY_MANGA, CATEGORY_MISC, CATEGORY_NON_H,
    CATEGORY_WESTERN,
};
use ehviewer_i18n::{Arg, Catalog, Str};
use ehviewer_screen_rules::image_limits::Summary;
use ehviewer_screens::account_button::{Answer, Dialog as AccountState, View as Account};
use ehviewer_screens::gallery_list::{
    AdvancedFlag, Dialog, GalleryListModel, NameRejection, Notice, SearchFilter,
};
use ehviewer_screens::search_bar::{SearchBar, Suggestion, SuggestionKind};

use super::super::access::{format_one, text};
use super::super::gallery_list::convert::title_text;
use super::records::{
    AccountDialog, AccountSnapshot, AdvancedChoice, AdvancedOption, BarSnapshot, CategoryChoice,
    LimitsBody, LimitsSummary, ListSearchSnapshot, MenuChoice, QuickChoice, QuickSnapshot,
    ResetButton, SearchBarSnapshot, SearchDialog, SearchFilterSnapshot, SuggestionRow,
    SuggestionSource,
};

const CATEGORY_NAMES: [(i32, Str); 10] = [
    (CATEGORY_DOUJINSHI, Str::Doujinshi),
    (CATEGORY_MANGA, Str::Manga),
    (CATEGORY_ARTIST_CG, Str::ArtistCg),
    (CATEGORY_GAME_CG, Str::GameCg),
    (CATEGORY_WESTERN, Str::Western),
    (CATEGORY_NON_H, Str::NonH),
    (CATEGORY_IMAGE_SET, Str::ImageSet),
    (CATEGORY_COSPLAY, Str::Cosplay),
    (CATEGORY_ASIAN_PORN, Str::AsianPorn),
    (CATEGORY_MISC, Str::Misc),
];

impl From<AdvancedOption> for AdvancedFlag {
    fn from(option: AdvancedOption) -> Self {
        match option {
            AdvancedOption::ShowExpunged => Self::ShowExpunged,
            AdvancedOption::OnlyWithTorrents => Self::OnlyWithTorrents,
            AdvancedOption::DisableLanguageFilter => Self::DisableLanguageFilter,
            AdvancedOption::DisableUploaderFilter => Self::DisableUploaderFilter,
            AdvancedOption::DisableTagFilter => Self::DisableTagFilter,
        }
    }
}

fn option_of(flag: AdvancedFlag) -> AdvancedOption {
    match flag {
        AdvancedFlag::ShowExpunged => AdvancedOption::ShowExpunged,
        AdvancedFlag::OnlyWithTorrents => AdvancedOption::OnlyWithTorrents,
        AdvancedFlag::DisableLanguageFilter => AdvancedOption::DisableLanguageFilter,
        AdvancedFlag::DisableUploaderFilter => AdvancedOption::DisableUploaderFilter,
        AdvancedFlag::DisableTagFilter => AdvancedOption::DisableTagFilter,
    }
}

fn flag_label(catalog: Catalog, flag: AdvancedFlag) -> String {
    let disabled = |key| format!("{}{}", catalog.text(Str::SearchSf), catalog.text(key));
    match flag {
        AdvancedFlag::ShowExpunged => text(catalog, Str::SearchSh),
        AdvancedFlag::OnlyWithTorrents => text(catalog, Str::SearchSto),
        AdvancedFlag::DisableLanguageFilter => disabled(Str::SearchSfl),
        AdvancedFlag::DisableUploaderFilter => disabled(Str::SearchSfu),
        AdvancedFlag::DisableTagFilter => disabled(Str::SearchSft),
    }
}

fn pages_text(catalog: Catalog, from: i32, to: i32) -> String {
    match (from > 0, to > 0) {
        (true, true) => format!("{from} - {to} P"),
        (true, false) => format!("{from}+ P"),
        (false, true) => format!("{to}- P"),
        (false, false) => text(catalog, Str::KeyPages),
    }
}

fn languages(catalog: Catalog) -> Vec<String> {
    let mut items = vec![text(catalog, Str::Any)];
    items.extend(
        (0..)
            .map_while(language_tag)
            .take(LANGUAGE_COUNT)
            .map(|tag| {
                tag.split_once(':')
                    .map_or(tag.clone(), |(_, name)| name.to_owned())
            }),
    );
    items
}

fn index_of(value: i32) -> u32 {
    u32::try_from(value).unwrap_or_default()
}

pub(super) fn filter(catalog: Catalog, filter: &SearchFilter) -> SearchFilterSnapshot {
    SearchFilterSnapshot {
        categories: filter
            .categories
            .iter()
            .filter_map(|chip| {
                CATEGORY_NAMES
                    .iter()
                    .find(|(category, _)| *category == chip.category)
                    .map(|(_, name)| CategoryChoice {
                        category: chip.category,
                        label: text(catalog, *name),
                        selected: chip.selected,
                    })
            })
            .collect(),
        languages: MenuChoice {
            label: text(catalog, Str::KeyLanguage),
            items: languages(catalog),
            selected: index_of(filter.language.saturating_add(1)),
        },
        ratings: MenuChoice {
            label: text(catalog, Str::SearchSr),
            items: vec![
                text(catalog, Str::Any),
                text(catalog, Str::Star2),
                text(catalog, Str::Star3),
                text(catalog, Str::Star4),
                text(catalog, Str::Star5),
            ],
            selected: index_of(filter.rating_index),
        },
        pages_text: pages_text(catalog, filter.page_from, filter.page_to),
        pages_selected: filter.page_from != 0 || filter.page_to != 0,
        advanced: AdvancedFlag::ALL
            .into_iter()
            .map(|flag| AdvancedChoice {
                option: option_of(flag),
                label: flag_label(catalog, flag),
                selected: filter.flags.contains(&flag),
            })
            .collect(),
    }
}

fn range_error(catalog: Catalog, error: PageRangeError) -> String {
    text(
        catalog,
        match error {
            PageRangeError::MaximumTooSmall => Str::SearchSpErr1,
            PageRangeError::MinimumTooLarge => Str::SearchSpErr2,
        },
    )
}

/// The question whether to delete the recorded search `keyword` and the text
/// of its delete button.
pub(in crate::ffi) fn delete_search(catalog: Catalog, keyword: &str) -> (String, String) {
    (
        format_one(catalog, Str::DeleteSearchHistory, Arg::Text(keyword)),
        text(catalog, Str::Delete),
    )
}

pub(super) fn dialog(catalog: Catalog, dialog: &Dialog) -> Option<SearchDialog> {
    match dialog {
        Dialog::PageRange { from, to, error } => Some(SearchDialog::PageRange {
            title: text(catalog, Str::KeyPages),
            from: *from,
            to: *to,
            between: text(catalog, Str::SearchSpTo),
            suffix: text(catalog, Str::SearchSpSuffix),
            error: error.map(|error| range_error(catalog, error)),
        }),
        Dialog::QuickSearchHelp => Some(SearchDialog::QuickHelp {
            title: text(catalog, Str::QuickSearch),
            message: text(catalog, Str::AddQuickSearchTip),
        }),
        Dialog::QuickSearchName {
            initial,
            save_progress,
            rejection,
        } => Some(SearchDialog::QuickName {
            title: text(catalog, Str::AddQuickSearchDialogTitle),
            hint: text(catalog, Str::QuickSearch),
            initial: title_text(catalog, initial),
            save_progress_text: text(catalog, Str::SaveProgress),
            save_progress: *save_progress,
            error: rejection.map(|rejection| match rejection {
                NameRejection::Empty => text(catalog, Str::NameIsEmpty),
                NameRejection::Taken => text(catalog, Str::DuplicateName),
            }),
        }),
        Dialog::DeleteQuickSearch { name } => Some(SearchDialog::DeleteQuick {
            message: format_one(catalog, Str::DeleteQuickSearch, Arg::Text(name)),
            confirm: text(catalog, Str::Delete),
        }),
        Dialog::DeleteSearch { keyword } => {
            let (message, confirm) = delete_search(catalog, keyword);
            Some(SearchDialog::DeleteSearch { message, confirm })
        }
        Dialog::Page { .. } | Dialog::Date => None,
    }
}

pub(super) fn limits(catalog: Catalog, answer: &Answer, refreshing: bool) -> LimitsBody {
    match answer {
        Answer::Loading => LimitsBody::Loading {
            text: text(catalog, Str::PleaseWait),
        },
        Answer::Failed(failure) => LimitsBody::Failed {
            message: failure.text(catalog),
        },
        Answer::Loaded(view) => LimitsBody::Loaded {
            meter: view.meter.then(|| {
                #[allow(
                    clippy::cast_precision_loss,
                    reason = "image counts are far below the precision of a float"
                )]
                let progress = view.current as f32 / view.maximum as f32;
                progress.clamp(0.0, 1.0)
            }),
            summary: match view.summary {
                Summary::Restricted => LimitsSummary::Restricted {
                    text: text(catalog, Str::ImageLimitsRestricted),
                },
                Summary::Normal => LimitsSummary::Normal {
                    text: text(catalog, Str::ImageLimitsNormal),
                },
                Summary::Count => LimitsSummary::Count {
                    text: text(catalog, Str::ImageLimitsSummary),
                    current: view.current,
                    maximum: view.maximum,
                },
            },
            funds_text: text(catalog, Str::CurrentFunds),
            refreshing,
            gp: view.gp,
            credit: view.credit,
            reset: view.reset_cost.map(|cost| ResetButton {
                text: format_one(catalog, Str::ResetCost, Arg::Int(i64::from(cost))),
                description: text(catalog, Str::Reset),
            }),
        },
    }
}

pub(in crate::ffi) fn account(catalog: Catalog, view: Account) -> AccountSnapshot {
    AccountSnapshot {
        signed_in: view.signed_in,
        avatar: view.avatar,
        dialog: view.dialog.map(|shown| match shown {
            AccountState::Limits => AccountDialog::Limits {
                title: text(catalog, Str::ImageLimits),
                body: limits(catalog, &view.answer, view.refreshing),
            },
            AccountState::SignIn => AccountDialog::SignIn {
                message: text(catalog, Str::SettingsEhIdentityCookiesGuest),
                confirm: text(catalog, Str::SignIn),
            },
        }),
        notice: view.notice.map(|failure| failure.text(catalog)),
    }
}

pub(super) fn notice(catalog: Catalog, notice: &Notice) -> String {
    match notice {
        Notice::ImageSearchNotQuickSearch => text(catalog, Str::ImageSearchNotQuickSearch),
        Notice::DuplicateQuickSearch(name) => format_one(
            catalog,
            Str::DuplicateQuickSearch,
            Arg::Text(&shortened(name)),
        ),
    }
}

/// The most characters of a name that a notice quotes.
const NOTICE_NAME_CHARS: usize = 40;

/// `name` as a notice quotes it: a longer one ends in an ellipsis, which keeps the notice to a few
/// lines.
fn shortened(name: &str) -> Cow<'_, str> {
    match name.char_indices().nth(NOTICE_NAME_CHARS) {
        Some((end, _)) => Cow::Owned(format!("{}…", name[..end].trim_end())),
        None => Cow::Borrowed(name),
    }
}

fn suggestion_row(catalog: Catalog, row: Suggestion) -> SuggestionRow {
    SuggestionRow {
        source: match row.kind {
            SuggestionKind::OpenGallery => SuggestionSource::OpenGallery,
            SuggestionKind::History => SuggestionSource::History,
            SuggestionKind::Tag => SuggestionSource::Tag,
            SuggestionKind::Label => SuggestionSource::Label,
        },
        keyword: if row.kind == SuggestionKind::OpenGallery {
            text(catalog, Str::GalleryListSearchBarOpenGallery)
        } else {
            row.keyword
        },
        hint: row.hint,
    }
}

pub(in crate::ffi) fn bar_snapshot(catalog: Catalog, bar: SearchBar, text: String) -> BarSnapshot {
    BarSnapshot {
        expanded: bar.expanded,
        text,
        suggestions: bar
            .suggestions
            .into_iter()
            .map(|row| suggestion_row(catalog, row))
            .collect(),
    }
}

pub(super) fn snapshot(model: &GalleryListModel, catalog: Catalog) -> ListSearchSnapshot {
    let view = model.view();
    let sheet = &view.quick_searches;
    ListSearchSnapshot {
        bar: SearchBarSnapshot {
            expanded: view.search_bar.expanded,
            text: view.search_text,
            suggestions: view
                .search_bar
                .suggestions
                .into_iter()
                .map(|row| suggestion_row(catalog, row))
                .collect(),
            quick_search_text: text(catalog, Str::QuickSearch),
        },
        filter: filter(catalog, &view.filter),
        quick: QuickSnapshot {
            title: text(catalog, Str::QuickSearch),
            help_text: text(catalog, Str::Readme),
            add_text: text(catalog, Str::Add),
            add_enabled: sheet.add_enabled,
            rows: sheet
                .rows
                .iter()
                .map(|row| QuickChoice {
                    id: row.id,
                    name: row.name.clone(),
                })
                .collect(),
            empty_tip: (sheet.loaded && sheet.rows.is_empty())
                .then(|| text(catalog, Str::QuickSearchTip)),
        },
        dialog: view
            .dialog
            .as_ref()
            .and_then(|asked| dialog(catalog, asked)),
        notice: view.notice.as_ref().map(|shown| notice(catalog, shown)),
        account: account(catalog, model.account_view()),
    }
}
