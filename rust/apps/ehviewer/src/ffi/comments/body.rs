//! A comment's body HTML as styled text runs.

use std::collections::{HashMap, VecDeque};
use std::sync::{LazyLock, Mutex, PoisonError};

use ehviewer_domain::comment_display::display_size;

use super::BodyRun;

const BODY_CACHE_CAP: usize = 256;

#[derive(Default)]
struct BodyCache {
    order: VecDeque<String>,
    entries: HashMap<String, Vec<BodyRun>>,
}

static BODY_CACHE: LazyLock<Mutex<BodyCache>> = LazyLock::new(|| Mutex::new(BodyCache::default()));

/// The schemes a bare address in the text starts with.
const SCHEMES: [&str; 2] = ["https://", "http://"];

/// What closes an address in the text.
const ADDRESS_END: &[char] = &[',', '.', ';', ':', '!', '?', ')', ']', '}', '"', '\''];

#[derive(Clone, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each flag is one independent text decoration"
)]
struct Style {
    bold: bool,
    italic: bool,
    underline: bool,
    strike: bool,
    link: Option<String>,
}

/// The runs of the body `html`: the bold, italic, underline and strikethrough
/// tags and style declarations, links, images and line breaks; every other tag
/// is dropped and the entities are decoded. Addresses written out in the text
/// are links.
pub(super) fn runs(html: &str) -> Vec<BodyRun> {
    {
        let cache = BODY_CACHE.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(cached) = cache.entries.get(html) {
            return cached.clone();
        }
    }
    let parsed = parse_runs(html);
    let mut cache = BODY_CACHE.lock().unwrap_or_else(PoisonError::into_inner);
    if !cache.entries.contains_key(html) {
        if cache.order.len() >= BODY_CACHE_CAP
            && let Some(evicted) = cache.order.pop_front()
        {
            cache.entries.remove(&evicted);
        }
        cache.order.push_back(html.to_owned());
        cache.entries.insert(html.to_owned(), parsed.clone());
    }
    parsed
}

fn parse_runs(html: &str) -> Vec<BodyRun> {
    let mut out = Vec::new();
    let mut style = Style::default();
    let mut open: Vec<(String, Style)> = Vec::new();
    let mut rest = html;
    while let Some(at) = rest.find(['<', '&']) {
        push_text(&mut out, &rest[..at], &style);
        rest = &rest[at..];
        if let Some(tag) = rest.strip_prefix('<') {
            let Some(end) = tag.find('>') else {
                return out;
            };
            apply(&mut out, &mut style, &mut open, &tag[..end]);
            rest = &tag[end + 1..];
        } else if let Some((decoded, length)) = entity(rest) {
            push_text(&mut out, decoded.encode_utf8(&mut [0; 4]), &style);
            rest = &rest[length..];
        } else {
            push_text(&mut out, "&", &style);
            rest = &rest[1..];
        }
    }
    push_text(&mut out, rest, &style);
    out
}

fn apply(out: &mut Vec<BodyRun>, style: &mut Style, open: &mut Vec<(String, Style)>, tag: &str) {
    let (closing, tag) = tag
        .strip_prefix('/')
        .map_or((false, tag), |tag| (true, tag));
    let name = tag
        .split(|unit: char| unit.is_whitespace() || unit == '/')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    if closing {
        if let Some(position) = open.iter().rposition(|(opened, _)| *opened == name) {
            open.truncate(position + 1);
            if let Some((_, before)) = open.pop() {
                *style = before;
            }
        }
        return;
    }
    match name.as_str() {
        "br" => push_text(out, "\n", style),
        "img" => {
            if let Some(url) = attribute(tag, "src") {
                let size = display_size(&url);
                out.push(BodyRun::Image {
                    url,
                    link: style.link.clone(),
                    width: size.width,
                    height: size.height,
                });
            }
        }
        "b" | "strong" | "i" | "em" | "u" | "s" | "strike" | "del" | "a" | "span" => {
            let before = style.clone();
            match name.as_str() {
                "b" | "strong" => style.bold = true,
                "i" | "em" => style.italic = true,
                "u" => style.underline = true,
                "s" | "strike" | "del" => style.strike = true,
                "a" => style.link = attribute(tag, "href").or_else(|| style.link.clone()),
                _ => declarations(
                    style,
                    attribute(tag, "style").as_deref().unwrap_or_default(),
                ),
            }
            if !tag.trim_end().ends_with('/') {
                open.push((name, before));
            }
        }
        _ => {}
    }
}

/// Applies the declarations of a `style` attribute that the body shows.
fn declarations(style: &mut Style, declared: &str) {
    for declaration in declared.split(';') {
        let Some((property, value)) = declaration.split_once(':') else {
            continue;
        };
        let (property, value) = (
            property.trim().to_ascii_lowercase(),
            value.trim().to_ascii_lowercase(),
        );
        match property.as_str() {
            "font-weight" => style.bold |= value == "bold" || value == "700",
            "font-style" => style.italic |= value == "italic",
            "text-decoration" => {
                style.underline |= value.contains("underline");
                style.strike |= value.contains("line-through");
            }
            _ => {}
        }
    }
}

/// The value of the attribute `name` of `tag`.
fn attribute(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let mut from = 0;
    while let Some(found) = lower[from..].find(name) {
        let start = from + found;
        from = start + name.len();
        let boundary = lower[..start]
            .chars()
            .next_back()
            .is_none_or(|before| before.is_whitespace() || before == '"' || before == '\'');
        let after = tag[from..].trim_start();
        let Some(value) = after.strip_prefix('=') else {
            continue;
        };
        if !boundary {
            continue;
        }
        let value = value.trim_start();
        let quote = value.chars().next().filter(|c| *c == '"' || *c == '\'');
        let raw = match quote {
            Some(quote) => value[1..].split(quote).next().unwrap_or_default(),
            None => value
                .split(|c: char| c.is_whitespace() || c == '>')
                .next()
                .unwrap_or_default(),
        };
        return Some(decode(raw));
    }
    None
}

/// `text` with its entities decoded.
fn decode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        if let Some((decoded, length)) = entity(rest) {
            out.push(decoded);
            rest = &rest[length..];
        } else {
            out.push('&');
            rest = &rest[1..];
        }
    }
    out.push_str(rest);
    out
}

/// The character an entity at the start of `text` names and its length.
fn entity(text: &str) -> Option<(char, usize)> {
    let end = text.get(..10.min(text.len()))?.find(';')?;
    let name = &text[1..end];
    let decoded = match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => ' ',
        _ => {
            let number = name.strip_prefix('#')?;
            let code = match number.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                None => number.parse().ok()?,
            };
            char::from_u32(code)?
        }
    };
    Some((decoded, end + 1))
}

/// Appends `text` in `style`; the addresses in unlinked text become links.
fn push_text(out: &mut Vec<BodyRun>, text: &str, style: &Style) {
    if text.is_empty() {
        return;
    }
    if style.link.is_some() {
        append(out, text, style);
        return;
    }
    let mut rest = text;
    while let Some(start) = SCHEMES.iter().filter_map(|scheme| rest.find(scheme)).min() {
        append(out, &rest[..start], style);
        let tail = &rest[start..];
        let stop = tail.find(char::is_whitespace).unwrap_or(tail.len());
        let address = tail[..stop].trim_end_matches(ADDRESS_END);
        let linked = Style {
            link: Some(address.to_owned()),
            ..style.clone()
        };
        append(out, address, &linked);
        rest = &tail[address.len()..];
    }
    append(out, rest, style);
}

/// Appends `text` to the last run when it has the same style.
fn append(out: &mut Vec<BodyRun>, text: &str, style: &Style) {
    if text.is_empty() {
        return;
    }
    if let Some(BodyRun::Text {
        text: last,
        bold,
        italic,
        underline,
        strike,
        link,
    }) = out.last_mut()
        && *bold == style.bold
        && *italic == style.italic
        && *underline == style.underline
        && *strike == style.strike
        && *link == style.link
    {
        last.push_str(text);
        return;
    }
    out.push(BodyRun::Text {
        text: text.to_owned(),
        bold: style.bold,
        italic: style.italic,
        underline: style.underline,
        strike: style.strike,
        link: style.link.clone(),
    });
}
