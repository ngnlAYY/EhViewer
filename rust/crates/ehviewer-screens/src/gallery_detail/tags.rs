//! The tag menu, the similar galleries search and the facts the information
//! sheet lists.

use ehviewer_domain::contracts::{GalleryDetail, GalleryTagGroup};
use ehviewer_domain::gallery_rules::extract_gallery_title;
use ehviewer_effects::request::Request as Platform;
use ehviewer_net::gallery::GallerySite;
use ehviewer_net::gallery::request::{Navigation, navigation_url};

use super::view::{Dialog, Notice, open_reader};
use super::{GalleryDetailModel, Shown, list};
use crate::navigator::Command;

/// The mode code of the galleries of one uploader.
const UPLOADER: i32 = 1;
/// The mode code of the galleries of one tag.
const TAG: i32 = 2;
/// The mode code of the search for words.
const NORMAL: i32 = 0;

/// The namespaces whose first tag names the artist of the gallery.
const ARTISTS: [&str; 2] = ["artist", "cosplayer"];

/// The first tag of the artist or cosplayer group, as `namespace:text`.
fn artist_tag(groups: &[GalleryTagGroup]) -> Option<String> {
    groups
        .iter()
        .find(|group| ARTISTS.contains(&group.namespace.as_str()))
        .and_then(|group| {
            group
                .tags
                .first()
                .map(|tag| format!("{}:{}", group.namespace, tag.text))
        })
}

impl GalleryDetailModel {
    /// The link of the gallery's detail page.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    /// The link of the gallery's torrent list.
    #[must_use]
    pub fn torrent_url(&self) -> String {
        let site = if self.lists.ex_hentai() {
            GallerySite::ExHentai
        } else {
            GallerySite::Public
        };
        navigation_url(
            site,
            &Navigation::Torrent {
                gid: self.gallery_id,
                token: self.token.clone(),
            },
        )
    }

    /// Whether titles show in Japanese where the gallery has one.
    #[must_use]
    pub fn japanese_title(&self) -> bool {
        self.lists.display().japanese_title
    }

    /// Copies `text` to the clipboard.
    pub fn copy_text(&mut self, text: &str) {
        self.command(Platform::CopyText {
            text: text.to_owned(),
            sensitive: false,
        });
        self.changes.bump();
    }

    /// Copies the gallery link `url`: the clipboard check does not offer it
    /// back.
    pub fn copy_link(&mut self, url: &str) {
        self.details.remember_link(url);
        self.copy_text(url);
    }

    /// A preview was tapped: opens the reader at `position`.
    pub fn open_page(&mut self, position: i32) {
        if let Shown::Detail(page) = &self.shown {
            let command = open_reader(&page.detail.gallery_info, position);
            self.commands.push(command);
            self.changes.bump();
        }
    }

    /// The loaded page's gallery metadata.
    #[must_use]
    pub fn detail(&self) -> Option<&GalleryDetail> {
        match &self.shown {
            Shown::Detail(page) => Some(&page.detail),
            _ => None,
        }
    }

    /// The translated namespace and tag of a `namespace:tag` keyword, when
    /// translations are shown and the dictionary is loaded.
    #[must_use]
    pub fn translate_tag(&self, keyword: &str) -> Option<(String, String)> {
        self.lists.translate_tag(keyword)
    }

    /// The tag menu's definition entry: opens the wiki page of `tag`, the
    /// text after the namespace.
    pub fn tag_definition(&mut self, tag: &str) {
        let raw = tag.split_once(':').map_or(tag, |(_, raw)| raw);
        let url = navigation_url(
            GallerySite::Public,
            &Navigation::TagDefinition {
                tag: raw.to_owned(),
            },
        );
        self.command(Platform::OpenUrl(url));
        self.changes.bump();
    }

    /// The tag menu's blocker entry: asks to filter out the galleries with
    /// `tag`.
    pub fn block_tag(&mut self, tag: &str) {
        if matches!(self.shown, Shown::Detail(_)) {
            self.dialog = Some(Dialog::FilterTag {
                tag: tag.to_owned(),
            });
            self.changes.bump();
        }
    }

    /// The tag blocker was confirmed.
    pub(super) fn filter_tag_confirmed(&mut self, tag: &str) {
        match self.details.filter_tag(tag) {
            Ok(()) => self.notice = Some(Notice::FilterAdded),
            Err(failure) => log::error!("tag filter: {failure}"),
        }
        self.changes.bump();
    }

    /// The similar button: searches the title's words, else lists the first
    /// artist's galleries, else the uploader's.
    pub fn similar(&mut self) {
        let Shown::Detail(page) = &self.shown else {
            return;
        };
        let info = &page.detail.gallery_info;
        let destination = if let Some(words) = extract_gallery_title(Some(&info.title)) {
            Some(list(NORMAL, -1, Some(format!("\"{words}\""))))
        } else if let Some(tag) = artist_tag(&page.tag_groups) {
            Some(list(TAG, -1, Some(tag)))
        } else {
            info.uploader
                .clone()
                .map(|uploader| list(UPLOADER, -1, Some(uploader)))
        };
        if let Some(destination) = destination {
            self.commands.push(Command::Navigate {
                destination,
                single_top: false,
            });
        }
        self.changes.bump();
    }
}
