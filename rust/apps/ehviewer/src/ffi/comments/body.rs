//! A comment's body HTML as styled text runs.

use ehviewer_domain::comment_display::{display_size, links};

use super::BodyRun;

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
/// are links, by the rule of [`links`].
pub(super) fn runs(html: &str) -> Vec<BodyRun> {
    let mut out = Vec::new();
    let mut style = Style::default();
    let mut open: Vec<(String, Style)> = Vec::new();
    let mut rest = html;
    while let Some(at) = rest.find(['<', '&']) {
        append(&mut out, &rest[..at], &style);
        rest = &rest[at..];
        if let Some(tag) = rest.strip_prefix('<') {
            let Some(end) = tag.find('>') else {
                // An unterminated tag ends the body.
                rest = "";
                break;
            };
            apply(&mut out, &mut style, &mut open, &tag[..end]);
            rest = &tag[end + 1..];
        } else if let Some((decoded, length)) = entity(rest) {
            append(&mut out, decoded.encode_utf8(&mut [0; 4]), &style);
            rest = &rest[length..];
        } else {
            append(&mut out, "&", &style);
            rest = &rest[1..];
        }
    }
    append(&mut out, rest, &style);
    linkify(out)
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
        "br" => append(out, "\n", style),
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

/// Links the addresses written out in the text. An address may run through
/// several styles; an image ends it, and one that touches an explicit link
/// stays as it is.
fn linkify(runs: Vec<BodyRun>) -> Vec<BodyRun> {
    let mut out = Vec::with_capacity(runs.len());
    let mut texts = Vec::new();
    for run in runs {
        if matches!(run, BodyRun::Text { .. }) {
            texts.push(run);
        } else {
            link_texts(&mut out, &mut texts);
            out.push(run);
        }
    }
    link_texts(&mut out, &mut texts);
    out
}

/// Moves the adjacent text runs `texts` to `out`, linking their addresses.
fn link_texts(out: &mut Vec<BodyRun>, texts: &mut Vec<BodyRun>) {
    let mut whole = String::new();
    let mut explicit = Vec::new();
    for run in texts.iter() {
        if let BodyRun::Text { text, link, .. } = run {
            let start = whole.len();
            whole.push_str(text);
            if link.is_some() {
                explicit.push(start..whole.len());
            }
        }
    }
    let mut found = links(&whole);
    found.retain(|address| {
        explicit
            .iter()
            .all(|taken| taken.end <= address.start || address.end <= taken.start)
    });
    if found.is_empty() {
        out.append(texts);
        return;
    }
    let mut start = 0;
    for run in texts.drain(..) {
        let BodyRun::Text {
            text,
            bold,
            italic,
            underline,
            strike,
            link,
        } = run
        else {
            continue;
        };
        let end = start + text.len();
        let plain = Style {
            bold,
            italic,
            underline,
            strike,
            link,
        };
        let mut at = start;
        for address in &found {
            if address.end <= at || address.start >= end {
                continue;
            }
            let from = address.start.max(at);
            let to = address.end.min(end);
            append(out, &whole[at..from], &plain);
            let linked = Style {
                link: Some(whole[address.clone()].to_owned()),
                ..plain.clone()
            };
            append(out, &whole[from..to], &linked);
            at = to;
        }
        append(out, &whole[at..end], &plain);
        start = end;
    }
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
