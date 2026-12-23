//! The rows of the settings pages as view data.

use ehviewer_screen_rules::eh_settings::FavSlotSummary;

use crate::env::Build;

/// What a row is called; the renderer maps it to the row's title and, when
/// the summary is fixed, to its summary text.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Id {
    /// The EH settings page.
    Eh,
    /// The download settings page.
    Download,
    /// The privacy settings page.
    Privacy,
    /// The advanced settings page.
    Advanced,
    /// The about page.
    About,
    /// The account's name; opens the sign-out dialog.
    Account,
    /// The gallery site.
    GallerySite,
    /// The site's own configuration page.
    UserConfig,
    /// The tag subscriptions of the account.
    MyTags,
    /// The default favorites slot.
    DefaultFavoriteSlot,
    /// The dark theme mode.
    DarkTheme,
    /// The black dark theme.
    BlackDarkTheme,
    /// Harmonizing the category colors.
    HarmonizeCategoryColor,
    /// The page the application opens on.
    LaunchPage,
    /// Detailed rows or thumbnails in lists.
    ListMode,
    /// The thumbnail size of detailed rows.
    ListThumbSize,
    /// The column width of detailed rows.
    DetailSize,
    /// The columns of the thumbnail grids.
    ThumbColumns,
    /// Showing a gallery's page count.
    ShowGalleryPages,
    /// Showing how far a gallery was read.
    ShowReadingProgress,
    /// Showing the votes of the account on tags.
    ShowVoteStatus,
    /// Showing comments on the detail page.
    ShowComments,
    /// The score below which comments are hidden.
    CommentThreshold,
    /// Showing translated tags.
    ShowTagTranslations,
    /// Where the tag translations come from.
    TagTranslationsSource,
    /// The filters of the lists.
    Filter,
    /// Warning before using a metered network.
    MeteredNetworkWarning,
    /// Showing the Japanese title.
    ShowJpnTitle,
    /// The daily event check.
    RequestNews,
    /// The time of the daily event check.
    RequestNewsTime,
    /// Hiding the site's events.
    HideHvEvents,
    /// Requiring authentication to open the application.
    Security,
    /// The minutes before the lock closes.
    SecurityDelay,
    /// Hiding the application from screenshots and the recents.
    EnabledSecurity,
    /// Clearing the recorded searches.
    ClearSearchHistory,
    /// Saving the body of a page that failed to parse.
    SaveParseErrorBody,
    /// Saving crash reports.
    SaveCrashLog,
    /// Writing the logs to a document.
    DumpLog,
    /// The size of the read cache.
    ReadCacheSize,
    /// The application's language.
    AppLanguage,
    /// The longest image side kept as a hardware bitmap.
    HardwareBitmapThreshold,
    /// Loading thumbnails ahead of the list.
    PreloadThumbAggressively,
    /// Animating list items.
    AnimateItems,
    /// Requesting the desktop site.
    DesktopSite,
    /// Exporting the database.
    ExportData,
    /// Importing a database.
    ImportData,
    /// Backing up the cloud favorites.
    BackupFavorites,
    /// The system page of the links the application opens.
    OpenByDefault,
    /// The download location.
    DownloadLocation,
    /// Scanning downloaded images into the media store.
    MediaScan,
    /// The images downloaded at once.
    MultiThreadDownload,
    /// The delay between downloaded pages.
    DownloadDelay,
    /// The speed below which a download times out.
    TimeoutSpeed,
    /// The pages loaded ahead.
    PreloadImage,
    /// Downloading original images.
    DownloadOriginImage,
    /// Saving downloads as comic archives.
    SaveAsCbz,
    /// Writing the archive metadata.
    ArchiveMetadata,
    /// The declaration of the application.
    Declaration,
    /// The authors.
    Author,
    /// The page of the latest release.
    LatestRelease,
    /// The source repository.
    Source,
    /// The licenses.
    License,
    /// The version and its commit.
    Version,
    /// Backing the database up before an update.
    BackupBeforeUpdate,
    /// Updating from the CI channel.
    CiUpdateChannel,
    /// How often the application checks for updates.
    AutoUpdates,
    /// Checking for updates now.
    CheckForUpdates,
}

/// How a row's value is written as a label.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Label {
    /// The text of this key.
    Key(&'static str),
    /// A number.
    Number(i32),
    /// A number of megabytes.
    Megabytes(i32),
}

/// One entry of a list choice.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Choice {
    /// The value stored when the entry is chosen.
    pub value: i32,
    /// What the entry shows.
    pub label: Label,
}

/// What a row does and the value it shows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Kind {
    /// Opens the settings page the row names.
    Page,
    /// Runs an action when tapped.
    Action,
    /// Shows its summary only.
    Info,
    /// Opens an address in the browser; `None` is the address the row's text
    /// gives in the current language.
    Link(Option<String>),
    /// An on and off switch.
    Switch {
        /// Whether it is on.
        checked: bool,
    },
    /// A choice among entries.
    Choice {
        /// The entries.
        choices: Vec<Choice>,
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
        /// The number each position from `min` to `max` is shown as while the
        /// slider moves; empty when a position shows its own value.
        shown_positions: Vec<i32>,
    },
    /// A choice of the application's language.
    Language {
        /// The language tags, the system's language (`system`) first.
        languages: Vec<String>,
        /// The tag in use.
        selected: String,
    },
}

/// What a row says below its title.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Summary {
    /// Nothing.
    None,
    /// The row's fixed text.
    Fixed,
    /// This text.
    Text(String),
    /// The row's text for a switch that is on or off.
    State(bool),
    /// The row's text with this number in it.
    Number(i32),
    /// The row's text for no waiting.
    Immediately,
    /// The default favorites slot.
    FavoriteSlot(FavSlotSummary),
    /// The version, its commit and the time of the commit.
    Build(Build),
}

/// One row of a settings page.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Row {
    /// Which row.
    pub id: Id,
    /// What it says below its title.
    pub summary: Summary,
    /// Whether the row reacts.
    pub enabled: bool,
    /// What it does and shows.
    pub kind: Kind,
}

impl Row {
    /// An enabled row of `kind` without a summary.
    #[must_use]
    pub const fn new(id: Id, kind: Kind) -> Self {
        Self {
            id,
            summary: Summary::None,
            enabled: true,
            kind,
        }
    }

    /// The row with a summary.
    #[must_use]
    pub fn with(mut self, summary: Summary) -> Self {
        self.summary = summary;
        self
    }

    /// The row, enabled or not.
    #[must_use]
    pub const fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}
