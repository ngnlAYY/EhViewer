//! A comment's body as text.

use ehviewer_domain::bbcode::StyledText;
use ehviewer_domain::text_spans::TextSpan;

/// The text of a comment body: tags dropped, a `<br>` as a line break,
/// entities decoded.
pub(super) fn plain(html: &str) -> String {
    convert(html, None)
}

/// The text of a comment body as the draft of an edit: the bold, italic,
/// underline and strikethrough tags become the styles of their text.
pub(super) fn styled(html: &str) -> StyledText {
    let mut styles = Styles::default();
    let text = convert(html, Some(&mut styles));
    let end = text.len();
    styles.spans.extend(
        styles
            .open
            .drain(..)
            .map(|(flags, start)| TextSpan { start, end, flags }),
    );
    StyledText::new(text, styles.spans)
}

/// The styles a body's tags open and close.
#[derive(Default)]
struct Styles {
    /// The open styles and where each starts.
    open: Vec<(u8, usize)>,
    spans: Vec<TextSpan>,
}

fn convert(html: &str, mut styles: Option<&mut Styles>) -> String {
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
            push_tag(&mut text, &tag[..end], styles.as_deref_mut());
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

fn push_tag(text: &mut String, tag: &str, styles: Option<&mut Styles>) {
    let (closing, tag) = tag
        .strip_prefix('/')
        .map_or((false, tag), |tag| (true, tag));
    let name = tag
        .split(|unit: char| unit.is_whitespace() || unit == '/')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let flags = match name.as_str() {
        "br" => {
            text.push('\n');
            return;
        }
        "b" | "strong" => 1,
        "i" | "em" => 2,
        "u" => 4,
        "s" | "strike" | "del" => 8,
        _ => return,
    };
    let Some(styles) = styles else {
        return;
    };
    if !closing {
        styles.open.push((flags, text.len()));
    } else if let Some(at) = styles.open.iter().rposition(|&(open, _)| open == flags) {
        let (_, start) = styles.open.remove(at);
        styles.spans.push(TextSpan {
            start,
            end: text.len(),
            flags,
        });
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
