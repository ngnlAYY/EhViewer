//! Shared gallery-tag table parsing.
//!
//! Gallery Detail and the tag-vote API expose the same row grammar with two
//! differences. Detail requires non-empty tag text but permits a
//! missing vote marker. Tag-vote responses preserve empty text but require the
//! first element child. Keeping that distinction
//! explicit prevents reuse from silently tightening or widening either protocol.

use ehviewer_domain::contracts::{GalleryTag, GalleryTagGroup, GalleryTagPower, GalleryTagVote};

use tl::{HTMLTag, Node, NodeHandle, Parser, VDom};

use crate::Error;
use crate::html::first_element_child;
use crate::text::unescape;

/// Source grammar applied to otherwise shared tag rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TagGrammar {
    /// Gallery Detail requires visible tag text and tolerates no vote child.
    Detail,
    /// Tag-vote responses permit empty text but require an element vote child.
    VoteResponse,
}

/// Parses the `#taglist` table embedded in a Gallery Detail response.
pub(crate) fn parse_detail(
    dom: &VDom<'_>,
    parser: &Parser<'_>,
) -> Result<Vec<GalleryTagGroup>, Error> {
    let table = dom
        .get_element_by_id("taglist")
        .and_then(|handle| handle.get(parser))
        .and_then(Node::as_tag)
        .ok_or_else(|| Error::Invalid("gallery tag table is missing".to_owned()))?;
    let Some(rows) = table.query_selector(parser, "tr") else {
        return Err(Error::Invalid("gallery tag row query failed".to_owned()));
    };
    rows.map(|row| parse_group(row, parser, TagGrammar::Detail))
        .collect()
}

/// Parses tag rows whose containing table is the response fragment root.
pub(crate) fn parse_vote_response(
    dom: &VDom<'_>,
    parser: &Parser<'_>,
) -> Result<Vec<GalleryTagGroup>, Error> {
    let Some(rows) = dom.query_selector("tr") else {
        return Err(Error::Invalid("gallery tag row query failed".to_owned()));
    };
    rows.filter(|row| row.get(parser).and_then(Node::children).is_some())
        .map(|row| parse_group(row, parser, TagGrammar::VoteResponse))
        .collect()
}

fn parse_group(
    row: NodeHandle,
    parser: &Parser<'_>,
    grammar: TagGrammar,
) -> Result<GalleryTagGroup, Error> {
    let Some(children) = row.get(parser).and_then(Node::children) else {
        return Err(Error::Invalid("gallery tag row is malformed".to_owned()));
    };
    let mut fields = children
        .top()
        .iter()
        .filter_map(|handle| handle.get(parser).and_then(Node::as_tag));
    let namespace = fields
        .next()
        .and_then(|field| {
            field
                .inner_text(parser)
                .strip_suffix(':')
                .map(str::to_owned)
        })
        .ok_or_else(|| Error::Invalid("gallery tag namespace is malformed".to_owned()))?;
    let tags = fields
        .next()
        .ok_or_else(|| Error::Invalid("gallery tag values are missing".to_owned()))?
        .children()
        .top()
        .iter()
        .filter_map(|handle| handle.get(parser).and_then(Node::as_tag))
        .map(|tag| parse_tag(tag, parser, grammar))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(GalleryTagGroup { namespace, tags })
}

fn parse_tag(
    tag: &HTMLTag<'_>,
    parser: &Parser<'_>,
    grammar: TagGrammar,
) -> Result<GalleryTag, Error> {
    let raw = tag.inner_text(parser);
    let decoded = unescape(&raw)
        .map_err(|_| Error::Invalid("gallery tag contains an invalid entity".to_owned()))?;
    let text = decoded.split('|').next().map_or_default(str::trim);
    if grammar == TagGrammar::Detail && text.is_empty() {
        return Err(Error::Invalid("gallery tag text is empty".to_owned()));
    }
    let power = match tag
        .attributes()
        .class()
        .and_then(|class| class.try_as_utf8_str())
    {
        Some("gt") => GalleryTagPower::Solid,
        Some("gtl") => GalleryTagPower::Active,
        Some("gtw") => GalleryTagPower::Weak,
        _ => {
            return Err(Error::Invalid("gallery tag power is malformed".to_owned()));
        }
    };
    let vote_child = first_element_child(tag, parser);
    if grammar == TagGrammar::VoteResponse && vote_child.is_none() {
        return Err(Error::Invalid(
            "gallery tag vote marker is missing".to_owned(),
        ));
    }
    let vote = match vote_child
        .and_then(|vote| vote.attributes().class())
        .and_then(|class| class.try_as_utf8_str())
    {
        Some("tup") => GalleryTagVote::Up,
        Some("tdn") => GalleryTagVote::Down,
        _ => GalleryTagVote::None,
    };
    Ok(GalleryTag {
        text: text.to_owned(),
        power,
        vote,
    })
}

#[cfg(test)]
mod tests;
