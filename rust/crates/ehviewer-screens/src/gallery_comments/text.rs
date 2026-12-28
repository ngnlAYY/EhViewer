//! A comment's body as text.

use ehviewer_domain::bbcode::StyledText;
use ehviewer_domain::comment_display::entity;
use ehviewer_domain::text_spans::TextSpan;

/// The text of a comment body: tags dropped, a `<br>` as a line break,
/// entities decoded.
pub(super) fn plain(html: &str) -> String {
    convert(html, None)
}

/// The text of a comment body as the draft of an edit: the bold, italic,
/// underline and strikethrough tags and the underline and line-through
/// declarations of spans become the styles of their text.
pub(super) fn styled(html: &str) -> StyledText {
    let mut styles = Styles::default();
    let text = convert(html, Some(&mut styles));
    let end = text.len();
    while let Some((flags, start)) = styles.open.pop() {
        styles.close(flags, start, end);
    }
    while let Some((flags, start)) = styles.spans_open.pop() {
        styles.close(flags, start, end);
    }
    StyledText::new(text, styles.spans)
}

/// The styles a body's tags open and close.
#[derive(Default)]
struct Styles {
    /// The open style tags and where each starts.
    open: Vec<(u8, usize)>,
    /// The open spans, innermost last, with the styles each declares.
    spans_open: Vec<(u8, usize)>,
    spans: Vec<TextSpan>,
}

impl Styles {
    /// Ends the styles `flags` opened at `start`, one span for each.
    fn close(&mut self, flags: u8, start: usize, end: usize) {
        self.spans.extend(
            [1, 2, 4, 8]
                .into_iter()
                .filter(|flag| flags & flag != 0)
                .map(|flags| TextSpan { start, end, flags }),
        );
    }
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
        "span" => {
            let Some(styles) = styles else {
                return;
            };
            if closing {
                if let Some((flags, start)) = styles.spans_open.pop() {
                    styles.close(flags, start, text.len());
                }
            } else if !tag.ends_with('/') {
                styles.spans_open.push((decorations(tag), text.len()));
            }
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
        styles.close(flags, start, text.len());
    }
}

/// The styles the `text-decoration` of the `style` attribute of `tag` names.
fn decorations(tag: &str) -> u8 {
    let tag = tag.to_ascii_lowercase();
    let declared = tag.match_indices("style").find_map(|(at, name)| {
        let value = tag[at + name.len()..].trim_start().strip_prefix('=')?;
        if !tag[..at].ends_with(char::is_whitespace) {
            return None;
        }
        let value = value.trim_start();
        let quote = value
            .chars()
            .next()
            .filter(|&unit| matches!(unit, '"' | '\''))?;
        value[1..].split(quote).next()
    });
    declared
        .unwrap_or_default()
        .split(';')
        .filter_map(|declaration| declaration.split_once(':'))
        .filter(|(property, _)| property.trim() == "text-decoration")
        .fold(0, |flags, (_, value)| {
            let underline = if value.contains("underline") { 4 } else { 0 };
            let strike = if value.contains("line-through") { 8 } else { 0 };
            flags | underline | strike
        })
}
