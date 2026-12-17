use super::Sdk;

#[test]
fn rules_change_at_their_api_levels() {
    let rows: [(u32, [bool; 7]); 6] = [
        (23, [false, true, false, false, false, false, false]),
        (28, [false, true, false, false, false, false, false]),
        (29, [true, true, false, false, true, false, false]),
        (31, [true, true, false, true, true, true, false]),
        (32, [true, true, false, true, true, true, false]),
        (33, [true, false, true, true, true, true, true]),
    ];
    for (level, expected) in rows {
        let sdk = Sdk::new(level);
        assert_eq!(sdk.level(), level);
        assert_eq!(
            [
                sdk.scoped_storage(),
                sdk.announces_copy(),
                sdk.marks_sensitive_clips(),
                sdk.classifies_clipboard(),
                sdk.internet_panel(),
                sdk.open_by_default_settings(),
                sdk.requests_notification_permission(),
            ],
            expected,
            "API {level}"
        );
        assert_eq!(sdk.requests_storage_permission(), level < 29);
        assert_eq!(sdk.verifies_app_links(), level >= 31);
    }
}

#[test]
fn levels_order_by_number() {
    assert!(Sdk::new(30) > Sdk::new(29));
}
