//! The application shell's state: the activity around the screens.
//!
//! The shell owns what surrounds the navigation host: the start destination,
//! the intents the activity receives, the navigation drawer and the side
//! sheet, the snackbar host, the clipboard check and the startup checks. It
//! reads no platform API: the caller passes intents, clipboard contents,
//! settings and window facts as data and runs the effects the shell returns.
//!
//! **Start.** A fresh launch opens sign-in while the sign-in setting is on,
//! otherwise the drawer item the launch-page setting indexes when the device
//! has a network, otherwise the downloads. A restored launch keeps the
//! restored destination and does not replay its intent.
//!
//! **Intents.** Intents queue, four at most, the oldest dropped first, and are
//! handled one at a time once the content is composed. A view intent opens a
//! `file` or `content` URI in the reader and any other URI as a site URL; a URL
//! the site grammars reject opens a text dialog that copies the edited text to
//! the clipboard, and dismissing that dialog stops intent handling. A text
//! share opens its URL, or searches it as a keyword; an image share searches
//! by the image's hash. The download notification opens the downloads, clearing
//! the download service first when it says so. Intents with any other action
//! are ignored. URLs open a gallery list first, then a gallery detail, then a
//! reader page.
//!
//! **Drawer.** The drawer lists eight items in a fixed order; the one whose
//! screen is current is selected. Its gestures work while a screen has
//! registered for the drawer and the side sheet is closed, and while the
//! drawer is open. Back closes the drawer, then the side sheet, then goes to
//! the screen, then pops the stack. The content blurs by the drawer's open
//! fraction, 0 to 10 dp.
//!
//! **Clipboard.** Each time the activity resumes, 300 ms later the clipboard
//! text is read. A text whose hash differs from the stored one and that names
//! a gallery (a reader page wins over a detail) offers a snackbar with an
//! action that opens it. The text's hash is stored once the snackbar ends, or
//! at once when nothing is offered; pausing before that stores nothing.

pub mod back;
pub mod clipboard;
pub mod destination;
pub mod drawer;
pub mod intent;
pub mod snackbar;
pub mod system_bars;
pub mod window;

mod model;
mod startup;

use std::collections::VecDeque;

pub use model::{Action, Config, DrawerEntry, Effect, Error, Platform, Setup, View};
pub use startup::Dialog;

use back::{BackTarget, back_target};
use clipboard::{ClipboardSnapshot, ClipboardTarget, clipboard_target, clipboard_text, text_hash};
use destination::{Destination, DrawerItem, Links, Screen};
use intent::{Intent, Wait};
use snackbar::{Message, Owner, Queue, Snackbar, SnackbarResult};
use startup::Phase;
use system_bars::SystemBars;

/// How long after a resume the clipboard is read, in milliseconds.
pub const CLIPBOARD_READ_DELAY_MS: u32 = 300;
/// How many intents wait for the collector.
const INTENT_QUEUE_CAPACITY: usize = 4;

/// Where the clipboard check is.
#[derive(Clone, Debug, Eq, PartialEq)]
enum Clipboard {
    /// No check runs.
    Idle,
    /// The delay or the read is pending.
    Waiting,
    /// The offer snackbar is queued or showing.
    Offering { target: ClipboardTarget, hash: i32 },
}

/// Where the application starts.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Start {
    SignIn,
    Item(DrawerItem),
}

/// The shell's state.
#[derive(Clone, Debug)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent facts of the activity's life"
)]
pub struct State {
    config: Config,
    start: Start,
    current: Screen,
    composed: bool,
    collecting: bool,
    intents: VecDeque<Intent>,
    intent_wait: Option<Wait>,
    dialog: Option<Dialog>,
    startup: Phase,
    snackbars: Queue,
    clipboard: Clipboard,
    metered_job: bool,
    metered_warning: bool,
    nav_drawer_open: bool,
    side_sheet_open: bool,
    drawer_handles: Vec<i64>,
    side_sheet_contents: Vec<u64>,
    snackbar_padding_dp: f32,
    bars: SystemBars,
}

impl State {
    /// The shell of a new activity. `restored` is the destination a restored
    /// navigation stack ends in, `None` on a fresh launch; `launch` is the
    /// intent that started the activity.
    ///
    /// # Errors
    ///
    /// [`Error::LaunchPageOutOfRange`] when the application would start on
    /// the launch page and the setting names no drawer item.
    pub fn create(
        config: Config,
        restored: Option<Screen>,
        launch: Intent,
    ) -> Result<(Self, Vec<Setup>), Error> {
        let start = Self::start_for(&config)?;
        let mut intents = VecDeque::new();
        if restored.is_none() && launch != Intent::Main {
            intents.push_back(launch);
        }
        let mut setup = vec![Setup::EnableEdgeToEdge];
        if !config.platform.at_least_r {
            setup.push(Setup::ClearLayoutStableFlag);
        }
        let state = Self {
            config,
            start,
            current: restored.unwrap_or(match start {
                Start::SignIn => Screen::SignIn,
                Start::Item(item) => item.screen(),
            }),
            composed: false,
            collecting: false,
            intents,
            intent_wait: None,
            dialog: None,
            startup: Phase::Idle,
            snackbars: Queue::default(),
            clipboard: Clipboard::Idle,
            metered_job: false,
            metered_warning: config.metered_warning,
            nav_drawer_open: false,
            side_sheet_open: false,
            drawer_handles: Vec::new(),
            side_sheet_contents: Vec::new(),
            snackbar_padding_dp: 0.0,
            bars: SystemBars::default(),
        };
        Ok((state, setup))
    }

    fn start_for(config: &Config) -> Result<Start, Error> {
        Ok(if config.need_sign_in {
            Start::SignIn
        } else if config.has_network {
            Start::Item(
                DrawerItem::from_launch_page(config.launch_page)
                    .ok_or(Error::LaunchPageOutOfRange(config.launch_page))?,
            )
        } else {
            Start::Item(DrawerItem::Downloads)
        })
    }

    /// Records that the application is signed in (or browses as a guest): the
    /// sign-in no longer gates the start, and the start destination is the
    /// one a launch without the gate has.
    ///
    /// # Errors
    ///
    /// [`Error::LaunchPageOutOfRange`] when the launch-page setting names no
    /// drawer item; the state is unchanged.
    pub fn signed_in(&mut self) -> Result<(), Error> {
        let config = Config {
            need_sign_in: false,
            ..self.config
        };
        self.start = Self::start_for(&config)?;
        self.config = config;
        Ok(())
    }

    /// Whether the navigation drawer is open.
    #[must_use]
    pub const fn nav_drawer_open(&self) -> bool {
        self.nav_drawer_open
    }

    /// The destination the navigation host starts at.
    #[must_use]
    pub const fn start_destination<L>(&self) -> Destination<L> {
        match self.start {
            Start::SignIn => Destination::SignIn,
            Start::Item(item) => item.destination(),
        }
    }

    /// The current destination.
    #[must_use]
    pub const fn current(&self) -> Screen {
        self.current
    }

    /// Whether a screen registered for the drawer.
    #[must_use]
    pub fn drawer_enabled(&self) -> bool {
        !self.drawer_handles.is_empty()
    }

    /// The surface that takes a Back press.
    #[must_use]
    pub const fn back_target(&self, screen_handles_back: bool, can_pop: bool) -> BackTarget {
        back_target(
            self.nav_drawer_open,
            self.side_sheet_open,
            screen_handles_back,
            can_pop,
        )
    }

    /// What the shell renders.
    #[must_use]
    pub fn view(&self) -> View {
        let selected = DrawerItem::selected(self.current);
        let drawer_enabled = self.drawer_enabled();
        View {
            splash_visible: !self.composed,
            drawer_items: DrawerItem::ALL.map(|item| DrawerEntry {
                item,
                selected: selected == Some(item),
            }),
            drawer_enabled,
            nav_gestures_enabled: drawer::nav_gestures_enabled(
                drawer_enabled,
                !self.side_sheet_open,
                self.nav_drawer_open,
            ),
            side_sheet_gestures_enabled: drawer::side_sheet_gestures_enabled(
                !self.side_sheet_contents.is_empty(),
                drawer_enabled,
            ),
            lock_overlay: self.composed && self.config.authentication_supported,
            dialog: self.dialog,
            snackbar: self.snackbars.showing().cloned(),
            snackbar_padding_dp: self.snackbar_padding_dp,
            system_bars: self.bars,
        }
    }

    /// Applies one action and returns the effects to run, in order.
    pub fn update<K: Links>(&mut self, links: &K, action: Action) -> Vec<Effect<K::List>> {
        let mut effects = Vec::new();
        match action {
            Action::Initialized => self.initialized(links, &mut effects),
            Action::NewIntent(intent) => {
                if self.intents.len() == INTENT_QUEUE_CAPACITY {
                    self.intents.pop_front();
                }
                self.intents.push_back(intent);
                self.drain_intents(links, &mut effects);
            }
            Action::DestinationChanged(screen) => self.current = screen,
            Action::ItemClicked(item) => {
                effects.push(Effect::Navigate {
                    destination: item.destination(),
                    single_top: false,
                });
                effects.push(Effect::CloseNavDrawer);
            }
            Action::NavDrawerSettled { open } => self.nav_drawer_open = open,
            Action::SideSheetSettled { open } => self.side_sheet_open = open,
            Action::DrawerHandleAdded(key) => self.drawer_handles.push(key),
            Action::DrawerHandleRemoved(key) => {
                if let Some(index) = self.drawer_handles.iter().position(|&held| held == key) {
                    self.drawer_handles.remove(index);
                }
            }
            Action::SideSheetContentAdded(id) => self.side_sheet_contents.insert(0, id),
            Action::SideSheetContentRemoved(id) => {
                if let Some(index) = self.side_sheet_contents.iter().position(|&held| held == id) {
                    self.side_sheet_contents.remove(index);
                }
            }
            Action::BackPressed {
                screen_handles_back,
                can_pop,
            } => match self.back_target(screen_handles_back, can_pop) {
                BackTarget::NavDrawer => effects.push(Effect::CloseNavDrawer),
                BackTarget::SideSheet => effects.push(Effect::CloseSideSheet),
                BackTarget::Screen => {}
                BackTarget::BackStack => effects.push(Effect::PopBackStack),
                BackTarget::System => effects.push(Effect::LetSystemHandleBack),
            },
            Action::SnackbarHostMeasured { height_dp } => self.snackbar_padding_dp = height_dp,
            Action::SnackbarFinished(result) => self.snackbar_finished(result, &mut effects),
            Action::Tip { message, use_toast } => self.tip(message, use_toast, &mut effects),
            Action::SecureScreenSetting(secure) => effects.push(Effect::SetSecureScreen(secure)),
            Action::MeteredWarningChanged(enabled) => {
                self.metered_warning_changed(enabled, &mut effects);
            }
            Action::MeteredNetworkRead(metered) => self.metered_network_read(metered, &mut effects),
            Action::Resumed => self.resumed(&mut effects),
            Action::Paused => self.paused(&mut effects),
            Action::ClipboardRead {
                snapshot,
                stored_hash,
            } => self.clipboard_read(links, &snapshot, stored_hash, &mut effects),
            Action::DownloadLocationChecked { valid } => {
                self.download_location_checked(valid, &mut effects);
            }
            Action::AppLinksRead(unverified) => self.app_links_read(unverified, &mut effects),
            Action::AppLinkBoxChecked(value) => {
                if let Some(Dialog::AppLink { checked }) = &mut self.dialog {
                    *checked = value;
                }
            }
            Action::DialogConfirmed => self.dialog_confirmed(&mut effects),
            Action::DialogCancelPressed => self.dialog_cancel_pressed(&mut effects),
            Action::DialogDismissed => {
                if let Some(dialog) = self.dialog.take() {
                    self.dialog_ended(dialog, &mut effects);
                }
            }
            Action::AppLinkSettingsOpened { succeeded } => {
                self.app_link_settings_opened(succeeded, &mut effects);
            }
            Action::UpdateChecked(result) => self.update_checked(result, &mut effects),
            Action::NewVersionOffered(result) => self.new_version_offered(result, &mut effects),
            Action::UrlTextConfirmed(text) => {
                if self.intent_wait == Some(Wait::UrlText) && self.dialog == Some(Dialog::UrlText) {
                    self.dialog = None;
                    self.intent_wait = None;
                    effects.push(Effect::CopyToClipboard(text));
                    self.drain_intents(links, &mut effects);
                }
            }
            Action::ImageHashed(hash) => self.image_hashed(links, Some(&hash), &mut effects),
            Action::ImageHashFailed => self.image_hashed(links, None, &mut effects),
            Action::SystemBars(bars) => {
                effects.extend(self.bars.apply(bars).into_iter().map(Effect::SystemBars));
            }
        }
        effects
    }

    /// The shared image's hash arrived, or the image could not be read; the
    /// queued intents go on.
    fn image_hashed<K: Links>(
        &mut self,
        links: &K,
        hash: Option<&str>,
        effects: &mut Vec<Effect<K::List>>,
    ) {
        if self.intent_wait != Some(Wait::ImageHash) {
            return;
        }
        self.intent_wait = None;
        if let Some(hash) = hash {
            effects.push(Effect::Navigate {
                destination: Destination::GalleryList(links.image_search_list(hash)),
                single_top: false,
            });
        }
        self.drain_intents(links, effects);
    }

    fn initialized<K: Links>(&mut self, links: &K, effects: &mut Vec<Effect<K::List>>) {
        if self.composed {
            return;
        }
        self.composed = true;
        self.collecting = true;
        self.begin_startup(effects);
        effects.push(Effect::ObserveSecureScreen);
        self.drain_intents(links, effects);
        if self.metered_warning {
            self.metered_job = true;
            effects.push(Effect::QueryMeteredNetwork);
        }
    }

    fn metered_warning_changed<L>(&mut self, enabled: bool, effects: &mut Vec<Effect<L>>) {
        if enabled == self.metered_warning {
            return;
        }
        self.metered_warning = enabled;
        if !self.composed {
            return;
        }
        if enabled {
            self.metered_job = true;
            effects.push(Effect::QueryMeteredNetwork);
        } else {
            self.metered_job = false;
            self.remove_snackbars(Owner::Metered, effects);
        }
    }

    fn metered_network_read<L>(&mut self, metered: bool, effects: &mut Vec<Effect<L>>) {
        if !self.metered_job {
            return;
        }
        if metered {
            let snackbar = if self.config.platform.at_least_q {
                Snackbar::with_action(Message::MeteredNetwork)
            } else {
                Snackbar::plain(Message::MeteredNetwork)
            };
            self.push_snackbar(Owner::Metered, snackbar, effects);
        } else {
            self.metered_job = false;
        }
    }

    fn tip<L>(&mut self, message: String, use_toast: bool, effects: &mut Vec<Effect<L>>) {
        if use_toast {
            effects.push(Effect::ShowToast(message));
        } else if self.composed {
            self.remove_snackbars(Owner::Tip, effects);
            self.push_snackbar(Owner::Tip, Snackbar::plain(Message::Tip(message)), effects);
        }
    }

    fn push_snackbar<L>(&mut self, owner: Owner, snackbar: Snackbar, effects: &mut Vec<Effect<L>>) {
        if let Some(shown) = self.snackbars.push(owner, snackbar) {
            effects.push(Effect::ShowSnackbar(shown));
        }
    }

    fn remove_snackbars<L>(&mut self, owner: Owner, effects: &mut Vec<Effect<L>>) {
        let removal = self.snackbars.remove(owner);
        if removal.showing_removed {
            effects.push(Effect::DismissSnackbar);
        }
        if let Some(next) = removal.next {
            effects.push(Effect::ShowSnackbar(next));
        }
    }

    fn snackbar_finished<L>(&mut self, result: SnackbarResult, effects: &mut Vec<Effect<L>>) {
        let Some((owner, next)) = self.snackbars.finish() else {
            return;
        };
        let performed = result == SnackbarResult::ActionPerformed;
        match owner {
            Owner::Startup | Owner::Tip => {}
            Owner::Metered => {
                self.metered_job = false;
                if performed {
                    effects.push(Effect::OpenInternetPanel);
                }
            }
            Owner::Clipboard => {
                if let Clipboard::Offering { target, hash } =
                    std::mem::replace(&mut self.clipboard, Clipboard::Idle)
                {
                    if performed {
                        effects.push(Effect::Navigate {
                            destination: target.into_destination(),
                            single_top: false,
                        });
                    }
                    effects.push(Effect::StoreClipboardHash(hash));
                }
            }
        }
        if let Some(next) = next {
            effects.push(Effect::ShowSnackbar(next));
        }
    }

    fn resumed<L>(&mut self, effects: &mut Vec<Effect<L>>) {
        if self.composed && self.clipboard == Clipboard::Idle {
            self.clipboard = Clipboard::Waiting;
            effects.push(Effect::ScheduleClipboardRead {
                delay_ms: CLIPBOARD_READ_DELAY_MS,
            });
        }
    }

    fn paused<L>(&mut self, effects: &mut Vec<Effect<L>>) {
        match std::mem::replace(&mut self.clipboard, Clipboard::Idle) {
            Clipboard::Idle => {}
            Clipboard::Waiting => effects.push(Effect::CancelClipboardRead),
            Clipboard::Offering { .. } => self.remove_snackbars(Owner::Clipboard, effects),
        }
    }

    fn clipboard_read<K: Links>(
        &mut self,
        links: &K,
        snapshot: &ClipboardSnapshot,
        stored_hash: i32,
        effects: &mut Vec<Effect<K::List>>,
    ) {
        if self.clipboard != Clipboard::Waiting {
            return;
        }
        let text = clipboard_text(snapshot);
        let hash = text.as_deref().map_or(0, text_hash);
        let target = text
            .as_deref()
            .filter(|_| hash != 0 && stored_hash != hash)
            .and_then(|text| clipboard_target(links, text));
        if let Some(target) = target {
            self.clipboard = Clipboard::Offering { target, hash };
            self.push_snackbar(
                Owner::Clipboard,
                Snackbar::with_action(Message::ClipboardGalleryUrl),
                effects,
            );
        } else {
            self.clipboard = Clipboard::Idle;
            effects.push(Effect::StoreClipboardHash(hash));
        }
    }
}

impl ClipboardTarget {
    /// The destination that opens the gallery.
    fn into_destination<L>(self) -> Destination<L> {
        match self {
            Self::Detail(gallery) => Destination::GalleryDetail {
                gid: gallery.gid,
                token: gallery.token,
                page: 0,
            },
            Self::Page(page) => Destination::Progress {
                gid: page.gid,
                page_token: page.token,
                page_index: page.page_index,
            },
        }
    }
}

#[cfg(test)]
mod tests;
