//! The EH settings page: the account, the site, the lists' look, the
//! comments and the daily event check.

use ehviewer_domain::destination::Destination;
use ehviewer_domain::settings::catalog;
use ehviewer_effects::request::Request;
use ehviewer_screen_rules::eh_settings::{Action, Effect, update};

use super::page::{Notices as _, PageBase, StoredRows};
use super::rows::{Id, Kind, Row, Summary};
use super::store;
use crate::base::Base;
use crate::env::{Failure, Work};
use crate::navigator::{Answer, Command, Context, Model, Saved, Tag};
use crate::scope::Slot;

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

impl From<Failure> for Notice {
    fn from(failure: Failure) -> Self {
        Self::Failed(failure)
    }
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
    base: Base<Message>,
    page: PageBase<Option<Notice>>,
    sign_out: Slot,
    site: Slot,
    dialog: Option<Dialog>,
}

impl EhModel {
    /// The page.
    #[must_use]
    pub fn new(context: &Context) -> Self {
        Self {
            base: Base::new(context),
            page: PageBase::new(context),
            sign_out: Slot::default(),
            site: Slot::default(),
            dialog: None,
        }
    }

    /// What the page shows.
    #[must_use]
    pub fn view(&self) -> View {
        View {
            rows: self.rows(),
            dialog: self.dialog.clone(),
            notice: self.page.notices.clone(),
            favorites: self.page.config.favorite_names(),
        }
    }

    fn rows(&self) -> Vec<Row> {
        let config = &*self.page.config;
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
        let slot = update(Action::FavSlotShown { slot })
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
            self.base.navigate(destination);
            self.base.bump();
            return;
        }
        let action = match id {
            Id::Account => Action::AccountTapped {
                igneous: self.page.config.has_igneous(),
            },
            Id::DefaultFavoriteSlot => Action::FavSlotTapped {
                slot: self.page.config.number(catalog::DEFAULT_FAVORITE_SLOT),
                signed_in: self.page.config.signed_in(),
            },
            Id::RequestNewsTime => Action::NewsTimeTapped {
                second_of_day: self.page.config.number(catalog::REQUEST_NEWS_TIME),
            },
            _ => return,
        };
        self.act(action);
    }

    /// A link row was tapped: opens `url` in the browser.
    pub fn open_link(&mut self, url: String) {
        self.base.ask(Request::OpenUrl(url));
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
            self.base.ask(Request::CopyText {
                text,
                sensitive: true,
            });
            self.base.bump();
        }
    }

    /// A dialog was dismissed.
    pub fn dismiss(&mut self) {
        self.dialog = None;
        self.base.bump();
    }

    fn act(&mut self, action: Action) {
        match update(action) {
            Ok(plan) => {
                for effect in plan.effects {
                    self.run(effect);
                }
            }
            Err(error) => self.page.notices.failed(Failure::new(error.to_string())),
        }
        self.base.bump();
    }

    fn run(&mut self, effect: Effect) {
        match effect {
            Effect::ConfirmSignOut { clear_igneous } => {
                self.dialog = Some(Dialog::SignOut {
                    cookies: self.page.config.identity_cookies(),
                    clear_igneous,
                });
            }
            Effect::SignOut => {
                let work = self.page.config.sign_out();
                self.base.spawn(
                    &self.sign_out,
                    async move { Message::SignedOut(work.await) },
                );
            }
            Effect::ClearIgneous => self.page.config.clear_igneous(),
            Effect::PickFavSlot {
                favorites,
                selected,
            } => {
                let count = usize::try_from(favorites).unwrap_or_default();
                let mut names = self.page.config.favorite_names();
                names.truncate(count);
                self.dialog = Some(Dialog::FavoriteSlot { names, selected });
            }
            Effect::StoreFavSlot { slot } => {
                let stored = self
                    .page
                    .config
                    .set_number(catalog::DEFAULT_FAVORITE_SLOT, slot);
                self.page.stored(stored);
            }
            Effect::PickNewsTime { hour, minute } => {
                self.dialog = Some(Dialog::NewsTime { hour, minute });
            }
            Effect::StoreNewsTime { second_of_day } => {
                let enabled = self.page.config.flag(catalog::REQUEST_NEWS);
                let stored = self.page.config.request_news(enabled, second_of_day);
                self.page.stored(stored);
            }
        }
    }
}

impl StoredRows for EhModel {
    type Notices = Option<Notice>;

    fn page(&mut self) -> &mut PageBase<Option<Notice>> {
        &mut self.page
    }

    fn set_switch(&mut self, id: Id, on: bool) {
        if id == Id::RequestNews {
            let time = self.page.config.number(catalog::REQUEST_NEWS_TIME);
            let stored = self.page.config.request_news(on, time);
            self.page.stored(stored);
        } else {
            self.page.set_switch(id, on);
        }
    }

    /// A new gallery site is stored and its settings page read.
    fn choose(&mut self, id: Id, value: i32) {
        if id == Id::GallerySite && store::offers(id, value) {
            let work: Work<_> = self.page.config.set_gallery_site(value);
            self.base
                .spawn(&self.site, async move { Message::SiteSet(work.await) });
            self.base.bump();
        } else {
            self.page.choose(id, value);
        }
    }
}

impl Model for EhModel {
    fn saved(&self) -> Saved {
        Saved::Blank
    }

    fn pump(&mut self) -> Vec<Command> {
        while let Some(Message::SignedOut(result) | Message::SiteSet(result)) = self.base.message()
        {
            self.page.stored(result);
        }
        self.base.take_commands()
    }

    fn answered(&mut self, _tag: Tag, answer: Answer) {
        self.page.link_answered(&answer);
    }
}
