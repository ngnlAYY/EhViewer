//! The records of the search surface of a gallery list.

/// Where a suggestion of the search bar comes from.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum SuggestionSource {
    /// The gallery or reader page a typed link names.
    OpenGallery,
    /// A recorded search, which has a delete button.
    History,
    /// A tag of the dictionary.
    Tag,
    /// A download label that `label:` asks for.
    Label,
}

/// One suggestion row of the expanded search bar.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct SuggestionRow {
    /// Where it comes from.
    pub source: SuggestionSource,
    /// The row's text.
    pub keyword: String,
    /// The row's second line.
    pub hint: Option<String>,
}

/// The expanded search bar's controls.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct SearchBarSnapshot {
    /// Whether the bar is expanded.
    pub expanded: bool,
    /// The field's text.
    pub text: String,
    /// The suggestions of the text, in order.
    pub suggestions: Vec<SuggestionRow>,
    /// Whether the image search button replaces the clear button, because the
    /// field is empty.
    pub image_search_offered: bool,
    /// The quick search button's description.
    pub quick_search_text: String,
}

/// The search bar of the history, the favorites or the downloads.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct BarSnapshot {
    /// Whether the bar is expanded.
    pub expanded: bool,
    /// The field's text.
    pub text: String,
    /// The suggestions of the text, in order.
    pub suggestions: Vec<SuggestionRow>,
    /// Whether the image search button replaces the clear button, because the
    /// field is empty.
    pub image_search_offered: bool,
}

/// A category chip of the search filter.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct CategoryChoice {
    /// The category's bit, which `toggle_category` takes.
    pub category: i32,
    /// The category's name.
    pub label: String,
    /// Whether searches include it.
    pub selected: bool,
}

/// A switch of the advanced search.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum AdvancedOption {
    /// Include the galleries the site expunged.
    ShowExpunged,
    /// Only the galleries that have a torrent.
    OnlyWithTorrents,
    /// Do not apply the language filter.
    DisableLanguageFilter,
    /// Do not apply the uploader filter.
    DisableUploaderFilter,
    /// Do not apply the tag filter.
    DisableTagFilter,
}

/// A switch chip of the search filter.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct AdvancedChoice {
    /// The switch.
    pub option: AdvancedOption,
    /// The chip's text.
    pub label: String,
    /// Whether the switch is on.
    pub selected: bool,
}

/// A chip that opens a menu of choices.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct MenuChoice {
    /// The chip's label.
    pub label: String,
    /// The choices.
    pub items: Vec<String>,
    /// The index of the current choice.
    pub selected: u32,
}

/// The search filter under the expanded search bar.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct SearchFilterSnapshot {
    /// The categories, the selected ones first.
    pub categories: Vec<CategoryChoice>,
    /// The language menu; `set_language` takes the index less one.
    pub languages: MenuChoice,
    /// The minimum rating menu; `set_rating` takes the index.
    pub ratings: MenuChoice,
    /// The page range chip's text.
    pub pages_text: String,
    /// Whether the page range limits the search.
    pub pages_selected: bool,
    /// The switches.
    pub advanced: Vec<AdvancedChoice>,
}

/// One quick search of the side sheet.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct QuickChoice {
    /// The store's id, which keys the row.
    pub id: i64,
    /// The name.
    pub name: String,
}

/// The quick search side sheet.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct QuickSnapshot {
    /// The sheet's title.
    pub title: String,
    /// The help button's description.
    pub help_text: String,
    /// The add button's description.
    pub add_text: String,
    /// Whether the add button works.
    pub add_enabled: bool,
    /// The saved quick searches, in order.
    pub rows: Vec<QuickChoice>,
    /// The tip an empty sheet shows once the searches loaded.
    pub empty_tip: Option<String>,
}

/// A dialog the search asks.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum SearchDialog {
    /// The page range of the filter, edited with `edit_page_range` and
    /// answered with `submit_page_range`.
    PageRange {
        /// The dialog's title.
        title: String,
        /// The minimum page count, 0 for none.
        from: i32,
        /// The maximum page count, 0 for none.
        to: i32,
        /// The text between the fields.
        between: String,
        /// The text after the fields.
        suffix: String,
        /// Why the range cannot be used.
        error: Option<String>,
    },
    /// What a quick search keeps.
    QuickHelp {
        /// The dialog's title.
        title: String,
        /// The explanation.
        message: String,
    },
    /// The name of a new quick search, answered with `submit_quick_name`.
    QuickName {
        /// The dialog's title.
        title: String,
        /// The field's hint.
        hint: String,
        /// The name the field starts with.
        initial: String,
        /// The text of the save-progress box.
        save_progress_text: String,
        /// Whether the box starts checked.
        save_progress: bool,
        /// Why the last name was refused.
        error: Option<String>,
    },
    /// Whether to delete a quick search, answered with `answer_quick_delete`.
    DeleteQuick {
        /// The question.
        message: String,
        /// The delete button's text.
        confirm: String,
    },
    /// Whether to delete a recorded search, answered with
    /// `EntrySearch::answer_delete`.
    DeleteSearch {
        /// The question.
        message: String,
        /// The delete button's text.
        confirm: String,
    },
}

/// What the image limits dialog shows of the limits.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum LimitsBody {
    /// The limits load.
    Loading {
        /// The text under the spinner.
        text: String,
    },
    /// The load failed.
    Failed {
        /// The reason.
        message: String,
    },
    /// The limits loaded.
    Loaded {
        /// The progress of the meter, from zero to one; `None` without a
        /// meter.
        meter: Option<f32>,
        /// The summary's kind.
        summary: LimitsSummary,
        /// The funds heading.
        funds_text: String,
        /// Whether the limits load again behind what is shown.
        refreshing: bool,
        /// The gallery points.
        gp: i32,
        /// The credits.
        credit: i32,
        /// The reset button, when a reset costs anything.
        reset: Option<ResetButton>,
    },
}

/// What the dialog says about the limits.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum LimitsSummary {
    /// The images are restricted.
    Restricted {
        /// The text.
        text: String,
    },
    /// No restrictions.
    Normal {
        /// The text.
        text: String,
    },
    /// The images viewed of the maximum.
    Count {
        /// The text before the numbers.
        text: String,
        /// The images viewed.
        current: i32,
        /// The maximum.
        maximum: i32,
    },
}

/// The button that pays for a reset of the limits.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct ResetButton {
    /// The button's text, with the cost.
    pub text: String,
    /// The icon's description.
    pub description: String,
}

/// A dialog of the account button.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum AccountDialog {
    /// The image limits.
    Limits {
        /// The dialog's title.
        title: String,
        /// What it shows.
        body: LimitsBody,
    },
    /// The question whether to sign in, which a guest answers with one
    /// button.
    SignIn {
        /// The explanation.
        message: String,
        /// The button's text.
        confirm: String,
    },
}

/// The account button of the bar.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct AccountSnapshot {
    /// Whether the account is signed in.
    pub signed_in: bool,
    /// The avatar's address, when the account has one.
    pub avatar: Option<String>,
    /// The dialog being shown.
    pub dialog: Option<AccountDialog>,
    /// The message being shown.
    pub notice: Option<String>,
}

/// What the search of a gallery list shows.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ListSearchSnapshot {
    /// The bar.
    pub bar: SearchBarSnapshot,
    /// The filter.
    pub filter: SearchFilterSnapshot,
    /// The quick search sheet.
    pub quick: QuickSnapshot,
    /// The dialog being asked.
    pub dialog: Option<SearchDialog>,
    /// The message being shown.
    pub notice: Option<String>,
    /// The account button.
    pub account: AccountSnapshot,
}

/// The image search screen.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct ImageSearchSnapshot {
    /// The heading of the card.
    pub heading: String,
    /// The picked image's address.
    pub image: Option<String>,
    /// The select button's text.
    pub select_text: String,
    /// Whether a search reads the image.
    pub searching: bool,
    /// The message being shown.
    pub notice: Option<String>,
}
