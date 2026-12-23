use ehviewer_preferences::preferences::Value;

use super::*;

struct Noon;

impl Clock for Noon {
    fn now_millis(&self) -> i64 {
        1_700_000_000_123
    }

    fn utc_offset_seconds(&self, _epoch_seconds: i64) -> i32 {
        0
    }
}

struct Rig {
    _root: tempfile::TempDir,
    directory: PathBuf,
    settings: SharedPreferences,
    files: ParseErrorFiles,
}

fn rig() -> Rig {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("files").join("parse_error");
    let settings = SharedPreferences::deferred(root.path().join("settings.preferences_pb"));
    let files = ParseErrorFiles::new(directory.clone(), settings.clone(), Arc::new(Noon));
    Rig {
        _root: root,
        directory,
        settings,
        files,
    }
}

fn put(settings: &SharedPreferences, value: Value) {
    settings
        .change(|preferences| preferences.set(catalog::SAVE_PARSE_ERROR_BODY.key.to_owned(), value))
        .unwrap();
}

const FILE: &str = "2023-11-14-22-13-20-123.txt";

#[test]
fn the_cause_and_the_body_are_saved_by_default() {
    let rig = rig();
    rig.files.record("no title", b"<html>\xff</html>");
    assert_eq!(
        fs::read(rig.directory.join(FILE)).unwrap(),
        b"no title\n<html>\xff</html>"
    );
}

#[test]
fn the_switch_is_read_when_the_failure_happens() {
    let rig = rig();
    put(&rig.settings, Value::Boolean(false));
    rig.files.record("off", b"page");
    assert!(!rig.directory.exists());
    put(&rig.settings, Value::Boolean(true));
    rig.files.record("on", b"page");
    assert_eq!(fs::read(rig.directory.join(FILE)).unwrap(), b"on\npage");
}

#[test]
fn an_unusable_switch_reads_as_on() {
    let rig = rig();
    put(&rig.settings, Value::Integer(3));
    rig.files.record("cause", b"");
    assert_eq!(fs::read(rig.directory.join(FILE)).unwrap(), b"cause\n");
}

#[test]
fn a_directory_that_cannot_be_created_loses_the_file_only() {
    let root = tempfile::tempdir().unwrap();
    let blocker = root.path().join("blocker");
    fs::write(&blocker, "file").unwrap();
    let settings = SharedPreferences::deferred(root.path().join("settings.preferences_pb"));
    let files = ParseErrorFiles::new(blocker.join("parse_error"), settings, Arc::new(Noon));
    files.record("cause", b"page");
    assert!(!blocker.join("parse_error").exists());
}
