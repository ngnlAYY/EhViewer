use super::*;
fn span(start: usize, end: usize, flags: u8) -> TextSpan {
    TextSpan { start, end, flags }
}
fn normalized(spans: &[TextSpan]) -> Result<Vec<TextSpan>, InvalidInput> {
    normalize(&"x".repeat(100), spans)
}
#[test]
fn merges_overlap_adjacency_duplicates_and_containment_by_style() {
    let plan = normalized(&[
        span(7, 9, 1),
        span(1, 4, 3),
        span(4, 7, 1),
        span(2, 3, 1),
        span(1, 4, 3),
        span(10, 11, 4),
        span(12, 13, 8),
    ]);
    assert_eq!(
        plan.unwrap(),
        vec![
            span(1, 9, 1),
            span(1, 4, 2),
            span(10, 11, 4),
            span(12, 13, 8)
        ]
    );
}
#[test]
fn ignores_empty_and_unrecognized_spans_preserving_separate_runs() {
    assert_eq!(
        normalized(&[span(3, 3, 15), span(0, 10, 0), span(8, 9, 2), span(1, 2, 2)]).unwrap(),
        vec![span(1, 2, 2), span(8, 9, 2)]
    );
    assert_eq!(normalized(&[]).unwrap(), [] as [_; 0]);
}
#[test]
fn rejects_out_of_bounds_reversed_ranges_and_unknown_flags() {
    for s in [span(9, 8, 1), span(0, 101, 1), span(0, 1, 16)] {
        assert_eq!(normalized(&[s]), Err(InvalidInput));
    }
}
#[test]
fn rejects_bounds_inside_a_character() {
    assert_eq!(normalize("a\u{1f600}", &[span(2, 3, 1)]), Err(InvalidInput));
    assert_eq!(normalize("a\u{1f600}", &[span(0, 2, 1)]), Err(InvalidInput));
    assert_eq!(
        normalize("a\u{1f600}", &[span(1, 5, 1)]).unwrap(),
        vec![span(1, 5, 1)]
    );
}
#[test]
fn merges_spans_of_a_short_text() {
    let spans = [span(3, 6, 3), span(0, 3, 1)];
    assert_eq!(
        normalize("abcdefghijkl", &spans).unwrap(),
        vec![span(0, 6, 1), span(3, 6, 2)]
    );
}
