//! Pure parsing for gallery torrent-list responses.
//!
//! The table grammar and per-row skip behavior are strict: raw `onclick` URLs
//! never leave this module. A row is returned only when its final path segment
//! is exactly a 40-hex info hash followed by `.torrent`; the hash is
//! canonicalized to lowercase.

use crate::Error;
use crate::html::parse as parse_html;
use crate::text::unescape;
use ehviewer_domain::contracts::{TorrentEntry, TorrentListPage};

/// Parses torrent tables while omitting expunged, malformed, or unsafe rows.
///
/// Empty and non-HTML text are successful empty lists.
///
/// # Errors
///
/// Returns [`Error::Invalid`] only for input the HTML parser cannot hold. Error
/// text never includes response data.
pub fn parse(html: &str) -> Result<TorrentListPage, Error> {
    let dom = parse_html(html, false)?;
    let parser = dom.parser();
    let torrents = dom
        .query_selector("table")
        .into_iter()
        .flatten()
        .filter_map(|handle| handle.get(parser))
        .filter_map(|table| parse_table(&table.inner_html(parser)))
        .collect();
    Ok(TorrentListPage { torrents })
}

fn parse_table(html: &str) -> Option<TorrentEntry> {
    if html.contains("Expunged") {
        return None;
    }
    let groups = regex!(
        "<span( style=\"color:red\")?>([0-9-]+) [0-9:]+</span>[\\s\\S]+</span> ([0-9.]+ [KMGT]iB)</td>[\\s\\S]+</span> ([0-9]+)</td>[\\s\\S]+</span> ([0-9]+)</td>[\\s\\S]+</span> ([0-9]+)</td>[\\s\\S]+</span> ([^<]+)</td>[\\s\\S]+onclick=\"document.location='([^\"]+)'[^<]+>([^<]+)</a>"
    )
    .captures(html)?;
    Some(TorrentEntry {
        outdated: groups.get(1).is_some(),
        posted: groups[2].to_owned(),
        size: groups[3].to_owned(),
        seeds: groups[4].parse().ok()?,
        peers: groups[5].parse().ok()?,
        downloads: groups[6].parse().ok()?,
        uploader: groups[7].to_owned(),
        info_hash: extract_info_hash(&groups[8])?,
        name: unescape(&groups[9]).ok()?.into_owned(),
    })
}

fn extract_info_hash(raw_url: &str) -> Option<String> {
    let file_name = raw_url.rsplit('/').next()?;
    let hash = file_name.strip_suffix(".torrent")?;
    (hash.len() == 40 && hash.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .then(|| hash.to_ascii_lowercase())
}

#[cfg(test)]
mod tests;
