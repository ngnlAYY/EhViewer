//! Gallery-comment response parsing.

use std::borrow::Cow;

use chrono::NaiveDateTime;
use ehviewer_domain::contracts::{GalleryComment, GalleryCommentsPage};
use tl::{HTMLTag, Node, NodeHandle, Parser, VDom};

use crate::Error;
use crate::html::{
    first_child_by_class, first_element_child, is_document, node_attr, parse as parse_html,
};
use crate::text::unescape;

/// Parses gallery comments and their current-account interaction state.
///
/// # Errors
///
/// Returns [`Error::IpBanned`] when the response is not HTML and
/// [`Error::Invalid`] when required comment markup, dates, identifiers, or
/// escaped text are malformed. A remote warning immediately after the comment
/// header is preserved as [`Error::Invalid`].
pub fn parse(html: &str) -> Result<GalleryCommentsPage, Error> {
    let mut dom = parse_html(html, true)?;
    if !is_document(&dom) {
        return Err(Error::IpBanned(html.to_owned()));
    }
    parse_dom(&mut dom)
}

pub(crate) fn parse_dom(dom: &mut VDom<'_>) -> Result<GalleryCommentsPage, Error> {
    let (comment_handles, has_more) = {
        let parser = dom.parser();
        let comment_container = dom
            .get_element_by_id("cdiv")
            .and_then(|handle| handle.get(parser))
            .and_then(Node::as_tag)
            .ok_or_else(|| Error::Invalid("gallery comment container is missing".to_owned()))?;
        let header_handle = dom
            .get_element_by_id("chd")
            .ok_or_else(|| Error::Invalid("gallery comment header is missing".to_owned()))?;
        let children = comment_container.children();
        let child_handles = children.top().as_slice();
        let header_index = child_handles
            .iter()
            .rposition(|handle| *handle == header_handle)
            .ok_or_else(|| {
                Error::Invalid("gallery comment header is not a direct child".to_owned())
            })?;

        if let Some(warning) = child_handles
            .iter()
            .skip(header_index + 1)
            .find_map(|handle| handle.get(parser).and_then(Node::as_tag))
            .filter(|tag| tag.name() == "p")
        {
            return Err(Error::Invalid(warning.inner_text(parser).into_owned()));
        }

        let has_more = header_handle
            .get(parser)
            .and_then(Node::as_tag)
            .and_then(|header| first_element_child(header, parser))
            .is_some_and(|control| {
                control
                    .attributes()
                    .id()
                    .and_then(|id| id.try_as_utf8_str())
                    != Some("postnewcomment")
            });
        let comment_handles = comment_container
            .query_selector(parser, ".c1")
            .ok_or(Error::Invalid("gallery comment query failed".to_owned()))?
            .collect::<Vec<_>>();
        (comment_handles, has_more)
    };

    let comments = comment_handles
        .into_iter()
        .map(|handle| parse_comment(dom, handle))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(GalleryCommentsPage { comments, has_more })
}

fn parse_comment(dom: &mut VDom<'_>, handle: NodeHandle) -> Result<GalleryComment, Error> {
    let (mut comment, body_handle, underline_handles) = {
        let parser = dom.parser();
        let node = handle.get(parser).ok_or(Error::Invalid(
            "gallery comment entry is missing".to_owned(),
        ))?;
        let mut comment = parse_comment_header(node, parser)?;
        apply_comment_controls(&mut comment, node, parser);
        parse_comment_metadata(&mut comment, node, parser)?;
        let (body_handle, underline_handles) = find_comment_body(node, parser)?;
        (comment, body_handle, underline_handles)
    };

    for underline_handle in underline_handles {
        let underline = underline_handle
            .get_mut(dom.parser_mut())
            .and_then(Node::as_tag_mut)
            .ok_or(Error::Invalid(
                "gallery comment underline is malformed".to_owned(),
            ))?;
        *underline.name_mut() = "u".into();
        underline.attributes_mut().remove("style");
    }

    let body_node = body_handle.get(dom.parser()).ok_or(Error::Invalid(
        "gallery comment body disappeared".to_owned(),
    ))?;
    let body = body_node.as_tag().ok_or(Error::Invalid(
        "gallery comment body is malformed".to_owned(),
    ))?;
    comment.id = node_attr(body_node, "id")
        .and_then(|id| id.strip_prefix("comment_"))
        .and_then(|id| id.parse::<i64>().ok())
        .filter(|id| *id >= 0)
        .ok_or_else(|| Error::Invalid("gallery comment identifier is malformed".to_owned()))?;
    comment.uploader = comment.id == 0;
    comment.body_html = body.inner_html(dom.parser());
    Ok(comment)
}

fn parse_comment_header(node: &Node<'_>, parser: &Parser<'_>) -> Result<GalleryComment, Error> {
    let header = first_child_by_class(node, parser, "c3")
        .and_then(Node::as_tag)
        .ok_or_else(|| Error::Invalid("gallery comment header is missing".to_owned()))?;
    let header_children = header.children();
    let posted_text = header_children
        .top()
        .as_slice()
        .first()
        .and_then(|child| child.get(parser))
        .map(|child| child.inner_text(parser))
        .ok_or_else(|| Error::Invalid("gallery comment posted date is missing".to_owned()))?;

    Ok(GalleryComment {
        posted_at: parse_comment_time(&posted_text, "Posted on ")
            .ok_or_else(|| Error::Invalid("gallery comment posted date is malformed".to_owned()))?,
        user: first_element_child(header, parser)
            .map(|author| {
                unescaped_inner_text(
                    author,
                    parser,
                    "gallery comment author contains an invalid entity",
                )
            })
            .transpose()?,
        ..GalleryComment::default()
    })
}

fn apply_comment_controls(comment: &mut GalleryComment, node: &Node<'_>, parser: &Parser<'_>) {
    let Some(controls) = first_child_by_class(node, parser, "c4").and_then(Node::as_tag) else {
        return;
    };
    let control_children = controls.children();
    for control_handle in control_children.top().iter() {
        let Some(control_node) = control_handle.get(parser) else {
            continue;
        };
        let Some(control) = control_node.as_tag() else {
            continue;
        };
        match control.inner_text(parser).as_ref() {
            "Vote+" => {
                comment.can_vote_up = true;
                comment.voted_up =
                    node_attr(control_node, "style").is_some_and(|style| !style.is_empty());
            }
            "Vote-" => {
                comment.can_vote_down = true;
                comment.voted_down =
                    node_attr(control_node, "style").is_some_and(|style| !style.is_empty());
            }
            "Edit" => comment.editable = true,
            _ => {}
        }
    }
}

fn parse_comment_metadata(
    comment: &mut GalleryComment,
    node: &Node<'_>,
    parser: &Parser<'_>,
) -> Result<(), Error> {
    comment.score = first_child_by_class(node, parser, "c5")
        .and_then(Node::as_tag)
        .and_then(|score| first_element_child(score, parser))
        .and_then(|score| score.inner_text(parser).parse::<i32>().ok())
        .unwrap_or(0);
    comment.vote_state = first_child_by_class(node, parser, "c7")
        .and_then(Node::as_tag)
        .map(|state| {
            unescaped_inner_text(
                state,
                parser,
                "gallery comment vote state contains an invalid entity",
            )
        })
        .transpose()?;
    comment.last_edited_at = first_child_by_class(node, parser, "c8")
        .and_then(|edited| parse_comment_time(&edited.inner_text(parser), "Last edited on "))
        .unwrap_or(0);
    Ok(())
}

fn find_comment_body(
    node: &Node<'_>,
    parser: &Parser<'_>,
) -> Result<(NodeHandle, Vec<NodeHandle>), Error> {
    let body_handle = node
        .find_node(parser, &mut |candidate| {
            candidate
                .as_tag()
                .is_some_and(|tag| tag.attributes().is_class_member("c6"))
        })
        .ok_or_else(|| Error::Invalid("gallery comment body is missing".to_owned()))?;
    let body = body_handle
        .get(parser)
        .and_then(Node::as_tag)
        .ok_or(Error::Invalid(
            "gallery comment body is malformed".to_owned(),
        ))?;
    let underline_handles = body
        .query_selector(parser, "span[style='text-decoration:underline;']")
        .ok_or(Error::Invalid(
            "gallery comment underline query failed".to_owned(),
        ))?
        .collect::<Vec<_>>();
    Ok((body_handle, underline_handles))
}

fn unescaped_inner_text(
    tag: &HTMLTag<'_>,
    parser: &Parser<'_>,
    error_message: &str,
) -> Result<String, Error> {
    let raw = tag.inner_text(parser);
    unescape(&raw)
        .map(Cow::into_owned)
        .map_err(|_| Error::Invalid(error_message.to_owned()))
}

fn parse_comment_time(value: &str, prefix: &str) -> Option<i64> {
    value
        .strip_prefix(prefix)
        .and_then(|value| NaiveDateTime::parse_and_remainder(value, "%d %B %Y, %R").ok())
        .map(|(date_time, _)| date_time.and_utc().timestamp_millis())
}

#[cfg(test)]
mod tests;
