//! Pure parsing for gallery torrent-list responses.
//!
//! The table grammar and per-row skip behavior are strict: raw `onclick` URLs
//! never leave this module. A row is returned only when its final path segment
//! is exactly a 40-hex info hash followed by `.torrent`; the hash is
//! canonicalized to lowercase.

use crate::Error;
use crate::html::too_long;
use crate::text::unescape;
use ehviewer_domain::contracts::{TorrentEntry, TorrentListPage};

/// Parses torrent tables while omitting expunged, malformed, or unsafe rows.
///
/// Empty and non-HTML text are successful empty lists.
///
/// # Errors
///
/// Returns [`Error::Other`] only for input the HTML parser cannot hold. Error
/// text never includes response data.
pub fn parse(html: &str) -> Result<TorrentListPage, Error> {
    // No nesting bound: nothing here walks the tree recursively.
    let dom = tl::parse(html, tl::ParserOptions::default()).map_err(too_long)?;
    let parser = dom.parser();
    let torrents = dom
        .query_selector("table")
        .into_iter()
        .flatten()
        .filter_map(|handle| handle.get(parser)?.as_tag())
        .filter_map(|table| {
            let (start, end) = table.boundaries(parser);
            parse_table(table_source(html, start, end + 1))
        })
        .collect();
    Ok(TorrentListPage { torrents })
}

/// The source text of the table at `start`, which the parser ends at `end`.
///
/// The text is read from the source: writing a parsed tree out again recurses
/// once per level of nesting. The parser ends a table it finds no end of, such
/// as one with an element left open inside, right after its opening tag; such a
/// table reaches up to the next table tag, so that the texts of damaged tables
/// do not overlap.
fn table_source(html: &str, start: usize, end: usize) -> &str {
    let parsed = &html[start..end];
    if parsed.ends_with("</table>") {
        return parsed;
    }
    let after = &html[end..];
    let length = ["<table", "</table"]
        .iter()
        .filter_map(|tag| after.find(tag))
        .min()
        .unwrap_or(after.len());
    &html[start..end + length]
}

fn parse_table(html: &str) -> Option<TorrentEntry> {
    // Every row has the link: the search spares the other tables the pattern.
    if html.contains("Expunged") || !html.contains("document.location=") {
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
