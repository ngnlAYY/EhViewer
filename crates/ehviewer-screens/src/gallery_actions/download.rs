//! Adding the gallery to the downloads.

use ehviewer_domain::entry_actions::{DefaultLabel as Default, Start, default_start, partition};
use ehviewer_domain::screen::common_operations::{Action as Step, Effect, LabelStart, plan};
use ehviewer_effects::request::{Permission, Request};

use super::{GalleryActions, Message, Notice, PERMISSION_TAG, Sheet, label_of};
use crate::env::DefaultLabel;
use crate::navigator::Command;
use crate::scope::Slot;

impl GalleryActions {
    /// Starts the download: the permission first where the platform asks.
    pub(super) fn download(&mut self) {
        let notifications = self.downloads.asks_notifications();
        for effect in plan(Step::DownloadRequested { notifications }) {
            if effect == Effect::AskNotifications {
                self.permission = true;
                self.commands.push(Command::Platform {
                    request: Request::RequestPermission(Permission::Notifications),
                    tag: PERMISSION_TAG,
                });
                return;
            }
            if effect == Effect::SortEntries {
                self.sort_entries();
            }
        }
    }

    /// A listed download resumes, a new one needs a label.
    pub(super) fn sort_entries(&mut self) {
        let Some(gallery_id) = self.gallery.as_ref().map(|gallery| gallery.gallery_id) else {
            return;
        };
        let sorted = partition(&[self.details.download(gallery_id).is_some()]);
        for effect in plan(Step::EntriesSorted {
            existing: !sorted.existing.is_empty(),
            added: !sorted.new.is_empty(),
        }) {
            if effect == Effect::ResumeExisting {
                let work = self.downloads.start_range(vec![gallery_id]);
                self.scope.spawn(
                    &Slot::default(),
                    async move { Message::Started(work.await) },
                );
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
        for effect in plan(Step::LabelChecked(start)) {
            if effect == Effect::StartWithDefault {
                let label = match &default {
                    DefaultLabel::Label(label) => Some(label.clone()),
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

    /// The label of the new download was picked: row `0` is the default group
    /// and row `n` the label at position `n - 1`; `remember` says whether
    /// the box to keep it as the default label was checked.
    pub fn pick_download_label(&mut self, row: usize, remember: bool) {
        let Some(Sheet::DownloadLabel { labels }) = &self.sheet else {
            return;
        };
        let Ok(label) = label_of(labels, row) else {
            return;
        };
        self.sheet = None;
        for effect in plan(Step::LabelPicked { remember }) {
            if effect == Effect::StartWithPicked {
                self.start(label.clone());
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
        self.changes.bump();
    }

    pub(super) fn start(&mut self, label: Option<String>) {
        let Some(gallery) = self.gallery.clone() else {
            return;
        };
        let work = self.downloads.start(gallery, label);
        self.scope.spawn(
            &Slot::default(),
            async move { Message::Started(work.await) },
        );
    }
}
