//! The effects of the detail body: the buttons, the chips and the rating.

use std::sync::Arc;

use ehviewer_domain::contracts::GalleryRating;
use ehviewer_domain::display_rules::rating_at_least_half;
use ehviewer_screen_rules::gallery_detail_body::{self as steps, Action, Effect, Page};

use super::view::{Dialog, Notice};
use super::{GalleryDetailModel, Message, Shown, list};
use crate::env::Failure;
use crate::navigator::Target;
use crate::navigator::query::{HOME, TAG, UPLOADER};

impl GalleryDetailModel {
    /// The read button.
    pub fn read(&mut self) {
        let action = Action::ReadTapped {
            loaded: matches!(self.shown, Shown::Detail(_)),
            downloaded: self.details.download(self.gallery_id).is_some(),
        };
        self.body_act(&action);
    }

    /// The download button: starts the download, updates an
    /// [outdated](Self::download_outdated) one, or asks to remove the one the
    /// gallery has.
    pub fn download(&mut self) {
        let page = if matches!(self.shown, Shown::Detail(_)) {
            Page::Loaded {
                downloaded: self.details.download(self.gallery_id).is_some(),
                outdated: self.download_outdated(),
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
        self.base.navigate(list(TAG, -1, Some(tag.to_owned())));
    }

    /// A newer version of the gallery was picked: records that the user went to
    /// it from this gallery, then opens it.
    pub fn newer_version(&mut self, index: usize) {
        if let Shown::Detail(page) = &self.shown
            && let Some(version) = page.detail.newer_versions.get(index)
        {
            self.versions.follow(self.gallery_id, version.gallery_id);
            self.base.navigate(Target::GalleryDetail {
                gid: version.gallery_id,
                token: version.token.clone(),
                page: 0,
            });
        }
    }

    pub(super) fn filter_confirmed(&mut self) {
        self.body_act(&Action::FilterConfirmed);
    }

    fn body_act(&mut self, action: &Action) {
        let uploader = self.summary().and_then(|gallery| gallery.uploader.clone());
        for effect in steps::update(action) {
            self.body_run(effect, uploader.as_deref());
        }
        self.base.bump();
    }

    fn body_run(&mut self, effect: Effect, uploader: Option<&str>) {
        match effect {
            Effect::OpenReader => {
                if let Some(gallery) = self.summary().cloned() {
                    let page = self.details.read_page(self.gallery_id);
                    self.base.command(super::view::open_reader(&gallery, page));
                }
            }
            Effect::StartDownload => {
                if let Some(gallery) = self.summary().cloned() {
                    self.actions.download(vec![gallery]);
                }
            }
            Effect::ListCategory => {
                if let Some(category) = self.summary().map(|gallery| gallery.category) {
                    self.base.navigate(list(HOME, category, None));
                }
            }
            Effect::ListUploader => {
                self.base
                    .navigate(list(UPLOADER, -1, uploader.map(str::to_owned)));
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
                    // The comments screen may have kept newer comments since.
                    super::run::take_cached_comments(self.details.as_ref(), page);
                    let edited = Arc::make_mut(page);
                    edited.detail.gallery_info.rating = rating.rating;
                    edited.detail.rating_count = rating.rating_count;
                    self.details.cache(Arc::clone(page));
                }
            }
            Effect::SayRated => self.notice = Some(Notice::Rated),
            Effect::SayRateFailed => self.notice = Some(Notice::RateFailed),
            Effect::RateGallery => {
                if let Shown::Detail(page) = &self.shown {
                    let work = self.details.rate(Arc::clone(page), self.stars);
                    self.base.spawn(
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

    pub(super) fn rated(&mut self, result: Result<GalleryRating, Failure>) {
        let failed = result.is_err();
        self.staged_rating = result.ok();
        self.body_act(&Action::RateFinished { failed });
    }
}
