//! The records of the settings surfaces.

use super::ids::RowId;

/// Which settings page a handle serves.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum SettingsKind {
    /// The hub, the list of pages.
    Hub,
    /// The EH settings.
    Eh,
    /// The privacy settings.
    Privacy,
    /// The advanced settings.
    Advanced,
    /// The download settings.
    Download,
    /// The about page.
    About,
}

/// How a span changes the look of its text.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum TextStyle {
    /// Bold.
    Bold,
    /// Struck through.
    Strike,
}

/// A styled range of a text, in UTF-16 units.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Record)]
pub struct StyleSpan {
    /// The style.
    pub style: TextStyle,
    /// The first unit.
    pub start: u32,
    /// The unit after the last.
    pub end: u32,
}

/// A text with styled ranges.
#[derive(Clone, Debug, Default, Eq, PartialEq, uniffi::Record)]
pub struct StyledText {
    /// The text, line feeds included.
    pub text: String,
    /// The styled ranges.
    pub spans: Vec<StyleSpan>,
}

/// One entry of a list choice.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct ChoiceEntry {
    /// The value stored when the entry is chosen.
    pub value: i32,
    /// What the entry shows.
    pub label: String,
}

/// One language of the language choice.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct LanguageEntry {
    /// The language tag (`system` follows the device).
    pub tag: String,
    /// The language's name in its own language.
    pub label: String,
}

/// What a row does and the value it shows.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum RowControl {
    /// Opens a settings page.
    Page,
    /// Runs an action when tapped.
    Action,
    /// Shows its text only.
    Info,
    /// Opens an address in the browser.
    Link {
        /// The address.
        url: String,
    },
    /// An on and off switch.
    Switch {
        /// Whether it is on.
        checked: bool,
    },
    /// A choice among entries.
    Choice {
        /// The entries.
        entries: Vec<ChoiceEntry>,
        /// The stored value.
        selected: i32,
    },
    /// A slider over `min..=max` with `steps` positions between its ends.
    Slider {
        /// The least value.
        min: i32,
        /// The greatest value.
        max: i32,
        /// How many positions lie between the ends.
        steps: i32,
        /// The stored value.
        value: i32,
        /// The number the value is shown as.
        shown: i32,
        /// The number each position from `min` to `max` is shown as, for a
        /// slider that moves; empty when a position shows its own value.
        shown_positions: Vec<i32>,
    },
    /// A choice of the application's language.
    Language {
        /// The languages, the device's first.
        entries: Vec<LanguageEntry>,
        /// The tag in use.
        selected: String,
    },
}

/// One row of a settings page, with its texts in the snapshot's locale.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct SettingsRow {
    /// Which row.
    pub id: RowId,
    /// The title.
    pub title: String,
    /// The text below the title.
    pub summary: Option<StyledText>,
    /// Whether the row reacts.
    pub enabled: bool,
    /// What it does and shows.
    pub control: RowControl,
}

/// The button next to a dialog's confirm button.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct OtherButton {
    /// Its text; none shows the platform's cancel text.
    pub label: Option<String>,
    /// Whether it is an input of the page (`other_dialog`) rather than a
    /// dismissal.
    pub acts: bool,
}

/// A dialog of a settings page.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum SettingsDialog {
    /// A question or notice with a confirm button.
    Confirm {
        /// The title.
        title: Option<String>,
        /// A heading above the text.
        heading: Option<String>,
        /// The text.
        text: String,
        /// The confirm button's text.
        confirm: String,
        /// The other button.
        other: Option<OtherButton>,
    },
    /// The sign-out question with the identity cookies.
    SignOut {
        /// The warning above the cookies.
        warning: StyledText,
        /// The cookies, one per line.
        cookies: String,
        /// The sign-out button's text.
        confirm: String,
        /// The text of the button that clears the restricted host's cookie,
        /// when it is offered.
        clear_igneous: Option<String>,
    },
    /// A choice of one item.
    Choose {
        /// The title.
        title: String,
        /// The items.
        items: Vec<String>,
        /// The checked item, which may be none of them.
        selected: i32,
    },
    /// A time of day.
    Time {
        /// The title.
        title: String,
        /// The hour to start at.
        hour: i32,
        /// The minute to start at.
        minute: i32,
    },
}

/// Everything a settings page shows at one moment.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct SettingsSnapshot {
    /// The rows, top to bottom.
    pub rows: Vec<SettingsRow>,
    /// The text of the progress dialog while a step runs that the page shows as progress.
    pub busy: Option<String>,
    /// The dialog.
    pub dialog: Option<SettingsDialog>,
    /// The message to show once.
    pub notice: Option<String>,
}

/// What a filter matches.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum FilterMode {
    /// A gallery's title.
    Title,
    /// A gallery's uploader.
    Uploader,
    /// A gallery's tag.
    Tag,
    /// A gallery's tag namespace.
    TagNamespace,
    /// A comment's poster.
    Commenter,
    /// A comment's text.
    Comment,
}

/// One filter.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct FilterEntry {
    /// The store's id.
    pub id: i64,
    /// The text it matches.
    pub text: String,
    /// Whether it applies.
    pub enable: bool,
}

/// The filters of one mode.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct FilterGroup {
    /// The mode.
    pub mode: FilterMode,
    /// The header.
    pub title: String,
    /// The filters.
    pub filters: Vec<FilterEntry>,
}

/// One mode the add dialog offers.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct FilterModeEntry {
    /// The mode.
    pub mode: FilterMode,
    /// Its name.
    pub label: String,
}

/// The add dialog.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct AddFilterDialog {
    /// The title.
    pub title: String,
    /// The label of the mode field.
    pub mode_label: String,
    /// The label of the text field.
    pub text_label: String,
    /// The add button's text.
    pub confirm: String,
    /// The modes on offer.
    pub modes: Vec<FilterModeEntry>,
    /// Why the last submission was refused.
    pub error: Option<String>,
}

/// The deletion to confirm.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct DeleteFilterDialog {
    /// The question.
    pub question: String,
    /// The delete button's text.
    pub confirm: String,
}

/// The help dialog.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct HelpDialog {
    /// The title.
    pub title: String,
    /// The text.
    pub text: String,
}

/// Everything the filter page shows at one moment.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each flag is an independent part of the view"
)]
pub struct FilterSnapshot {
    /// The filters loaded, so the list shows.
    pub loaded: bool,
    /// The modes that hold a filter, in their order.
    pub groups: Vec<FilterGroup>,
    /// The list loaded empty, so it shows the tip.
    pub show_tip: bool,
    /// The add dialog.
    pub add: Option<AddFilterDialog>,
    /// The deletion to confirm.
    pub confirm: Option<DeleteFilterDialog>,
    /// The help dialog.
    pub help: Option<HelpDialog>,
    /// The message to show once.
    pub notice: Option<String>,
}

/// One library of the licenses page.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct LibraryEntry {
    /// The library's name.
    pub name: String,
    /// The version in use.
    pub version: String,
    /// The licenses it is offered under.
    pub licenses: Vec<String>,
    /// Whether tapping it opens its web page.
    pub has_website: bool,
}

/// Everything the licenses page shows.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct LicensesSnapshot {
    /// The libraries, sorted by name.
    pub libraries: Vec<LibraryEntry>,
    /// The message to show once: a link that no application takes.
    pub notice: Option<String>,
}
