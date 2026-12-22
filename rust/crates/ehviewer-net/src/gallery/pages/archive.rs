//! Gallery archive-list and final-download response parsing.

use ehviewer_domain::contracts::{
    ArchiveDownloadTarget, ArchiveFunds, ArchiveListPage, ArchiveOption,
};

use tl::{HTMLTag, Node, Parser, VDom};
use url::Url;

use crate::Error;
use crate::html::{captures_from, is_document, node_attr, parse as parse_document};
use crate::text::grouped_i32;

const ERROR_NEED_HATH_CLIENT: &str =
    "You must have a H@H client assigned to your account to use this feature.";
const ERROR_INSUFFICIENT_FUNDS: &str = "You do not have enough funds to download this archive.";

/// Parses available direct and H@H archive choices.
///
/// `include_funds` must be `false` when the caller already fetched the active
/// account's balances from a separate endpoint. The returned option order and
/// display strings are preserved.
///
/// # Errors
///
/// Returns [`Error::Invalid`] when required archive markup or requested balance
/// values are missing or malformed.
pub fn parse_list(html: &str, include_funds: bool) -> Result<ArchiveListPage, Error> {
    let dom = parse_html(html)?;
    let parser = dom.parser();
    let mut options = parse_direct_options(&dom, parser)?;
    options.extend(parse_hath_options(html));
    let funds = include_funds.then(|| parse_funds(html)).transpose()?;
    Ok(ArchiveListPage { options, funds })
}

/// Parses and validates the final archive download URL.
///
/// A response without the `continue` element is a successful pending result so
/// the caller may retry once. A present link must be an
/// absolute HTTPS URL without credentials or a fragment. Query fields
/// are preserved, and exactly one `start=1` field is required in the result.
///
/// # Errors
///
/// Returns typed H@H/funds failures for the two established remote messages and
/// [`Error::Invalid`] for malformed or unsafe final targets.
pub fn parse_target(html: &str) -> Result<ArchiveDownloadTarget, Error> {
    if html.contains(ERROR_NEED_HATH_CLIENT) {
        return Err(Error::NoHathClient);
    }
    if html.contains(ERROR_INSUFFICIENT_FUNDS) {
        return Err(Error::InsufficientFunds);
    }

    let dom = parse_html(html)?;
    let parser = dom.parser();
    let Some(continue_handle) = dom.get_element_by_id("continue") else {
        return Ok(ArchiveDownloadTarget { url: None });
    };
    let continue_node = continue_handle.get(parser).ok_or(Error::Invalid(
        "gallery archive continue element is missing".to_owned(),
    ))?;
    let continue_tag = continue_node.as_tag().ok_or(Error::Invalid(
        "gallery archive continue element is malformed".to_owned(),
    ))?;
    let anchor = first_descendant(continue_tag, parser, "a")
        .ok_or_else(|| Error::Invalid("gallery archive continue link is missing".to_owned()))?;
    let href = anchor
        .attributes()
        .get("href")
        .flatten()
        .and_then(|value| value.try_as_utf8_str())
        .ok_or_else(|| Error::Invalid("gallery archive target is missing".to_owned()))?;
    let href = href.replace("&amp;", "&");
    let url = validate_target(&href)?;
    Ok(ArchiveDownloadTarget { url: Some(url) })
}

fn parse_html(html: &str) -> Result<VDom<'_>, Error> {
    let dom = parse_document(html, true)?;
    if !is_document(&dom) {
        return Err(Error::invalid("gallery archive response is not HTML"));
    }
    Ok(dom)
}

fn parse_direct_options(dom: &VDom<'_>, parser: &Parser<'_>) -> Result<Vec<ArchiveOption>, Error> {
    let container = dom
        .get_element_by_id("db")
        .and_then(|handle| handle.get(parser))
        .and_then(Node::as_tag)
        .and_then(|database| first_descendant(database, parser, "div"))
        .ok_or_else(|| Error::Invalid("gallery archive choices are missing".to_owned()))?;
    let children = container.children();
    Ok(children
        .top()
        .iter()
        .filter_map(|handle| handle.get(parser))
        .filter_map(|node| parse_direct_option(node, parser))
        .collect())
}

fn parse_direct_option(node: &Node<'_>, parser: &Parser<'_>) -> Option<ArchiveOption> {
    let tag = node.as_tag()?;
    let style = node_attr(node, "style")?;
    if tag.name() != "div" || style.contains("color:#CCCCCC") {
        return None;
    }

    let form = first_descendant(tag, parser, "form")?;
    let input = first_descendant(form, parser, "input")?;
    let size = first_descendant(first_descendant(tag, parser, "p")?, parser, "strong")?;
    let cost = first_descendant(first_descendant(tag, parser, "div")?, parser, "strong")?;
    Some(ArchiveOption {
        resolution: input
            .attributes()
            .get("value")
            .flatten()?
            .try_as_utf8_str()?
            .to_owned(),
        name: String::new(),
        size: size.inner_text(parser).into_owned(),
        cost: cost.inner_text(parser).replace(',', ""),
        is_hath: false,
    })
}

fn parse_hath_options(html: &str) -> Vec<ArchiveOption> {
    // Every match starts with this; the engine need not step through the text before it.
    let options = html.find(r#"<p><a href=""#).map_or("", |at| &html[at..]);
    regex!(
        r#"<p><a href="[^"]*" onclick="return do_hathdl\('([0-9]+|org)'\)">([^<]+)</a></p>\s*<p>([\w. ]+)</p>\s*<p>([\w. ]+)</p>"#
    )
    .captures_iter(options)
    .map(|capture| ArchiveOption {
        resolution: capture[1].to_owned(),
        name: capture[2].to_owned(),
        size: capture[3].to_owned(),
        cost: capture[4].to_owned(),
        is_hath: true,
    })
    .collect()
}

fn parse_funds(html: &str) -> Result<ArchiveFunds, Error> {
    let regex = regex!(r"<p>([\d,]+) GP \[[^]]*] &nbsp; ([\d,]+) Credits \[[^]]*]</p>");
    let capture = captures_from(regex, html, "<p>")
        .ok_or_else(|| Error::Invalid("gallery archive funds are missing".to_owned()))?;
    Ok(ArchiveFunds {
        gp: grouped_i32(&capture[1]) / 1_000,
        credit: grouped_i32(&capture[2]),
    })
}

fn validate_target(href: &str) -> Result<String, Error> {
    if href.trim() != href || href.chars().any(char::is_control) {
        return Err(Error::Invalid(
            "gallery archive target contains invalid characters".to_owned(),
        ));
    }
    let mut url = Url::parse(href)
        .map_err(|_| Error::Invalid("gallery archive target is malformed".to_owned()))?;
    if url.scheme() != "https" {
        return Err(Error::Invalid(
            "gallery archive target must use HTTPS".to_owned(),
        ));
    }
    if url.host_str().is_none() {
        return Err(Error::Invalid(
            "gallery archive target host is missing".to_owned(),
        ));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(Error::Invalid(
            "gallery archive target credentials are forbidden".to_owned(),
        ));
    }
    if url.fragment().is_some() {
        return Err(Error::Invalid(
            "gallery archive target fragment is forbidden".to_owned(),
        ));
    }

    let start_values = url
        .query_pairs()
        .filter_map(|(name, value)| (name == "start").then_some(value.into_owned()))
        .collect::<Vec<_>>();
    match start_values.as_slice() {
        [] => {
            url.query_pairs_mut().append_pair("start", "1");
        }
        [value] if value == "1" => {}
        _ => {
            return Err(Error::Invalid(
                "gallery archive target has a conflicting start query".to_owned(),
            ));
        }
    }
    Ok(url.into())
}

fn first_descendant<'a>(
    tag: &'a HTMLTag<'_>,
    parser: &'a Parser<'_>,
    selector: &str,
) -> Option<&'a HTMLTag<'a>> {
    tag.query_selector(parser, selector)?
        .next()?
        .get(parser)?
        .as_tag()
}

#[cfg(test)]
mod tests;
