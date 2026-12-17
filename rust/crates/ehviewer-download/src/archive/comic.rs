//! The `ComicInfo.xml` an archive carries.

use std::sync::Arc;

use ehviewer_domain::comic_info::{ComicInfo, decode_xml, encode_xml, from_gallery};
use ehviewer_domain::comic_info_policy::{
    Action, FetchMode, Metadata, prepare, resolve_export, write as plan_write,
};
use ehviewer_net::gallery::GallerySite;
use ehviewer_spider::{Directory, Downloads, Gallery};

use super::{COMIC_INFO_FILE, Context, Error};

/// The stored `ComicInfo.xml`, when there is a readable one.
fn observe(directory: &dyn Directory) -> Option<ComicInfo> {
    let bytes = directory.read_file(COMIC_INFO_FILE).ok()?;
    decode_xml(&bytes).ok()
}

fn metadata(stored: Option<&ComicInfo>) -> Metadata {
    stored.map_or(Metadata::Missing, |comic| Metadata::Present {
        pages: comic.page_count,
    })
}

fn count(pages: usize) -> Result<i32, Error> {
    i32::try_from(pages)
        .map_err(|_| Error::Pages(ehviewer_domain::comic_info_policy::Error::InvalidPages))
}

struct PreparedWrite {
    xml: Vec<u8>,
    artists: Option<Vec<String>>,
}

async fn plan_and_encode(
    context: Context<'_>,
    stored: Option<ComicInfo>,
    gallery: &mut Gallery,
    expected: i32,
) -> Result<Option<PreparedWrite>, Error> {
    let detailed = gallery.tag_groups.is_some();
    let step =
        prepare(true, detailed, expected, metadata(stored.as_ref())).map_err(Error::Pages)?;
    if step.fetch_mode == FetchMode::Continue {
        let mut summary = gallery.summary.clone();
        let refreshed = context
            .engine
            .fill_gallery_list(
                context.site,
                std::slice::from_mut(&mut summary),
                None,
                |_| String::new(),
            )
            .await;
        match refreshed {
            Ok(()) => gallery.summary = summary,
            Err(error) => log::warn!("gallery metadata not refreshed: {error}"),
        }
    }
    if let Some(pages) = step.page_count {
        gallery.summary.page_count = pages;
    }
    match (step.action, stored) {
        (Action::Create, _) => {
            let comic = from_gallery(gallery.comic_source(context.site));
            let xml = encode_xml(&comic).map_err(Error::Xml)?;
            Ok(Some(PreparedWrite {
                xml,
                artists: Some(comic.penciller.unwrap_or_default()),
            }))
        }
        (Action::Rewrite, Some(comic)) => {
            let comic = ComicInfo {
                page_count: gallery.summary.page_count,
                ..comic
            };
            Ok(Some(PreparedWrite {
                xml: encode_xml(&comic).map_err(Error::Xml)?,
                artists: None,
            }))
        }
        _ => Ok(None),
    }
}

/// Brings `ComicInfo.xml` in line with an archive of `expected_pages` pages:
/// an existing file keeps its content and gets the page count, a missing one is
/// made from the gallery after a metadata refresh that may fail.
pub(super) async fn prepare_file(
    context: Context<'_>,
    directory: &dyn Directory,
    gallery: &mut Gallery,
    expected_pages: usize,
) -> Result<(), Error> {
    let expected = count(expected_pages)?;
    let read = prepare(
        true,
        gallery.tag_groups.is_some(),
        expected,
        Metadata::Unread,
    )
    .map_err(Error::Pages)?;
    let stored = match read.action {
        Action::ReadMetadata => observe(directory),
        _ => None,
    };
    if let Some(write) = plan_and_encode(context, stored, gallery, expected).await? {
        directory.write_file(COMIC_INFO_FILE, &write.xml)?;
        if let Some(artists) = write.artists {
            context
                .downloads
                .artists_written(gallery.summary.gallery_id, &artists);
        }
    }
    Ok(())
}

/// Offloaded version of [`prepare_file`] for async archive creation.
pub(super) async fn prepare_file_async(
    context: Context<'_>,
    directory: Arc<dyn Directory>,
    gallery: &mut Gallery,
    expected_pages: usize,
) -> Result<(), Error> {
    let expected = count(expected_pages)?;
    let read = prepare(
        true,
        gallery.tag_groups.is_some(),
        expected,
        Metadata::Unread,
    )
    .map_err(Error::Pages)?;
    let stored = match read.action {
        Action::ReadMetadata => {
            let dir = Arc::clone(&directory);
            tokio::task::spawn_blocking(move || observe(dir.as_ref()))
                .await
                .map_err(|_| Error::Interrupted)?
        }
        _ => None,
    };
    if let Some(write) = plan_and_encode(context, stored, gallery, expected).await? {
        let xml = write.xml;
        tokio::task::spawn_blocking(move || directory.write_file(COMIC_INFO_FILE, &xml))
            .await
            .map_err(|_| Error::Interrupted)??;
        if let Some(artists) = write.artists {
            context
                .downloads
                .artists_written(gallery.summary.gallery_id, &artists);
        }
    }
    Ok(())
}

/// The page count of an export: the gallery's, else the stored
/// `ComicInfo.xml`'s. The gallery takes it over.
pub(super) fn resolve_export_pages(
    directory: &dyn Directory,
    gallery: &mut Gallery,
) -> Result<usize, Error> {
    let pages = gallery.summary.page_count;
    let first = resolve_export(true, pages, Metadata::Unread).map_err(Error::Pages)?;
    let step = match first.action {
        Action::ReadMetadata => resolve_export(true, pages, metadata(observe(directory).as_ref()))
            .map_err(Error::Pages)?,
        _ => first,
    };
    let resolved = step.page_count.ok_or(Error::Pages(
        ehviewer_domain::comic_info_policy::Error::InvalidPages,
    ))?;
    gallery.summary.page_count = resolved;
    Ok(usize::try_from(resolved).unwrap_or_default())
}

/// Writes `ComicInfo.xml` into the download directory of `gallery`, which is
/// made when it is missing. A gallery without its tag groups would need its
/// metadata refreshed first, which this does not do: it is written from what
/// the gallery holds.
pub(super) fn write_file(
    downloads: &dyn Downloads,
    site: GallerySite,
    gallery: &Gallery,
) -> Result<(), Error> {
    let directory = downloads.directory(&gallery.summary, true)?;
    let step = plan_write(directory.is_some(), gallery.tag_groups.is_some(), false);
    let Some(directory) = directory.filter(|_| step.action == Action::Create) else {
        return Ok(());
    };
    let comic = from_gallery(gallery.comic_source(site));
    let xml = encode_xml(&comic).map_err(Error::Xml)?;
    directory.write_file(COMIC_INFO_FILE, &xml)?;
    downloads.artists_written(
        gallery.summary.gallery_id,
        &comic.penciller.unwrap_or_default(),
    );
    Ok(())
}
