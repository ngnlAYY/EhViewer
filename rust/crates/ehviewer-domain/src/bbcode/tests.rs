use super::*;

fn span(start: usize, end: usize, flags: u8) -> TextSpan {
    TextSpan { start, end, flags }
}
fn exported(spans: &[TextSpan]) -> String {
    export_bbcode("abcd", spans).unwrap()
}

#[test]
fn export_preserves_all_tags_and_source_order_for_equal_bounds() {
    for (flag, tag) in [
        (1, "b"),
        (2, "i"),
        (4, "u"),
        (8, "s"),
        (3, "b"),
        (5, "b"),
        (9, "b"),
        (6, "i"),
        (10, "i"),
        (12, "u"),
        (15, "b"),
    ] {
        assert_eq!(
            exported(&[span(1, 3, flag)]),
            format!("a[{tag}]bc[/{tag}]d")
        );
    }
    assert_eq!(
        exported(&[span(0, 4, 2), span(0, 4, 1)]),
        "[i][b]abcd[/b][/i]"
    );
    assert_eq!(
        exported(&[span(0, 2, 2), span(0, 4, 1)]),
        "[b][i]ab[/i]cd[/b]"
    );
    assert_eq!(exported(&[]), "abcd");
}
#[test]
fn export_closes_every_tag_of_crossing_spans() {
    assert_eq!(
        export_bbcode("abcdefgh", &[span(0, 5, 1), span(3, 8, 2)]).unwrap(),
        "[b]abc[i]de[/i][/b][i]fgh[/i]"
    );
    assert_eq!(
        exported(&[span(0, 2, 1), span(1, 3, 2)]),
        "[b]a[i]b[/i][/b][i]c[/i]d"
    );
    // The tags above the ending one reopen in the order they were opened.
    assert_eq!(
        exported(&[span(0, 2, 1), span(0, 4, 2), span(1, 3, 4)]),
        "[i][b]a[u]b[/u][/b][u]c[/u]d[/i]"
    );
}

#[test]
fn export_writes_no_tag_for_an_empty_span() {
    assert_eq!(exported(&[span(0, 4, 1), span(1, 1, 2)]), "[b]abcd[/b]");
    assert_eq!(exported(&[span(0, 4, 1), span(1, 1, 0)]), "[b]abcd[/b]");
    assert_eq!(exported(&[span(4, 4, 1)]), "abcd");
}

#[test]
fn export_nests_overlapping_styles_over_mixed_text() {
    // 3-byte CJK character, 4-byte emoji, 1-byte letter.
    let text = "\u{4e2d}\u{1f600}x";
    assert_eq!(
        export_bbcode(text, &[span(0, 8, 3), span(3, 7, 2)]).unwrap(),
        "[b]\u{4e2d}[i]\u{1f600}[/i]x[/b]"
    );
}

#[test]
fn export_handles_many_spans() {
    let many = vec![span(0, 4, 1); 100_000];
    assert_eq!(exported(&many).len(), 700_004);
}

#[test]
fn invalid_spans_are_rejected() {
    for s in [span(3, 2, 1), span(0, 5, 1), span(0, 1, 16)] {
        assert_eq!(export_bbcode("abcd", &[s]), Err(InvalidInput));
    }
    assert_eq!(
        export_bbcode("a\u{1f600}", &[span(0, 3, 1)]),
        Err(InvalidInput)
    );
}

#[test]
fn edit_plans_cover_equality_insert_delete_replace_and_multi_hunk() {
    let splice = |source_start, source_end, target_start, target_end| {
        EditPlan::Splice(TextEdit {
            source_start,
            source_end,
            target_start,
            target_end,
        })
    };
    for (origin, target, expected) in [
        ("abc", "abc", EditPlan::Original),
        ("abc", "aXbc", splice(1, 1, 1, 2)),
        ("abc", "ac", splice(1, 2, 1, 1)),
        ("abc", "aXc", EditPlan::Target),
        ("aaa", "aaXaa", EditPlan::Target),
        ("\u{fffd}", "\u{fffd}", EditPlan::Original),
        ("a\u{1f600}", "a\u{1f600}\u{1f600}", splice(5, 5, 5, 9)),
    ] {
        assert_eq!(plan_edit(origin, target), expected);
    }
}
