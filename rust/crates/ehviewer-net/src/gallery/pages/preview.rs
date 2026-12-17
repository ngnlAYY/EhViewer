//! Gallery-preview and total-page response parsing.

use ehviewer_domain::contracts::{GalleryPreview, GalleryPreviewPage};

use tl::{Node, Parser, ParserOptions, VDom};

use crate::gallery::Error;
use crate::html::{first_by_class, handle_attr};

/// Parses preview thumbnails and the gallery's total image-page count.
///
/// # Errors
///
/// Returns [`Error::GalleryUnavailable`] when the remote page contains its
/// gallery-unavailable panel, [`Error::IpBanned`] when the response is not
/// HTML, and [`Error::Invalid`] for missing or malformed preview/page markup.
pub fn parse(html: &str) -> Result<GalleryPreviewPage, Error> {
    let dom = tl::parse(html, ParserOptions::default())
        .map_err(|error| Error::Invalid(format!("invalid gallery-preview HTML: {error}")))?;
    if dom.version().is_none() {
        return Err(Error::IpBanned(html.to_owned()));
    }
    parse_dom(&dom, dom.parser())
}

pub(crate) fn parse_dom(dom: &VDom<'_>, parser: &Parser<'_>) -> Result<GalleryPreviewPage, Error> {
    if let Some(error) = first_by_class(dom, "d") {
        let message = error.inner_text(parser).trim().to_owned();
        if !message.is_empty() {
            return Err(Error::GalleryUnavailable(message));
        }
    }

    let preview_container = dom
        .get_element_by_id("gdt")
        .and_then(|handle| handle.get(parser))
        .and_then(Node::as_tag)
        .ok_or_else(|| Error::Invalid("gallery preview container is missing".to_owned()))?;
    let preview_children = preview_container.children();
    let preview_handles = preview_children
        .top()
        .iter()
        .filter(|handle| handle.get(parser).and_then(Node::as_tag).is_some());
    let previews = preview_handles
        .map(|handle| parse_preview(handle.get(parser), parser))
        .collect::<Result<Vec<_>, _>>()?;
    if previews.is_empty() {
        return Err(Error::Invalid(
            "gallery preview container has no previews".to_owned(),
        ));
    }
    let total = parse_total_pages(dom, parser)?;
    if previews.iter().any(|preview| preview.position >= total) {
        return Err(Error::Invalid(
            "gallery preview position exceeds the total page count".to_owned(),
        ));
    }

    Ok(GalleryPreviewPage { previews, total })
}

fn parse_preview(node: Option<&Node<'_>>, parser: &Parser<'_>) -> Result<GalleryPreview, Error> {
    let anchor = node.and_then(Node::as_tag).ok_or_else(|| {
        Error::Invalid("gallery preview entry is not an anchor element".to_owned())
    })?;
    let href = anchor
        .attributes()
        .get("href")
        .flatten()
        .and_then(|value| value.try_as_utf8_str())
        .ok_or_else(|| Error::Invalid("gallery preview link is missing".to_owned()))?;
    let link = regex!(r##"(?:https?://[^"#]+/s/([0-9a-f]{10})/\d+-|#page)(\d+)"##)
        .captures(href)
        .ok_or_else(|| Error::Invalid("gallery preview link is malformed".to_owned()))?;
    let page_token = link.get(1).map_or("", |value| value.as_str());
    let position = link[2]
        .parse::<i32>()
        .ok()
        .and_then(|page| page.checked_sub(1))
        .filter(|position| *position >= 0)
        .ok_or_else(|| Error::Invalid("gallery preview position is invalid".to_owned()))?;

    let preview = anchor
        .query_selector(parser, "div[title]")
        .and_then(|mut matches| matches.next())
        .ok_or_else(|| Error::Invalid("gallery preview image is missing".to_owned()))?;
    let style = handle_attr(preview, parser, "style")
        .ok_or_else(|| Error::Invalid("gallery preview style is missing".to_owned()))?;
    let style = regex!(r"\D+(\d+)\D+(\d+)[^(]+\(([^)]+)\)(?: -(\d+))?")
        .captures(style)
        .ok_or_else(|| Error::Invalid("gallery preview style is malformed".to_owned()))?;
    let clip_width = parse_positive_dimension(&style[1], "width")?;
    let clip_height = parse_positive_dimension(&style[2], "height")?;
    let url = style[3].to_owned();

    if let Some(offset) = style.get(4) {
        let offset_x = offset
            .as_str()
            .parse::<i32>()
            .map_err(|_| Error::Invalid("gallery preview offset is invalid".to_owned()))?;
        Ok(GalleryPreview::v2(
            url,
            position,
            page_token,
            offset_x,
            clip_width,
            clip_height,
        ))
    } else {
        Ok(GalleryPreview::v1(url, position, page_token))
    }
}

fn parse_positive_dimension(value: &str, name: &str) -> Result<i32, Error> {
    value
        .parse::<i32>()
        .ok()
        .filter(|value| *value > 0)
        .ok_or_else(|| Error::Invalid(format!("gallery preview {name} is invalid")))
}

fn parse_total_pages(dom: &VDom<'_>, parser: &Parser<'_>) -> Result<i32, Error> {
    let table = dom
        .get_element_by_id("gdd")
        .and_then(|handle| handle.get(parser))
        .and_then(Node::as_tag)
        .ok_or_else(|| Error::Invalid("gallery detail table is missing".to_owned()))?;
    table
        .query_selector(parser, "td.gdt2")
        .and_then(|matches| {
            matches
                .filter_map(|handle| {
                    let text = handle.get(parser)?.inner_text(parser);
                    text.trim().strip_suffix(" pages")?.parse::<i32>().ok()
                })
                .find(|total| *total > 0)
        })
        .ok_or_else(|| Error::Invalid("gallery page count is missing or invalid".to_owned()))
}

#[cfg(test)]
mod tests {
    use crate::gallery::Error;
    use ehviewer_domain::contracts::GalleryPreview;

    use super::{parse, parse_preview};

    const FULL_PAGE: &str = include_str!("../../../test_data/gallery_preview.html");
    const UNAVAILABLE_PAGE: &str =
        include_str!("../../../test_data/gallery_preview_unavailable.html");
    #[test]
    fn parses_standalone_and_sprite_previews_from_offline_html() {
        let page = parse(FULL_PAGE).expect("the checked-in preview page should parse");
        assert_eq!(page.total, 12);
        assert_eq!(page.previews.len(), 2);
        assert_eq!(
            page.previews[0],
            GalleryPreview::v1("https://img.example/one.jpg", 0, "abcdef1234")
        );
        assert_eq!(
            page.previews[1],
            GalleryPreview::v2("https://img.example/sprite.jpg", 1, "", 16, 80, 120)
        );
    }

    #[test]
    fn returns_typed_unavailable_and_non_html_errors() {
        assert_eq!(
            parse(UNAVAILABLE_PAGE),
            Err(Error::GalleryUnavailable(
                "Gallery removed by uploader".to_owned()
            ))
        );
        assert_eq!(parse("blocked"), Err(Error::IpBanned("blocked".to_owned())));
    }

    #[test]
    fn ignores_an_empty_unavailable_marker() {
        let html = FULL_PAGE.replacen("<body>", "<body><div class='d'></div>", 1);
        assert_eq!(
            parse(&html).expect("empty marker should be ignored").total,
            12
        );
    }

    #[test]
    fn rejects_missing_or_malformed_preview_markup() {
        let cases = [
            (
                "<!doctype html><html><body><div id='gdd'><td class='gdt2'>1 pages</td></div></body></html>",
                "container is missing",
            ),
            (
                "<!doctype html><html><body><div id='gdt'></div><div id='gdd'><td class='gdt2'>1 pages</td></div></body></html>",
                "has no previews",
            ),
            (
                "<!doctype html><html><body><div id='gdt'><div></div></div><div id='gdd'><td class='gdt2'>1 pages</td></div></body></html>",
                "link is missing",
            ),
            (
                "<!doctype html><html><body><div id='gdt'><a href='bad'><div title='x' style='width:1px;height:1px;background:url(x)'></div></a></div><div id='gdd'><td class='gdt2'>1 pages</td></div></body></html>",
                "link is malformed",
            ),
            (
                "<!doctype html><html><body><div id='gdt'><a href='#page0'><div title='x' style='width:1px;height:1px;background:url(x)'></div></a></div><div id='gdd'><td class='gdt2'>1 pages</td></div></body></html>",
                "position is invalid",
            ),
            (
                "<!doctype html><html><body><div id='gdt'><a href='#page1'></a></div><div id='gdd'><td class='gdt2'>1 pages</td></div></body></html>",
                "image is missing",
            ),
            (
                "<!doctype html><html><body><div id='gdt'><a href='#page1'><div title='x'></div></a></div><div id='gdd'><td class='gdt2'>1 pages</td></div></body></html>",
                "style is missing",
            ),
            (
                "<!doctype html><html><body><div id='gdt'><a href='#page1'><div title='x' style='bad'></div></a></div><div id='gdd'><td class='gdt2'>1 pages</td></div></body></html>",
                "style is malformed",
            ),
            (
                "<!doctype html><html><body><div id='gdt'><a href='#page1'><div title='x' style='width:0px;height:1px;background:url(x)'></div></a></div><div id='gdd'><td class='gdt2'>1 pages</td></div></body></html>",
                "width is invalid",
            ),
            (
                "<!doctype html><html><body><div id='gdt'><a href='#page1'><div title='x' style='width:1px;height:1px;background:url(x) -999999999999999999999px 0'></div></a></div><div id='gdd'><td class='gdt2'>1 pages</td></div></body></html>",
                "offset is invalid",
            ),
            (
                "<!doctype html><html><body><div id='gdt'><a href='#page1'><div title='x' style='width:1px;height:1px;background:url(x)'></div></a></div></body></html>",
                "detail table is missing",
            ),
            (
                "<!doctype html><html><body><div id='gdt'><a href='#page1'><div title='x' style='width:1px;height:1px;background:url(x)'></div></a></div><div id='gdd'><td class='gdt2'>unknown</td></div></body></html>",
                "page count",
            ),
            (
                "<!doctype html><html><body><div id='gdt'><a href='#page2'><div title='x' style='width:1px;height:1px;background:url(x)'></div></a></div><div id='gdd'><td class='gdt2'>1 pages</td></div></body></html>",
                "exceeds the total",
            ),
        ];

        for (html, expected) in cases {
            let error = parse(html).expect_err("malformed preview HTML must be rejected");
            assert!(error.to_string().contains(expected), "{error}");
        }

        let dom = tl::parse("<!doctype html><html></html>", tl::ParserOptions::default())
            .expect("test HTML should parse");
        assert!(
            parse_preview(None, dom.parser())
                .expect_err("an absent entry must be rejected")
                .to_string()
                .contains("not an anchor")
        );
    }

    #[test]
    fn parses_success_and_reports_an_unavailable_gallery() {
        assert_eq!(parse(FULL_PAGE).expect("preview should parse").total, 12);
        assert_eq!(
            parse(UNAVAILABLE_PAGE),
            Err(Error::GalleryUnavailable(
                "Gallery removed by uploader".to_owned()
            ))
        );
    }
}
