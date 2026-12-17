//! Repair and normalization rules for stored settings.
//!
//! The caller owns the preference store, locale detection and every resulting
//! side effect. This module receives sanitized snapshots and returns complete
//! repair or clamp plans.

pub mod catalog;
pub mod language;

const DOWNLOAD_FILTER_MODE_ARTIST: i32 = 1;
const READ_CACHE_SIZE_MIN_MIB: i32 = 320;
const READ_CACHE_SIZE_MAX_MIB: i32 = 5120;

/// Facts needed to repair startup settings.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RepairFacts {
    /// Whether the current locale resolved as Chinese.
    pub chinese_locale: bool,
    /// Whether the tag-translation preference is absent.
    pub show_tag_translations_absent: bool,
    /// Current download-filter mode discriminator.
    pub download_filter_mode: i32,
    /// Optional recent label.
    pub recent_download_label: Option<String>,
    /// Current orientation mode discriminator.
    pub orientation_mode: i32,
    /// Every supported orientation mode.
    pub valid_orientation_modes: Vec<i32>,
}

/// Startup repair decisions.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RepairPlan {
    /// Whether to enable tag translations.
    pub enable_tag_translations: bool,
    /// Whether to reset the missing recent label.
    pub reset_recent_download_label: bool,
    /// Whether to remove the invalid orientation value.
    pub remove_orientation_mode: bool,
}

/// Plans startup repairs without reading or mutating the preference store.
#[must_use]
pub fn plan_repair(facts: &RepairFacts) -> RepairPlan {
    RepairPlan {
        enable_tag_translations: facts.chinese_locale && facts.show_tag_translations_absent,
        reset_recent_download_label: facts.download_filter_mode == DOWNLOAD_FILTER_MODE_ARTIST
            && facts.recent_download_label.is_none(),
        remove_orientation_mode: !facts
            .valid_orientation_modes
            .contains(&facts.orientation_mode),
    }
}

/// Clamps a configured read-cache size, in mebibytes, to the supported range.
#[must_use]
pub fn read_cache_size_mib(configured_mib: i32) -> i32 {
    configured_mib.clamp(READ_CACHE_SIZE_MIN_MIB, READ_CACHE_SIZE_MAX_MIB)
}

#[cfg(test)]
mod tests {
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
}
