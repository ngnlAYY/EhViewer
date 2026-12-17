use super::{CompileError, Compiled, CompiledSpan, Node, compile};

fn text(value: &str) -> Node {
    Node::Text(value.to_owned())
}

fn span(name: &str, children: Vec<Node>) -> Node {
    Node::Span {
        name: name.to_owned(),
        children,
    }
}

fn plain(value: &str) -> String {
    compile(&[text(value)]).expect("compiles").text
}

#[test]
fn whitespace_collapses_and_the_ends_are_trimmed() {
    assert_eq!(plain("  a \n\t b\r\u{b}\u{c}c  "), "a b c");
    assert_eq!(plain("   "), "");
    assert_eq!(compile(&[]).expect("compiles"), Compiled::default());
    assert_eq!(
        plain("a\u{a0}\u{3000} b"),
        "a\u{a0}\u{3000} b",
        "only ASCII whitespace collapses"
    );
}

#[test]
fn quotes_keep_whitespace_and_disappear() {
    assert_eq!(plain("a \"  b \n c \" d"), "a   b \n c  d");
    assert_eq!(plain("\"it's\""), "it's");
    assert_eq!(plain("a\"b"), "ab", "an open quote lasts to the end");
    assert_eq!(plain("\"\" a"), " a");
}

#[test]
fn escapes_stand_for_their_characters() {
    assert_eq!(plain("a\\nb\\tc"), "a\nb\tc");
    assert_eq!(plain("\\\\ \\' \\\" \\@ \\? \\#"), "\\ ' \" @ ? #");
    assert_eq!(plain("\\q\\ x"), "q x");
    assert_eq!(plain("end\\"), "end", "a trailing backslash disappears");
    assert_eq!(plain("\\u2665 %d"), "\u{2665} %d");
    assert_eq!(plain("\\u00e9\\u00C9"), "\u{e9}\u{c9}");
    assert_eq!(
        plain("\\u26"),
        "&",
        "fewer digits at the end still make a character"
    );
    assert_eq!(
        plain("\\n  b"),
        "\n b",
        "an escaped newline is not whitespace"
    );
}

#[test]
fn bad_escapes_and_apostrophes_are_errors() {
    assert_eq!(
        compile(&[text("don't")]),
        Err(CompileError::UnescapedApostrophe)
    );
    assert_eq!(
        compile(&[text("\\u12g4")]),
        Err(CompileError::InvalidUnicodeEscape)
    );
    assert_eq!(
        compile(&[text("\\ud800")]),
        Err(CompileError::InvalidUnicodeEscape)
    );
    assert_eq!(
        compile(&[text("a"), span("b", vec![text("don't")])]),
        Err(CompileError::UnescapedApostrophe)
    );
    for error in [
        CompileError::UnescapedApostrophe,
        CompileError::InvalidUnicodeEscape,
        CompileError::NestedGroup,
    ] {
        assert!(!error.to_string().is_empty());
    }
}

#[test]
fn spans_count_utf16_units_and_end_the_text_state() {
    let nodes = [
        text(" a "),
        span("b", vec![text(" \u{1F600} x ")]),
        text(" c "),
    ];
    let compiled = compile(&nodes).expect("compiles");
    assert_eq!(compiled.text, " a  \u{1F600} x  c ");
    assert_eq!(
        compiled.spans,
        [CompiledSpan {
            name: "b".to_owned(),
            first: 3,
            last: 8
        }]
    );
    let nested = [span(
        "b",
        vec![text("x"), span("i", vec![text("y")]), text("z")],
    )];
    let compiled = compile(&nested).expect("compiles");
    assert_eq!(compiled.text, "xyz");
    let found: Vec<_> = compiled
        .spans
        .iter()
        .map(|s| (s.name.as_str(), s.first, s.last))
        .collect();
    assert_eq!(found, [("b", 0, 2), ("i", 1, 1)]);
    let quoted = [text("\"a "), span("u", vec![text("b  c")]), text(" d")];
    assert_eq!(compile(&quoted).expect("compiles").text, "a b c d");
    let empty = compile(&[span("b", vec![])]).expect("compiles");
    assert_eq!(empty.spans[0].first, 0);
    assert_eq!(empty.spans[0].last, u32::MAX);
}

#[test]
fn trimming_only_happens_without_spans() {
    let compiled =
        compile(&[text("  "), span("b", vec![text("x")]), text("  ")]).expect("compiles");
    assert_eq!(compiled.text, " x ");
    let grouped =
        compile(&[text("  a"), Node::Group(vec![text(" b  ")]), text(" c  ")]).expect("compiles");
    assert_eq!(grouped.text, "a b c");
}

#[test]
fn groups_hold_text_without_spans_and_do_not_nest() {
    let compiled =
        compile(&[text("x "), Node::Group(vec![text("%s")]), text(" y")]).expect("compiles");
    assert_eq!(
        compiled,
        Compiled {
            text: "x %s y".to_owned(),
            spans: vec![]
        }
    );
    let nested = [Node::Group(vec![Node::Group(vec![text("a")])])];
    assert_eq!(compile(&nested), Err(CompileError::NestedGroup));
    let beside = [Node::Group(vec![text("a")]), Node::Group(vec![text("b")])];
    assert_eq!(compile(&beside).expect("compiles").text, "ab");
}

#[test]
fn adjacent_text_merges_before_trimming() {
    let compiled = compile(&[text(" "), text(" a"), text("  b "), text(" ")]).expect("compiles");
    assert_eq!(compiled.text, "a b");
}
