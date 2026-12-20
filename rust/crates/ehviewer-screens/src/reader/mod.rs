//! The reader screen's model: the pages of a gallery or an archive over a
//! [`PageLoader`], the slider, the tap zones and keys, the settings and the
//! actions of a page.
//!
//! - **Opening.** A gallery opens through [`Readers::open_gallery`] at the
//!   destination's page (`-1` continues where the reader stopped), an archive
//!   through [`Readers::open_archive`]; a locked archive asks for its password
//!   with the steps of `ehviewer_screen_rules::reader`, and dismissing the
//!   dialog leaves the screen. The first pages show the navigation overlay as
//!   those steps say.
//! - **Pages.** [`View::body`] holds every page with its state, its decoded
//!   image and the size it was last decoded at. A page that enters the viewer
//!   ([`page_visible`](ReaderModel::page_visible)) is requested, and so the
//!   preload window around it, from the loader; a page that leaves it
//!   ([`page_released`](ReaderModel::page_released)) gives its image back.
//!   The screen changes with the status and the size of every page, those
//!   the loader decodes ahead of the viewer included.
//! - **Slider.** [`slider_to`](ReaderModel::slider_to) moves the slider and asks
//!   the viewer to show the page ([`take_moves`](ReaderModel::take_moves)); the
//!   viewer's reports leave the slider alone until
//!   [`touch_released`](ReaderModel::touch_released). The view counts the moves
//!   asked for, so each one changes it.
//! - **Taps and keys.** [`tap`](ReaderModel::tap) and [`key`](ReaderModel::key)
//!   follow `ehviewer_domain::reader_navigation`: a step turns the page or
//!   scrolls a continuous reader, a tap in no zone toggles the bars.
//! - **Settings.** [`set`](ReaderModel::set) stores a setting and applies its
//!   effect: the orientation, the screen kept on, the brightness, the system
//!   bars, the reading mode and the navigation overlay when the tap layout or
//!   its inversion changes. The color overlay and the dimming are view data.
//! - **Page actions.** A long tap opens the page's sheet; retry, share, copy,
//!   save and save to a document follow `ehviewer_screen_rules::page_actions`
//!   through the platform's effects.
//! - **Leaving.** Leaving the stack closes the loader, stores the reading
//!   progress and gives the window back.
//!
//! `Saved::Reader` keeps the gallery and the page.

mod actions;
mod navigate;
mod open;
mod settings;
mod view;

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_domain::reader_navigation::{Layout, Mode, Region, regions};
use ehviewer_domain::reader_options::TapInversion;
use ehviewer_effects::port::Effects;
use ehviewer_effects::request::Request;
use ehviewer_reader::loader::PageLoader;
use ehviewer_reader::page::Page;
use ehviewer_reader::picture::Pin;
use tokio::runtime::Handle;
use tokio::task::JoinSet;

use crate::env::{Archive, Details, Failure, Locked, Opened, Readers};
use crate::navigator::{Answer, Command, Context, Model, Saved, Tag, Target};
use crate::scope::{Scope, Slot};
use crate::view::Changes;
use actions::{Run, Waiting};
pub use settings::{Choice, Flag, ReaderSettings, Setting};
pub use view::{
    Blend, Body, ColorOverlay, Dialog, Move, Notice, PageView, PasswordError, Reading, Scroll,
    SettingsPage, View, stand_in_sizes,
};

enum Source {
    Gallery {
        gallery_id: i64,
        token: String,
        page: i32,
    },
    Archive {
        source: String,
    },
}

enum Message {
    Gallery(Result<Box<Opened>, Failure>),
    Archive(Result<Archive, Failure>),
    Tried(Result<bool, Failure>),
    Unlocked(Result<PageLoader, Failure>),
    Provided(Option<ehviewer_effects::request::Uri>),
}

#[derive(Default)]
struct Slots {
    open: Slot,
    password: Slot,
    image: Slot,
}

struct Open {
    loader: PageLoader,
    gallery: Option<GalleryItemSummary>,
    mode: Mode,
    slider: usize,
    follows: bool,
    shown: usize,
    bars: bool,
    overlay: bool,
    pins: HashMap<usize, Pin>,
}

enum State {
    Opening,
    Failed(Failure),
    Locked {
        prompt: Arc<dyn Locked>,
        error: Option<PasswordError>,
        busy: bool,
    },
    Reading(Box<Open>),
}

/// The model of the reader screen.
pub struct ReaderModel {
    readers: Arc<dyn Readers>,
    details: Arc<dyn Details>,
    effects: Arc<dyn Effects>,
    handle: Handle,
    source: Source,
    restored: Option<usize>,
    settings: ReaderSettings,
    state: State,
    dialog: Option<Dialog>,
    notices: VecDeque<Notice>,
    scope: Scope<Message>,
    slots: Slots,
    watchers: JoinSet<()>,
    run: Option<Run>,
    waiting: Option<(Tag, Waiting)>,
    moves: Vec<Move>,
    moved: u64,
    commands: Vec<Command>,
    next_tag: Tag,
    changes: Changes,
    closed: bool,
}

impl ReaderModel {
    /// The reader of `destination` (a gallery or an archive), restored from
    /// `saved` after a restart, and its request to open the pages.
    #[must_use]
    pub fn new(context: &Context, destination: &Target, saved: Option<&Saved>) -> Self {
        let (source, gallery_id) = match destination {
            Target::Reader { gid, token, page } => (
                Source::Gallery {
                    gallery_id: *gid,
                    token: token.clone(),
                    page: *page,
                },
                Some(*gid),
            ),
            Target::ReaderArchive { source } => (
                Source::Archive {
                    source: source.clone(),
                },
                None,
            ),
            _ => unreachable!("the reader is built for its own destinations"),
        };
        let restored = match saved {
            Some(Saved::Reader {
                gallery_id: kept,
                page,
            }) if *kept == gallery_id => Some(*page),
            _ => None,
        };
        let readers = context.env.readers();
        let mut model = Self {
            settings: readers.settings(),
            readers,
            details: context.env.details(),
            effects: context.env.effects(),
            handle: context.env.handle(),
            source,
            restored,
            state: State::Opening,
            dialog: None,
            notices: VecDeque::new(),
            scope: Scope::new(context.env.handle()),
            slots: Slots::default(),
            watchers: JoinSet::new(),
            run: None,
            waiting: None,
            moves: Vec::new(),
            moved: 0,
            commands: Vec::new(),
            next_tag: 0,
            changes: context.changes.clone(),
            closed: false,
        };
        model.start();
        model
    }

    /// What the screen shows.
    #[must_use]
    pub fn view(&self) -> View {
        self.build_view(true)
    }

    /// Screen metadata without cloning `pages` (callers read [`Self::pages`]).
    #[must_use]
    pub fn meta_view(&self) -> View {
        self.build_view(false)
    }

    /// The loaded pages of an open reader; empty before opening.
    #[must_use]
    pub fn pages(&self) -> &[ehviewer_reader::page::Page] {
        self.reading_ref().map_or(&[], |open| open.loader.pages())
    }

    fn build_view(&self, include_pages: bool) -> View {
        let body = match &self.state {
            State::Opening => Body::Opening,
            State::Failed(failure) => Body::Failed(failure.clone()),
            State::Locked { .. } => Body::Locked,
            State::Reading(open) => Body::Reading(Box::new(self.reading(open, include_pages))),
        };
        let dialog = match &self.state {
            State::Locked { error, busy, .. } => Some(Dialog::Password {
                error: error.clone(),
                busy: *busy,
            }),
            _ => self.dialog.clone(),
        };
        View {
            body,
            dialog,
            notice: self.notices.front().cloned(),
            settings: self.settings,
        }
    }

    fn reading(&self, open: &Open, include_pages: bool) -> Reading {
        let settings = &self.settings;
        let brightness = settings.choice(Choice::BrightnessValue);
        Reading {
            title: open.loader.title().to_owned(),
            mode: open.mode,
            pages: if include_pages {
                let pages = open.loader.pages();
                let decoded: Vec<_> = pages.iter().map(Page::size).collect();
                pages
                    .iter()
                    .zip(stand_in_sizes(&decoded))
                    .map(|(page, size)| PageView {
                        index: page.index(),
                        status: page.status(),
                        size,
                    })
                    .collect()
            } else {
                Vec::new()
            },
            slider: open.slider,
            moves: self.moved,
            reversed: open.mode.is_right_to_left(),
            bars: open.bars,
            overlay: open.overlay,
            regions: self.regions(open.mode),
            page_number: settings.flag(Flag::ShowPageNumber) && !open.bars,
            seekbar: settings.flag(Flag::ShowSeekbar),
            dimming: (settings.flag(Flag::CustomBrightness) && brightness < 0)
                .then_some(brightness),
            color: settings.flag(Flag::ColorFilter).then(|| ColorOverlay {
                argb: u32::from_ne_bytes(settings.choice(Choice::ColorFilterValue).to_ne_bytes()),
                blend: Blend::from_setting(settings.choice(Choice::ColorFilterMode)),
            }),
        }
    }

    /// The tap zones of the layout the settings pick for `mode`.
    fn regions(&self, mode: Mode) -> Vec<Region> {
        let (layout, inversion) = self.navigation(mode);
        regions(layout, inversion.horizontal(), inversion.vertical())
    }

    /// The tap layout and its inversion the settings pick for `mode`.
    fn navigation(&self, mode: Mode) -> (Layout, TapInversion) {
        let (layout, inverted) = if mode.is_continuous() {
            (Choice::WebtoonNav, Choice::WebtoonNavInverted)
        } else {
            (Choice::PagerNav, Choice::PagerNavInverted)
        };
        let layout = Layout::from_preference(self.settings.choice(layout), mode.is_vertical());
        let inversion = TapInversion::from_preference(self.settings.choice(inverted))
            .unwrap_or(TapInversion::None);
        (layout, inversion)
    }

    fn reading_mut(&mut self) -> Option<&mut Open> {
        match &mut self.state {
            State::Reading(open) => Some(open),
            _ => None,
        }
    }

    fn reading_ref(&self) -> Option<&Open> {
        match &self.state {
            State::Reading(open) => Some(open),
            _ => None,
        }
    }

    fn tag(&mut self) -> Tag {
        self.next_tag += 1;
        self.next_tag
    }

    fn perform(&self, request: Request) {
        if let Err(error) = self.effects.perform(request) {
            log::debug!("the reader's window request failed: {error}");
        }
    }

    /// The message being shown was dismissed; the next one shows.
    pub fn dismiss_notice(&mut self) {
        self.notices.pop_front();
        self.changes.bump();
    }

    /// Stops the reader: closes the loader, stores the reading progress and
    /// gives the window back. Leaving the stack does it too.
    pub fn close(&mut self) {
        if std::mem::replace(&mut self.closed, true) {
            return;
        }
        // A loader that was opened but never shown still holds its source,
        // whether or not a newer request superseded it.
        for message in self.scope.finish() {
            let loader = match message {
                Message::Gallery(Ok(opened)) => Some(opened.loader),
                Message::Archive(Ok(Archive::Ready(loader))) | Message::Unlocked(Ok(loader)) => {
                    Some(loader)
                }
                _ => None,
            };
            if let Some(loader) = loader {
                loader.close();
            }
        }
        self.watchers.abort_all();
        if let State::Reading(open) = &self.state {
            if let Some(progress) = open.loader.close() {
                self.readers.save_progress(progress);
            }
            self.release_window();
        }
    }
}

impl Drop for ReaderModel {
    fn drop(&mut self) {
        self.close();
    }
}

impl Model for ReaderModel {
    fn saved(&self) -> Saved {
        let gallery_id = match &self.source {
            Source::Gallery { gallery_id, .. } => Some(*gallery_id),
            Source::Archive { .. } => None,
        };
        let page = self.reading_ref().map_or_else(
            || self.restored.unwrap_or(0),
            |open| open.loader.start_page(),
        );
        Saved::Reader { gallery_id, page }
    }

    fn pump(&mut self) -> Vec<Command> {
        while let Some(message) = self.scope.try_next() {
            self.deliver(message);
            self.changes.bump();
        }
        std::mem::take(&mut self.commands)
    }

    fn answered(&mut self, tag: Tag, answer: Answer) {
        self.answer(tag, answer);
        self.changes.bump();
    }
}

#[cfg(test)]
mod action_tests;
#[cfg(test)]
mod image_tests;
#[cfg(test)]
mod tests;
