//! The torrent and archive lists: the buttons of the body, the lists' dialogs
//! and what picking a row asks of the platform.

use std::sync::Arc;

use ehviewer_domain::contracts::{ArchiveListPage, ArchiveOption};
use ehviewer_domain::display_rules::{ArchiveCost, ArchiveFacts, ArchiveName, archive_options};
use ehviewer_domain::file_rules::{archive_name, archive_public_path};
use ehviewer_domain::gallery_rules::suitable_title;
use ehviewer_effects::request::Request as Platform;
use ehviewer_net::gallery::GallerySite;
use ehviewer_net::gallery::request::{Navigation, navigation_url};
use ehviewer_screen_rules::gallery_transfers::{self as steps, Action, Effect, magnet_link};

use super::view::{ArchiveLabel, ArchiveRow, CostLabel, Dialog, Notice};
use super::{GalleryDetailModel, Message, Shown};
use crate::env::{Failure, Torrents, Transfers};
use crate::navigator::{Answer, Tag};

/// The media type of an archive the site offers.
const SITE_ZIP_MIME: &str = "application/zip";

/// What an opened address is, to follow up on how it went.
enum Opening {
    Magnet(String),
    Archive { url: String, name: String },
    Download,
}

/// The state of the torrent and archive lists.
pub(super) struct Transfer {
    port: Arc<dyn Transfers>,
    /// The first read of each list, a failure included, until the page is
    /// replaced.
    torrents: Option<Result<Torrents, Failure>>,
    archives: Option<Result<ArchiveListPage, Failure>>,
    opening: Vec<(Tag, Opening)>,
    /// Whether the torrents are being read.
    reading_torrents: bool,
    /// Whether the archive options are being read.
    reading_archives: bool,
}

impl Transfer {
    pub(super) fn new(port: Arc<dyn Transfers>) -> Self {
        Self {
            port,
            torrents: None,
            archives: None,
            opening: Vec::new(),
            reading_torrents: false,
            reading_archives: false,
        }
    }

    /// Whether a list is being read.
    pub(super) const fn loading_list(&self) -> bool {
        self.reading_torrents || self.reading_archives
    }

    /// Forgets the lists read for a page that was replaced.
    pub(super) fn forget(&mut self) {
        self.torrents = None;
        self.archives = None;
    }
}

impl GalleryDetailModel {
    /// The torrent button.
    pub fn torrents_tapped(&mut self) {
        let Shown::Detail(page) = &self.shown else {
            return;
        };
        let count = page.detail.torrent_count;
        for effect in steps::update(Action::TorrentsPicked { count }) {
            match effect {
                Effect::SayNoTorrents => self.notice = Some(Notice::NoTorrents),
                Effect::LoadTorrents => self.load_torrents(),
                _ => {}
            }
        }
        self.base.bump();
    }

    fn load_torrents(&mut self) {
        if let Some(read) = &self.transfer.torrents {
            match read.clone() {
                Ok(_) => self.torrents_listed(),
                Err(failure) => self.transfer_failed(failure),
            }
            return;
        }
        self.transfer.reading_torrents = true;
        let work = self
            .transfer
            .port
            .torrents(self.gallery_id, self.token.clone());
        self.base.spawn(&self.slots.torrents, async move {
            Message::Torrents(work.await)
        });
    }

    /// The torrents arrived.
    pub(super) fn torrents_read(&mut self, result: Result<Torrents, Failure>) {
        self.transfer.reading_torrents = false;
        self.transfer.torrents = Some(result.clone());
        match result {
            Ok(_) => self.torrents_listed(),
            Err(failure) => self.transfer_failed(failure),
        }
    }

    fn torrents_listed(&mut self) {
        let Some(Ok(torrents)) = &self.transfer.torrents else {
            return;
        };
        let empty = torrents.torrents.is_empty();
        for effect in steps::update(Action::TorrentsLoaded { empty }) {
            match effect {
                Effect::SayNoTorrents => self.notice = Some(Notice::NoTorrents),
                Effect::ShowTorrents => {
                    self.dialog = Some(Dialog::Torrents {
                        torrents: torrents.torrents.clone(),
                    });
                }
                _ => {}
            }
        }
    }

    /// The torrent at `index` of the shown list was picked: its magnet link
    /// opens in the application that takes it.
    pub fn torrent_chosen(&mut self, index: usize) {
        let (Some(Dialog::Torrents { torrents }), Some(Ok(read))) =
            (&self.dialog, &self.transfer.torrents)
        else {
            return;
        };
        let Some(torrent) = torrents.get(index).cloned() else {
            return;
        };
        let tracker = navigation_url(
            GallerySite::Public,
            &Navigation::Tracker {
                gid: self.gallery_id,
                key: read.key.clone(),
            },
        );
        let link = magnet_link(&torrent.info_hash, &torrent.name, &tracker);
        self.dialog = None;
        if steps::update(Action::TorrentChosen).contains(&Effect::OpenMagnet) {
            let tag = self.base.ask(Platform::OpenWith {
                url: link.clone(),
                mime: None,
            });
            self.transfer
                .opening
                .push((tag, Opening::Magnet(link.clone())));
        }
        self.base.bump();
    }

    /// The archive button.
    pub fn archives_tapped(&mut self) {
        let Shown::Detail(page) = &self.shown else {
            return;
        };
        let guest = page.detail.api_uid < 0;
        for effect in steps::update(Action::ArchivesPicked { guest }) {
            match effect {
                Effect::SaySignInFirst => self.notice = Some(Notice::SignInFirst),
                Effect::LoadArchives => self.load_archives(),
                _ => {}
            }
        }
        self.base.bump();
    }

    fn load_archives(&mut self) {
        if let Some(read) = &self.transfer.archives {
            match read.clone() {
                Ok(_) => self.archives_listed(),
                Err(failure) => self.transfer_failed(failure),
            }
            return;
        }
        self.transfer.reading_archives = true;
        let work = self
            .transfer
            .port
            .archives(self.gallery_id, self.token.clone());
        self.base.spawn(&self.slots.archives, async move {
            Message::Archives(work.await)
        });
    }

    /// The archive options arrived.
    pub(super) fn archives_read(&mut self, result: Result<ArchiveListPage, Failure>) {
        self.transfer.reading_archives = false;
        self.transfer.archives = Some(result.clone());
        match result {
            Ok(_) => self.archives_listed(),
            Err(failure) => self.transfer_failed(failure),
        }
    }

    fn archives_listed(&mut self) {
        let Some(Ok(page)) = &self.transfer.archives else {
            return;
        };
        let empty = page.options.is_empty();
        for effect in steps::update(Action::ArchivesLoaded { empty }) {
            match effect {
                Effect::SayNoArchives => self.notice = Some(Notice::NoArchives),
                Effect::ShowArchives => self.dialog = Some(archive_dialog(page)),
                _ => {}
            }
        }
    }

    /// The archive option `source` (its index among the options of the shown
    /// list) was picked: the site is asked for it.
    pub fn archive_chosen(&mut self, source: usize) {
        if !matches!(self.dialog, Some(Dialog::Archives { .. })) {
            return;
        }
        let Some(option) = self
            .transfer
            .archives
            .as_ref()
            .and_then(|read| read.as_ref().ok())
            .and_then(|page| page.options.get(source).cloned())
        else {
            return;
        };
        self.dialog = None;
        if steps::update(Action::ArchiveChosen).contains(&Effect::RequestArchive) {
            self.request_archive(option);
        }
        self.base.bump();
    }

    fn request_archive(&mut self, option: ArchiveOption) {
        let work = self
            .transfer
            .port
            .request_archive(self.gallery_id, self.token.clone(), option);
        // Each choice has reached the site, so each answer is delivered while the
        // screen lives.
        self.base
            .detach(async move { Message::ArchiveRequested(work.await) });
    }

    /// The site answered the archive request.
    pub(super) fn archive_requested(&mut self, result: Result<Option<String>, Failure>) {
        let address = match result {
            Ok(address) => address,
            Err(failure) => return self.transfer_failed(failure),
        };
        let name = self.archive_file_name();
        for effect in steps::update(Action::ArchiveRequested {
            address: address.is_some(),
        }) {
            match (effect, &address) {
                (Effect::OpenArchive, Some(url)) => {
                    let tag = self.base.ask(Platform::OpenWith {
                        url: url.clone(),
                        mime: Some(SITE_ZIP_MIME.to_owned()),
                    });
                    let opening = Opening::Archive {
                        url: url.clone(),
                        name: name.clone(),
                    };
                    self.transfer.opening.push((tag, opening));
                }
                (Effect::SayArchiveStarted, _) => self.notice = Some(Notice::ArchiveStarted),
                _ => {}
            }
        }
    }

    /// The name of the archive of the shown gallery.
    fn archive_file_name(&self) -> String {
        let shown = self.summary();
        let title = suitable_title(
            shown.map(|gallery| gallery.title.as_str()),
            shown.and_then(|gallery| gallery.title_japanese.as_deref()),
            self.transfer.port.prefers_japanese_title(),
        );
        archive_name(self.gallery_id, title)
    }

    fn transfer_failed(&mut self, failure: Failure) {
        if steps::update(Action::Failed).contains(&Effect::SayFailed) {
            self.notice = Some(Notice::TransferFailed(failure));
        }
    }

    /// The platform answered an address the model opened; `false` when the
    /// tag is not one of its own.
    pub(super) fn opened(&mut self, tag: Tag, answer: &Answer) -> bool {
        let Some(at) = self
            .transfer
            .opening
            .iter()
            .position(|(own, _)| *own == tag)
        else {
            return false;
        };
        let (_, opening) = self.transfer.opening.remove(at);
        let taken = matches!(answer, Answer::Done);
        let action = match &opening {
            Opening::Magnet(_) | Opening::Download if taken => None,
            Opening::Magnet(_) => Some(Action::MagnetNotOpened),
            Opening::Archive { .. } => Some(Action::ArchiveOpened { taken }),
            Opening::Download => Some(Action::ArchiveQueueFailed),
        };
        for effect in action.into_iter().flat_map(steps::update) {
            self.follow_up(effect, &opening);
        }
        if taken && !matches!(opening, Opening::Magnet(_)) {
            self.archive_delivered();
        }
        self.base.bump();
        true
    }

    /// An application took the archive's address or the download manager
    /// queued it.
    fn archive_delivered(&mut self) {
        let metadata = self.transfer.port.archive_metadata();
        if steps::update(Action::ArchiveDelivered { metadata })
            .contains(&Effect::WriteArchiveMetadata)
        {
            self.write_archive_metadata();
        }
    }

    /// The gallery's metadata file was written, or not.
    pub(super) fn archive_metadata_written(&mut self, result: Result<(), Failure>) {
        if let Err(failure) = result {
            self.transfer_failed(failure);
        }
    }

    fn write_archive_metadata(&mut self) {
        let Shown::Detail(page) = &self.shown else {
            return;
        };
        let work = self
            .transfer
            .port
            .write_archive_metadata(page.detail.gallery_info.clone(), page.tag_groups.clone());
        self.base.spawn(&self.slots.metadata, async move {
            Message::ArchiveMetadata(work.await)
        });
    }

    fn follow_up(&mut self, effect: Effect, opening: &Opening) {
        let request = match (effect, opening) {
            (Effect::CopyMagnet, Opening::Magnet(link)) => Platform::CopyText {
                text: link.clone(),
                sensitive: false,
            },
            (Effect::CopyArchiveName, Opening::Archive { name, .. }) => Platform::CopyText {
                text: name.clone(),
                sensitive: false,
            },
            (Effect::DownloadArchive, Opening::Archive { url, name }) => {
                let Ok(path) = archive_public_path(name) else {
                    self.notice = Some(Notice::ArchiveDownloadFailed);
                    return;
                };
                let request = Platform::QueueDownload {
                    url: url.clone(),
                    path,
                };
                let tag = self.base.ask(request);
                self.transfer.opening.push((tag, Opening::Download));
                return;
            }
            (Effect::SayArchiveDownloadFailed, _) => {
                self.notice = Some(Notice::ArchiveDownloadFailed);
                return;
            }
            _ => return,
        };
        self.base.ask(request);
    }
}

/// The archive options as the dialog lists them: the regular ones, then the
/// H@H ones, each as the domain names them.
fn archive_dialog(page: &ArchiveListPage) -> Dialog {
    let facts: Vec<ArchiveFacts<'_>> = page
        .options
        .iter()
        .map(|option| ArchiveFacts {
            hath: option.is_hath,
            res: &option.resolution,
            cost: &option.cost,
        })
        .collect();
    let layout = archive_options(&facts);
    let mut rows: Vec<ArchiveRow> = layout
        .choices
        .iter()
        .map(|choice| {
            let option = &page.options[choice.source];
            ArchiveRow {
                source: choice.source,
                name: match choice.name {
                    ArchiveName::Original => ArchiveLabel::Original,
                    ArchiveName::Resample => ArchiveLabel::Resample,
                    ArchiveName::Server => ArchiveLabel::Server(option.name.clone()),
                },
                cost: match choice.cost {
                    ArchiveCost::Free => CostLabel::Free,
                    ArchiveCost::Server => CostLabel::Text(option.cost.clone()),
                },
                size: option.size.clone(),
            }
        })
        .collect();
    let hath = rows.split_off(layout.regular);
    Dialog::Archives {
        funds: page.funds.clone(),
        regular: rows,
        hath,
    }
}
