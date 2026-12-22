//! Gallery-list response parsing.

use std::borrow::Cow;
use std::ops::Index;

use ehviewer_domain::contracts::{GalleryItemSummary, GalleryPage};

use ehviewer_domain::gallery_rules::category_value;
use tl::{Node, Parser, VDom};

use crate::Error;
use crate::html::{
    child_by_id, first_by_class, first_child_by_class, first_descendant_attr, handle_attr,
    is_document, node_attr, parse as parse_html,
};
use crate::text::unescape;

const EHGT_PREFIX: &str = "https://ehgt.org/";
const EX_PREFIX: &str = "https://s.exhentai.org/";

/// Parses one gallery-list HTML response into the stable domain contract.
///
/// # Errors
///
/// Returns [`Error::NoWatched`] for the watched-tags empty state,
/// [`Error::NoHits`] when no complete gallery entries are present, and
/// [`Error::IpBanned`] when the response is not an HTML document.
/// [`Error::Invalid`] represents a malformed document or remote warning.
pub fn parse(html: &str) -> Result<GalleryPage, Error> {
    let dom = parse_html(html, false)?;
    if !is_document(&dom) {
        return Err(Error::IpBanned(html.to_owned()));
    }
    parse_dom(&dom, dom.parser())
}

/// Parses a pre-built HTML DOM so callers parse the document once.
///
/// # Errors
///
/// Returns the same typed failures as [`parse`].
pub fn parse_dom(dom: &VDom<'_>, parser: &Parser<'_>) -> Result<GalleryPage, Error> {
    if let Some(warning) = first_by_class(dom, "searchwarn") {
        let text = warning.inner_text(parser);
        return if text.contains("You do not have any watched tags") {
            Err(Error::NoWatched)
        } else {
            Err(Error::Invalid(text.into_owned()))
        };
    }

    let items = first_by_class(dom, "itg")
        .and_then(Node::children)
        .map(|children| {
            children
                .top()
                .iter()
                .filter_map(|handle| parse_item(handle.get(parser)?, parser))
                .collect::<Vec<_>>()
        })
        .filter(|items| !items.is_empty())
        .ok_or(Error::NoHits)?;

    Ok(GalleryPage {
        previous: page_cursor(dom, parser, "uprev", "prev"),
        next: page_cursor(dom, parser, "unext", "next"),
        items,
    })
}

/// Removes the known gallery-thumbnail host and `t/` prefix from a URL.
#[must_use]
pub fn thumbnail_key(url: &str) -> String {
    url.trim_start_matches(EHGT_PREFIX)
        .trim_start_matches(EX_PREFIX)
        .trim_start_matches("t/")
        .to_owned()
}

/// Extracts the numeric gallery ID and ten-character access token from a
/// supported gallery or multi-page-viewer URL.
#[must_use]
pub fn gallery_key(url: &str) -> Option<(i64, String)> {
    let captures =
        regex!("https?://(?:exhentai.org|e-hentai.org(?:/lofi)?)/(?:g|mpv)/(\\d+)/([0-9a-f]{10})")
            .captures(url)?;
    Some((captures[1].parse().ok()?, captures[2].to_owned()))
}

fn parse_item(node: &Node<'_>, parser: &Parser<'_>) -> Option<GalleryItemSummary> {
    let tag = node.as_tag()?;
    let title = first_child_by_class(node, parser, "glink")?.inner_text(parser);
    let name = first_child_by_class(node, parser, "glname")?;
    let detail_url = first_descendant_attr(name, parser, "href")
        .or_else(|| first_descendant_attr(node, parser, "href"))?;
    let (gallery_id, token) = gallery_key(detail_url)?;

    let tags = tag
        .query_selector(parser, ".gt, .gtl")?
        .filter_map(|handle| handle_attr(handle, parser, "title").map(str::to_owned))
        .collect();
    let (thumbnail, (thumbnail_height, thumbnail_width)) = parse_thumbnail(tag, parser)?;

    let category = first_child_by_class(node, parser, "cn")
        .or_else(|| first_child_by_class(node, parser, "cs"))
        .map_or_else(
            || Cow::Borrowed("unknown"),
            |value| value.inner_text(parser),
        );
    let mut id_buf = [0_u8; 32];
    let posted_id = prefixed_id(&mut id_buf, b"posted_", gallery_id);
    let (posted, favorite_name) = child_by_id(node, parser, posted_id).map_or_else(
        || (String::new(), None),
        |posted_node| {
            (
                posted_node.inner_text(parser).trim().to_owned(),
                node_attr(posted_node, "title")
                    .map(|value| unescape(value).as_deref().unwrap_or(value).to_owned()),
            )
        },
    );

    let rating_node = first_child_by_class(node, parser, "ir")
        .and_then(Node::as_tag)?
        .attributes();
    let rating_class = rating_node.class()?.try_as_utf8_str()?;
    let rating_style = rating_node.get("style")??.try_as_utf8_str()?;
    let (uploader, disowned, page_count) = tag
        .query_selector(parser, ".glhide, .gl3e, .gl5t")?
        .next()
        .and_then(|handle| handle.get(parser))
        .map_or((None, false, 0), |details| {
            parse_uploader_and_pages(details, parser)
        });
    let favorite_note_id = prefixed_id(&mut id_buf, b"favnote_", gallery_id);
    let favorite_note = child_by_id(node, parser, favorite_note_id).map(|value| {
        let text = value.inner_text(parser);
        unescape(&text).as_deref().unwrap_or(&text).to_owned()
    });

    Some(GalleryItemSummary {
        gallery_id,
        token,
        title: unescape(title.trim()).ok()?.into_owned(),
        title_japanese: None,
        thumbnail_key: thumbnail_key(thumbnail),
        category: category_value(category.trim()),
        posted,
        uploader,
        disowned,
        rating: parse_rating(rating_style),
        rated: rating_class.contains("irr")
            || rating_class.contains("irg")
            || rating_class.contains("irb"),
        tags,
        page_count,
        thumbnail_width,
        thumbnail_height,
        language: None,
        favorite_slot: if favorite_name.is_some() { 0 } else { -2 },
        favorite_name,
        favorite_note,
    })
}

fn parse_thumbnail<'a>(
    tag: &'a tl::HTMLTag<'_>,
    parser: &'a Parser<'_>,
) -> Option<(&'a str, (i32, i32))> {
    let handle = tag
        .query_selector(parser, "[data-src]")?
        .next()
        .map(|handle| (handle, "data-src"))
        .or_else(|| {
            tag.query_selector(parser, "[src]")?
                .next()
                .map(|handle| (handle, "src"))
        })?;
    let url = handle_attr(handle.0, parser, handle.1)?;
    let resolution = parse_thumbnail_resolution(handle_attr(handle.0, parser, "style")?);
    Some((url, resolution))
}

fn parse_rating(style: &str) -> f32 {
    let mut values = regex!("\\d+px")
        .find_iter(style)
        .filter_map(|value| value.as_str().trim_end_matches("px").parse::<i16>().ok());
    match (values.next(), values.next()) {
        (Some(horizontal), Some(vertical)) => {
            let whole = 5 - horizontal / 16;
            if vertical == 21 {
                f32::from(whole - 1) + 0.5
            } else {
                f32::from(whole)
            }
        }
        _ => -1.0,
    }
}

fn prefixed_id<'a>(buf: &'a mut [u8; 32], prefix: &[u8], gid: i64) -> &'a str {
    let mut cursor = std::io::Cursor::new(&mut buf[..]);
    let _ = std::io::Write::write_all(&mut cursor, prefix);
    let _ = std::io::Write::write_fmt(&mut cursor, format_args!("{gid}"));
    let len = usize::try_from(cursor.position()).unwrap_or(0);
    std::str::from_utf8(&buf[..len]).unwrap_or_default()
}

fn parse_uploader_and_pages(
    details: &Node<'_>,
    parser: &Parser<'_>,
) -> (Option<String>, bool, i32) {
    let mut uploader = None;
    let mut has_disowned_text = false;
    let mut disowned = false;
    let mut page_count = 0;

    let _ = details.find_node(parser, &mut |candidate| {
        if let Some(candidate_tag) = candidate.as_tag() {
            if candidate_tag
                .attributes()
                .get("style")
                .flatten()
                .and_then(|value| value.try_as_utf8_str())
                .is_some_and(|style| style.contains("opacity:0.5"))
            {
                disowned = true;
            }
            let name = candidate_tag.name();
            if uploader.is_none()
                && name == "a"
                && node_attr(candidate, "href").is_some_and(|href| {
                    href.starts_with("https://e-hentai.org/uploader/")
                        || href.starts_with("https://exhentai.org/uploader/")
                })
            {
                let text = candidate.inner_text(parser);
                let text = text.as_ref();
                uploader = Some(unescape(text).as_deref().unwrap_or(text).to_owned());
            } else if page_count == 0 && name == "div" {
                let text = candidate.inner_text(parser);
                if let Some(count) = text
                    .trim()
                    .strip_suffix(" pages")
                    .and_then(|digits| digits.parse::<i32>().ok())
                {
                    page_count = count;
                }
            }
        } else if !has_disowned_text
            && let Some(raw) = candidate.as_raw()
            && raw
                .try_as_utf8_str()
                .is_some_and(|text| text.contains("(Disowned)"))
        {
            has_disowned_text = true;
        }
        false
    });
    if uploader.is_none() && has_disowned_text {
        uploader = Some("(Disowned)".to_owned());
    }
    (uploader, disowned, page_count)
}

fn parse_thumbnail_resolution(style: &str) -> (i32, i32) {
    regex!(r"height:(\d+)px;width:(\d+)px")
        .captures(style)
        .map_or((0, 0), |captures| {
            (
                captures[1].parse().unwrap_or(0),
                captures[2].parse().unwrap_or(0),
            )
        })
}

fn page_cursor(
    dom: &VDom<'_>,
    parser: &Parser<'_>,
    element_id: &str,
    parameter: &str,
) -> Option<String> {
    let href = handle_attr(dom.get_element_by_id(element_id)?, parser, "href")?;
    regex!(r"(?:prev|next)=(\d+(?:-\d+)?)")
        .captures(href)
        .filter(|_| href.contains(parameter))
        .map(|captures| captures.index(1).to_owned())
}

#[cfg(test)]
mod tests;
