//! The shell's inputs, actions, effects and view.

use super::clipboard::ClipboardSnapshot;
use super::intent::Intent;
use super::snackbar::{Snackbar, SnackbarResult};
use super::startup::Dialog;
use ehviewer_domain::destination::{Destination, DrawerItem, Screen};
use ehviewer_domain::system_bars::{BarsAction, BarsEffect, SystemBars};

/// What the shell cannot start with.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// The launch-page setting names no drawer item.
    LaunchPageOutOfRange(i32),
}

/// The platform's API level facts.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Platform {
    /// API 30 or newer: system-bar insets need no layout-stable fix.
    pub at_least_r: bool,
    /// API 29 or newer: the metered-network snackbar opens the connectivity
    /// panel.
    pub at_least_q: bool,
    /// API 31 or newer: the app-link verification is checked.
    pub at_least_s: bool,
}

/// The settings and device facts the shell reads.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "one input per setting or device fact"
)]
pub struct Config {
    /// The sign-in setting: sign-in starts the application.
    pub need_sign_in: bool,
    /// The launch-page setting: an index into [`DrawerItem::ALL`].
    pub launch_page: i32,
    /// The device has an active network.
    pub has_network: bool,
    /// A benchmark build: the startup checks are skipped.
    pub benchmark: bool,
    /// The device can authenticate: the app lock covers the shell.
    pub authentication_supported: bool,
    /// The app-link tip was dismissed for good.
    pub app_link_verify_tip_shown: bool,
    /// The metered-network warning setting.
    pub metered_warning: bool,
    /// The platform's API level facts.
    pub platform: Platform,
}

/// A window change to make when the activity is created.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Setup {
    /// Draw behind the system bars.
    EnableEdgeToEdge,
    /// Clear the layout-stable system UI flag of the decor view.
    ClearLayoutStableFlag,
}

/// What happened to the shell, or to an effect the caller ran.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// The application finished initialising: the splash ends and the
    /// content composes. Report `Resumed` after it when the activity is
    /// resumed.
    Initialized,
    /// The activity received an intent.
    NewIntent(Intent),
    /// The navigation host's current destination changed.
    DestinationChanged(Screen),
    /// A drawer item was clicked.
    ItemClicked(DrawerItem),
    /// The navigation drawer settled open or closed.
    NavDrawerSettled {
        /// The drawer is open.
        open: bool,
    },
    /// The side sheet settled open or closed.
    SideSheetSettled {
        /// The sheet is open.
        open: bool,
    },
    /// A screen registered for the drawer under a key.
    DrawerHandleAdded(i64),
    /// A screen's registration ended; the first registration with the key
    /// goes.
    DrawerHandleRemoved(i64),
    /// A screen provided side sheet content under an id; it becomes the
    /// content shown.
    SideSheetContentAdded(u64),
    /// A screen's side sheet content ended.
    SideSheetContentRemoved(u64),
    /// Back was pressed.
    BackPressed {
        /// The current screen has an enabled Back handler.
        screen_handles_back: bool,
        /// The navigation stack holds more than one entry.
        can_pop: bool,
    },
    /// The snackbar host measured its height.
    SnackbarHostMeasured {
        /// The height in dp.
        height_dp: f32,
    },
    /// The showing snackbar ended. A snackbar the shell dismissed does not
    /// report.
    SnackbarFinished(SnackbarResult),
    /// A screen shows a tip.
    Tip {
        /// The text.
        message: String,
        /// A toast shows it instead of a snackbar.
        use_toast: bool,
    },
    /// The secure-screen setting has a value.
    SecureScreenSetting(bool),
    /// The metered-network warning setting changed.
    MeteredWarningChanged(bool),
    /// The active network's metered state was read.
    MeteredNetworkRead(bool),
    /// The activity resumed.
    Resumed,
    /// The activity paused.
    Paused,
    /// The clipboard was read after the delay.
    ClipboardRead {
        /// The clipboard's contents.
        snapshot: ClipboardSnapshot,
        /// The stored hash of the last checked text.
        stored_hash: i32,
    },
    /// The download location was checked.
    DownloadLocationChecked {
        /// It is an existing directory.
        valid: bool,
    },
    /// The app-link verification was read; `None` when the platform reports
    /// no state, `Some(true)` when a host is unverified.
    AppLinksRead(Option<bool>),
    /// The app-link dialog's box changed.
    AppLinkBoxChecked(bool),
    /// The confirm button of the dialog on screen was pressed.
    DialogConfirmed,
    /// The cancel button of the dialog on screen was pressed.
    DialogCancelPressed,
    /// The dialog on screen was dismissed.
    DialogDismissed,
    /// The app-link settings were opened, or could not be.
    AppLinkSettingsOpened {
        /// The settings opened.
        succeeded: bool,
    },
    /// The update check ended: `Ok` tells whether a newer release exists, an
    /// `Err` carries the failure text.
    UpdateChecked(Result<bool, String>),
    /// The update offer ended.
    NewVersionOffered(Result<(), String>),
    /// The URL text dialog was confirmed with this text.
    UrlTextConfirmed(String),
    /// The shared image's hash was computed.
    ImageHashed(String),
    /// The shared image could not be read; the intents behind it go on.
    ImageHashFailed,
    /// A screen changes the system bars.
    SystemBars(BarsAction),
}

/// An effect the caller runs, in order.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect<L> {
    /// Navigate to a destination; `single_top` reuses an entry already on
    /// top.
    Navigate {
        /// The destination.
        destination: Destination<L>,
        /// Reuse the top entry.
        single_top: bool,
    },
    /// Animate the navigation drawer shut.
    CloseNavDrawer,
    /// Animate the side sheet shut.
    CloseSideSheet,
    /// Pop the navigation stack.
    PopBackStack,
    /// Let the system handle Back.
    LetSystemHandleBack,
    /// Show a text dialog titled as an unparsable URL, filled with `initial`;
    /// report `UrlTextConfirmed` or `DialogDismissed`.
    PromptUrlText {
        /// The text to edit.
        initial: String,
    },
    /// Copy a text to the clipboard.
    CopyToClipboard(String),
    /// Compute the SHA-1 of the image stream's file; report `ImageHashed`.
    HashImage {
        /// The stream's URI text.
        stream: String,
    },
    /// Clear the download service.
    ClearDownloadService,
    /// Report each value of the secure-screen setting as
    /// `SecureScreenSetting`.
    ObserveSecureScreen,
    /// Mark the window secure or not.
    SetSecureScreen(bool),
    /// Check that the download location is an existing directory; report
    /// `DownloadLocationChecked`.
    CheckDownloadLocation,
    /// Show the invalid-download-location warning, which has a confirm button
    /// only.
    ShowDownloadLocationDialog,
    /// Read the app-link verification state; report `AppLinksRead`.
    ReadAppLinks,
    /// Show the unverified-app-links prompt with a "don't show again" box;
    /// report `AppLinkBoxChecked`, `DialogConfirmed`, `DialogCancelPressed` or
    /// `DialogDismissed`.
    ShowAppLinkDialog,
    /// Store that the app-link tip is not shown again.
    StoreAppLinkVerifyTip,
    /// Open the system's open-by-default settings for the package; report
    /// `AppLinkSettingsOpened`.
    OpenAppLinkSettings,
    /// Open the package's application details settings.
    OpenApplicationDetails,
    /// Check for an update off the main thread; report `UpdateChecked`.
    CheckForUpdate,
    /// Show the new-version offer; report `DialogConfirmed` or
    /// `DialogDismissed`.
    OfferNewVersion,
    /// Install the offered release: back the database up when the setting
    /// says so, download the package and hand it to the installer; report
    /// `NewVersionOffered`.
    InstallNewVersion,
    /// Show a snackbar; report `SnackbarFinished`.
    ShowSnackbar(Snackbar),
    /// Dismiss the showing snackbar without reporting.
    DismissSnackbar,
    /// Show a toast.
    ShowToast(String),
    /// Report `ClipboardRead` after the delay.
    ScheduleClipboardRead {
        /// The delay in milliseconds.
        delay_ms: u32,
    },
    /// Cancel the pending clipboard read.
    CancelClipboardRead,
    /// Store the checked clipboard text's hash.
    StoreClipboardHash(i32),
    /// Read whether the active network is metered; report `MeteredNetworkRead`.
    QueryMeteredNetwork,
    /// Open the system's internet connectivity panel.
    OpenInternetPanel,
    /// Change the system bars.
    SystemBars(BarsEffect),
}

/// One row of the drawer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DrawerEntry {
    /// The item.
    pub item: DrawerItem,
    /// The item's screen is current.
    pub selected: bool,
}

/// What the shell renders.
#[derive(Clone, Debug, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "one flag per rendered switch"
)]
pub struct View {
    /// The splash screen still covers the activity.
    pub splash_visible: bool,
    /// The drawer's rows, in order.
    pub drawer_items: [DrawerEntry; 8],
    /// A screen registered for the drawer.
    pub drawer_enabled: bool,
    /// The navigation drawer reacts to swipes.
    pub nav_gestures_enabled: bool,
    /// The side sheet reacts to swipes.
    pub side_sheet_gestures_enabled: bool,
    /// The app lock overlays the shell.
    pub lock_overlay: bool,
    /// The dialog on screen.
    pub dialog: Option<Dialog>,
    /// The snackbar showing.
    pub snackbar: Option<Snackbar>,
    /// The bottom padding floating buttons keep to clear the snackbar host,
    /// in dp.
    pub snackbar_padding_dp: f32,
    /// The system bars.
    pub system_bars: SystemBars,
}
