//! The metadata file of a gallery: where it is read from and written to, and
//! how fetched preview pages update its token map.

use std::io::Read;

use ehviewer_domain::contracts::GalleryPreview;
use ehviewer_domain::preview_tokens::{PreviewToken, apply_page, preview_page};
use ehviewer_domain::spider_info::SpiderInfo;

use crate::storage::{BlobCache, Directory};

/// The name of the metadata file in a download directory.
pub(crate) const FILE_NAME: &str = ".ehviewer";
/// The largest metadata file that is read.
const MAX_BYTES: u64 = 512 * 1024;

/// The metadata file of the gallery in its download directory, in either of its
/// forms, when it belongs to the gallery.
pub(crate) fn read_directory(dir: &dyn Directory, gid: i64, token: &str) -> Option<SpiderInfo> {
    let found = dir.exists(FILE_NAME).unwrap_or(false);
    if !found {
        return None;
    }
    let mut bytes = Vec::new();
    let read = dir
        .open(FILE_NAME)
        .and_then(|reader| reader.take(MAX_BYTES + 1).read_to_end(&mut bytes));
    if let Err(error) = read {
        log::warn!("metadata file unreadable: {error}");
        return None;
    }
    belonging(decode(&bytes, true), gid, token)
}

/// The cached metadata of the gallery, when it belongs to the gallery.
pub(crate) fn read_cache(cache: &dyn BlobCache, gid: i64, token: &str) -> Option<SpiderInfo> {
    match cache.read(&gid.to_string()) {
        Ok(Some(blob)) => belonging(decode(&blob.data, false), gid, token),
        Ok(None) => None,
        Err(error) => {
            log::warn!("cached metadata unreadable: {error}");
            None
        }
    }
}

/// Writes the metadata file into the download directory.
pub(crate) fn write_directory(dir: &dyn Directory, info: &SpiderInfo) -> std::io::Result<()> {
    dir.write_file(FILE_NAME, &info.to_cbor())
}

/// Caches the metadata; a failure is logged.
pub(crate) fn write_cache(cache: &dyn BlobCache, info: &SpiderInfo) {
    if let Err(error) = cache.write(&info.gid.to_string(), "", &info.to_cbor()) {
        log::warn!("metadata not cached: {error}");
    }
}

fn decode(bytes: &[u8], legacy: bool) -> Option<SpiderInfo> {
    if bytes.is_empty() || u64::try_from(bytes.len()).is_ok_and(|length| length > MAX_BYTES) {
        return None;
    }
    let decoded = if legacy {
        SpiderInfo::from_file(bytes)
    } else {
        SpiderInfo::from_cbor(bytes)
    };
    decoded.ok()
}

fn belonging(info: Option<SpiderInfo>, gid: i64, token: &str) -> Option<SpiderInfo> {
    info.filter(|info| info.gid == gid && info.token == token)
}

/// Applies the previews fetched for preview page `preview_index` to the token
/// map and the preview size.
///
/// # Errors
/// `InvalidInput` when a page after the first has no previews.
pub(crate) fn apply_previews(
    info: &mut SpiderInfo,
    preview_index: i32,
    previews: &[GalleryPreview],
) -> Result<(), ehviewer_domain::InvalidInput> {
    let rows: Vec<PreviewToken> = previews
        .iter()
        .map(|preview| PreviewToken {
            position: preview.position,
            p_token: preview.page_token.clone(),
        })
        .collect();
    let update = apply_page(preview_index, &rows)?;
    info.preview_per_page = update.preview_per_page;
    for index in update.updates {
        let row = &rows[index];
        info.p_token_map.insert(row.position, row.p_token.clone());
    }
    Ok(())
}

/// The preview page that lists image `index`.
pub(crate) fn preview_index(info: &SpiderInfo, index: i32) -> i32 {
    preview_page(index, info.preview_per_page)
}

#[cfg(test)]
mod tests;
