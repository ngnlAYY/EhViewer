//! The application's own classes (its package and the libraries it bundles)
//! are reached through the application's class loader: a JNI class lookup by
//! name sees only the platform's classes on a thread the JVM did not start.

use std::fs;
use std::path::Path;

/// Slash-separated names are what a lookup by name takes; the loader takes
/// dotted names.
const BUNDLED: [&str; 4] = [
    "jni_str!(\"androidx/",
    "jni_str!(\"moe/",
    "jni_str!(\"com/google/",
    "jni_str!(\"kotlin/",
];

fn sources(directory: &Path, found: &mut Vec<(String, String)>) {
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push((
                path.display().to_string(),
                fs::read_to_string(&path).unwrap(),
            ));
        }
    }
}

#[test]
fn bundled_classes_are_not_looked_up_by_name() {
    let mut found = Vec::new();
    sources(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut found,
    );
    assert!(found.len() > 10);
    let by_name: Vec<_> = found
        .iter()
        .filter(|(_, text)| BUNDLED.iter().any(|name| text.contains(name)))
        .map(|(path, _)| path.as_str())
        .collect();
    assert!(by_name.is_empty(), "{by_name:?}");
}
