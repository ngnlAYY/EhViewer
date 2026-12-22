//! Text-span normalization over byte offsets, and the whitespace texts are
//! trimmed with.

use crate::InvalidInput;

/// Whether `character` is whitespace to the application's text rules: Unicode's
/// `White_Space` without U+0085, and U+001C to U+001F.
#[must_use]
pub fn is_text_whitespace(character: char) -> bool {
    matches!(character, '\u{1c}'..='\u{1f}') || (character.is_whitespace() && character != '\u{85}')
}

/// One observed half-open span of a text, potentially carrying multiple
/// recognized styles. Offsets are byte offsets on character boundaries.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TextSpan {
    /// Inclusive start offset.
    pub start: usize,
    /// Exclusive end offset.
    pub end: usize,
    /// Bold, italic, underline and strikethrough bits (1, 2, 4 and 8).
    pub flags: u8,
}

/// Checks that every span is ordered, lies within `text` on character
/// boundaries and carries only the four recognized flag bits.
pub(crate) fn validate(text: &str, spans: &[TextSpan]) -> Result<(), InvalidInput> {
    let valid = spans.iter().all(|s| {
        s.start <= s.end
            && s.end <= text.len()
            && text.is_char_boundary(s.start)
            && text.is_char_boundary(s.end)
            && s.flags <= 15
    });
    if valid { Ok(()) } else { Err(InvalidInput) }
}

/// Normalizes each style independently, in the style order bold, italic,
/// underline, strikethrough.
///
/// `spans` are all spans of `text` in source order, including empty and
/// unrecognized ones. Overlapping and touching spans of one style merge.
///
/// # Errors
/// Returns [`InvalidInput`] for a reversed or out-of-text span, a span bound
/// inside a character, or flags outside the four recognized bits.
pub fn normalize(text: &str, spans: &[TextSpan]) -> Result<Vec<TextSpan>, InvalidInput> {
    validate(text, spans)?;
    let mut output = Vec::new();
    for flag in [1, 2, 4, 8] {
        let mut group = spans
            .iter()
            .filter(|s| s.flags & flag != 0 && s.start != s.end)
            .copied()
            .collect::<Vec<_>>();
        group.sort_by_key(|s| (s.start, s.end));
        let mut current: Option<TextSpan> = None;
        for span in group {
            match current.as_mut() {
                Some(merged) if span.start <= merged.end => merged.end = merged.end.max(span.end),
                _ => {
                    if let Some(previous) = current.take() {
                        output.push(previous);
                    }
                    current = Some(TextSpan {
                        flags: flag,
                        ..span
                    });
                }
            }
        }
        if let Some(previous) = current {
            output.push(previous);
        }
    }
    Ok(output)
}

#[cfg(test)]
mod tests;
