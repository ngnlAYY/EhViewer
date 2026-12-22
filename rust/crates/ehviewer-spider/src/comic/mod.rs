//! `ComicInfo.xml` of a download directory.

use std::sync::{Arc, Mutex};

use ehviewer_domain::comic_info::{encode_xml, from_gallery};
use ehviewer_domain::comic_info_policy::{Action, FetchMode, write as plan_write};
use ehviewer_engine::Engine;
use ehviewer_net::gallery::GallerySite;

use crate::den::Den;
use crate::error::Failure;
use crate::gallery::Gallery;
use crate::queen::blocking;
use crate::storage::Downloads;
use ehviewer_locks::Locked;

/// The name of the file in a download directory.
pub(crate) const FILE_NAME: &str = "ComicInfo.xml";

/// Writes `ComicInfo.xml` into the download directory, when there is one.
///
/// A gallery that was not opened has its metadata refreshed first when
/// `refresh` asks for it. The host is told the artists once the file is
/// written.
///
/// # Errors
/// The failure of the refresh, of the encoding or of the write.
pub(crate) async fn write(
    den: &Den,
    engine: &Engine,
    site: GallerySite,
    downloads: &Arc<dyn Downloads>,
    gallery: &Mutex<Gallery>,
    refresh: bool,
) -> Result<(), Failure> {
    let directory = den.directory();
    let detailed = gallery.locked().tag_groups.is_some();
    let step = plan_write(directory.is_some(), detailed, refresh);
    let Some(directory) = directory.filter(|_| step.action == Action::Create) else {
        return Ok(());
    };
    if step.fetch_mode == FetchMode::Propagate {
        let mut summary = gallery.locked().summary.clone();
        let pages = summary.page_count;
        engine
            .fill_gallery_list(site, std::slice::from_mut(&mut summary), None, |_| {
                String::new()
            })
            .await
            .map_err(Failure::Engine)?;
        if pages > 0 {
            summary.page_count = pages;
        }
        gallery.locked().summary = summary;
    }
    let (comic, gid) = {
        let gallery = gallery.locked();
        (
            from_gallery(gallery.comic_source(site)),
            gallery.summary.gallery_id,
        )
    };
    let xml = encode_xml(&comic).map_err(|_| Failure::Xml)?;
    let downloads = Arc::clone(downloads);
    let artists = comic.penciller.unwrap_or_default();
    blocking(move || {
        directory.write_file(FILE_NAME, &xml)?;
        downloads.artists_written(gid, &artists);
        Ok(())
    })
    .await
    .and_then(|res| res)
    .map_err(Failure::Storage)?;
    Ok(())
}
