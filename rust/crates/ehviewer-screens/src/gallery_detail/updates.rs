//! Newer versions of the shown gallery: the list the page shows of them, the
//! card that offers an update with its quick judgement, and the update dialog.

use std::collections::BTreeMap;

use ehviewer_domain::contracts::{GalleryDetailPage, GalleryVersionSummary};
use ehviewer_domain::download::DownloadState;
use ehviewer_domain::gallery_versions::{Depth, Reuse, VersionKey};

use super::{GalleryDetailModel, Shown, UpdateCard, UpdateKind};
use crate::env::DownloadEvent;
use crate::scope::{Scope, Slot};

/// The update the card offers.
pub(super) struct Updating {
    kind: UpdateKind,
    /// The downloaded gallery the update is from.
    earlier: i64,
    newer: VersionKey,
    reuse: Option<Reuse>,
    /// Whether the judgement ended, with a verdict or not.
    judged: bool,
    /// The judgement in flight; dropping it aborts it.
    work: Option<Scope<Option<Reuse>>>,
}

impl Updating {
    fn is_about(&self, kind: UpdateKind, earlier: i64, newer: &VersionKey) -> bool {
        self.kind == kind && self.earlier == earlier && self.newer == *newer
    }
}

impl GalleryDetailModel {
    /// What the card of the update says; `None` without one.
    pub(super) fn update_card(&self) -> Option<UpdateCard> {
        self.offer.as_ref().map(|offer| UpdateCard {
            kind: offer.kind,
            reuse: offer.reuse,
            checking: offer.work.is_some(),
        })
    }

    /// The page tokens the page's own previews hold, by page from zero.
    fn preview_tokens(&self) -> BTreeMap<i32, String> {
        let Shown::Detail(page) = &self.shown else {
            return BTreeMap::new();
        };
        page.previews
            .previews
            .iter()
            .filter(|preview| !preview.page_token.is_empty())
            .map(|preview| (preview.position, preview.page_token.clone()))
            .collect()
    }

    /// The newer versions of `page`, and the newest the host knows when the
    /// page lists none that new.
    fn newer_versions(&self, page: &GalleryDetailPage) -> Vec<GalleryVersionSummary> {
        let mut listed = page.detail.newer_versions.clone();
        if let Some(newest) = self
            .versions
            .newer(&[self.gallery_id])
            .remove(&self.gallery_id)
            && !listed
                .iter()
                .any(|version| version.gallery_id >= newest.gallery_id)
        {
            listed.push(GalleryVersionSummary {
                gallery_id: newest.gallery_id,
                token: newest.token,
                title: String::new(),
                posted: String::new(),
            });
        }
        listed
    }

    /// Which update the screen offers: from the gallery's own download to the
    /// newest version, or to the shown gallery from an earlier download.
    fn offered(&self) -> Option<(UpdateKind, i64, VersionKey)> {
        let Shown::Detail(page) = &self.shown else {
            return None;
        };
        if self.details.has_download(self.gallery_id) {
            let newest = self.newer.iter().max_by_key(|version| version.gallery_id)?;
            (!self.details.has_download(newest.gallery_id)).then(|| {
                let newer = VersionKey {
                    gallery_id: newest.gallery_id,
                    token: newest.token.clone(),
                };
                (UpdateKind::Downloaded, self.gallery_id, newer)
            })
        } else {
            let earlier = *self.versions.earlier_downloads(self.gallery_id).first()?;
            let newer = VersionKey {
                gallery_id: self.gallery_id,
                token: page.detail.gallery_info.token.clone(),
            };
            Some((UpdateKind::Earlier, earlier, newer))
        }
    }

    /// Reads the newer versions and the downloads again: the list, the card
    /// and the judgement it needs.
    pub(super) fn refresh_update(&mut self) {
        let newer = match &self.shown {
            Shown::Detail(page) => self.newer_versions(page),
            _ => Vec::new(),
        };
        if newer != self.newer {
            self.newer = newer;
            self.base.bump();
        }
        match self.offered() {
            Some((kind, earlier, newer)) => {
                let mut offer = match self.offer.take() {
                    Some(offer) if offer.is_about(kind, earlier, &newer) => offer,
                    _ => {
                        self.base.bump();
                        Updating {
                            kind,
                            earlier,
                            newer,
                            reuse: None,
                            judged: false,
                            work: None,
                        }
                    }
                };
                self.judge_offer(&mut offer);
                self.offer = Some(offer);
            }
            None => {
                if self.offer.take().is_some() {
                    self.base.bump();
                }
            }
        }
    }

    /// Judges the offered update with the quick depth, once the earlier
    /// download neither waits nor runs.
    fn judge_offer(&mut self, offer: &mut Updating) {
        let busy = self
            .details
            .download(offer.earlier)
            .is_some_and(|download| {
                matches!(
                    download.state,
                    DownloadState::Waiting | DownloadState::Downloading
                )
            });
        let known = self.preview_tokens();
        let pages = self
            .summary()
            .map(|gallery| gallery.page_count)
            .and_then(|pages| usize::try_from(pages).ok())
            .filter(|&pages| pages > 0);
        if busy {
            // The pages the download holds are about to change.
            if offer.work.is_some() || offer.judged {
                offer.work = None;
                offer.reuse = None;
                offer.judged = false;
                self.base.bump();
            }
            return;
        }
        if offer.judged || offer.work.is_some() {
            return;
        }
        // The page's tokens and count are of the shown gallery only.
        let (pages, known) = if offer.newer.gallery_id == self.gallery_id {
            (pages, known)
        } else {
            (None, BTreeMap::new())
        };
        let asked = self
            .versions
            .judge(offer.newer.clone(), pages, known, Depth::Quick);
        let mut work = Scope::new(self.handle.clone());
        let _ = work.spawn(&Slot::default(), async move { asked.await.ok() });
        offer.work = Some(work);
        self.base.bump();
    }

    /// Takes the judgement and the dialog's result that arrived.
    pub(super) fn pump_updates(&mut self) {
        if let Some(offer) = &mut self.offer
            && let Some(work) = &mut offer.work
            && let Some(reuse) = work.try_next()
        {
            offer.work = None;
            offer.reuse = reuse;
            offer.judged = true;
            self.base.bump();
        }
        if let Some(judged) = self.update.pump()
            && let Some(offer) = &mut self.offer
            && offer.earlier == judged.earlier
            && offer.newer == judged.newer
        {
            offer.work = None;
            offer.reuse = Some(judged.reuse);
            offer.judged = true;
            self.base.bump();
        }
    }

    /// Follows a change of the downloads that can move the card.
    pub(super) fn downloads_moved(&mut self, event: &DownloadEvent) {
        match event {
            DownloadEvent::Removed(item) => {
                if self.update.earlier() == Some(item.gid()) {
                    self.update.close();
                }
            }
            DownloadEvent::Changed(item) => {
                let gallery_id = item.gid();
                let concerned = gallery_id == self.gallery_id
                    || self
                        .newer
                        .iter()
                        .any(|version| version.gallery_id == gallery_id)
                    || self
                        .offer
                        .as_ref()
                        .is_some_and(|offer| offer.earlier == gallery_id);
                if !concerned {
                    return;
                }
            }
            DownloadEvent::Started(_)
            | DownloadEvent::Finished(_)
            | DownloadEvent::Cancelled(_) => {}
            DownloadEvent::Progress(_) | DownloadEvent::Fatal(_) => return,
        }
        self.refresh_update();
    }

    /// The button of the update card: opens the update dialog.
    pub fn open_update(&mut self) {
        let known = self.preview_tokens();
        let Some(offer) = &self.offer else {
            return;
        };
        let known = if offer.newer.gallery_id == self.gallery_id {
            known
        } else {
            BTreeMap::new()
        };
        self.update.open(offer.earlier, offer.newer.clone(), known);
    }
}
