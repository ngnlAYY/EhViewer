use super::*;
use crate::support::{TempDir, repo_root};

fn input(content: &[u8]) -> Input {
    Input {
        name: "demo".to_owned(),
        version: "1".to_owned(),
        sha256: sha256_hex(content),
        url: "https://example.invalid/demo.jar".to_owned(),
        cache: None,
        classes_sha256: None,
    }
}

#[test]
fn installs_a_download_that_matches_its_pin() {
    let dir = TempDir::new("xtask-inputs-good-").unwrap();
    let path = input(b"x").path(dir.path()).unwrap();
    assert_eq!(path, dir.path().join("build/parity-inputs/demo.jar"));
    install(&input(b"x"), &path, &|_, part| {
        fs::write(part, b"x").map_err(|e| e.to_string())
    })
    .unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"x");
    assert!(!path.with_extension("part").exists());
}

#[test]
fn keeps_nothing_of_a_download_that_differs_or_fails() {
    let dir = TempDir::new("xtask-inputs-bad-").unwrap();
    let path = dir.path().join("demo.jar");
    let wrong = install(&input(b"x"), &path, &|_, part| {
        fs::write(part, b"y").map_err(|e| e.to_string())
    });
    assert!(wrong.unwrap_err().contains("artifact drift"));
    let failed = install(&input(b"x"), &path, &|_, part| {
        fs::write(part, b"x").map_err(|e| e.to_string())?;
        Err("cut off".to_owned())
    });
    assert_eq!(failed.unwrap_err(), "cut off");
    assert!(!path.exists() && !path.with_extension("part").exists());
}

#[test]
fn every_committed_input_is_well_formed() {
    let inputs = load(&repo_root().unwrap()).unwrap();
    let mut names = std::collections::BTreeSet::new();
    for input in &inputs {
        assert!(names.insert(&input.name), "{} is listed twice", input.name);
        assert!(input.url.starts_with("https://"), "{}", input.url);
        assert_eq!(input.sha256.len(), 64, "{}", input.name);
        if let Some(cache) = &input.cache {
            assert!(cache.contains(&input.version), "{cache}");
        }
    }
}

#[test]
fn an_unknown_name_is_refused() {
    let missing = verified(&repo_root().unwrap(), "no-such-input");
    assert!(missing.is_err_and(|e| e.contains("has no input")));
}
