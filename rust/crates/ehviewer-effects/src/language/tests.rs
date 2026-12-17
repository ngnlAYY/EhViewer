use super::AppLanguage;

#[test]
fn the_system_setting_is_the_system_language() {
    assert_eq!(AppLanguage::from_setting("system"), AppLanguage::System);
    assert_eq!(AppLanguage::System.setting(), "system");
    assert_eq!(AppLanguage::System.tag(), None);
}

#[test]
fn any_other_setting_is_a_tag() {
    let language = AppLanguage::from_setting("zh-CN");
    assert_eq!(language, AppLanguage::Tag("zh-CN".to_owned()));
    assert_eq!(language.setting(), "zh-CN");
    assert_eq!(language.tag(), Some("zh-CN"));
}

#[test]
fn a_locale_names_its_language() {
    assert_eq!(AppLanguage::from_locale(None, ""), AppLanguage::System);
    assert_eq!(
        AppLanguage::from_locale(Some("zh"), "TW"),
        AppLanguage::Tag("zh-TW".to_owned())
    );
    assert_eq!(
        AppLanguage::from_locale(Some("nb"), "NO"),
        AppLanguage::Tag("nb-NO".to_owned())
    );
    assert_eq!(
        AppLanguage::from_locale(Some("ja"), "JP"),
        AppLanguage::Tag("ja".to_owned())
    );
    assert_eq!(
        AppLanguage::from_locale(Some("zh"), ""),
        AppLanguage::Tag("zh".to_owned())
    );
}
