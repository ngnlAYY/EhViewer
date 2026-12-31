//! Adding galleries to the downloads, and what a newer version takes over from
//! an earlier download.

use std::sync::Arc;

use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_domain::entry_actions::{DefaultLabel as Default, Start, default_start, partition};
use ehviewer_effects::request::{Permission, Request};
use ehviewer_screen_rules::common_operations::{Action as Step, Effect, LabelStart, update};

use super::{GalleryActions, Message, Notice, PERMISSION_TAG, Plan, Replacing, Sheet, label_of};
use crate::env::DefaultLabel;
use crate::navigator::Command;

impl GalleryActions {
    /// Downloads `galleries`; an empty list does nothing.
    pub fn download(&mut self, galleries: Vec<GalleryItemSummary>) {
        self.request(galleries, None);
    }

    /// Downloads `newer` as the update of the download `earlier`, which is
    /// deleted or kept as `delete` says once the start has succeeded. A
    /// request that is dismissed or fails stores nothing.
    pub(crate) fn update(&mut self, newer: GalleryItemSummary, earlier: i64, delete: bool) {
        let plan = Plan {
            earlier,
            newer: newer.gallery_id,
            delete,
        };
        self.request(vec![newer], Some(plan));
    }

    fn request(&mut self, galleries: Vec<GalleryItemSummary>, plan: Option<Plan>) {
        if galleries.is_empty() {
            return;
        }
        self.single = match galleries.as_slice() {
            [gallery] => Some(gallery.gallery_id),
            _ => None,
        };
        self.favoring = None;
        self.downloading = galleries;
        self.planned = plan;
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
                self.start_in_order(&existing, None, None);
            } else if effect == Effect::CheckLabel {
                self.check_label();
            } else if effect == Effect::SayAdded {
                self.notice = Some(Notice::Added);
            }
        }
    }

    fn check_label(&mut self) {
        let labels = self.downloads.labels();
        // An earlier download's label stands in for the default, for a request
        // for one gallery; the label is checked only when it is new.
        let inherited = self
            .single
            .and_then(|newer| self.versions.inherited(newer).label);
        let (start, default) = if let Some(label) = inherited {
            (LabelStart::Default, label)
        } else {
            let default = self.downloads.options().default_label;
            let known = match &default {
                DefaultLabel::Ask => Default::Unset,
                DefaultLabel::Ungrouped => Default::Unlabeled,
                DefaultLabel::Label(label) => Default::Label {
                    exists: labels.contains(label),
                },
            };
            let start = match default_start(known, !labels.is_empty()) {
                Start::Ask => LabelStart::Ask,
                Start::Default => LabelStart::Default,
                Start::Unlabeled => LabelStart::Unlabelled,
            };
            let label = match default {
                DefaultLabel::Label(label) => Some(label),
                DefaultLabel::Ask | DefaultLabel::Ungrouped => None,
            };
            (start, label)
        };
        for effect in update(Step::LabelChecked(start)) {
            if effect == Effect::StartWithDefault {
                self.start(default.as_deref());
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

    pub(super) fn start(&mut self, label: Option<&str>) {
        let galleries = std::mem::take(&mut self.downloading);
        let newer = galleries
            .iter()
            .map(|gallery| gallery.gallery_id)
            .find(|gallery| self.single == Some(*gallery));
        self.start_in_order(&galleries, label, newer);
    }

    /// Asks about the download of an earlier version of `newer`, when there is
    /// one now that `newer` is in the list. A question not yet answered stays.
    pub(super) fn ask_replacement(&mut self, newer: i64) {
        if let Some((earlier, title)) = self.versions.inherited(newer).earlier {
            self.replacing.get_or_insert(Replacing {
                earlier,
                newer,
                title,
            });
        }
    }

    /// The question to show: the one about an earlier download, while nothing
    /// else is being asked.
    pub(super) fn replacing(&self) -> Option<&Replacing> {
        let free = self.sheet.is_none() && self.favoring.is_none() && !self.permission;
        self.replacing.as_ref().filter(|_| free)
    }

    /// [`Sheet::ReplaceEarlier`] was answered: with `delete` the earlier
    /// download and its files go once the newer one has finished, else it
    /// stays.
    pub fn answer_replacement(&mut self, delete: bool) {
        let Some(&Replacing { earlier, newer, .. }) = self.replacing() else {
            return;
        };
        self.replacing = None;
        let work = self.versions.answer_replacement(earlier, newer, delete);
        self.base
            .commit(async move { Message::Answered(work.await) });
        self.base.bump();
    }

    /// Starts `galleries` one after the other, so that they wait in the
    /// download list in the order they were chosen in, and reports the first
    /// failure.
    fn start_in_order(
        &mut self,
        galleries: &[GalleryItemSummary],
        label: Option<&str>,
        newer: Option<i64>,
    ) {
        let works: Vec<_> = galleries
            .iter()
            .map(|gallery| {
                self.downloads
                    .start(gallery.clone(), label.map(str::to_owned))
            })
            .collect();
        // The answer of the update dialog replaces the question.
        let plan = self
            .planned
            .take_if(|plan| {
                galleries
                    .iter()
                    .any(|gallery| gallery.gallery_id == plan.newer)
            })
            .map(|plan| (plan, Arc::clone(&self.versions)));
        let newer = newer.filter(|_| plan.is_none());
        self.base.commit(async move {
            let mut outcome = Ok(());
            for work in works {
                outcome = outcome.and(work.await);
            }
            if outcome.is_ok()
                && let Some((plan, versions)) = plan
                && let Err(failure) = versions
                    .answer_replacement(plan.earlier, plan.newer, plan.delete)
                    .await
            {
                return Message::Answered(Err(failure));
            }
            Message::Started(outcome, newer)
        });
    }
}
