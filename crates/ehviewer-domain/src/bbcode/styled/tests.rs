use super::{Format, StyledText};
use crate::text_spans::TextSpan;

fn span(start: usize, end: usize, flags: u8) -> TextSpan {
    TextSpan { start, end, flags }
}

fn bold(text: &str, start: usize, end: usize) -> StyledText {
    StyledText::new(text.to_owned(), vec![span(start, end, 1)])
}

#[test]
fn an_insertion_keeps_the_styles_around_it_and_stays_plain() {
    let mut draft = bold("hello world", 6, 11);
    draft.edit("hello big world");
    assert_eq!(draft.spans(), [span(10, 15, 1)]);
    assert_eq!(draft.to_bbcode(), "hello big [b]world[/b]");

    let mut inside = bold("hello", 0, 5);
    inside.edit("helXlo");
    assert_eq!(inside.text(), "helXlo");
    assert_eq!(inside.to_bbcode(), "[b]hel[/b]X[b]lo[/b]");
}

#[test]
fn a_deletion_moves_the_styles_after_it() {
    let mut draft = bold("hello world", 6, 11);
    draft.edit("helworld");
    assert_eq!(draft.spans(), [span(3, 8, 1)]);
    draft.edit("helworld");
    assert_eq!(draft.spans(), [span(3, 8, 1)]);
}

#[test]
fn a_replaced_text_drops_the_styles_and_a_plain_one_takes_any_text() {
    let mut draft = bold("abc", 0, 3);
    draft.edit("xyz");
    assert_eq!(draft.text(), "xyz");
    assert!(draft.spans().is_empty());

    let mut plain = StyledText::default();
    plain.edit("typed [b]tags[/b]");
    assert_eq!(plain.to_bbcode(), "typed [b]tags[/b]");
}

#[test]
fn formats_style_the_selection_and_decorations_replace_each_other() {
    let mut draft = StyledText::new("one two three".to_owned(), Vec::new());
    draft.format(0, 7, Format::Strikethrough);
    draft.format(4, 13, Format::Underline);
    assert_eq!(draft.spans(), [span(4, 13, 4), span(0, 4, 8)]);
    assert_eq!(draft.to_bbcode(), "[s]one [/s][u]two three[/u]");

    draft.format(0, 3, Format::Bold);
    draft.format(8, 13, Format::Italic);
    assert_eq!(
        draft.to_bbcode(),
        "[s][b]one[/b] [/s][u]two [i]three[/i][/u]"
    );
}

#[test]
fn plain_clears_the_selection_only() {
    let mut draft = bold("one two three", 0, 13);
    draft.format(4, 7, Format::Plain);
    assert_eq!(draft.to_bbcode(), "[b]one [/b]two[b] three[/b]");
    draft.format(5, 5, Format::Bold);
    assert_eq!(draft.to_bbcode(), "[b]one [/b]two[b] three[/b]");
}

#[test]
fn offsets_widen_to_the_characters_they_touch_and_bad_spans_drop() {
    let mut draft = StyledText::new("日本語".to_owned(), Vec::new());
    draft.format(1, 4, Format::Bold);
    assert_eq!(draft.to_bbcode(), "[b]日本[/b]語");
    draft.format(7, 99, Format::Italic);
    assert_eq!(draft.to_bbcode(), "[b]日本[/b][i]語[/i]");
    draft.format(99, 120, Format::Underline);
    assert_eq!(draft.to_bbcode(), "[b]日本[/b][i]語[/i]");

    let kept = StyledText::new(
        "abc".to_owned(),
        vec![
            span(0, 9, 1),
            span(2, 1, 1),
            span(0, 1, 16),
            span(1, 1, 2),
            span(0, 2, 2),
        ],
    );
    assert_eq!(kept.spans(), [span(0, 2, 2)]);
}
