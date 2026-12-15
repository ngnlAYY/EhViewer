//! A comment's body as text.

/// The text of a comment body: tags dropped, a `<br>` as a line break,
/// entities decoded.
pub(super) fn plain(html: &str) -> String {
    convert(html, false)
}

/// The text of a comment body as the draft of an edit: the bold, italic,
/// underline and strikethrough tags become their `BBCode`.
pub(super) fn tagged(html: &str) -> String {
    convert(html, true)
}

fn convert(html: &str, keep: bool) -> String {
    let mut text = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(at) = rest.find(['<', '&']) {
        text.push_str(&rest[..at]);
        rest = &rest[at..];
        if let Some(tag) = rest.strip_prefix('<') {
            let Some(end) = tag.find('>') else {
                rest = "";
                break;
            };
            push_tag(&mut text, &tag[..end], keep);
            rest = &tag[end + 1..];
        } else if let Some((decoded, length)) = entity(rest) {
            text.push(decoded);
            rest = &rest[length..];
        } else {
            text.push('&');
            rest = &rest[1..];
        }
    }
    text.push_str(rest);
    text
}

fn push_tag(text: &mut String, tag: &str, keep: bool) {
    let (closing, tag) = tag
        .strip_prefix('/')
        .map_or((false, tag), |tag| (true, tag));
    let name = tag
        .split(|unit: char| unit.is_whitespace() || unit == '/')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let code = match name.as_str() {
        "br" => {
            text.push('\n');
            return;
        }
        "b" | "strong" => "b",
        "i" | "em" => "i",
        "u" => "u",
        "s" | "strike" | "del" => "s",
        _ => return,
    };
    if keep {
        text.push_str(if closing { "[/" } else { "[" });
        text.push_str(code);
        text.push(']');
    }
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
