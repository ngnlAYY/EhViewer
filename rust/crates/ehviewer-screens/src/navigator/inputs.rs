//! The inputs of the application root: drawer, back, intents, links and the
//! notification permission.
//!
//! Each input changes the shell's state or the stack and bumps the revision.
//! The caller calls [`pump`](Navigator::pump) after it to perform what the
//! input asked for.

use ehviewer_domain::destination::DrawerItem;
use ehviewer_effects::port::Outcome;
use ehviewer_effects::request::Request;
use ehviewer_screen_rules::shell::back::BackTarget;
use ehviewer_screen_rules::shell::intent::Intent;
use ehviewer_screen_rules::shell::{Action, Dialog};

use super::{Answer, EntryId, LOCK, Navigator, Tag};
use crate::root::{self, Drawer, NOTIFICATIONS_TAG, Root};

/// The owner of the requests the application root makes.
pub(super) const ROOT: EntryId = EntryId::new(u64::MAX);

impl Navigator {
    /// The revision of everything the navigator shows: it moves with every
    /// change of the root and of each entry.
    #[must_use]
    pub fn revision(&self) -> u64 {
        self.changes.revision()
    }

    /// The revision of each entry's own view data, bottom entry first; an
    /// entry's number moves when its model changed.
    #[must_use]
    pub fn entry_revisions(&self) -> Vec<(EntryId, u64)> {
        self.stack
            .iter()
            .map(|entry| (entry.id, entry.changes.revision()))
            .collect()
    }

    /// The application root's state.
    #[must_use]
    pub const fn root(&self) -> &Root {
        &self.root
    }

    /// What the application root shows.
    #[must_use]
    pub fn root_view(&self) -> root::View {
        let shell = self.shell.view();
        let dialog = shell.dialog.and_then(|dialog| match dialog {
            Dialog::DownloadLocation => Some(root::Dialog::DownloadLocation),
            Dialog::AppLink { checked } => Some(root::Dialog::AppLinks { checked }),
            Dialog::NewVersion => self.host.offer().cloned().map(root::Dialog::NewVersion),
            Dialog::UrlText => None,
        });
        root::View {
            drawer: Drawer {
                items: shell.drawer_items,
                open: self.shell.nav_drawer_open(),
                gestures: shell.nav_gestures_enabled,
            },
            gate: self.root.gate(),
            notifications: self.root.notifications(),
            url_prompt: self.root.url_prompt().map(str::to_owned),
            back_enabled: self.back_target() != BackTarget::System,
            dialog,
            snackbar: shell.snackbar.map(|snackbar| root::Shown {
                serial: self.host.snackbar_serial(),
                failure: self.host.failure_of(&snackbar),
                snackbar,
            }),
            snackbar_padding_dp: shell.snackbar_padding_dp,
            toast: self.host.toast(),
        }
    }

    /// The content composed: the splash ends and the intents that waited are
    /// handled.
    pub fn initialized(&mut self) {
        self.act(Action::Initialized);
    }

    /// The dictionary of tag translations changed: every screen is read
    /// again.
    pub fn translations_changed(&mut self) {
        for entry in &mut self.stack {
            entry.model.on_translations();
            entry.changes.bump();
        }
    }

    /// The drawer settled open or closed after the user's gesture.
    pub fn drawer_settled(&mut self, open: bool) {
        self.act(Action::NavDrawerSettled { open });
    }

    /// A side sheet of the screen opened or closed: while one is open the
    /// drawer takes no swipe.
    pub fn side_sheet_settled(&mut self, open: bool) {
        self.act(Action::SideSheetSettled { open });
    }

    /// A drawer item was clicked: its destination opens and the drawer
    /// closes.
    pub fn select(&mut self, item: DrawerItem) {
        self.act(Action::ItemClicked(item));
    }

    /// The activity received `intent`.
    pub fn deliver(&mut self, intent: Intent) {
        self.act(Action::NewIntent(intent));
    }

    /// The URL prompt was confirmed with `text`, which goes to the clipboard.
    pub fn confirm_url_text(&mut self, text: String) {
        self.root.close_prompt();
        self.act(Action::UrlTextConfirmed(text));
    }

    /// The URL prompt was dismissed; the intents that waited stay unhandled.
    pub fn dismiss_dialog(&mut self) {
        self.root.close_prompt();
        self.act(Action::DialogDismissed);
    }

    /// Back was pressed. The open drawer closes, a screen with a step of its
    /// own takes it, otherwise the stack pops. `false` when nothing took it
    /// and the system handles Back.
    pub fn back(&mut self) -> bool {
        let mut handles = self.top_handles_back();
        let can_pop = self.stack.len() > 1;
        if self.shell.back_target(handles, can_pop) == BackTarget::Screen {
            if self.stack.last_mut().is_some_and(|top| top.model.back()) {
                self.changes.bump();
                return true;
            }
            handles = false;
        }
        let rest = self.dispatch(Action::BackPressed {
            screen_handles_back: handles,
            can_pop,
        });
        !self.run(rest)
    }

    /// Asks for the permission to post notifications where the platform asks
    /// for it; the answer is [`Root::notifications`].
    pub fn ask_notifications(&mut self) {
        let asks = self.env.downloads().asks_notifications();
        if let Some(request) = self.root.ask_notifications(asks)
            && let Some(answer) = self.platform(ROOT, request, NOTIFICATIONS_TAG)
        {
            self.root.answered(NOTIFICATIONS_TAG, &answer);
        }
        self.changes.bump();
    }

    pub(super) fn act(&mut self, action: Action) {
        let rest = self.dispatch(action);
        self.run(rest);
    }

    fn top_handles_back(&self) -> bool {
        self.stack
            .last()
            .is_some_and(|top| top.model.handles_back())
    }

    fn back_target(&self) -> BackTarget {
        self.shell
            .back_target(self.top_handles_back(), self.stack.len() > 1)
    }

    /// Performs a platform request for `owner`; the answer when it is known
    /// now, `None` when it arrives later through the router.
    pub(super) fn platform(
        &mut self,
        owner: EntryId,
        request: Request,
        tag: Tag,
    ) -> Option<Answer> {
        match self.env.effects().perform(request) {
            Ok(Outcome::Done) => Some(Answer::Done),
            Ok(Outcome::Started(ticket)) => {
                self.router.register(ticket, owner, tag);
                None
            }
            Err(error) => Some(Answer::Failed(error)),
        }
    }

    /// Hands an answer to the root, the lock or the entry that asked;
    /// `false` when the entry left.
    pub(super) fn answer(&mut self, owner: EntryId, tag: Tag, answer: Answer) -> bool {
        if owner == ROOT {
            self.root.answered(tag, &answer);
            return true;
        }
        if owner == LOCK {
            self.lock_answered(tag, answer);
            return true;
        }
        let Some(entry) = self.stack.iter_mut().find(|entry| entry.id == owner) else {
            return false;
        };
        entry.model.answered(tag, answer);
        true
    }
}
