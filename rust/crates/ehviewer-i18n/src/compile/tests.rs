use super::{CompileError, compile};

fn plain(value: &str) -> String {
    compile(value).expect("compiles")
}

#[test]
fn whitespace_collapses_and_the_ends_are_trimmed() {
    assert_eq!(plain("  a \n\t b\r\u{b}\u{c}c  "), "a b c");
    assert_eq!(plain("   "), "");
    assert_eq!(plain(""), "");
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
    assert_eq!(compile("don't"), Err(CompileError::UnescapedApostrophe));
    assert_eq!(compile("\\u12g4"), Err(CompileError::InvalidUnicodeEscape));
    assert_eq!(compile("\\ud800"), Err(CompileError::InvalidUnicodeEscape));
    for error in [
        CompileError::UnescapedApostrophe,
        CompileError::InvalidUnicodeEscape,
    ] {
        assert_ne!(error.to_string(), "");
    }
}
