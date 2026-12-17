//! A draft's text and its styles: edits keep the styles on the characters
//! they style, a format applies to a selection, and the whole becomes
//! `BBCode`.

use super::{EditPlan, export_bbcode, plan_edit};
use crate::text_spans::{TextSpan, normalize};

const BOLD: u8 = 1;
const ITALIC: u8 = 2;
const UNDERLINE: u8 = 4;
const STRIKETHROUGH: u8 = 8;
const DECORATIONS: u8 = UNDERLINE | STRIKETHROUGH;
const ALL: u8 = BOLD | ITALIC | DECORATIONS;

/// A format the composer applies to the selected text.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Format {
    /// Bold.
    Bold,
    /// Italic.
    Italic,
    /// Underlined, in place of a strikethrough.
    Underline,
    /// Struck through, in place of an underline.
    Strikethrough,
    /// No style.
    Plain,
}

/// A text and the style spans over it, in byte offsets.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct StyledText {
    text: String,
    spans: Vec<TextSpan>,
}

impl StyledText {
    /// `text` with `spans`; a span that does not lie on its characters, or
    /// carries no known style, is dropped.
    #[must_use]
    pub fn new(text: String, spans: Vec<TextSpan>) -> Self {
        let spans = spans
            .into_iter()
            .filter(|span| {
                span.start < span.end
                    && span.end <= text.len()
                    && text.is_char_boundary(span.start)
                    && text.is_char_boundary(span.end)
                    && span.flags & ALL != 0
                    && span.flags & !ALL == 0
            })
            .collect();
        Self { text, spans }
    }

    /// The text.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The styles, one style per span, the spans of a style merged where
    /// they overlap or touch.
    #[must_use]
    pub fn spans(&self) -> Vec<TextSpan> {
        normalize(&self.text, &self.spans).unwrap_or_default()
    }

    /// The renderer's text is now `target`. One insertion or deletion keeps
    /// the styles of the characters around it and leaves the inserted text
    /// plain; any other change drops the styles.
    pub fn edit(&mut self, target: &str) {
        if self.spans.is_empty() {
            target.clone_into(&mut self.text);
            return;
        }
        match plan_edit(&self.text, target) {
            EditPlan::Original => {}
            EditPlan::Target => {
                target.clone_into(&mut self.text);
                self.spans.clear();
            }
            EditPlan::Splice(edit) => {
                let inserted = &target[edit.target_start..edit.target_end];
                let mut text = String::with_capacity(target.len());
                text.push_str(&self.text[..edit.source_start]);
                text.push_str(inserted);
                text.push_str(&self.text[edit.source_end..]);
                let shift =
                    |offset: usize| offset - edit.source_end + edit.source_start + inserted.len();
                let mut spans = Vec::with_capacity(self.spans.len());
                for span in &self.spans {
                    if span.start < edit.source_start {
                        spans.push(TextSpan {
                            end: span.end.min(edit.source_start),
                            ..*span
                        });
                    }
                    if span.end > edit.source_end {
                        spans.push(TextSpan {
                            start: shift(span.start.max(edit.source_end)),
                            end: shift(span.end),
                            flags: span.flags,
                        });
                    }
                }
                self.text = text;
                self.spans = spans;
            }
        }
    }

    /// Applies `format` to the bytes `start..end`, widened to the characters
    /// they touch. An underline replaces a strikethrough there and the other
    /// way around; plain drops every style there.
    pub fn format(&mut self, start: usize, end: usize, format: Format) {
        let start = floor(&self.text, start);
        let end = ceil(&self.text, end);
        if start >= end {
            return;
        }
        let flag = match format {
            Format::Bold => BOLD,
            Format::Italic => ITALIC,
            Format::Underline => {
                self.cut(start, end, DECORATIONS);
                UNDERLINE
            }
            Format::Strikethrough => {
                self.cut(start, end, DECORATIONS);
                STRIKETHROUGH
            }
            Format::Plain => {
                self.cut(start, end, ALL);
                return;
            }
        };
        self.spans.push(TextSpan {
            start,
            end,
            flags: flag,
        });
    }

    /// The text as `BBCode`, each style's spans merged first.
    #[must_use]
    pub fn to_bbcode(&self) -> String {
        match export_bbcode(&self.text, &self.spans()) {
            Ok(bbcode) => bbcode,
            Err(_) => self.text.clone(),
        }
    }

    /// Removes the styles `flags` from the bytes `start..end`.
    fn cut(&mut self, start: usize, end: usize, flags: u8) {
        let mut spans = Vec::with_capacity(self.spans.len());
        for span in self.spans.drain(..) {
            let cut = span.flags & flags;
            if cut == 0 || span.end <= start || span.start >= end {
                spans.push(span);
                continue;
            }
            let kept = span.flags & !flags;
            if kept != 0 {
                spans.push(TextSpan {
                    flags: kept,
                    ..span
                });
            }
            if span.start < start {
                spans.push(TextSpan {
                    start: span.start,
                    end: start,
                    flags: cut,
                });
            }
            if span.end > end {
                spans.push(TextSpan {
                    start: end,
                    end: span.end,
                    flags: cut,
                });
            }
        }
        self.spans = spans;
    }
}

/// `offset` within `text`, moved back to a character boundary.
fn floor(text: &str, offset: usize) -> usize {
    let mut offset = offset.min(text.len());
    while !text.is_char_boundary(offset) {
        offset -= 1;
    }
    offset
}

/// `offset` within `text`, moved on to a character boundary.
fn ceil(text: &str, offset: usize) -> usize {
    let mut offset = offset.min(text.len());
    while !text.is_char_boundary(offset) {
        offset += 1;
    }
    offset
}

#[cfg(test)]
mod tests;
