//! Importing download directories that already exist under the download
//! root into the list, for example after the application was reinstalled.

use std::collections::HashSet;
use std::sync::Arc;

use ehviewer_domain::comic_info::{ComicInfo, decode_xml};
use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_domain::download::DownloadState;
use ehviewer_domain::download_files::page_filename;
use ehviewer_domain::entry_actions::NOT_FAVORITED;
use ehviewer_domain::spider_info::SpiderInfo;
use ehviewer_domain::thumbnail_flow::local_cover_key;
use ehviewer_net::gallery::list::gallery_key;
use ehviewer_spider::Directory;
use ehviewer_storage::downloads::{self, Dirname};
use ehviewer_storage::library::{self, Gallery};

use super::{Library, artist_rows, ordering};
use crate::archive::{self, COMIC_INFO_FILE, SPIDER_INFO_FILE};
use crate::error::Error;
use crate::event::Event;
use crate::item::Item;

impl Library {
    /// Imports the download directories under the download root that hold
    /// `.ehviewer`, `ComicInfo.xml` or a complete `<gid>.cbz` or `<gid>.zip`
    /// archive. The gallery id and token come from the metadata, else from the
    /// gallery URL in `ComicInfo.xml`; the id else from the `<gid>-<title>`
    /// directory name. Skipped are listed galleries, listed directories and
    /// those of downloads removed with their files kept. Returns how many
    /// downloads were imported.
    ///
    /// # Errors
    /// [`Error::Io`] when the download root or a directory cannot be listed,
    /// and the database error when a row cannot be stored. What was stored
    /// before the failure stays imported.
    pub fn import_existing_downloads(&self) -> Result<usize, Error> {
        self.recover_local_covers()?;
        let mut imported = Vec::new();
        let outcome = self.import_directories(&mut imported);
        // Ordered once for all imports, before any is announced.
        if !imported.is_empty() {
            let settings = self.settings();
            {
                let mut lists = self.lists();
                if let Ok(settings) = &settings {
                    ordering::arrange(&mut lists.items, *settings);
                }
                lists.rebuild_index();
            }
            for item in &imported {
                self.emit(&Event::Changed(Arc::clone(item)));
            }
            settings?;
        }
        outcome.map(|()| imported.len())
    }

    /// Stores each importable directory and appends its download to the list
    /// and to `imported`.
    fn import_directories(&self, imported: &mut Vec<Arc<Item>>) -> Result<(), Error> {
        let names = self.location.directories()?;
        // A stored name marks a directory that is listed or was removed from
        // the list with its files kept.
        let stored = self.write(|database| downloads::dirnames(database))?;
        let mut known: HashSet<String> = stored.into_iter().map(|row| row.dirname).collect();
        known.extend(
            self.lists()
                .items
                .iter()
                .filter_map(|item| item.dirname.clone()),
        );
        for dirname in names {
            if known.contains(&dirname) {
                continue;
            }
            let Some(directory) = self.location.directory(&dirname, false)? else {
                continue;
            };
            let Some(mut item) = self.imported_item(&dirname, directory.as_ref()) else {
                continue;
            };
            let gid = item.gid();
            // The lists stay locked from the check to the push, so the gallery
            // is not listed or written by another change in between.
            let mut lists = self.lists();
            if lists.contains(gid) {
                continue;
            }
            self.write(|database| {
                if let Some(stored) = library::gallery(database, gid)? {
                    item.gallery = filled(stored, item.gallery.clone());
                }
                downloads::put_download_info_keeping_favorite(database, &item.to_row())?;
                let artists = artist_rows(gid, &item.artists);
                downloads::put_download_artists(database, gid, &artists)?;
                // Last: a stored name marks the directory as imported, and one
                // whose rows were not all stored is imported again.
                let directory_row = Dirname {
                    gid,
                    dirname: dirname.clone(),
                };
                downloads::put_dirname(database, &directory_row)
            })?;
            imported.push(Arc::new(item.clone()));
            lists.push(item);
        }
        Ok(())
    }

    fn recover_local_covers(&self) -> Result<(), Error> {
        let uncovered: Vec<(i64, String)> = self
            .lists()
            .items
            .iter()
            .filter(|item| item.gallery.thumb_key.as_deref().is_none_or(str::is_empty))
            .filter_map(|item| Some((item.gid(), item.dirname.clone()?)))
            .collect();
        for (gid, dirname) in uncovered {
            let Some(directory) = self.location.directory(&dirname, false)? else {
                continue;
            };
            let extension = cover_extension(directory.as_ref()).or_else(|| {
                archive::write_archive_cover(directory.as_ref(), gid)
                    .ok()
                    .flatten()
            });
            let Some(extension) = extension else {
                continue;
            };
            match self.set_thumbnail_key(gid, &local_cover_key(gid, &extension)) {
                // The download may have left the list while its directory was
                // read.
                Ok(()) | Err(Error::InvalidInput) => {}
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }

    fn imported_item(&self, dirname: &str, directory: &dyn Directory) -> Option<Item> {
        let spider = directory
            .read_file(SPIDER_INFO_FILE)
            .ok()
            .and_then(|bytes| SpiderInfo::from_file(&bytes).ok())
            .filter(|info| info.gid > 0);
        let comic = directory
            .read_file(COMIC_INFO_FILE)
            .ok()
            .and_then(|bytes| decode_xml(&bytes).ok());
        let has_metadata = spider.is_some() || comic.is_some();
        if !has_metadata {
            let gid = gid_from_dirname(dirname)?;
            archive::find_archive(directory, gid).ok().flatten()?;
        }
        let (gid, token) = identity(dirname, spider.as_ref(), comic.as_ref())?;
        let (pages, finished) = stored_pages(directory, gid, spider.as_ref(), comic.as_ref());
        if !has_metadata && !finished {
            return None;
        }
        let cover = cover_extension(directory)
            .or_else(|| archive::write_archive_cover(directory, gid).ok().flatten());
        let thumbnail_key =
            cover.map_or_else(String::new, |extension| local_cover_key(gid, &extension));
        let (summary, tags, artists) =
            summary_from(dirname, gid, token, pages, thumbnail_key, comic.as_ref());
        let mut item = Item::new(&summary, dirname.to_owned(), None, self.now_millis());
        item.gallery.simple_tags = tags;
        item.artists = artists;
        item.state = if finished {
            DownloadState::Finished
        } else {
            DownloadState::None
        };
        Some(item)
    }
}

/// The row history or a local favorite keeps may hold more than a directory
/// tells: `stored` with each column it leaves empty taken from `found`; the
/// favorite slot is the stored one. The page count is the directory's where it
/// has one, as that is what the download holds, and the stored one is what the
/// site last showed.
fn filled(stored: Gallery, found: Gallery) -> Gallery {
    fn text(stored: Option<String>, found: Option<String>) -> Option<String> {
        match stored {
            Some(stored) if !stored.is_empty() => Some(stored),
            empty => found.filter(|found| !found.is_empty()).or(empty),
        }
    }
    Gallery {
        gid: stored.gid,
        token: if stored.token.is_empty() {
            found.token
        } else {
            stored.token
        },
        title: text(stored.title, found.title),
        title_jpn: text(stored.title_jpn, found.title_jpn),
        thumb_key: text(stored.thumb_key, found.thumb_key),
        category: if stored.category == 0 {
            found.category
        } else {
            stored.category
        },
        posted: text(stored.posted, found.posted),
        uploader: text(stored.uploader, found.uploader),
        rating: if stored.rating > 0.0 {
            stored.rating
        } else {
            found.rating
        },
        simple_tags: stored
            .simple_tags
            .filter(|tags| !tags.is_empty())
            .or(found.simple_tags),
        pages: if found.pages > 0 {
            found.pages
        } else {
            stored.pages
        },
        simple_language: text(stored.simple_language, found.simple_language),
        favorite_slot: stored.favorite_slot,
    }
}

fn identity(
    dirname: &str,
    spider: Option<&SpiderInfo>,
    comic: Option<&ComicInfo>,
) -> Option<(i64, String)> {
    let web = comic
        .and_then(|info| info.web.as_deref())
        .and_then(gallery_key);
    let gid = spider
        .map(|info| info.gid)
        .or_else(|| web.as_ref().map(|(gid, _)| *gid))
        .or_else(|| gid_from_dirname(dirname))?;
    if gid <= 0 {
        return None;
    }
    let token = spider
        .filter(|info| info.gid == gid && !info.token.is_empty())
        .map(|info| info.token.clone())
        .or_else(|| {
            web.filter(|(web_gid, token)| *web_gid == gid && !token.is_empty())
                .map(|(_, token)| token)
        })
        .unwrap_or_default();
    Some((gid, token))
}

fn stored_pages(
    directory: &dyn Directory,
    gid: i64,
    spider: Option<&SpiderInfo>,
    comic: Option<&ComicInfo>,
) -> (i32, bool) {
    let declared_pages = comic.map_or(0, |info| info.page_count).max(0);
    let spider_pages = spider.map_or(0, |info| info.pages).max(0);
    let archived_pages = archive::archived_pages(directory, gid)
        .ok()
        .flatten()
        .and_then(|count| i32::try_from(count).ok());
    let declared = if declared_pages > 0 {
        declared_pages
    } else {
        spider_pages
    };
    let pages = if declared > 0 {
        declared
    } else {
        archived_pages.unwrap_or(0)
    };
    let finished = pages > 0
        && (archived_pages == Some(pages)
            || usize::try_from(pages)
                .is_ok_and(|count| archive::page_files(directory, count).is_ok()));
    (pages, finished)
}

fn summary_from(
    dirname: &str,
    gid: i64,
    token: String,
    pages: i32,
    thumbnail_key: String,
    comic: Option<&ComicInfo>,
) -> (GalleryItemSummary, Option<Vec<String>>, Vec<String>) {
    let title = comic
        .and_then(|info| info.series.as_deref())
        .filter(|title| !title.is_empty())
        .map_or_else(|| title_from_dirname(dirname), str::to_owned);
    let title_japanese = comic
        .and_then(|info| info.alternate_series.clone())
        .filter(|title| !title.trim().is_empty());
    let tags = comic.and_then(|info| info.simple_tags.clone());
    let artists = comic
        .and_then(|info| info.penciller.clone())
        .unwrap_or_default();
    let language = comic.and_then(|info| info.language_iso.clone());
    let rating = comic
        .and_then(|info| info.community_rating.as_deref())
        .and_then(|text| text.parse::<f32>().ok())
        .filter(|rating| rating.is_finite())
        .unwrap_or(0.0);
    let summary = GalleryItemSummary {
        gallery_id: gid,
        title,
        token,
        title_japanese,
        thumbnail_key,
        category: 0,
        posted: String::new(),
        uploader: None,
        disowned: false,
        rating,
        rated: false,
        tags: tags.clone().unwrap_or_default(),
        page_count: pages,
        thumbnail_width: 0,
        thumbnail_height: 0,
        language,
        favorite_slot: NOT_FAVORITED,
        favorite_name: None,
        favorite_note: None,
    };
    (summary, tags, artists)
}

fn cover_extension(directory: &dyn Directory) -> Option<String> {
    let mut names = directory.names().ok()?;
    names.sort();
    names
        .iter()
        .find_map(|name| {
            let extension = name.strip_prefix("thumb.")?;
            archive::is_extension(extension).then(|| extension.to_owned())
        })
        .or_else(|| {
            let prefix = page_filename(0, '0', "").ok()?;
            names.iter().find_map(|name| {
                if std::path::Path::new(name)
                    .extension()
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("tmp"))
                {
                    return None;
                }
                let extension = name.strip_prefix(&prefix)?;
                archive::is_extension(extension).then(|| extension.to_owned())
            })
        })
}

fn gid_from_dirname(dirname: &str) -> Option<i64> {
    let prefix = dirname
        .split_once('-')
        .map_or(dirname, |(gid, _)| gid)
        .trim();
    prefix.parse::<i64>().ok().filter(|gid| *gid > 0)
}

fn title_from_dirname(dirname: &str) -> String {
    dirname
        .split_once('-')
        .map_or(dirname, |(_, title)| title)
        .to_owned()
}
