//! The EH settings page: the account, the site, the lists' look, the
//! comments and the daily event check.

use std::sync::Arc;

use ehviewer_domain::screen::eh_settings::{Action, Effect, plan};
use ehviewer_domain::screen::shell::destination::Destination;
use ehviewer_domain::settings::catalog;
use ehviewer_effects::request::Request;

use super::rows::{Id, Kind, Row, Summary};
use super::store;
use crate::env::{Configuration, Failure, Work};
use crate::navigator::{Answer, Command, Context, Model, Saved, Tag};
use crate::scope::{Scope, Slot};
use crate::view::Changes;

/// A dialog the page shows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Dialog {
    /// Asks whether to sign out and shows the identity cookies.
    SignOut {
        /// The cookies as names and values.
        cookies: Vec<(String, String)>,
        /// Whether the other button clears the restricted host's cookie.
        clear_igneous: bool,
    },
    /// Picks the default favorites slot from "disabled", local favorites and
    /// the cloud slots `names`.
    FavoriteSlot {
        /// The names of the cloud slots on offer, none for a guest.
        names: Vec<String>,
        /// The checked row, which may be none of them.
        selected: i32,
    },
    /// Picks the time of the daily event check.
    NewsTime {
        /// The hour to start at.
        hour: i32,
        /// The minute to start at.
        minute: i32,
    },
}

/// A message shown once.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Notice {
    /// A step failed, with the reason.
    Failed(Failure),
}

/// What the page shows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct View {
    /// The rows, top to bottom.
    pub rows: Vec<Row>,
    /// The dialog.
    pub dialog: Option<Dialog>,
    /// The message to show.
    pub notice: Option<Notice>,
    /// The names of the account's cloud favorites slots, which the default
    /// slot's summary names.
    pub favorites: Vec<String>,
}

enum Message {
    SignedOut(Result<(), Failure>),
    SiteSet(Result<(), Failure>),
}

/// The model of the EH settings page.
pub struct EhModel {
    config: Arc<dyn Configuration>,
    scope: Scope<Message>,
    sign_out: Slot,
    site: Slot,
    changes: Changes,
    commands: Vec<Command>,
    dialog: Option<Dialog>,
    notice: Option<Notice>,
}

impl EhModel {
    /// The page.
    #[must_use]
    pub fn new(context: &Context) -> Self {
        Self {
            config: context.env.configuration(),
            scope: Scope::new(context.env.handle()),
            sign_out: Slot::default(),
            site: Slot::default(),
            changes: context.changes.clone(),
            commands: Vec::new(),
            dialog: None,
            notice: None,
        }
    }

    /// What the page shows.
    #[must_use]
    pub fn view(&self) -> View {
        View {
            rows: self.rows(),
            dialog: self.dialog.clone(),
            notice: self.notice.clone(),
            favorites: self.config.favorite_names(),
        }
    }

    fn rows(&self) -> Vec<Row> {
        let config = &*self.config;
        let signed_in = config.signed_in();
        let row = |id| store::row(config, id);
        let fixed = |id| row(id).with(Summary::Fixed);
        let mut rows = Vec::new();
        if signed_in {
            let name = config.text(catalog::DISPLAY_NAME).unwrap_or_default();
            rows.push(Row::new(Id::Account, Kind::Action).with(Summary::Text(name)));
            rows.push(row(Id::GallerySite));
            rows.push(Row::new(Id::UserConfig, Kind::Action).with(Summary::Fixed));
            rows.push(Row::new(Id::MyTags, Kind::Action).with(Summary::Fixed));
        }
        let slot = config.number(catalog::DEFAULT_FAVORITE_SLOT);
        let slot = plan(Action::FavSlotShown { slot })
            .ok()
            .and_then(|plan| plan.fav_slot);
        rows.push(
            Row::new(Id::DefaultFavoriteSlot, Kind::Action)
                .with(slot.map_or(Summary::None, Summary::FavoriteSlot)),
        );
        rows.extend([
            row(Id::DarkTheme),
            row(Id::BlackDarkTheme),
            row(Id::HarmonizeCategoryColor),
            row(Id::LaunchPage),
            row(Id::ListMode),
        ]);
        if config.number(catalog::LIST_MODE) == 0 {
            rows.extend([row(Id::ListThumbSize), row(Id::DetailSize)]);
        }
        rows.extend([
            row(Id::ThumbColumns),
            fixed(Id::ShowGalleryPages),
            fixed(Id::ShowReadingProgress),
            row(Id::ShowVoteStatus),
            fixed(Id::ShowComments),
        ]);
        if config.flag(catalog::SHOW_COMMENTS) {
            rows.push(fixed(Id::CommentThreshold));
        }
        if config.tags_translatable() {
            rows.push(fixed(Id::ShowTagTranslations));
            rows.push(Row::new(Id::TagTranslationsSource, Kind::Link(None)));
        }
        rows.push(Row::new(Id::Filter, Kind::Action).with(Summary::Fixed));
        rows.push(row(Id::MeteredNetworkWarning));
        if signed_in {
            rows.push(fixed(Id::ShowJpnTitle));
            rows.push(row(Id::RequestNews));
            if config.flag(catalog::REQUEST_NEWS) {
                rows.push(Row::new(Id::RequestNewsTime, Kind::Action));
            }
            rows.push(row(Id::HideHvEvents));
        }
        rows
    }

    /// A row that runs an action was tapped. The filter, user config and
    /// my tags rows open their pages.
    pub fn tap(&mut self, id: Id) {
        let page = match id {
            Id::Filter => Some(Destination::Filter),
            Id::UserConfig => Some(Destination::UserConfig),
            Id::MyTags => Some(Destination::MyTags),
            _ => None,
        };
        if let Some(destination) = page {
            self.commands.push(Command::Navigate {
                destination,
                single_top: false,
            });
            self.changes.bump();
            return;
        }
        let action = match id {
            Id::Account => Action::AccountTapped {
                igneous: self.config.has_igneous(),
            },
            Id::DefaultFavoriteSlot => Action::FavSlotTapped {
                slot: self.config.number(catalog::DEFAULT_FAVORITE_SLOT),
                signed_in: self.config.signed_in(),
            },
            Id::RequestNewsTime => Action::NewsTimeTapped {
                second_of_day: self.config.number(catalog::REQUEST_NEWS_TIME),
            },
            _ => return,
        };
        self.act(action);
    }

    /// A link row was tapped: opens `url` in the browser.
    pub fn open_link(&mut self, url: String) {
        self.commands.push(Command::Platform {
            request: Request::OpenUrl(url),
            tag: 0,
        });
    }

    /// A switch was set.
    pub fn set_switch(&mut self, id: Id, on: bool) {
        let stored = if id == Id::RequestNews {
            let time = self.config.number(catalog::REQUEST_NEWS_TIME);
            self.config.request_news(on, time)
        } else {
            store::flip(&*self.config, id, on)
        };
        self.stored(stored);
    }

    /// An entry of a choice was picked. A new gallery site is stored and its
    /// settings page read.
    pub fn choose(&mut self, id: Id, value: i32) {
        if id == Id::GallerySite && store::offers(id, value) {
            let work: Work<_> = self.config.set_gallery_site(value);
            self.scope
                .spawn(&self.site, async move { Message::SiteSet(work.await) });
            self.changes.bump();
        } else {
            let stored = store::choose(&*self.config, id, value);
            self.stored(stored);
        }
    }

    /// A slider was moved to `value`.
    pub fn slide(&mut self, id: Id, value: i32) {
        let stored = store::slide(&*self.config, id, value).map(drop);
        self.stored(stored);
    }

    /// The sign-out dialog's confirm button.
    pub fn confirm_sign_out(&mut self) {
        self.dialog = None;
        self.act(Action::SignOutConfirmed);
    }

    /// The sign-out dialog's other button, which clears the restricted
    /// host's cookie.
    pub fn clear_igneous(&mut self) {
        self.dialog = None;
        self.act(Action::IgneousCleared);
    }

    /// The favorites picker's row `index`.
    pub fn pick_favorite_slot(&mut self, index: i32) {
        self.dialog = None;
        self.act(Action::FavSlotPicked { index });
    }

    /// The time the picker returned.
    pub fn pick_news_time(&mut self, hour: i32, minute: i32) {
        self.dialog = None;
        self.act(Action::NewsTimePicked { hour, minute });
    }

    /// The sign-out dialog's copy button: puts the identity cookies on the
    /// clipboard as a secret.
    pub fn copy_cookies(&mut self) {
        if let Some(Dialog::SignOut { cookies, .. }) = &self.dialog {
            let text = cookies
                .iter()
                .map(|(name, value)| format!("{name}: {value}"))
                .collect::<Vec<_>>()
                .join("\n");
            self.commands.push(Command::Platform {
                request: Request::CopyText {
                    text,
                    sensitive: true,
                },
                tag: 0,
            });
            self.changes.bump();
        }
    }

    /// A dialog was dismissed.
    pub fn dismiss(&mut self) {
        self.dialog = None;
        self.changes.bump();
    }

    /// The message was read.
    pub fn dismiss_notice(&mut self) {
        self.notice = None;
        self.changes.bump();
    }

    fn stored(&mut self, result: Result<(), Failure>) {
        if let Err(failure) = result {
            self.notice = Some(Notice::Failed(failure));
        }
        self.changes.bump();
    }

    fn act(&mut self, action: Action) {
        match plan(action) {
            Ok(plan) => {
                for effect in plan.effects {
                    self.run(effect);
                }
            }
            Err(error) => self.notice = Some(Notice::Failed(Failure::new(error.to_string()))),
        }
        self.changes.bump();
    }

    fn run(&mut self, effect: Effect) {
        match effect {
            Effect::ConfirmSignOut { clear_igneous } => {
                self.dialog = Some(Dialog::SignOut {
                    cookies: self.config.identity_cookies(),
                    clear_igneous,
                });
            }
            Effect::SignOut => {
                let work = self.config.sign_out();
                self.scope.spawn(
                    &self.sign_out,
                    async move { Message::SignedOut(work.await) },
                );
            }
            Effect::ClearIgneous => self.config.clear_igneous(),
            Effect::PickFavSlot {
                favorites,
                selected,
            } => {
                let count = usize::try_from(favorites).unwrap_or_default();
                let mut names = self.config.favorite_names();
                names.truncate(count);
                self.dialog = Some(Dialog::FavoriteSlot { names, selected });
            }
            Effect::StoreFavSlot { slot } => {
                let stored = self.config.set_number(catalog::DEFAULT_FAVORITE_SLOT, slot);
                self.stored(stored);
            }
            Effect::PickNewsTime { hour, minute } => {
                self.dialog = Some(Dialog::NewsTime { hour, minute });
            }
            Effect::StoreNewsTime { second_of_day } => {
                let enabled = self.config.flag(catalog::REQUEST_NEWS);
                let stored = self.config.request_news(enabled, second_of_day);
                self.stored(stored);
            }
        }
    }
}

impl Model for EhModel {
    fn saved(&self) -> Saved {
        Saved::Blank
    }

    fn pump(&mut self) -> Vec<Command> {
        while let Some(Message::SignedOut(result) | Message::SiteSet(result)) =
            self.scope.try_next()
        {
            if let Err(failure) = result {
                self.notice = Some(Notice::Failed(failure));
            }
            self.changes.bump();
        }
        std::mem::take(&mut self.commands)
    }

    fn answered(&mut self, _tag: Tag, _answer: Answer) {}
}
