//! Adding galleries to the downloads.

use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_domain::entry_actions::{DefaultLabel as Default, Start, default_start, partition};
use ehviewer_effects::request::{Permission, Request};
use ehviewer_screen_rules::common_operations::{Action as Step, Effect, LabelStart, update};

use super::{GalleryActions, Message, Notice, PERMISSION_TAG, Sheet, label_of};
use crate::env::DefaultLabel;
use crate::navigator::Command;

impl GalleryActions {
    /// Downloads `galleries`: the notification permission first where the
    /// platform asks, then the listed ones resume and the new ones start in
    /// one label.
    pub fn download(&mut self, galleries: Vec<GalleryItemSummary>) {
        if galleries.is_empty() {
            return;
        }
        self.downloading = galleries;
        let notifications = self.downloads.asks_notifications();
        for effect in update(Step::DownloadRequested { notifications }) {
            if effect == Effect::AskNotifications {
                self.permission = true;
                self.base.command(Command::Platform {
                    request: Request::RequestPermission(Permission::Notifications),
                    tag: PERMISSION_TAG,
                });
                break;
            }
            if effect == Effect::SortEntries {
                self.sort_entries();
            }
        }
        self.base.bump();
    }

    /// The listed downloads resume, the new ones need a label.
    pub(super) fn sort_entries(&mut self) {
        let galleries = std::mem::take(&mut self.downloading);
        if galleries.is_empty() {
            return;
        }
        let listed: Vec<bool> = galleries
            .iter()
            .map(|gallery| self.details.download(gallery.gallery_id).is_some())
            .collect();
        let sorted = partition(&listed);
        let existing: Vec<GalleryItemSummary> = sorted
            .existing
            .iter()
            .map(|&position| galleries[position].clone())
            .collect();
        self.downloading = sorted
            .new
            .iter()
            .map(|&position| galleries[position].clone())
            .collect();
        for effect in update(Step::EntriesSorted {
            existing: !existing.is_empty(),
            added: !self.downloading.is_empty(),
        }) {
            if effect == Effect::ResumeExisting {
                self.start_in_order(&existing, None);
            } else if effect == Effect::CheckLabel {
                self.check_label();
            } else if effect == Effect::SayAdded {
                self.notice = Some(Notice::Added);
            }
        }
    }

    fn check_label(&mut self) {
        let default = self.downloads.options().default_label;
        let labels = self.downloads.labels();
        let known = match &default {
            DefaultLabel::Ask => Default::Unset,
            DefaultLabel::Ungrouped => Default::Unlabeled,
            DefaultLabel::Label(label) => Default::Label {
                exists: labels.contains(label),
            },
        };
        let start = match default_start(false, known, !labels.is_empty()) {
            Start::Ask => LabelStart::Ask,
            Start::Default => LabelStart::Default,
            Start::Unlabeled => LabelStart::Unlabelled,
        };
        for effect in update(Step::LabelChecked(start)) {
            if effect == Effect::StartWithDefault {
                let label = match &default {
                    DefaultLabel::Label(label) => Some(label.as_str()),
                    DefaultLabel::Ask | DefaultLabel::Ungrouped => None,
                };
                self.start(label);
            } else if effect == Effect::StartUnlabelled {
                self.start(None);
            } else if effect == Effect::AskLabel {
                self.sheet = Some(Sheet::DownloadLabel {
                    labels: labels.clone(),
                });
            } else if effect == Effect::SayAdded {
                self.notice = Some(Notice::Added);
            }
        }
    }

    /// The label of the new downloads was picked: row `0` is the default
    /// group and row `n` the label at position `n - 1`; `remember` says
    /// whether the box to keep it as the default label was checked.
    pub fn pick_download_label(&mut self, row: usize, remember: bool) {
        let Some(Sheet::DownloadLabel { labels }) = &self.sheet else {
            return;
        };
        let Ok(label) = label_of(labels, row) else {
            return;
        };
        self.sheet = None;
        for effect in update(Step::LabelPicked { remember }) {
            if effect == Effect::StartWithPicked {
                self.start(label.as_deref());
            } else if effect == Effect::RememberLabel {
                self.downloads.set_default_label(
                    label
                        .clone()
                        .map_or(DefaultLabel::Ungrouped, DefaultLabel::Label),
                );
            } else if effect == Effect::ForgetLabel {
                self.downloads.set_default_label(DefaultLabel::Ask);
            } else if effect == Effect::SayAdded {
                self.notice = Some(Notice::Added);
            }
        }
        self.base.bump();
    }

    /// Starts every new download in `label`.
    pub(super) fn start(&mut self, label: Option<&str>) {
        let galleries = std::mem::take(&mut self.downloading);
        self.start_in_order(&galleries, label);
    }

    /// Starts `galleries` one after the other, so that they wait in the
    /// download list in the order they were chosen in, and reports the first
    /// failure.
    fn start_in_order(&mut self, galleries: &[GalleryItemSummary], label: Option<&str>) {
        let works: Vec<_> = galleries
            .iter()
            .map(|gallery| {
                self.downloads
                    .start(gallery.clone(), label.map(str::to_owned))
            })
            .collect();
        self.base.commit(async move {
            let mut outcome = Ok(());
            for work in works {
                outcome = outcome.and(work.await);
            }
            Message::Started(outcome)
        });
    }
}
