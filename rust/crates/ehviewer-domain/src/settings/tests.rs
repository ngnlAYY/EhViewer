use super::*;

fn facts() -> RepairFacts {
    RepairFacts {
        chinese_locale: false,
        show_tag_translations_absent: false,
        download_filter_mode: 0,
        recent_download_label: Some("label".to_owned()),
        orientation_mode: 1,
        valid_orientation_modes: vec![0, 1, 2],
    }
}

#[test]
fn repairs_only_invalid_or_missing_settings() {
    let plan = plan_repair(&RepairFacts {
        chinese_locale: true,
        show_tag_translations_absent: true,
        download_filter_mode: DOWNLOAD_FILTER_MODE_ARTIST,
        recent_download_label: None,
        orientation_mode: 99,
        ..facts()
    });

    assert!(plan.enable_tag_translations);
    assert!(plan.reset_recent_download_label);
    assert!(plan.remove_orientation_mode);
}

#[test]
fn preserves_valid_settings() {
    assert_eq!(
        plan_repair(&facts()),
        RepairPlan {
            enable_tag_translations: false,
            reset_recent_download_label: false,
            remove_orientation_mode: false,
        }
    );
}

#[test]
fn clamps_read_cache_size() {
    assert_eq!(read_cache_size_mib(1), READ_CACHE_SIZE_MIN_MIB);
    assert_eq!(read_cache_size_mib(9000), READ_CACHE_SIZE_MAX_MIB);
    assert_eq!(read_cache_size_mib(1024), 1024);
}
