//! `BBCode` export, text-edit classification and the styled text of a draft.
//!
//! Text offsets are byte offsets on character boundaries. Text lives only for
//! one operation; nothing is logged or stored.

use crate::InvalidInput;
use crate::text_spans::{TextSpan, validate};
use std::cmp::Reverse;

mod diff;
mod styled;

pub use diff::EditPlan;
pub use styled::{Format, StyledText};

/// Half-open byte-range plan. Insertions have equal source bounds; deletions
/// have equal target bounds.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TextEdit {
    /// Original prefix end and changed source start.
    pub source_start: usize,
    /// Original suffix start and changed source end.
    pub source_end: usize,
    /// New inserted range start.
    pub target_start: usize,
    /// New inserted range end.
    pub target_end: usize,
}

/// Serializes `text` into `BBCode` using the observed style `spans`.
///
/// Spans carry bold/italic/underline/strikethrough bits (1/2/4/8) and the
/// first set bit selects the tag; a span with no bit writes none, and neither
/// does an empty one. Tags always nest: where a span ends inside one that
/// opened after it, the later ones close and open again around the end.
///
/// # Errors
/// Returns [`InvalidInput`] for a reversed or out-of-text span, a span bound
/// inside a character, or unknown flag bits.
pub fn export_bbcode(text: &str, spans: &[TextSpan]) -> Result<String, InvalidInput> {
    validate(text, spans)?;
    let mut order = (0..spans.len()).collect::<Vec<_>>();
    // Stable sort preserves source order for same-start/same-end observations.
    order.sort_by_key(|&index| (spans[index].start, Reverse(spans[index].end)));
    let mut stack: Vec<usize> = Vec::new();
    let mut next = 0;
    let mut output = String::with_capacity(text.len());
    let boundaries = text
        .char_indices()
        .map(|(offset, ch)| (offset, Some(ch)))
        .chain(std::iter::once((text.len(), None)));
    for (position, ch) in boundaries {
        if let Some(first) = stack.iter().position(|&index| spans[index].end == position) {
            let closing = stack.split_off(first);
            for &index in closing.iter().rev() {
                output.push_str(tag(spans[index].flags, true));
            }
            for index in closing {
                if spans[index].end > position {
                    output.push_str(tag(spans[index].flags, false));
                    stack.push(index);
                }
            }
        }
        let Some(ch) = ch else {
            break;
        };
        while next < order.len() && spans[order[next]].start == position {
            let index = order[next];
            next += 1;
            if spans[index].end > position {
                output.push_str(tag(spans[index].flags, false));
                stack.push(index);
            }
        }
        output.push(ch);
    }
    Ok(output)
}

/// Classifies the change from `origin` to `target`: unchanged, one insertion or
/// deletion, or a complex change that keeps the target text.
#[must_use]
pub fn plan_edit(origin: &str, target: &str) -> EditPlan {
    diff::classify(origin, target)
}

fn tag(flags: u8, close: bool) -> &'static str {
    let flag = [1, 2, 4, 8]
        .into_iter()
        .find(|&bit| flags & bit != 0)
        .unwrap_or(0);
    match (flag, close) {
        (1, false) => "[b]",
        (1, true) => "[/b]",
        (2, false) => "[i]",
        (2, true) => "[/i]",
        (4, false) => "[u]",
        (4, true) => "[/u]",
        (8, false) => "[s]",
        (8, true) => "[/s]",
        _ => "",
    }
}

#[cfg(test)]
mod tests;
