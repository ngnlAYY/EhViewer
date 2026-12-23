//! Thumbnail and image cache keys, timed-preview normalization and thumbnail
//! URL reconstruction.
pub(crate) const THUMB_E: &str = "https://ehgt.org/";
pub(crate) const THUMB_EX: &str = "https://s.exhentai.org/";
const THUMB_EX_PATH: &str = "https://s.exhentai.org/t/";

/// Cache key of one gallery page image.
#[must_use]
pub fn image_key(gid: i64, index: i32) -> String {
    format!("image:{gid}:{index}")
}

/// Strips each known thumbnail host prefix, in order, from a thumbnail URL.
#[must_use]
pub fn thumb_key(url: &str) -> String {
    let key = url.strip_prefix(THUMB_E).unwrap_or(url);
    let key = key.strip_prefix(THUMB_EX_PATH).unwrap_or(key);
    key.strip_prefix(THUMB_EX).unwrap_or(key).to_owned()
}

/// Normalizes a timed v2 preview path to `$<bucket>/<range>`; other inputs
/// keep their full text after a `$` marker.
#[must_use]
pub fn preview_key(url: &str) -> String {
    let captures = regex!(r"/c([m12]/)[^/]+/(\d+-\d+)").captures(url);
    captures.map_or_else(
        || format!("${url}"),
        |captures| format!("${}{}", &captures[1], &captures[2]),
    )
}

/// Restores a thumbnail URL for the selected site from a stored key.
#[must_use]
pub fn thumb_url(key: &str, ex_hentai: bool) -> String {
    if key.starts_with("https:") {
        return key.to_owned();
    }
    let prefix = if !ex_hentai {
        THUMB_E
    } else if key.ends_with("webp") {
        THUMB_EX
    } else {
        THUMB_EX_PATH
    };
    format!("{prefix}{key}")
}

#[cfg(test)]
mod tests;
