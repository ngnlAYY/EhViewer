use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use ehviewer_preferences::preferences::Value;
use ehviewer_preferences::shared::SharedPreferences;

use ehviewer_domain::gallery_rules::CATEGORY_UNKNOWN;

use super::{Appearance, AppearanceListener, CategoryColor, DarkMode, ThemeSnapshot};

struct Count(Arc<AtomicUsize>);

impl AppearanceListener for Count {
    fn changed(&self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

fn open(file: Arc<Mutex<Option<SharedPreferences>>>) -> (Arc<Appearance>, Arc<AtomicUsize>) {
    let count = Arc::new(AtomicUsize::new(0));
    let appearance = Appearance::with_settings(
        move || file.lock().unwrap().clone(),
        Box::new(Count(Arc::clone(&count))),
    );
    (appearance, count)
}

fn write_value(settings: &SharedPreferences, key: &str, value: Value) {
    settings
        .change(|preferences| preferences.set(key.to_owned(), value))
        .unwrap();
}

#[test]
fn no_settings_file_reads_the_defaults() {
    let (appearance, count) = open(Arc::new(Mutex::new(None)));
    assert_eq!(appearance.snapshot(), ThemeSnapshot::default());
    assert_eq!(appearance.snapshot().dark_mode, DarkMode::FollowSystem);
    assert!(!appearance.snapshot().black_dark_theme);
    assert!(appearance.snapshot().harmonize_category_color);
    assert!(appearance.snapshot().animate_items);
    appearance.reload();
    assert_eq!(count.load(Ordering::SeqCst), 0);
}

#[test]
fn the_stored_values_are_read_and_a_change_is_announced_once() {
    let directory = tempfile::tempdir().unwrap();
    let settings = SharedPreferences::new(directory.path().join("settings.preferences_pb"));
    let file = Arc::new(Mutex::new(Some(settings.clone())));
    let (appearance, count) = open(Arc::clone(&file));
    assert_eq!(appearance.snapshot(), ThemeSnapshot::default());

    write_value(&settings, "theme_2", Value::Integer(2));
    write_value(&settings, "black_dark_theme", Value::Boolean(true));
    write_value(&settings, "harmonize_category_color", Value::Boolean(false));
    write_value(&settings, "animate_items", Value::Boolean(false));
    appearance.reload();
    appearance.reload();
    assert_eq!(
        appearance.snapshot(),
        ThemeSnapshot {
            dark_mode: DarkMode::Dark,
            black_dark_theme: true,
            harmonize_category_color: false,
            animate_items: false,
        }
    );
    assert_eq!(count.load(Ordering::SeqCst), 1);

    write_value(&settings, "theme_2", Value::Integer(1));
    appearance.reload();
    assert_eq!(appearance.snapshot().dark_mode, DarkMode::Light);
    assert_eq!(count.load(Ordering::SeqCst), 2);
}

#[test]
fn values_of_another_type_read_as_the_defaults() {
    let directory = tempfile::tempdir().unwrap();
    let settings = SharedPreferences::new(directory.path().join("settings.preferences_pb"));
    write_value(&settings, "theme_2", Value::Boolean(true));
    write_value(&settings, "black_dark_theme", Value::Integer(1));
    let (appearance, _) = open(Arc::new(Mutex::new(Some(settings))));
    assert_eq!(appearance.snapshot(), ThemeSnapshot::default());
}

#[test]
fn an_unreadable_file_reads_the_defaults() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("settings.preferences_pb");
    std::fs::write(&path, b"not a preferences file").unwrap();
    let (appearance, _) = open(Arc::new(Mutex::new(Some(SharedPreferences::new(path)))));
    assert_eq!(appearance.snapshot(), ThemeSnapshot::default());
}

#[test]
fn the_process_appearance_reads_the_defaults_before_the_services_run() {
    let count = Arc::new(AtomicUsize::new(0));
    let appearance = Appearance::open(Box::new(Count(count)));
    assert_eq!(appearance.snapshot(), ThemeSnapshot::default());
}

#[test]
fn the_category_colors_are_the_badges_of_the_rules() {
    let colors: Vec<_> = (0..10)
        .map(|bit| 1 << bit)
        .chain([CATEGORY_UNKNOWN])
        .map(CategoryColor::of)
        .collect();
    assert_eq!(colors[0].category, 1);
    assert_eq!(colors[0].label, "MISC");
    assert_eq!(colors[0].argb, 0xFFF0_6292);
    assert_eq!(colors[1].label, "DOUJINSHI");
    assert_eq!(colors[1].argb, 0xFFF4_4336);
    assert_eq!(colors[9].label, "WESTERN");
    assert_eq!(colors[10].category, 0x800);
    assert_eq!(colors[10].label, "UNKNOWN");
    assert_eq!(colors[10].argb, 0xFF00_0000);
}
