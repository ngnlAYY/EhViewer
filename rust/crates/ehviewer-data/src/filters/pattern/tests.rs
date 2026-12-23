use super::Pattern;
use crate::error::Error;

/// Reverses the field escaping of the corpus: `\\`, `\t`, `\n` and `\u{HEX}`.
fn unescape(field: &str) -> String {
    let mut out = String::new();
    let mut chars = field.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('\\') => out.push('\\'),
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some('u') => {
                let hex: String = chars.by_ref().skip(1).take_while(|c| *c != '}').collect();
                out.push(char::from_u32(u32::from_str_radix(&hex, 16).unwrap()).unwrap());
            }
            other => panic!("bad escape {other:?}"),
        }
    }
    out
}

/// Patterns whose outcome differs from the JDK on a corpus case; the crate
/// README names the families.
const KNOWN_DIFFERENCES: &[&str] = &[
    r"\<",
    r"^$",
    r"\0101",
    r"(?<1a>a)",
    r"a{",
    r"a{1",
    r"a{1,",
    r"a{,2}",
    r"a{2,1}",
    r"a.b",
    r"abc$",
    r"a\Q\E",
    r"\cA",
    r"(?d)a.b",
    r"\h",
    r"(?'n'a)",
    r"(?<n>a)(?<n>b)",
    r"\N{LATIN SMALL LETTER A}",
    r"\p{InBasicLatin}",
    r"\p{^L}",
    r"(?P<n>a)",
    r"\Q",
    r"\Qabc",
    r"\Qa.b\E",
    r"\Qa\E+",
    r"[\Qa-z\E]",
    r"\Q(\E",
    r"\Q*+\E",
    r"\Q\\E",
    r"\v",
    r"\X",
    r"(?x)[a b]",
];

#[test]
fn java_oracle_outcomes_are_replayed() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../tools/parity/java-regex/expected.tsv"
    );
    let expected = std::fs::read_to_string(path).unwrap();
    let mut mismatches = Vec::new();
    let mut differing = std::collections::BTreeSet::new();
    let mut count = 0;
    for line in expected.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        assert_eq!(fields.len(), 3, "{line}");
        let (pattern, input) = (unescape(fields[0]), unescape(fields[1]));
        let outcome = match Pattern::new(&pattern) {
            Err(Error::Pattern) => "E",
            Err(_) => unreachable!(),
            Ok(compiled) if compiled.is_match(&input) => "M",
            Ok(_) => "N",
        };
        count += 1;
        if outcome == fields[2] {
            continue;
        }
        if KNOWN_DIFFERENCES.contains(&pattern.as_str()) {
            differing.insert(pattern);
        } else {
            mismatches.push(format!("{line} => {outcome}"));
        }
    }
    assert!(count > 500);
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
    let listed: std::collections::BTreeSet<String> =
        KNOWN_DIFFERENCES.iter().map(|p| (*p).to_owned()).collect();
    assert_eq!(
        differing, listed,
        "every listed difference must still differ"
    );
}

#[test]
fn an_exhausted_backtracking_budget_finds_no_match() {
    let pattern = Pattern::new(r"(a+)+\1b").unwrap();
    assert!(!pattern.is_match(&"a".repeat(40)));
}

#[test]
fn a_rejected_expression_is_the_pattern_error() {
    assert!(matches!(Pattern::new("("), Err(Error::Pattern)));
}

#[test]
fn shorthands_and_case_folding_are_unicode_aware() {
    for (pattern, text) in [
        (r"\w", "é"),
        (r"\d", "٣"),
        (r"\s", "\u{a0}"),
        (r"\bé", "é"),
        ("(?i)é", "É"),
    ] {
        assert!(Pattern::new(pattern).unwrap().is_match(text), "{pattern}");
    }
}
