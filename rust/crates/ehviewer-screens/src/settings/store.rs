//! The setting-backed rows: each row's stored setting and control, read and
//! written through [`Configuration`].

use ehviewer_domain::reader_policy::speed_kib_per_second;
use ehviewer_domain::settings::catalog::{self, Setting};

use super::rows::{Choice, Id, Kind, Label, Row};
use crate::env::{Configuration, Failure};

/// How a setting-backed row is controlled.
enum Control {
    Switch,
    Choice(&'static [(i32, Label)]),
    Slider {
        min: i32,
        max: i32,
        steps: i32,
        /// The number a value is shown as, when it is not the value itself.
        shown: Option<fn(i32) -> i32>,
    },
}

struct Spec {
    id: Id,
    setting: Setting,
    control: Control,
}

macro_rules! slider {
    ($min:expr, $max:expr, $steps:expr) => {
        Control::Slider {
            min: $min,
            max: $max,
            steps: $steps,
            shown: None,
        }
    };
}

macro_rules! spec {
    ($id:expr, $setting:expr, $control:expr $(,)?) => {
        Spec {
            id: $id,
            setting: $setting,
            control: $control,
        }
    };
}

const SITES: &[(i32, Label)] = &[(0, Label::Key("site_e")), (1, Label::Key("site_ex"))];
const THEMES: &[(i32, Label)] = &[
    (-1, Label::Key("dark_theme_follow_system")),
    (1, Label::Key("dark_theme_off")),
    (2, Label::Key("dark_theme_on")),
];
const LAUNCH_PAGES: &[(i32, Label)] = &[
    (0, Label::Key("homepage")),
    (1, Label::Key("subscription")),
    (2, Label::Key("whats_hot")),
    (3, Label::Key("toplist")),
];
const LIST_MODES: &[(i32, Label)] = &[
    (0, Label::Key("settings_eh_list_mode_detail")),
    (1, Label::Key("settings_eh_list_mode_thumb")),
];
const DETAIL_SIZES: &[(i32, Label)] = &[
    (0, Label::Key("settings_eh_detail_size_long")),
    (1, Label::Key("settings_eh_detail_size_short")),
];
const CACHE_SIZES: &[(i32, Label)] = &[
    (320, Label::Megabytes(320)),
    (640, Label::Megabytes(640)),
    (1280, Label::Megabytes(1280)),
    (2560, Label::Megabytes(2560)),
    (5120, Label::Megabytes(5120)),
];
const THREADS: &[(i32, Label)] = &[
    (1, Label::Number(1)),
    (3, Label::Number(3)),
    (5, Label::Number(5)),
    (7, Label::Number(7)),
];
const DELAYS: &[(i32, Label)] = &[
    (0, Label::Number(0)),
    (500, Label::Number(500)),
    (1000, Label::Number(1000)),
    (1500, Label::Number(1500)),
    (2000, Label::Number(2000)),
    (3000, Label::Number(3000)),
    (4000, Label::Number(4000)),
    (5000, Label::Number(5000)),
    (10000, Label::Number(10000)),
    (20000, Label::Number(20000)),
];
const PRELOADS: &[(i32, Label)] = &[
    (3, Label::Number(3)),
    (5, Label::Number(5)),
    (7, Label::Number(7)),
    (11, Label::Number(11)),
    (13, Label::Number(13)),
    (17, Label::Number(17)),
];
const FREQUENCIES: &[(i32, Label)] = &[
    (0, Label::Key("update_frequency_never")),
    (1, Label::Key("update_frequency_daily")),
    (3, Label::Key("update_frequency_3days")),
    (7, Label::Key("update_frequency_weekly")),
    (14, Label::Key("update_frequency_biweekly")),
    (30, Label::Key("update_frequency_monthly")),
];

/// The least level of the timeout speed.
const MIN_SPEED_LEVEL: i32 = 3;

const SPECS: &[Spec] = &[
    spec!(
        Id::GallerySite,
        catalog::GALLERY_SITE,
        Control::Choice(SITES),
    ),
    spec!(Id::DarkTheme, catalog::THEME, Control::Choice(THEMES)),
    spec!(
        Id::BlackDarkTheme,
        catalog::BLACK_DARK_THEME,
        Control::Switch,
    ),
    spec!(
        Id::HarmonizeCategoryColor,
        catalog::HARMONIZE_CATEGORY_COLOR,
        Control::Switch,
    ),
    spec!(
        Id::LaunchPage,
        catalog::LAUNCH_PAGE,
        Control::Choice(LAUNCH_PAGES),
    ),
    spec!(
        Id::ListMode,
        catalog::LIST_MODE,
        Control::Choice(LIST_MODES),
    ),
    spec!(
        Id::ListThumbSize,
        catalog::LIST_THUMB_SIZE,
        slider!(20, 60, 7),
    ),
    spec!(
        Id::DetailSize,
        catalog::DETAIL_SIZE,
        Control::Choice(DETAIL_SIZES),
    ),
    spec!(Id::ThumbColumns, catalog::THUMB_COLUMNS, slider!(1, 10, 8)),
    spec!(
        Id::ShowGalleryPages,
        catalog::SHOW_GALLERY_PAGES,
        Control::Switch,
    ),
    spec!(
        Id::ShowReadingProgress,
        catalog::SHOW_READING_PROGRESS,
        Control::Switch,
    ),
    spec!(
        Id::ShowVoteStatus,
        catalog::SHOW_VOTE_STATUS,
        Control::Switch,
    ),
    spec!(Id::ShowComments, catalog::SHOW_COMMENTS, Control::Switch),
    spec!(
        Id::CommentThreshold,
        catalog::COMMENT_THRESHOLD,
        slider!(-101, 100, 200),
    ),
    spec!(
        Id::ShowTagTranslations,
        catalog::SHOW_TAG_TRANSLATIONS,
        Control::Switch,
    ),
    spec!(
        Id::MeteredNetworkWarning,
        catalog::METERED_NETWORK_WARNING,
        Control::Switch,
    ),
    spec!(Id::ShowJpnTitle, catalog::SHOW_JPN_TITLE, Control::Switch),
    spec!(Id::RequestNews, catalog::REQUEST_NEWS, Control::Switch),
    spec!(Id::HideHvEvents, catalog::HIDE_HV_EVENTS, Control::Switch),
    spec!(Id::Security, catalog::SECURITY, Control::Switch),
    spec!(
        Id::SecurityDelay,
        catalog::SECURITY_DELAY,
        slider!(0, 30, 29),
    ),
    spec!(
        Id::EnabledSecurity,
        catalog::ENABLED_SECURITY,
        Control::Switch,
    ),
    spec!(
        Id::SaveParseErrorBody,
        catalog::SAVE_PARSE_ERROR_BODY,
        Control::Switch,
    ),
    spec!(Id::SaveCrashLog, catalog::SAVE_CRASH_LOG, Control::Switch),
    spec!(
        Id::ReadCacheSize,
        catalog::READ_CACHE_SIZE,
        Control::Choice(CACHE_SIZES),
    ),
    spec!(
        Id::HardwareBitmapThreshold,
        catalog::HARDWARE_BITMAP_THRESHOLD,
        slider!(0, 16384, 3),
    ),
    spec!(
        Id::PreloadThumbAggressively,
        catalog::PRELOAD_THUMB_AGGRESSIVELY,
        Control::Switch,
    ),
    spec!(Id::AnimateItems, catalog::ANIMATE_ITEMS, Control::Switch),
    spec!(Id::DesktopSite, catalog::DESKTOP_SITE, Control::Switch),
    spec!(Id::MediaScan, catalog::MEDIA_SCAN, Control::Switch),
    spec!(
        Id::MultiThreadDownload,
        catalog::MULTI_THREAD_DOWNLOAD,
        Control::Choice(THREADS),
    ),
    spec!(
        Id::DownloadDelay,
        catalog::DOWNLOAD_DELAY,
        Control::Choice(DELAYS),
    ),
    spec!(
        Id::TimeoutSpeed,
        catalog::TIMEOUT_SPEED,
        Control::Slider {
            min: MIN_SPEED_LEVEL,
            max: 10,
            steps: 6,
            shown: Some(speed_kib_per_second),
        },
    ),
    spec!(
        Id::PreloadImage,
        catalog::PRELOAD_IMAGE,
        Control::Choice(PRELOADS),
    ),
    spec!(
        Id::DownloadOriginImage,
        catalog::DOWNLOAD_ORIGIN_IMAGE,
        Control::Switch,
    ),
    spec!(Id::SaveAsCbz, catalog::SAVE_AS_CBZ, Control::Switch),
    spec!(
        Id::ArchiveMetadata,
        catalog::ARCHIVE_METADATA,
        Control::Switch,
    ),
    spec!(
        Id::BackupBeforeUpdate,
        catalog::BACKUP_BEFORE_UPDATE,
        Control::Switch,
    ),
    spec!(
        Id::CiUpdateChannel,
        catalog::CI_UPDATE_CHANNEL,
        Control::Switch,
    ),
    spec!(
        Id::AutoUpdates,
        catalog::UPDATE_INTERVAL_DAYS,
        Control::Choice(FREQUENCIES),
    ),
];

fn find(id: Id) -> Option<&'static Spec> {
    SPECS.iter().find(|spec| spec.id == id)
}

/// The setting a row stores.
pub(super) fn setting(id: Id) -> Option<Setting> {
    find(id).map(|spec| spec.setting)
}

/// The row of a setting-backed `id`, with the value stored now.
pub(super) fn row(config: &dyn Configuration, id: Id) -> Row {
    let spec = find(id).expect("every setting-backed row has a spec");
    let kind = match &spec.control {
        Control::Switch => Kind::Switch {
            checked: config.flag(spec.setting),
        },
        Control::Choice(choices) => Kind::Choice {
            choices: choices
                .iter()
                .map(|(value, label)| Choice {
                    value: *value,
                    label: label.clone(),
                })
                .collect(),
            selected: config.number(spec.setting),
        },
        Control::Slider {
            min,
            max,
            steps,
            shown,
        } => {
            let value = config.number(spec.setting);
            Kind::Slider {
                min: *min,
                max: *max,
                steps: *steps,
                value,
                shown: shown.map_or(value, |shown| shown(value)),
                shown_positions: shown.map_or_else(Vec::new, |shown| {
                    let parts = steps + 1;
                    (0..=parts)
                        .map(|position| shown(min + position * (max - min) / parts))
                        .collect()
                }),
            }
        }
    };
    Row::new(id, kind)
}

fn refused(id: Id) -> Failure {
    Failure::new(format!("{id:?} does not take this value"))
}

/// Stores a switch.
pub(super) fn flip(config: &dyn Configuration, id: Id, on: bool) -> Result<(), Failure> {
    match find(id) {
        Some(Spec {
            setting,
            control: Control::Switch,
            ..
        }) => config.set_flag(*setting, on),
        _ => Err(refused(id)),
    }
}

/// Whether `value` is one of the entries of the choice `id`.
pub(super) fn offers(id: Id, value: i32) -> bool {
    matches!(
        find(id),
        Some(Spec { control: Control::Choice(choices), .. })
            if choices.iter().any(|(entry, _)| *entry == value)
    )
}

/// Stores the entry of a choice; the value must be one of the entries.
pub(super) fn choose(config: &dyn Configuration, id: Id, value: i32) -> Result<(), Failure> {
    match setting(id) {
        Some(setting) if offers(id, value) => config.set_number(setting, value),
        _ => Err(refused(id)),
    }
}

/// The position of the slider nearest to `value`, as a slider snaps to its
/// steps.
fn snapped(min: i32, max: i32, steps: i32, value: i32) -> i32 {
    let (min, max) = (i64::from(min), i64::from(max));
    let parts = i64::from(steps) + 1;
    let span = max - min;
    let clamped = (i64::from(value) - min).clamp(0, span);
    let position = (clamped * parts * 2 + span) / (span * 2);
    let snapped = min + (position * span * 2 + parts) / (parts * 2);
    i32::try_from(snapped).unwrap_or(i32::MAX)
}

/// Stores a slider's value, moved to the nearest position; returns it.
pub(super) fn slide(config: &dyn Configuration, id: Id, value: i32) -> Result<i32, Failure> {
    match find(id) {
        Some(Spec {
            setting,
            control: Control::Slider {
                min, max, steps, ..
            },
            ..
        }) => {
            let value = snapped(*min, *max, *steps, value);
            config.set_number(*setting, value)?;
            Ok(value)
        }
        _ => Err(refused(id)),
    }
}
