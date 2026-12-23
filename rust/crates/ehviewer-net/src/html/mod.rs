use regex_lite::{Captures, Regex};
use tl::{Bytes, HTMLTag, Node, NodeHandle, Parser, ParserOptions, VDom};

use crate::Error;
use crate::error::invalid;

/// The most levels of nested elements a parsed document holds.
const MAX_DEPTH: u32 = 512;

/// Parses `html`, indexing ids when `track_ids` is set.
///
/// # Errors
///
/// Returns [`Error::Other`] for a text the parser cannot hold and for elements
/// nested past a bound: the parsed tree's readers recurse once per level, so a
/// deeper one overflows the stack.
pub(crate) fn parse(html: &str, track_ids: bool) -> Result<VDom<'_>, Error> {
    let options = ParserOptions::default();
    let options = if track_ids {
        options.track_ids()
    } else {
        options
    };
    let dom = tl::parse(html, options).map_err(too_long)?;
    if too_deep(&dom) {
        return Err(invalid("response HTML is nested too deeply"));
    }
    Ok(dom)
}

/// Whether an element nests past [`MAX_DEPTH`]. A child follows its parent in
/// the parser's node list, so one pass over the list reaches every level.
fn too_deep(dom: &VDom<'_>) -> bool {
    let nodes = dom.nodes();
    let mut depth = vec![1_u32; nodes.len()];
    for (index, node) in nodes.iter().enumerate() {
        let Some(tag) = node.as_tag() else {
            continue;
        };
        let below = depth[index] + 1;
        for child in tag.children().top().iter() {
            if below > MAX_DEPTH {
                return true;
            }
            depth[child.get_inner() as usize] = below;
        }
    }
    false
}

/// The parser refuses only a text longer than its 32-bit offsets reach.
pub(crate) fn too_long(_: tl::ParseError) -> Error {
    invalid("response HTML is too long")
}

/// Whether the parsed text is an HTML document; the site's ban notices are
/// plain text.
pub(crate) fn is_document(dom: &VDom<'_>) -> bool {
    dom.version().is_some()
}

/// The first match of `regex`, every match of which starts with `literal`.
///
/// The search for the literal skips the text before it, which the regex engine
/// would otherwise step through byte by byte.
pub(crate) fn captures_from<'h>(
    regex: &Regex,
    haystack: &'h str,
    literal: &str,
) -> Option<Captures<'h>> {
    regex.captures_at(haystack, haystack.find(literal)?)
}

pub(crate) fn first_by_class<'a>(dom: &'a VDom<'_>, name: &str) -> Option<&'a Node<'a>> {
    dom.get_elements_by_class_name(name)
        .next()?
        .get(dom.parser())
}

pub(crate) fn first_child_by_class<'a>(
    node: &'a Node<'_>,
    parser: &'a Parser<'_>,
    name: &str,
) -> Option<&'a Node<'a>> {
    node.find_node(parser, &mut |candidate| {
        candidate
            .as_tag()
            .is_some_and(|tag| tag.attributes().is_class_member(name))
    })?
    .get(parser)
}

pub(crate) fn first_element_child<'a>(
    tag: &'a HTMLTag<'_>,
    parser: &'a Parser<'_>,
) -> Option<&'a HTMLTag<'a>> {
    tag.children()
        .top()
        .iter()
        .find_map(|handle| handle.get(parser).and_then(Node::as_tag))
}

pub(crate) fn child_by_id<'a>(
    node: &'a Node<'_>,
    parser: &'a Parser<'_>,
    id: &str,
) -> Option<&'a Node<'a>> {
    let id = Bytes::from(id);
    node.find_node(parser, &mut |candidate| {
        candidate
            .as_tag()
            .and_then(|tag| tag.attributes().id())
            .is_some_and(|candidate_id| candidate_id.eq(&id))
    })?
    .get(parser)
}

pub(crate) fn first_descendant_attr<'a>(
    node: &'a Node<'_>,
    parser: &'a Parser<'_>,
    attribute: &'a str,
) -> Option<&'a str> {
    let handle = node.find_node(parser, &mut |candidate| {
        node_attr(candidate, attribute).is_some()
    })?;
    handle_attr(handle, parser, attribute)
}

pub(crate) fn handle_attr<'a>(
    handle: NodeHandle,
    parser: &'a Parser<'_>,
    attribute: &'a str,
) -> Option<&'a str> {
    node_attr(handle.get(parser)?, attribute)
}

pub(crate) fn node_attr<'a>(node: &'a Node<'_>, attribute: &'a str) -> Option<&'a str> {
    node.as_tag()?
        .attributes()
        .get(attribute)??
        .try_as_utf8_str()
}

#[cfg(test)]
mod tests;
