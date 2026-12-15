//! The effects of the detail body: the buttons, the chips and the rating.

use ehviewer_domain::contracts::GalleryRating;
use ehviewer_domain::display_rules::rating_at_least_half;
use ehviewer_domain::screen::gallery_detail_body::{self as steps, Action, Effect, Page};

use super::view::{Dialog, Notice};
use super::{GalleryDetailModel, Message, Shown, list};
use crate::env::Failure;
use crate::navigator::{Command, Target};

/// The mode code of the galleries of one uploader.
const UPLOADER: i32 = 1;
/// The mode code of the galleries of one tag.
const TAG: i32 = 2;
/// The mode code of the home list.
const HOME: i32 = 0;

impl GalleryDetailModel {
    /// The read button.
    pub fn read(&mut self) {
        let action = Action::ReadTapped {
            loaded: matches!(self.shown, Shown::Detail(_)),
            downloaded: self.details.download(self.gallery_id).is_some(),
        };
        self.body_act(&action);
    }

    /// The download button: starts the download, or asks to remove the one
    /// the gallery has.
    pub fn download(&mut self) {
        let page = if matches!(self.shown, Shown::Detail(_)) {
            Page::Loaded {
                downloaded: self.details.download(self.gallery_id).is_some(),
            }
        } else {
            Page::Pending
        };
        self.body_act(&Action::DownloadTapped(page));
    }

    /// The category chip.
    pub fn category(&mut self) {
        if let Some(category) = self.summary().map(|gallery| gallery.category) {
            self.body_act(&Action::CategoryTapped { category });
        }
    }

    /// The uploader chip.
    pub fn uploader(&mut self) {
        let uploader = self.summary().and_then(|gallery| gallery.uploader.clone());
        self.body_act(&Action::UploaderTapped { uploader });
    }

    /// The uploader chip's icon: asks to filter the uploader out.
    pub fn block_uploader(&mut self) {
        let uploader = self.summary().and_then(|gallery| gallery.uploader.clone());
        self.body_act(&Action::BlockUploaderTapped { uploader });
    }

    /// The information card.
    pub fn info(&mut self) {
        let loaded = matches!(self.shown, Shown::Detail(_));
        self.body_act(&Action::InfoTapped { loaded });
    }

    /// The rating card: asks for a rating, or says to sign in first.
    pub fn rate(&mut self) {
        if let Shown::Detail(page) = &self.shown {
            let guest = page.detail.api_uid < 0;
            self.body_act(&Action::RateTapped { guest });
        }
    }

    /// The rating dialog's choice, in stars.
    pub fn rating_chosen(&mut self, rating: f32) {
        if matches!(self.dialog, Some(Dialog::Rating { .. })) {
            self.dialog = None;
            self.stars = rating_at_least_half(rating);
            self.body_act(&Action::RatingChosen);
        }
    }

    /// A tag was tapped: lists the galleries with it.
    pub fn tag_tapped(&mut self, tag: &str) {
        self.commands.push(Command::Navigate {
            destination: list(TAG, -1, Some(tag.to_owned())),
            single_top: false,
        });
    }

    /// A newer version of the gallery was picked.
    pub fn newer_version(&mut self, index: usize) {
        if let Shown::Detail(page) = &self.shown
            && let Some(version) = page.detail.newer_versions.get(index)
        {
            self.commands.push(Command::Navigate {
                destination: Target::GalleryDetail {
                    gid: version.gallery_id,
                    token: version.token.clone(),
                    page: 0,
                },
                single_top: false,
            });
        }
    }

    /// The filter dialog was confirmed.
    pub(super) fn filter_confirmed(&mut self) {
        self.body_act(&Action::FilterConfirmed);
    }

    fn body_act(&mut self, action: &Action) {
        let uploader = self.summary().and_then(|gallery| gallery.uploader.clone());
        for effect in steps::update(action) {
            self.body_run(effect, uploader.as_deref());
        }
        self.changes.bump();
    }

    fn body_run(&mut self, effect: Effect, uploader: Option<&str>) {
        match effect {
            Effect::OpenReader => {
                if let Some(gallery) = self.summary().cloned() {
                    let page = self.details.read_page(self.gallery_id);
                    self.commands.push(super::view::open_reader(&gallery, page));
                }
            }
            Effect::StartDownload => {
                if let Some(gallery) = self.summary().cloned() {
                    let work = self.details.start_download(gallery);
                    self.scope.spawn(&self.slots.downloads, async move {
                        Message::DownloadStarted(work.await)
                    });
                }
            }
            Effect::ListCategory => {
                if let Some(category) = self.summary().map(|gallery| gallery.category) {
                    self.navigate(list(HOME, category, None));
                }
            }
            Effect::ListUploader => {
                self.navigate(list(UPLOADER, -1, uploader.map(str::to_owned)));
            }
            Effect::ConfirmFilterUploader => {
                self.dialog = uploader.map(|uploader| Dialog::FilterUploader {
                    uploader: uploader.to_owned(),
                });
            }
            Effect::RememberFilter => {
                if let Some(uploader) = uploader
                    && let Err(failure) = self.details.filter_uploader(uploader)
                {
                    log::error!("uploader filter: {failure}");
                }
            }
            Effect::SayFilterAdded => self.notice = Some(Notice::FilterAdded),
            Effect::ShowInfo => self.dialog = Some(Dialog::Info),
            Effect::SaySignInFirst => self.notice = Some(Notice::SignInFirst),
            Effect::AskRating => {
                if let Shown::Detail(page) = &self.shown {
                    self.dialog = Some(Dialog::Rating {
                        initial: rating_at_least_half(page.detail.gallery_info.rating),
                    });
                }
            }
            Effect::KeepRating => {
                if let (Some(rating), Shown::Detail(page)) =
                    (self.staged_rating.take(), &mut self.shown)
                {
                    page.detail.gallery_info.rating = rating.rating;
                    page.detail.rating_count = rating.rating_count;
                    self.details.cache((**page).clone());
                }
            }
            Effect::SayRated => self.notice = Some(Notice::Rated),
            Effect::SayRateFailed => self.notice = Some(Notice::RateFailed),
            Effect::RateGallery => {
                if let Shown::Detail(page) = &self.shown {
                    let work = self.details.rate((**page).clone(), self.stars);
                    self.scope.spawn(
                        &self.slots.ratings,
                        async move { Message::Rated(work.await) },
                    );
                }
            }
            Effect::ConfirmRemoveDownload => self.ask_remove(),
            // The view reads the rating the page keeps.
            Effect::ShowRating => {}
        }
    }

    fn navigate(&mut self, destination: Target) {
        self.commands.push(Command::Navigate {
            destination,
            single_top: false,
        });
    }

    /// A rating ended.
    pub(super) fn rated(&mut self, result: Result<GalleryRating, Failure>) {
        let failed = result.is_err();
        self.staged_rating = result.ok();
        self.body_act(&Action::RateFinished { failed });
    }
}
