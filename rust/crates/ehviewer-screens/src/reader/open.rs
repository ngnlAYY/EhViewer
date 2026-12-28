//! Opening the pages, the archive's password, the settings and the window.

use std::collections::HashMap;

use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_domain::reader_navigation;
use ehviewer_domain::reader_options::Orientation;
use ehviewer_domain::system_bars::{BarsBehavior, BarsEffect};
use ehviewer_effects::request::Request;
use ehviewer_effects::window::Brightness;
use ehviewer_reader::loader::PageLoader;
use ehviewer_screen_rules::reader::{Action, Effect, update};

use super::{
    Archive, Choice, Dialog, Flag, Message, Open, PasswordError, ReaderModel, Setting,
    SettingsPage, Sizes, Source, State,
};
use crate::navigator::Command;
use crate::scope;

impl ReaderModel {
    pub(super) fn start(&mut self) {
        match &self.source {
            Source::Gallery {
                gallery_id,
                token,
                page,
            } => {
                let page = self
                    .restored
                    .and_then(|page| i32::try_from(page).ok())
                    .unwrap_or(*page);
                let work = self.readers.open_gallery(*gallery_id, token.clone(), page);
                self.base.spawn(&self.slots.open, async move {
                    Message::Gallery(work.await.map(Box::new))
                });
            }
            Source::Archive { source } => {
                let work = self.readers.open_archive(source.clone());
                self.base.spawn(
                    &self.slots.open,
                    async move { Message::Archive(work.await) },
                );
            }
        }
    }

    pub(super) fn deliver(&mut self, message: Message) {
        match message {
            Message::Gallery(Ok(opened)) => {
                self.begin(opened.loader, Some(opened.gallery));
            }
            Message::Archive(Ok(Archive::Ready(loader))) | Message::Unlocked(Ok(loader)) => {
                self.begin(loader, None);
            }
            Message::Archive(Ok(Archive::Locked(prompt))) => {
                self.state = State::Locked {
                    prompt,
                    error: None,
                    busy: false,
                };
            }
            Message::Gallery(Err(failure))
            | Message::Archive(Err(failure))
            | Message::Unlocked(Err(failure)) => {
                self.state = State::Failed(failure);
            }
            Message::Tried(result) => self.tried(&result),
            Message::Provided(image) => self.provided(image.as_ref()),
            Message::Stored(notices) => self.notices.extend(notices),
        }
    }

    /// The pages are open: reads the settings, applies the window's effects
    /// and shows the first page, which loads while the viewer builds.
    fn begin(&mut self, loader: PageLoader, gallery: Option<GalleryItemSummary>) {
        self.settings = self.readers.settings();
        let mode = self.mode_of(gallery.as_ref());
        // Before the loader hears of any page, which starts its decodes.
        loader.set_view(self.view_in(mode));
        if let Some(page) = self.restored {
            loader.set_start_page(page);
        }
        // What changed before now is part of the sizes read here.
        drop(loader.take_changed());
        let sizes = Sizes::new(loader.pages());
        self.rows.replaced(loader.size());
        let start = loader.start_page();
        self.state = State::Reading(Box::new(Open {
            loader,
            gallery,
            mode,
            slider: start + 1,
            follows: true,
            shown: start,
            bars: false,
            overlay: false,
            pins: HashMap::new(),
            sizes,
        }));
        self.follow_pages();
        self.apply_window();
        self.apply_bars();
        let effects = update(Action::Opened {
            new_user: self.settings.flag(Flag::NavigationOverlayNewUser),
            on_start: self.settings.flag(Flag::NavigationOverlayOnStart),
        });
        for effect in effects {
            match effect {
                Effect::ShowOverlay => {
                    if let Some(open) = self.reading_mut() {
                        open.overlay = true;
                    }
                }
                Effect::ForgetNewUser => {
                    self.store(Setting::Flag(Flag::NavigationOverlayNewUser, false));
                }
                _ => {}
            }
        }
        self.page_shown(start);
        self.request(start);
    }

    /// Asks for a pump with every change of a page's status or size, for the
    /// pages the viewer asked for and those the loader decodes ahead alike;
    /// the pump marks the page's row.
    fn follow_pages(&mut self) {
        let Some(open) = self.reading_ref() else {
            return;
        };
        let mut pages = open.loader.subscribe();
        let handle = self.handle.clone();
        self.watchers.spawn_on(
            async move {
                while pages.changed().await.is_ok() {
                    scope::wake();
                }
            },
            &handle,
        );
    }

    fn mode_of(&self, gallery: Option<&GalleryItemSummary>) -> reader_navigation::Mode {
        let tags: Vec<&str> =
            gallery.map_or_default(|gallery| gallery.tags.iter().map(String::as_str).collect());
        reader_navigation::mode(self.settings.choice(Choice::ReadingMode), &tags)
    }

    /// The password dialog's button.
    pub fn password_entered(&mut self, password: &str) {
        let State::Locked {
            prompt,
            error,
            busy,
        } = &mut self.state
        else {
            return;
        };
        if *busy {
            return;
        }
        let prompt = prompt.clone();
        for effect in update(Action::PasswordEntered {
            blank: password.trim().is_empty(),
        }) {
            match effect {
                Effect::RejectEmpty => *error = Some(PasswordError::Empty),
                Effect::TryPassword => {
                    *busy = true;
                    *error = None;
                    let work = prompt.try_password(password.to_owned());
                    self.base.spawn(
                        &self.slots.password,
                        async move { Message::Tried(work.await) },
                    );
                }
                _ => {}
            }
        }
        self.base.bump();
    }

    fn tried(&mut self, result: &Result<bool, crate::env::Failure>) {
        let State::Locked {
            prompt,
            error,
            busy,
        } = &mut self.state
        else {
            return;
        };
        *busy = false;
        let accepted = match result {
            Ok(accepted) => *accepted,
            Err(failure) => {
                *error = Some(PasswordError::Failed(failure.clone()));
                return;
            }
        };
        for effect in update(Action::PasswordTried { accepted }) {
            if effect == Effect::RejectWrong {
                *error = Some(PasswordError::Wrong);
            }
        }
        if accepted {
            *busy = true;
            let work = prompt.open();
            self.base.spawn(&self.slots.password, async move {
                Message::Unlocked(work.await)
            });
        }
    }

    /// The password dialog was dismissed: leaves the screen.
    pub fn password_dismissed(&mut self) {
        for effect in update(Action::PasswordDismissed) {
            if effect == Effect::Leave {
                self.base.command(Command::Pop);
            }
        }
    }

    /// Stores `setting` and applies what it changes: the window's effects,
    /// the border crop, the reading mode, the view the next pages are decoded
    /// for, and the navigation overlay when the tap layout or its inversion
    /// changes.
    pub fn set(&mut self, setting: Setting) {
        let setting = setting.clamped();
        let navigation = self.reading_ref().map(|open| self.navigation(open.mode));
        self.store(setting);
        match setting {
            Setting::Choice(Choice::Orientation | Choice::BrightnessValue, _)
            | Setting::Flag(Flag::KeepScreenOn | Flag::CustomBrightness, _) => {
                self.apply_window();
            }
            Setting::Flag(Flag::Fullscreen, _) => self.apply_bars(),
            Setting::Flag(Flag::CropBorders, crop) => self.crop_borders(crop),
            Setting::Choice(Choice::ReadingMode, _) => {
                let gallery = self.reading_ref().and_then(|open| open.gallery.clone());
                let mode = self.mode_of(gallery.as_ref());
                if let Some(open) = self.reading_mut() {
                    open.mode = mode;
                }
            }
            _ => {}
        }
        if let Some(open) = self.reading_ref() {
            open.loader.set_view(self.view_in(open.mode));
        }
        let changed = self
            .reading_ref()
            .is_some_and(|open| navigation != Some(self.navigation(open.mode)));
        if changed && let Some(open) = self.reading_mut() {
            open.overlay = true;
        }
        self.base.bump();
    }

    fn store(&mut self, setting: Setting) {
        self.readers.store(setting);
        self.settings.apply(setting);
    }

    /// The decoder crops (or stops cropping) the borders of the pages from
    /// now on: every page goes back to waiting, and those the reader needs are
    /// decoded again.
    fn crop_borders(&mut self, crop: bool) {
        if let Some(open) = self.reading_ref() {
            open.loader.set_crop_border(crop);
        }
    }

    /// The settings sheet opens on its first page.
    pub fn open_settings(&mut self) {
        if self.reading_ref().is_some() {
            self.dialog = Some(Dialog::Settings {
                page: SettingsPage::Mode,
            });
            self.base.bump();
        }
    }

    /// The settings sheet shows `page`; the color filter's page hides the bars
    /// so the pages can be seen through the filter.
    pub fn settings_page(&mut self, page: SettingsPage) {
        if matches!(self.dialog, Some(Dialog::Settings { .. })) {
            self.dialog = Some(Dialog::Settings { page });
            self.set_bars(page != SettingsPage::ColorFilter);
        }
    }

    /// The sheet or dialog was dismissed.
    pub fn dismiss_dialog(&mut self) {
        self.dialog = None;
        self.base.bump();
    }

    /// Applies the orientation, the screen kept on and the brightness; nothing
    /// while the reader is covered.
    pub(super) fn apply_window(&self) {
        if self.covered {
            return;
        }
        let settings = &self.settings;
        self.perform(Request::HoldOrientation(Orientation::from_preference(
            settings.choice(Choice::Orientation),
        )));
        self.perform(Request::KeepScreenOn(settings.flag(Flag::KeepScreenOn)));
        self.perform(Request::SetBrightness(
            if settings.flag(Flag::CustomBrightness) {
                Brightness::from_setting(settings.choice(Choice::BrightnessValue))
            } else {
                Brightness::System
            },
        ));
    }

    /// Shows the system bars while the app bars show or the reader is not
    /// fullscreen, and hides them otherwise; nothing while the reader is
    /// covered.
    pub(super) fn apply_bars(&self) {
        if self.covered {
            return;
        }
        let show = self.reading_ref().is_some_and(|open| open.bars)
            || !self.settings.flag(Flag::Fullscreen);
        self.perform(Request::Bars(BarsEffect::SetBehavior(
            BarsBehavior::TransientBySwipe,
        )));
        let (status, navigation) = if show {
            (BarsEffect::ShowStatusBar, BarsEffect::ShowNavigationBar)
        } else {
            (BarsEffect::HideStatusBar, BarsEffect::HideNavigationBar)
        };
        self.perform(Request::Bars(status));
        self.perform(Request::Bars(navigation));
    }

    /// Gives the orientation, the screen, the brightness and the bars back.
    pub(super) fn release_window(&self) {
        self.perform(Request::ReleaseOrientation);
        self.perform(Request::KeepScreenOn(false));
        self.perform(Request::SetBrightness(Brightness::System));
        self.perform(Request::Bars(BarsEffect::ShowStatusBar));
        self.perform(Request::Bars(BarsEffect::ShowNavigationBar));
        self.perform(Request::Bars(BarsEffect::SetBehavior(
            BarsBehavior::Default,
        )));
    }
}
