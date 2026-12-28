//! The metadata file of a gallery: where it is read from and written to, and
//! how fetched preview pages update its token map.

use std::collections::BTreeMap;
use std::io::Read;

use ehviewer_domain::contracts::GalleryPreview;
use ehviewer_domain::preview_tokens::{PreviewToken, apply_page, preview_page};
use ehviewer_domain::spider_info::SpiderInfo;

use crate::storage::{Blob, BlobCache, Directory};

pub(crate) use ehviewer_domain::spider_info::FILE_NAME;

/// The largest metadata file that is read.
const MAX_BYTES: u64 = 512 * 1024;

/// The page tokens of a gallery that are stored: those of the cached metadata,
/// replaced by those of the metadata file in `directory` where both know a page.
#[must_use]
pub fn stored_tokens(
    directory: Option<&dyn Directory>,
    info_cache: &dyn BlobCache,
    gid: i64,
    token: &str,
) -> BTreeMap<i32, String> {
    read_stored(directory, info_cache, gid, token)
        .map_or_else(BTreeMap::new, |info| info.p_token_map)
}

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

pub(crate) fn write_directory(dir: &dyn Directory, info: &SpiderInfo) -> std::io::Result<()> {
    dir.write_file(FILE_NAME, &info.to_cbor())
}

/// Puts `info` into the cache, merged with what is cached of the gallery: a
/// page token only the cache knows stays.
pub(crate) fn write_cache(cache: &dyn BlobCache, info: &SpiderInfo) {
    let mut merge = |blob: Option<Blob>| {
        let cached =
            blob.and_then(|blob| belonging(decode(&blob.data, false), info.gid, &info.token));
        let mut merged = info.clone();
        if let Some(cached) = cached {
            merged = overlay(cached, merged);
        }
        merged.to_cbor()
    };
    if let Err(error) = cache.update(&info.gid.to_string(), "", &mut merge) {
        log::warn!("metadata not cached: {error}");
    }
}

/// Takes page token `forgotten` of `page` out of the cached metadata of the
/// gallery of `info`, which no longer has it, so that a merge does not bring it
/// back. Another token of the page stays.
pub(crate) fn forget_cached(cache: &dyn BlobCache, info: &SpiderInfo, page: i32, forgotten: &str) {
    let held = |cached: &SpiderInfo| {
        cached
            .p_token_map
            .get(&page)
            .is_some_and(|token| token == forgotten)
    };
    // An update always writes, so nothing is changed without the token.
    if !read_cache(cache, info.gid, &info.token).is_some_and(|cached| held(&cached)) {
        return;
    }
    let mut remove = |blob: Option<Blob>| {
        let mut kept = blob
            .and_then(|blob| belonging(decode(&blob.data, false), info.gid, &info.token))
            .unwrap_or_else(|| info.clone());
        if held(&kept) {
            kept.p_token_map.remove(&page);
        }
        kept.to_cbor()
    };
    if let Err(error) = cache.update(&info.gid.to_string(), "", &mut remove) {
        log::warn!("page token not removed from the cache: {error}");
    }
}

/// `newer` with what only `older` knows: page tokens, and the preview size.
/// A page token of `older` also stays where `newer` has something that is none.
pub(crate) fn overlay(older: SpiderInfo, mut newer: SpiderInfo) -> SpiderInfo {
    for (page, token) in older.p_token_map {
        let replaced = newer
            .p_token_map
            .get(&page)
            .is_some_and(|known| is_page_token(known) || !is_page_token(&token));
        if !replaced {
            newer.p_token_map.insert(page, token);
        }
    }
    if newer.preview_per_page <= 0 {
        newer.preview_per_page = older.preview_per_page;
    }
    newer
}

/// The stored metadata of a gallery: that of the metadata file, filled up from
/// the cached one.
pub(crate) fn read_stored(
    directory: Option<&dyn Directory>,
    info_cache: &dyn BlobCache,
    gid: i64,
    token: &str,
) -> Option<SpiderInfo> {
    let cached = read_cache(info_cache, gid, token);
    let filed = directory.and_then(|directory| read_directory(directory, gid, token));
    match (cached, filed) {
        (Some(cached), Some(filed)) => Some(overlay(cached, filed)),
        (cached, filed) => filed.or(cached),
    }
}

/// Whether `text` is a page token, ten hexadecimal digits, and not a marker.
#[must_use]
pub fn is_page_token(text: &str) -> bool {
    text.len() == 10 && text.bytes().all(|byte| byte.is_ascii_hexdigit())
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

pub(crate) fn preview_index(info: &SpiderInfo, index: i32) -> i32 {
    preview_page(index, info.preview_per_page)
}

#[cfg(test)]
mod tests;
