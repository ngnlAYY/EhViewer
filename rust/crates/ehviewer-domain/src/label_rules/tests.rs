use super::*;

fn labels() -> Vec<Label> {
    [Some("a"), Some("A"), Some("a"), None, Some("")]
        .into_iter()
        .map(|s| s.map(String::from))
        .collect()
}

#[test]
fn name_validation_checks_blank_then_reserved_then_duplicate() {
    let names = labels();
    let check = |name: &str, blank, reserved: &str| validate_name(&names, name, blank, reserved);
    assert_eq!(check("new", false, "default"), NameCheck::Valid);
    assert_eq!(check("a", false, "default"), NameCheck::Duplicate);
    assert_eq!(check("a", false, "a"), NameCheck::Reserved);
    assert_eq!(check("a", true, "a"), NameCheck::Blank);
    let only_default = [Some("default".to_string())];
    assert_eq!(
        validate_name(&only_default, "default", false, "default"),
        NameCheck::Reserved
    );
}

#[test]
fn settings_menu_selection_and_choice_have_separate_prefix_semantics() {
    let names = labels();
    assert_eq!(default_selection(&names, Some("a"), false), 0);
    assert_eq!(default_selection(&names, Some("a"), true), 2);
    assert_eq!(default_selection(&names, None, true), 1);
    assert_eq!(default_selection(&names, Some("gone"), true), 1);
    assert_eq!(default_choice(0, 5), Ok(DefaultChoice::Ask));
    assert_eq!(default_choice(1, 5), Ok(DefaultChoice::Default));
    for entry in 2..=6 {
        assert_eq!(
            default_choice(entry, 5),
            Ok(DefaultChoice::Label(usize::try_from(entry - 2).unwrap()))
        );
    }
    assert_eq!(default_choice(7, 5), Err(InvalidInput));
    assert_eq!(default_choice(-1, 5), Err(InvalidInput));
}

#[test]
fn exact_first_match_append_uses_count_and_null_assignment() {
    let mut names = labels();
    assert_eq!(lookup(&names, Some("a")), Some(0));
    assert_eq!(lookup(&names, Some("A")), Some(1));
    assert_eq!(lookup(&names, None), None);
    assert!(can_assign(&names, None));
    assert!(can_assign(&names, Some("a")));
    assert!(!can_assign(&names, Some("new")));
    assert_eq!(add(&names, Some("new")), Some(5));
    assert_eq!(add(&names, Some("")), None);
    assert_eq!(add(&names, None), None);
    assert_eq!(matching(&names, Some("a")), [0, 2]);
    assert_eq!(matching(&names, None), [3]);
    names.push(Some("中😀".to_string()));
    assert_eq!(matching(&names, Some("中😀")), [5]);
    assert_eq!(lookup(&names, Some("中😀")), Some(5));
}
