//! The application shell: the services, the navigator over them and the
//! application root.

use std::sync::Arc;
use std::thread;

use ehviewer_i18n::{Catalog, Locale, Str};
use ehviewer_screen_rules::shell::destination::DrawerItem;
use ehviewer_screens::navigator::{EntryId, Navigator, Saved, SavedEntry, SavedStack as Stack};
use ehviewer_screens::root::SignInGate;

use super::access::Access;
use super::comments::CommentsScreen;
use super::destination::Destination;
use super::gallery_detail::GalleryDetailScreen;
use super::images::ImageLoader;
use super::inner::Inner;
use super::intent::ShellIntent;
use super::launch::{self, Started};
use super::progress::ProgressScreen;
use super::reader::{PageRenderer, Platform};
use super::sign_in::SignInScreen;
use super::site_page::SitePageScreen;
use super::startup;
use super::types::{
    DrawerDestination, DrawerEntry, DrawerSnapshot, Notifications, Phase, PlatformFacts,
    RootSnapshot, SavedEntry as SavedRecord, SavedStack, ShellListener, ShellSnapshot, StackEntry,
    UrlPrompt,
};
use super::web_view_sign_in::WebViewSignInScreen;
use crate::screens::Facts;

/// The label key of a drawer item.
const fn label(item: DrawerItem) -> Str {
    match item {
        DrawerItem::HomePage => Str::Homepage,
        DrawerItem::Subscription => Str::Subscription,
        DrawerItem::Whatshot => Str::WhatsHot,
        DrawerItem::Toplist => Str::Toplist,
        DrawerItem::Favourites => Str::Favourite,
        DrawerItem::History => Str::History,
        DrawerItem::Downloads => Str::Downloads,
        DrawerItem::Settings => Str::Settings,
    }
}

/// The navigator's stack of the one the platform saved, with what each screen
/// kept.
pub(super) fn restored(saved: SavedStack) -> Stack {
    Stack {
        version: saved.version,
        entries: saved
            .entries
            .into_iter()
            .map(|entry| SavedEntry {
                destination: entry.destination.into(),
                saved: entry.state.as_deref().and_then(Saved::decode),
            })
            .collect(),
    }
}

/// The application shell the UI binds: it starts the services and the
/// navigator over them, answers the snapshot and takes the inputs.
#[derive(uniffi::Object)]
pub struct Shell {
    inner: Arc<Inner>,
}

impl Shell {
    /// A shell whose services and navigator start in `launch`, which runs on
    /// its own thread.
    pub(super) fn with_launcher(
        locales: Vec<String>,
        listener: Box<dyn ShellListener>,
        launch: impl FnOnce() -> Result<Started, String> + Send + 'static,
    ) -> Arc<Self> {
        let inner = Inner::new(locales, listener);
        let starting = Arc::clone(&inner);
        // The thread ends with the start; the shell does not wait for it.
        thread::spawn(move || match launch() {
            Ok(Started {
                services,
                mut navigator,
                handle,
            }) => {
                navigator.initialized();
                launch::receive(&mut navigator);
                navigator.pump();
                let changes = navigator.subscribe();
                starting.change(|state| {
                    state.services = Some(services);
                    state.navigator = Some(navigator);
                    state.phase = Phase::Ready;
                });
                handle.spawn(Inner::drive(Arc::downgrade(&starting), changes));
            }
            Err(message) => starting.change(|state| state.phase = Phase::Failed { message }),
        });
        Arc::new(Self { inner })
    }

    /// The access of the handle of entry `entry`; see [`Access`].
    #[must_use]
    pub fn access(&self, entry: u64) -> Access {
        Access::new(Arc::clone(&self.inner), EntryId::new(entry))
    }
}

fn snapshot_of(navigator: Option<&Navigator>, catalog: Catalog) -> (Vec<StackEntry>, RootSnapshot) {
    let view = navigator.map(Navigator::root_view);
    let items = view.as_ref().map_or_else(
        || DrawerItem::ALL.map(|item| (item, false)),
        |view| view.drawer.items.map(|entry| (entry.item, entry.selected)),
    );
    let stack = navigator.map_or_else(Vec::new, |navigator| {
        navigator
            .stack()
            .iter()
            .enumerate()
            .map(|(index, entry)| {
                let destination = Destination::from(entry.destination());
                StackEntry {
                    id: entry.id().number(),
                    title: destination.title(catalog),
                    destination,
                    root: index == 0,
                }
            })
            .collect()
    });
    let application = RootSnapshot {
        drawer: DrawerSnapshot {
            entries: items
                .into_iter()
                .map(|(item, selected)| DrawerEntry {
                    destination: item.into(),
                    label: catalog.text(label(item)).to_owned(),
                    selected,
                })
                .collect(),
            open: view.as_ref().is_some_and(|view| view.drawer.open),
            gestures: view.as_ref().is_some_and(|view| view.drawer.gestures),
        },
        sign_in_required: view
            .as_ref()
            .is_some_and(|view| view.gate == SignInGate::Closed),
        notifications: view
            .as_ref()
            .map_or(Notifications::NotAsked, |view| view.notifications.into()),
        url_prompt: view
            .as_ref()
            .and_then(|view| view.url_prompt.clone())
            .map(|text| UrlPrompt {
                title: catalog.text(Str::ErrorCannotParseTheUrl).to_owned(),
                text,
            }),
        back_enabled: view.as_ref().is_some_and(|view| view.back_enabled),
        dialog: view
            .as_ref()
            .and_then(|view| view.dialog.as_ref())
            .map(|dialog| startup::dialog(catalog, dialog)),
        snackbar: view
            .as_ref()
            .and_then(|view| view.snackbar.as_ref())
            .map(|shown| startup::snackbar(catalog, shown)),
        snackbar_padding: view.as_ref().map_or(0.0, |view| view.snackbar_padding_dp),
        toast: view
            .as_ref()
            .and_then(|view| view.toast.as_ref())
            .map(startup::toast),
        locked: navigator.is_some_and(Navigator::locked),
    };
    (stack, application)
}

#[uniffi::export]
impl Shell {
    /// Starts the application's services and the navigator on a thread of
    /// their own and returns at once. `locales` are the device's language
    /// tags, most preferred first; `facts` are what the platform reports;
    /// `restored` is the stack the platform's saved state kept; `listener`
    /// is told after every change, the end of the start included; `renderer`
    /// keeps the pixels of the reader's still pages.
    #[uniffi::constructor]
    #[must_use]
    pub fn start(
        locales: Vec<String>,
        facts: PlatformFacts,
        restored: Option<SavedStack>,
        listener: Box<dyn ShellListener>,
        renderer: Box<dyn PageRenderer>,
    ) -> Arc<Self> {
        let facts = Facts {
            has_network: facts.has_network,
            sdk: facts.sdk,
            benchmark: facts.benchmark,
        };
        let stack = restored.map(self::restored);
        let renderer = Arc::new(Platform::new(renderer));
        Self::with_launcher(locales, listener, move || {
            launch::start(facts, stack, renderer)
        })
    }

    /// The handle of the sign-in screen of entry `entry`.
    #[must_use]
    pub fn sign_in(&self, entry: u64) -> Arc<SignInScreen> {
        Arc::new(SignInScreen::new(self.access(entry)))
    }

    /// The handle of the `WebView` sign-in screen of entry `entry`.
    #[must_use]
    pub fn web_view_sign_in(&self, entry: u64) -> Arc<WebViewSignInScreen> {
        Arc::new(WebViewSignInScreen::new(self.access(entry)))
    }

    /// The handle of the gallery detail screen of entry `entry`.
    #[must_use]
    pub fn gallery_detail(&self, entry: u64) -> Arc<GalleryDetailScreen> {
        self.detail_handle(entry)
    }

    /// The handle of the comments screen of entry `entry`.
    #[must_use]
    pub fn comments(&self, entry: u64) -> Arc<CommentsScreen> {
        self.comments_handle(entry)
    }

    /// The handle of the progress screen of entry `entry`.
    #[must_use]
    pub fn progress(&self, entry: u64) -> Arc<ProgressScreen> {
        Arc::new(ProgressScreen::new(self.access(entry)))
    }

    /// The handle of the site page (my tags or the user configuration) of
    /// entry `entry`.
    #[must_use]
    pub fn site_page(&self, entry: u64) -> Arc<SitePageScreen> {
        Arc::new(SitePageScreen::new(self.access(entry)))
    }

    /// The loader of images for the UI.
    #[must_use]
    pub fn images(&self) -> Arc<ImageLoader> {
        Arc::new(ImageLoader::new(Arc::clone(&self.inner)))
    }

    /// The shell as it is now.
    #[must_use]
    pub fn snapshot(&self) -> ShellSnapshot {
        let state = self.inner.state();
        let locale = state.locale;
        let catalog = Catalog::new(locale);
        let (stack, application) = snapshot_of(state.navigator.as_ref(), catalog);
        ShellSnapshot {
            locale: locale.tag().to_owned(),
            phase: state.phase.clone(),
            stack,
            application,
        }
    }

    /// The back stack for the platform's saved state; `None` until the
    /// services run.
    #[must_use]
    pub fn save_stack(&self) -> Option<SavedStack> {
        let state = self.inner.state();
        let saved = state.navigator.as_ref()?.save();
        Some(SavedStack {
            version: saved.version,
            entries: saved
                .entries
                .into_iter()
                .map(|entry| SavedRecord {
                    destination: Destination::from(&entry.destination),
                    state: entry.saved.as_ref().map(Saved::encode),
                })
                .collect(),
        })
    }

    /// Opens a drawer entry and closes the drawer.
    pub fn select(&self, destination: DrawerDestination) {
        self.inner
            .act(|navigator| navigator.select(destination.into()));
    }

    /// The drawer settled open or closed after the user's gesture.
    pub fn drawer_settled(&self, open: bool) {
        self.inner.act(|navigator| navigator.drawer_settled(open));
    }

    /// A side sheet of the screen opened or closed: while one is open the
    /// drawer takes no swipe.
    pub fn side_sheet_settled(&self, open: bool) {
        self.inner
            .act(|navigator| navigator.side_sheet_settled(open));
    }

    /// Back was pressed or swiped. `false` when nothing in the application
    /// took it and the system handles it.
    pub fn back(&self) -> bool {
        self.inner.act(Navigator::back).unwrap_or(false)
    }

    /// Opens a site URL; `false` for an empty or unrecognised one.
    #[must_use]
    pub fn open_url(&self, url: &str) -> bool {
        self.inner
            .act(|navigator| navigator.open_url(url))
            .unwrap_or(false)
    }

    /// The activity received an intent.
    pub fn open_intent(&self, intent: ShellIntent) {
        self.inner.act(|navigator| navigator.deliver(intent.into()));
    }

    /// Takes the intents the activities delivered to the platform's queue.
    pub fn receive_intents(&self) {
        self.inner.act(launch::receive);
    }

    /// The URL prompt was confirmed with the edited text, which goes to the
    /// clipboard.
    pub fn confirm_url_text(&self, text: String) {
        self.inner.act(|navigator| navigator.confirm_url_text(text));
    }

    /// The URL prompt or the startup check's dialog was dismissed.
    pub fn dismiss_dialog(&self) {
        self.inner.act(Navigator::dismiss_dialog);
    }

    /// The confirm button of the startup check's dialog was pressed.
    pub fn confirm_dialog(&self) {
        self.inner.act(Navigator::confirm_dialog);
    }

    /// The cancel button of the startup check's dialog was pressed.
    pub fn cancel_dialog(&self) {
        self.inner.act(Navigator::cancel_dialog);
    }

    /// The "don't show again" box of the app-link dialog was set.
    pub fn check_app_link_box(&self, checked: bool) {
        self.inner
            .act(|navigator| navigator.check_app_link_box(checked));
    }

    /// A screen shows `message` as a tip: a snackbar, or a toast when
    /// `use_toast`.
    pub fn tip(&self, message: String, use_toast: bool) {
        self.inner
            .act(|navigator| navigator.tip(message, use_toast));
    }

    /// The snackbar numbered `serial` ended: `performed` when its action
    /// button was pressed, otherwise it timed out or was dismissed.
    pub fn snackbar_finished(&self, serial: u64, performed: bool) {
        self.inner
            .act(|navigator| navigator.snackbar_finished(serial, performed));
    }

    /// The snackbar host measured its height, in dp.
    pub fn snackbar_measured(&self, height: f32) {
        self.inner
            .act(|navigator| navigator.snackbar_measured(height));
    }

    /// The toast numbered `id` was shown.
    pub fn toast_shown(&self, id: u64) {
        self.inner.act(|navigator| navigator.toast_shown(id));
    }

    /// The activity resumed: the clipboard is checked for a gallery link.
    pub fn resumed(&self) {
        self.inner.act(Navigator::resumed);
    }

    /// The activity paused.
    pub fn paused(&self) {
        self.inner.act(Navigator::paused);
    }

    /// The window gained focus while the lock covers the application: the
    /// lock asks the user to authenticate.
    pub fn lock_focused(&self) {
        let title = {
            let state = self.inner.state();
            Catalog::new(state.locale)
                .text(Str::SettingsPrivacyRequireUnlock)
                .to_owned()
        };
        self.inner.act(|navigator| navigator.lock_focused(title));
    }

    /// Asks for the permission to post notifications where the platform asks
    /// for it.
    pub fn ask_notifications(&self) {
        self.inner.act(Navigator::ask_notifications);
    }

    /// Replaces the device's language tags, most preferred first.
    pub fn set_locales(&self, locales: Vec<String>) {
        self.inner.change(|state| {
            state.locale = Locale::resolve(&locales);
            state.locales = locales;
        });
    }
}
