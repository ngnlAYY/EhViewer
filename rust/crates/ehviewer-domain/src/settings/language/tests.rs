use super::*;

#[test]
fn a_listed_tag_loses_the_united_states_suffix() {
    assert_eq!(listed_language("en-US"), "en");
    assert_eq!(listed_language("zh-TW"), "zh-TW");
}
