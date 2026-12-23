//! Home-page image-limit, torrent-key, and account-funds response parsing.

use crate::error::invalid;
use ehviewer_domain::contracts::{ArchiveFunds, ImageLimits, TorrentKey};
use tl::Node;

use crate::Error;
use crate::html::{captures_from, first_by_class, is_document, parse as parse_html};
use crate::text::grouped_i32;

const INSUFFICIENT_FUNDS: &str = "Insufficient funds.";

/// Detects the exact insufficient-funds marker in a reset response.
///
/// # Errors
///
/// Returns [`Error::InsufficientFunds`] only when the case-sensitive marker
/// occurs. Every other response is accepted.
pub fn parse_reset_limits(html: &str) -> Result<(), Error> {
    if html.contains(INSUFFICIENT_FUNDS) {
        Err(Error::InsufficientFunds)
    } else {
        Ok(())
    }
}

/// Captures the torrent key without trimming or normalizing source text.
///
/// # Errors
///
/// Returns a fixed parse failure when the case-sensitive pattern is absent.
pub fn parse_torrent_key(html: &str) -> Result<TorrentKey, Error> {
    let regex = regex!(r"Your current key is: <[^>]*>([^<]*)<");
    let key = captures_from(regex, html, "Your current key is: ")
        .and_then(|captures| captures.get(1))
        .map(|capture| capture.as_str().to_owned())
        .ok_or_else(|| invalid("Parse torrent key error"))?;
    Ok(TorrentKey { key })
}

/// Parses source-ordered Credits and kGP balances with grouping commas ignored.
///
/// Numeric overflow maps to zero independently for each capture. The returned field order remains `(gp, credit)`.
///
/// # Errors
///
/// Returns a fixed parse failure when the case-sensitive pattern is absent.
pub fn parse_funds(html: &str) -> Result<ArchiveFunds, Error> {
    let regex = regex!(r"Available: ([0-9,]+) Credits[\s\S]*Available: ([0-9,]+) kGP");
    let captures =
        captures_from(regex, html, "Available: ").ok_or_else(|| invalid("Parse funds error"))?;
    let credit = captures
        .get(1)
        .map_or(0, |capture| grouped_i32(capture.as_str()));
    let gp = captures
        .get(2)
        .map_or(0, |capture| grouped_i32(capture.as_str()));
    Ok(ArchiveFunds { gp, credit })
}

/// Parses image-request quota values from the account home page.
///
/// Three numeric `strong` values represent current usage, maximum quota, and
/// reset cost. A single numeric value is a sentinel shape: exact
/// `No restrictions` text maps to maximum zero, while every other shape maps to
/// maximum `-1`. Grouping commas are ignored and non-numeric values are skipped.
///
/// # Errors
///
/// Returns [`Error::Other`] when the response is not HTML, the image-limit
/// panel is absent, or the remaining numeric-value count is neither one nor three.
pub fn parse(html: &str) -> Result<ImageLimits, Error> {
    let dom = parse_html(html, false)?;
    if !is_document(&dom) {
        return Err(invalid("image-limits response is not HTML"));
    }
    let parser = dom.parser();
    let panel = first_by_class(&dom, "homebox")
        .and_then(Node::as_tag)
        .ok_or_else(|| invalid("image-limits panel is missing"))?;
    let values = panel
        .query_selector(parser, "strong")
        .into_iter()
        .flatten()
        .filter_map(|handle| {
            handle
                .get(parser)?
                .inner_text(parser)
                .replace(',', "")
                .parse::<i32>()
                .ok()
        })
        .collect::<Vec<_>>();

    match values.as_slice() {
        [current, maximum, reset_cost] => Ok(ImageLimits {
            current: *current,
            maximum: *maximum,
            reset_cost: *reset_cost,
        }),
        [_] => Ok(ImageLimits {
            current: 0,
            maximum: if panel.inner_text(parser).contains("No restrictions") {
                0
            } else {
                -1
            },
            reset_cost: 0,
        }),
        _ => Err(invalid("image-limits value count is invalid")),
    }
}

#[cfg(test)]
mod tests;
