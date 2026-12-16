//! The draft's styles and the composer's formats in the renderer's UTF-16
//! units.

use ehviewer_domain::bbcode::{Format, StyledText};
use ehviewer_i18n::{Catalog, Str};

use super::records::{DraftFormat, DraftSpan, DraftStyle, FormatEntry};

/// The byte offset of the character of `text` that holds the UTF-16 unit
/// `unit`; past the end, the text's length.
pub(super) fn byte_offset(text: &str, unit: u32) -> usize {
    let mut counted = 0_u32;
    for (offset, character) in text.char_indices() {
        let next = counted + u32::try_from(character.len_utf16()).unwrap_or(2);
        if next > unit {
            return offset;
        }
        counted = next;
    }
    text.len()
}

/// The UTF-16 units of `text` before its byte `offset`.
fn units(text: &str, offset: usize) -> u32 {
    let head = text.get(..offset).unwrap_or(text);
    u32::try_from(head.encode_utf16().count()).unwrap_or(u32::MAX)
}

/// The styles of `draft`, one record per style.
pub(super) fn styles(draft: &StyledText) -> Vec<DraftSpan> {
    let text = draft.text();
    draft
        .spans()
        .into_iter()
        .flat_map(|span| {
            [
                (1, DraftStyle::Bold),
                (2, DraftStyle::Italic),
                (4, DraftStyle::Underline),
                (8, DraftStyle::Strikethrough),
            ]
            .into_iter()
            .filter(move |&(bit, _)| span.flags & bit != 0)
            .map(move |(_, style)| DraftSpan {
                style,
                start: units(text, span.start),
                end: units(text, span.end),
            })
        })
        .collect()
}

/// The domain's format of the menu's `format`.
pub(super) const fn format(format: DraftFormat) -> Format {
    match format {
        DraftFormat::Bold => Format::Bold,
        DraftFormat::Italic => Format::Italic,
        DraftFormat::Underline => Format::Underline,
        DraftFormat::Strikethrough => Format::Strikethrough,
        DraftFormat::Plain => Format::Plain,
    }
}

/// The entries of the composer's text menu.
pub(super) fn entries(catalog: Catalog) -> Vec<FormatEntry> {
    [
        (DraftFormat::Bold, Str::FormatBold),
        (DraftFormat::Italic, Str::FormatItalic),
        (DraftFormat::Underline, Str::FormatUnderline),
        (DraftFormat::Strikethrough, Str::FormatStrikethrough),
        (DraftFormat::Plain, Str::FormatPlain),
    ]
    .into_iter()
    .map(|(format, key)| FormatEntry {
        format,
        label: catalog.text(key).to_owned(),
    })
    .collect()
}
