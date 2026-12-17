use super::*;

#[test]
fn the_stored_language_keeps_the_country_for_chinese_and_bokmal() {
    assert_eq!(stored_language(None), "system");
    assert_eq!(stored_language(Some(("zh", "TW"))), "zh-TW");
    assert_eq!(stored_language(Some(("nb", "NO"))), "nb-NO");
    assert_eq!(stored_language(Some(("zh", ""))), "zh");
    assert_eq!(stored_language(Some(("fr", "FR"))), "fr");
}

#[test]
fn the_system_language_applies_no_locale() {
    assert_eq!(locale_tag("system"), None);
    assert_eq!(locale_tag("zh-TW"), Some("zh-TW"));
}

#[test]
fn a_listed_tag_loses_the_united_states_suffix() {
    assert_eq!(listed_language("en-US"), "en");
    assert_eq!(listed_language("zh-TW"), "zh-TW");
}
