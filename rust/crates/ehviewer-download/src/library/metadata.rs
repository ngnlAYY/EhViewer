//! Filling the missing pages, tags and artists of downloads from the files of
//! their download directories.

use std::sync::Arc;

use ehviewer_domain::comic_info::decode_xml;
use ehviewer_domain::download_metadata::{
    ComicFacts, Observation, Patch, Snapshot, plan_patches, plan_reads,
};
use ehviewer_domain::spider_info::SpiderInfo;
use ehviewer_spider::Directory;
use ehviewer_storage::downloads;
use ehviewer_storage::library;

use super::{Library, artist_rows};
use crate::archive::{COMIC_INFO_FILE, SPIDER_INFO_FILE};
use crate::error::Error;
use crate::event::Event;
use crate::item::Item;

/// The most downloads one refresh step reads.
const BATCH: usize = 32;

/// What a refresh step knew of a download when it read the files.
pub(super) struct Pinned {
    item: Item,
}

impl Pinned {
    #[cfg(test)]
    pub(super) fn new(item: Item) -> Self {
        Self { item }
    }

    /// Whether the download in the list still has the fields that were read.
    fn is_current(&self, current: Option<&Item>) -> bool {
        current.is_some_and(|current| {
            current.gid() == self.item.gid()
                && current.gallery.pages == self.item.gallery.pages
                && current.gallery.simple_tags == self.item.gallery.simple_tags
                && current.artists == self.item.artists
        })
    }
}

fn snapshot(item: &Item) -> Snapshot {
    Snapshot {
        pages: item.gallery.pages,
        tags_missing: item.gallery.simple_tags.is_none(),
        artists_missing: item.artists.is_empty(),
        has_directory: item.dirname.is_some(),
    }
}

impl Library {
    /// Reads the `ComicInfo.xml` (else the metadata file for the page count) of
    /// every download that lacks pages, tags or artists, and stores what it
    /// finds. A step whose downloads changed while their files were read is
    /// dropped.
    ///
    /// # Errors
    /// The error of the database write.
    pub fn read_metadata_from_local(&self) -> Result<(), Error> {
        let pinned: Vec<Pinned> = self
            .lists()
            .items
            .iter()
            .filter(|item| !plan_reads(&[snapshot(item)]).is_empty())
            .map(|item| Pinned { item: item.clone() })
            .collect();
        for batch in pinned.chunks(BATCH) {
            let snapshots: Vec<Snapshot> =
                batch.iter().map(|pinned| snapshot(&pinned.item)).collect();
            let observations: Vec<Observation> = plan_reads(&snapshots)
                .into_iter()
                .map(|read| {
                    let directory = batch[read.index]
                        .item
                        .dirname
                        .as_deref()
                        .and_then(|dirname| self.location.directory(dirname, false).ok().flatten());
                    let comic = directory.as_deref().and_then(comic_facts);
                    let spider_pages = if comic.is_none() && read.spider_if_comic_missing {
                        directory.as_deref().and_then(spider_pages)
                    } else {
                        None
                    };
                    Observation {
                        index: read.index,
                        comic,
                        spider_pages,
                    }
                })
                .collect();
            let patches = plan_patches(&snapshots, &observations)?;
            self.apply_patches(batch, &patches)?;
        }
        Ok(())
    }

    pub(super) fn apply_patches(&self, batch: &[Pinned], patches: &[Patch]) -> Result<(), Error> {
        let mut lists = self.lists();
        let stale = patches.iter().any(|patch| {
            let pinned = &batch[patch.index];
            !pinned.is_current(lists.get(pinned.item.gid()))
        });
        if stale {
            log::info!("download metadata step is stale; nothing applied");
            return Ok(());
        }
        // The list shows what the files say also when the database cannot store
        // it; the next start reads the files again then.
        let mut artists = Vec::new();
        let mut galleries = Vec::new();
        let mut changed = Vec::new();
        for patch in patches {
            let Some(item) = lists.get_mut(batch[patch.index].item.gid()) else {
                continue;
            };
            if let Some(pages) = patch.pages {
                item.gallery.pages = pages;
            }
            if patch.update_tags {
                item.gallery.simple_tags.clone_from(&patch.simple_tags);
            }
            if let Some(artists) = &patch.artists {
                item.artists.clone_from(artists);
            }
            if patch.persist_artists {
                artists.push((item.gid(), artist_rows(item.gid(), &item.artists)));
            }
            if patch.persist_gallery {
                galleries.push(item.gallery.clone());
            }
            if patch.persist_artists || patch.persist_gallery {
                changed.push(Arc::new(item.clone()));
            }
        }
        let stored = self.write(|database| {
            for (gid, rows) in &artists {
                downloads::put_download_artists(database, *gid, rows)?;
            }
            if galleries.is_empty() {
                return Ok(());
            }
            library::update_galleries_keeping_favorite(database, &galleries)
        });
        drop(lists);
        for item in changed {
            self.emit(&Event::Changed(item));
        }
        stored
    }
}

fn comic_facts(directory: &dyn Directory) -> Option<ComicFacts> {
    let bytes = directory.read_file(COMIC_INFO_FILE).ok()?;
    let comic = decode_xml(&bytes).ok()?;
    Some(ComicFacts {
        pages: comic.page_count,
        simple_tags: comic.simple_tags,
        penciller: comic.penciller,
    })
}

fn spider_pages(directory: &dyn Directory) -> Option<i32> {
    let bytes = directory.read_file(SPIDER_INFO_FILE).ok()?;
    SpiderInfo::from_file(&bytes).ok().map(|info| info.pages)
}
