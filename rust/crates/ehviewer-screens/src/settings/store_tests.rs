use ehviewer_domain::settings::catalog;

use super::rows::{Id, Kind, Label};
use super::store::{choose, flip, offers, row, setting, slide};
use crate::testing::{ConfigCall, ScriptedConfiguration};

fn slider(config: &ScriptedConfiguration, id: Id) -> (i32, i32, i32, i32, i32) {
    match row(config, id).kind {
        Kind::Slider {
            min,
            max,
            steps,
            value,
            shown,
            ..
        } => (min, max, steps, value, shown),
        other => panic!("{other:?}"),
    }
}

#[test]
fn rows_read_the_stored_value_or_the_default() {
    let config = ScriptedConfiguration::default();
    assert_eq!(
        row(&config, Id::HarmonizeCategoryColor).kind,
        Kind::Switch { checked: true }
    );
    assert_eq!(
        row(&config, Id::BlackDarkTheme).kind,
        Kind::Switch { checked: false }
    );
    config.put_flag(catalog::BLACK_DARK_THEME, true);
    assert_eq!(
        row(&config, Id::BlackDarkTheme).kind,
        Kind::Switch { checked: true }
    );
    let Kind::Choice { choices, selected } = row(&config, Id::ReadCacheSize).kind else {
        panic!("not a choice");
    };
    assert_eq!(selected, 640);
    assert_eq!(choices.len(), 5);
    assert_eq!(choices[0].label, Label::Megabytes(320));
    assert_eq!(slider(&config, Id::ListThumbSize), (20, 60, 7, 40, 40));
}

#[test]
fn the_timeout_slider_shows_the_speed_of_its_level() {
    let config = ScriptedConfiguration::default();
    assert_eq!(slider(&config, Id::TimeoutSpeed), (3, 10, 6, 6, 64));
    config.put_number(catalog::TIMEOUT_SPEED, 3);
    assert_eq!(slider(&config, Id::TimeoutSpeed).4, 0);
}

#[test]
fn a_slider_that_shows_other_numbers_names_the_number_of_every_position() {
    let config = ScriptedConfiguration::default();
    let positions = |id| match row(&config, id).kind {
        Kind::Slider {
            shown_positions, ..
        } => shown_positions,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        positions(Id::TimeoutSpeed),
        [0, 16, 32, 64, 128, 256, 512, 1024]
    );
    assert_eq!(positions(Id::ListThumbSize), [] as [i32; 0]);
}

#[test]
fn a_switch_is_stored_and_other_rows_refuse_it() {
    let config = ScriptedConfiguration::default();
    assert!(flip(&config, Id::SaveAsCbz, true).is_ok());
    assert_eq!(
        config.calls(),
        [ConfigCall::Flag(catalog::SAVE_AS_CBZ.key, true)]
    );
    assert!(flip(&config, Id::DarkTheme, true).is_err());
    assert!(flip(&config, Id::Account, true).is_err());
    assert_eq!(config.calls().len(), 1);
}

#[test]
fn a_choice_takes_only_its_entries() {
    let config = ScriptedConfiguration::default();
    assert!(offers(Id::DownloadDelay, 1500));
    assert!(!offers(Id::DownloadDelay, 1501));
    assert!(!offers(Id::SaveAsCbz, 1));
    assert!(choose(&config, Id::DownloadDelay, 1500).is_ok());
    assert!(choose(&config, Id::DownloadDelay, 7).is_err());
    assert!(choose(&config, Id::SaveAsCbz, 1).is_err());
    assert_eq!(
        config.calls(),
        [ConfigCall::Number(catalog::DOWNLOAD_DELAY.key, 1500)]
    );
    assert_eq!(setting(Id::DownloadDelay), Some(catalog::DOWNLOAD_DELAY));
    assert_eq!(setting(Id::Account), None);
}

#[test]
fn a_slider_moves_to_its_nearest_position() {
    let config = ScriptedConfiguration::default();
    for (id, asked, stored) in [
        (Id::ListThumbSize, 22, 20),
        (Id::ListThumbSize, 23, 25),
        (Id::ListThumbSize, 99, 60),
        (Id::ListThumbSize, -5, 20),
        (Id::ThumbColumns, 4, 4),
        (Id::CommentThreshold, -101, -101),
        (Id::CommentThreshold, 100, 100),
        (Id::SecurityDelay, 12, 12),
        (Id::HardwareBitmapThreshold, 5000, 4096),
        (Id::HardwareBitmapThreshold, 16384, 16384),
        (Id::TimeoutSpeed, 3, 3),
    ] {
        assert_eq!(slide(&config, id, asked), Ok(stored), "{id:?} {asked}");
    }
    assert!(slide(&config, Id::SaveAsCbz, 1).is_err());
}
