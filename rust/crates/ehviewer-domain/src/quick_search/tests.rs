use super::*;

fn query() -> QuickSearchSnapshot {
    QuickSearchSnapshot {
        mode: 0,
        category: 1,
        keyword: None,
        advanced_search: -1,
        minimum_rating: 0,
        page_from: 1,
        page_to: 2,
    }
}
fn saved(names: &[&str]) -> Vec<Saved> {
    names
        .iter()
        .map(|s| Saved {
            query: query(),
            name: (*s).to_string(),
        })
        .collect()
}
fn duplicate(saved: &[Saved], gid: i64) -> Option<usize> {
    check(&query(), saved, gid).unwrap().duplicate
}
fn created(input: &str, save_progress: bool, names: &[&str]) -> Created {
    let names: Vec<String> = names.iter().map(|n| (*n).to_string()).collect();
    create(input, save_progress, 42, &names)
}
fn named(name: &str, position: usize) -> Created {
    Created::Name {
        name: name.to_string(),
        position,
    }
}

#[test]
fn dialog_check_with_non_ascii_digits_finds_the_first_duplicate() {
    let rows = saved(&["old@41", "book@\u{664}\u{662}"]);
    assert_eq!(
        check(&query(), &rows, 41),
        Ok(Check {
            next: 42,
            duplicate: Some(1)
        })
    );
}

#[test]
fn dialog_create_trims_whitespace_and_keeps_inner_text() {
    let names = ["X😀@42".to_string()];
    assert_eq!(
        create("\u{2003}X\u{1f600}\u{20}", true, 42, &names),
        Created::Rejected(NameError::Duplicate)
    );
    assert_eq!(
        create("\u{2003}X\u{1f600}\u{20}", true, 43, &names),
        named("X😀@43", 1)
    );
}

#[test]
fn eligibility_and_first_duplicate_reuse_query_equality() {
    assert!(!creation_allowed(4));
    assert!(creation_allowed(-1));
    let mut rows = saved(&["missing", "a@+42", "b@42", "x@1@42"]);
    assert_eq!(duplicate(&rows, 41), Some(1));
    assert_eq!(check(&query(), &rows, 41).unwrap().next, 42);
    rows[1].query.category = 2;
    assert_eq!(duplicate(&rows, 41), Some(2));
    rows[2].query.keyword = Some(String::new());
    assert_eq!(duplicate(&rows, 41), Some(3));
    rows[3].name = "x@42@".to_string();
    assert_eq!(duplicate(&rows, 41), None);
    let mut current = query();
    current.mode = 4;
    assert_eq!(check(&current, &rows, 41), Err(InvalidInput));
}

#[test]
fn signed_progress_limits_last_suffix_and_non_ascii_digits() {
    for (suffix, expected) in [
        ("0", Some(0)),
        ("+0", Some(0)),
        ("-0", Some(0)),
        ("00042", Some(42)),
        ("-42", Some(-42)),
        ("9223372036854775807", Some(i64::MAX)),
        ("-9223372036854775808", Some(i64::MIN)),
        ("9223372036854775808", None),
        ("-9223372036854775809", None),
        ("", None),
        ("+", None),
        ("-", None),
        (" 42", None),
        ("42 ", None),
        ("1.0", None),
        ("1e2", None),
        ("x", None),
        ("42@41", Some(41)),
        ("999999999999999999999999999999", None),
        ("\u{664}\u{662}", Some(42)),
    ] {
        assert_eq!(
            saved_progress(&format!("name@{suffix}")),
            expected,
            "{suffix}"
        );
    }
    assert_eq!(saved_progress("42"), None);
    assert_eq!(
        duplicate(&saved(&["x@-9223372036854775808"]), i64::MAX),
        Some(0)
    );
    assert_eq!(duplicate(&saved(&["\u{1f600}@42"]), 41), Some(0));
}

#[test]
fn creation_trims_whitespace_and_checks_the_final_name() {
    assert_eq!(created("\u{2003} \tbook\n", true, &[]), named("book@42", 0));
    assert_eq!(
        created("\u{2003} \tbook\n", true, &["book@42"]),
        Created::Rejected(NameError::Duplicate)
    );
    assert_eq!(
        created("\u{2003} \tbook\n", false, &["book@42"]),
        named("book", 1)
    );
    assert_eq!(
        created("\t\n\u{2003} ", false, &["book@42"]),
        Created::Rejected(NameError::Empty)
    );
    assert_eq!(
        create("X@1", true, i64::MIN, &[]),
        named("X@1@-9223372036854775808", 0)
    );
    assert_eq!(created("\u{85}", true, &[]), named("\u{85}@42", 0));
    assert_eq!(created("\u{1c}x\u{a0}", false, &[]), named("x", 0));
    let long = "x".repeat(40_000);
    assert_eq!(created(&long, false, &[]), named(&long, 0));
}
