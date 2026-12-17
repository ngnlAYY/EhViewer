use super::{Category, Rule};

fn table(rule: Rule, counts: &[u64]) -> Vec<Category> {
    counts.iter().map(|count| rule.select(*count)).collect()
}

#[test]
fn one_other_languages_single_out_one() {
    use Category::{One, Other};
    assert_eq!(
        table(Rule::One, &[0, 1, 2, 5, 11, 21, 100, 1_000_000]),
        [Other, One, Other, Other, Other, Other, Other, Other]
    );
}

#[test]
fn french_counts_zero_and_one_as_one_and_millions_as_many() {
    use Category::{Many, One, Other};
    assert_eq!(
        table(
            Rule::French,
            &[0, 1, 2, 5, 999_999, 1_000_000, 2_000_000, 1_000_001]
        ),
        [One, One, Other, Other, Other, Many, Many, Other]
    );
}

#[test]
fn spanish_counts_one_as_one_and_millions_as_many() {
    use Category::{Many, One, Other};
    assert_eq!(
        table(
            Rule::Spanish,
            &[0, 1, 2, 999_999, 1_000_000, 3_000_000, 1_000_001]
        ),
        [Other, One, Other, Other, Many, Many, Other]
    );
}

#[test]
fn east_asian_languages_have_only_other() {
    let counts = [0, 1, 2, 5, 1_000_000, u64::MAX];
    assert!(
        table(Rule::Other, &counts)
            .iter()
            .all(|category| *category == Category::Other)
    );
}
