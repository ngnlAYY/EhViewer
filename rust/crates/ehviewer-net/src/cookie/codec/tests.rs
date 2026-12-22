use super::{is_text_whitespace, trim};
use crate::cookie::corpus;

#[test]
fn the_oracle_cases_match() {
    let count = corpus::replay(|op| {
        matches!(op, "encode" | "decode") || op.starts_with("encval:") || op.starts_with("decval:")
    });
    assert!(count > 0);
}

#[test]
fn whitespace_is_ktors_set() {
    // Unicode `White_Space` and space separators, plus the ASCII separators.
    let expected: Vec<u32> = (0x09..=0x0d)
        .chain(0x1c..=0x20)
        .chain([0xa0, 0x1680])
        .chain(0x2000..=0x200a)
        .chain([0x2028, 0x2029, 0x202f, 0x205f, 0x3000])
        .collect();
    let actual: Vec<u32> = (0..=0xffff)
        .filter_map(char::from_u32)
        .filter(|&c| is_text_whitespace(c))
        .map(u32::from)
        .collect();
    assert_eq!(actual, expected);
    assert_eq!(trim("\u{2000}\u{1c} a b\u{3000}\u{a0}"), "a b");
    assert_eq!(trim("\u{85}a\u{85}"), "\u{85}a\u{85}");
}
