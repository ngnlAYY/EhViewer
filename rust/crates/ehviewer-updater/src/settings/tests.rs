use ehviewer_preferences::preferences::Value;
use tempfile::TempDir;

use super::*;

fn fixture(snapshot: bool, commit_time: i64) -> (Settings, SharedPreferences, TempDir) {
    let directory = TempDir::new().unwrap();
    let file = SharedPreferences::deferred(directory.path().join("preferences.pb"));
    let mut installed = Installed::new("p", "1");
    installed.snapshot = snapshot;
    installed.commit_time = commit_time;
    (Settings::new(file.clone(), &installed), file, directory)
}

#[test]
fn absent_keys_read_as_the_defaults_of_the_build() {
    let (settings, _file, _directory) = fixture(true, 1_700_000_000);
    assert!(settings.ci_channel().unwrap());
    assert_eq!(settings.interval_days().unwrap(), DEFAULT_INTERVAL_DAYS);
    assert_eq!(settings.last_update_time().unwrap(), 1_700_000_000);
    assert_eq!(
        settings.timeout_speed_level().unwrap(),
        DEFAULT_TIMEOUT_SPEED_LEVEL
    );
    let (release, _file, _directory) = fixture(false, 0);
    assert!(!release.ci_channel().unwrap());
}

#[test]
fn stored_values_are_read_back_through_every_handle() {
    let (settings, file, _directory) = fixture(false, 0);
    settings.set_ci_channel(true).unwrap();
    settings.set_interval_days(-3).unwrap();
    settings.set_last_update_time(1_800_000_000).unwrap();
    assert!(settings.ci_channel().unwrap());
    assert_eq!(settings.interval_days().unwrap(), -3);
    assert_eq!(settings.last_update_time().unwrap(), 1_800_000_000);
    let stored = file.with(Clone::clone).unwrap();
    assert_eq!(
        stored.get("update_interval_days"),
        Some(&Value::Integer(-3))
    );
    assert_eq!(
        stored.get("last_update_time"),
        Some(&Value::Long(1_800_000_000))
    );
}

#[test]
fn a_value_of_another_type_is_an_error_naming_its_key() {
    let (settings, file, _directory) = fixture(false, 0);
    file.change(|preferences| {
        preferences.set("ci_update_channel".into(), Value::Integer(1));
        preferences.set("update_interval_days".into(), Value::Boolean(true));
        preferences.set("last_update_time".into(), Value::Integer(5));
        preferences.set("timeout_speed_level".into(), Value::Long(5));
    })
    .unwrap();
    for (result, key) in [
        (settings.ci_channel().map(drop), "ci_update_channel"),
        (settings.interval_days().map(drop), "update_interval_days"),
        (settings.last_update_time().map(drop), "last_update_time"),
        (
            settings.timeout_speed_level().map(drop),
            "timeout_speed_level",
        ),
    ] {
        assert!(
            matches!(result, Err(Error::SettingType(found)) if found == key),
            "{key}"
        );
    }
}

#[test]
fn a_file_that_cannot_be_read_is_an_error() {
    let directory = TempDir::new().unwrap();
    let path = directory.path().join("preferences.pb");
    std::fs::write(&path, b"not a preferences file").unwrap();
    let settings = Settings::new(SharedPreferences::deferred(path), &Installed::new("p", "1"));
    assert!(matches!(
        settings.interval_days(),
        Err(Error::Preferences(_))
    ));
    assert!(matches!(
        settings.set_interval_days(1),
        Err(Error::Preferences(_))
    ));
}
