//! Naming and module-path gate.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;

use crate::json::{self, Json};
use crate::support::{relative_posix, run_checked, walk_files};

const FORBIDDEN_MODULES: &[&str] = &["common", "helpers", "manager", "misc", "util", "utils"];

pub fn run(root: &Path) -> Result<(), String> {
    let errors = check_repository(root)?;
    if !errors.is_empty() {
        eprintln!("Naming check failed:");
        for error in &errors {
            eprintln!("- {error}");
        }
        return Err(format!(
            "Naming check failed with {} violation(s)",
            errors.len()
        ));
    }
    println!("Naming check passed");
    Ok(())
}

pub fn check_repository(root: &Path) -> Result<Vec<String>, String> {
    let mut errors = Vec::new();
    let mut manifests = Vec::new();
    for group in ["rust/crates", "rust/apps"] {
        let packages = root.join(group);
        if !packages.is_dir() {
            errors.push(format!("{group}: package directory is missing"));
            continue;
        }
        let mut dirs = Vec::new();
        for entry in fs::read_dir(&packages)
            .map_err(|e| format!("cannot read {}: {e}", packages.display()))?
        {
            let path = entry
                .map_err(|e| format!("cannot read entry in {}: {e}", packages.display()))?
                .path();
            if path.is_dir() {
                dirs.push(path);
            }
        }
        dirs.sort();
        for package in dirs {
            check_package(&package, root, &mut errors)?;
            if package.join("Cargo.toml").is_file() {
                manifests.push(relative_posix(&package, root)?);
            }
        }
    }
    if !manifests.is_empty() {
        check_package_names(root, &manifests, &mut errors)?;
    }
    Ok(errors)
}

/// Every package with a manifest is a workspace member named as its directory.
fn check_package_names(
    root: &Path,
    directories: &[String],
    errors: &mut Vec<String>,
) -> Result<(), String> {
    let mut cargo = Command::new("cargo");
    cargo
        .current_dir(root)
        .args(["metadata", "--no-deps", "--offline", "--format-version=1"]);
    let output = match run_checked(&mut cargo, "cargo metadata") {
        Ok(output) => output,
        Err(error) => {
            errors.push(format!("cannot read package metadata: {error}"));
            return Ok(());
        }
    };
    let text = std::str::from_utf8(&output.stdout)
        .map_err(|e| format!("cargo metadata output is not UTF-8: {e}"))?;
    let metadata = json::parse(text)?;
    let field = |value: &Json, key: &str| {
        value
            .get(key)
            .and_then(Json::as_str)
            .map(str::to_owned)
            .ok_or_else(|| format!("cargo metadata omits {key}"))
    };
    let workspace = field(&metadata, "workspace_root")?;
    let mut names = BTreeMap::new();
    for package in metadata
        .get("packages")
        .and_then(Json::as_array)
        .ok_or_else(|| "cargo metadata omits packages".to_owned())?
    {
        let manifest = field(package, "manifest_path")?;
        let directory = Path::new(&manifest)
            .parent()
            .ok_or_else(|| format!("{manifest} has no parent"))?;
        names.insert(
            relative_posix(directory, Path::new(&workspace))?,
            field(package, "name")?,
        );
    }
    for directory in directories {
        let expected = directory.rsplit('/').next().unwrap_or(directory);
        match names.get(directory) {
            Some(name) if name == expected => {}
            Some(name) => errors.push(format!(
                "{directory}/Cargo.toml: package name must be {expected:?}, found {name:?}"
            )),
            None => errors.push(format!("{directory}: not a workspace member")),
        }
    }
    Ok(())
}

fn check_package(package_dir: &Path, root: &Path, errors: &mut Vec<String>) -> Result<(), String> {
    check_package_directory(package_dir, root, errors)?;
    let manifest = package_dir.join("Cargo.toml");
    if !manifest.is_file() {
        errors.push(format!(
            "{}: Cargo.toml is missing",
            relative_posix(package_dir, root)?
        ));
        return Ok(());
    }
    let source_root = package_dir.join("src");
    if !source_root.is_dir() {
        errors.push(format!(
            "{}: src directory is missing",
            relative_posix(package_dir, root)?
        ));
        return Ok(());
    }

    let mut sources = Vec::new();
    walk_files(&source_root, &mut sources)?;
    for source in sources {
        if source.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let rel_source = source
            .strip_prefix(&source_root)
            .map_err(|e| format!("path error: {e}"))?;
        let parent_rel = relative_posix(
            source.parent().ok_or_else(|| "missing parent".to_owned())?,
            root,
        )?;
        if let Some(parent) = rel_source.parent() {
            for comp in parent.components() {
                if let Some(dir) = comp.as_os_str().to_str() {
                    check_domain_name(dir, &parent_rel, errors);
                }
            }
        }
        let stem = source.file_stem().and_then(|n| n.to_str()).unwrap_or("");
        let source_rel = relative_posix(&source, root)?;
        if !matches!(stem, "lib" | "mod" | "main") {
            check_domain_name(stem, &source_rel, errors);
        }

        let content = fs::read_to_string(&source)
            .map_err(|e| format!("cannot read {}: {e}", source.display()))?;
        let masked = mask_non_code(&content);
        for module in find_rust_modules(&masked) {
            check_domain_name(&module, &source_rel, errors);
        }
    }
    Ok(())
}

fn check_package_directory(
    directory: &Path,
    root: &Path,
    errors: &mut Vec<String>,
) -> Result<(), String> {
    let label = relative_posix(directory, root)?;
    let dir_name = directory.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let Some(domain) = parse_application_crate(dir_name) else {
        errors.push(format!(
            "{label}: package directory must be ehviewer[-<kebab-case>]"
        ));
        return Ok(());
    };
    if let Some(domain) = domain {
        check_domain_name(&domain.replace('-', "_"), &label, errors);
    }
    Ok(())
}

fn check_domain_name(name: &str, label: &str, errors: &mut Vec<String>) {
    if !is_snake_case(name) {
        errors.push(format!(
            "{label}: expected snake_case domain name, found {name:?}"
        ));
    }
    if FORBIDDEN_MODULES.contains(&name) {
        errors.push(format!("{label}: forbidden catch-all module name {name:?}"));
    }
}

fn is_snake_case(s: &str) -> bool {
    let mut parts = s.split('_');
    let Some(first) = parts.next() else {
        return false;
    };
    if first.is_empty()
        || !first.as_bytes()[0].is_ascii_lowercase()
        || !first
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    {
        return false;
    }
    parts.all(|p| {
        !p.is_empty()
            && p.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    })
}

fn parse_application_crate(name: &str) -> Option<Option<&str>> {
    if name == "ehviewer" {
        return Some(None);
    }
    let rest = name.strip_prefix("ehviewer-")?;
    let mut parts = rest.split('-');
    let first = parts.next()?;
    if first.is_empty()
        || !first.as_bytes()[0].is_ascii_lowercase()
        || !first
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    {
        return None;
    }
    if parts.all(|p| {
        !p.is_empty()
            && p.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    }) {
        Some(Some(rest))
    } else {
        None
    }
}

fn mask_non_code(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut masked = bytes.to_vec();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index..].starts_with(b"//") {
            let end = bytes[index + 2..]
                .iter()
                .position(|&b| b == b'\n')
                .map_or(bytes.len(), |p| index + 2 + p);
            for slot in &mut masked[index..end] {
                *slot = b' ';
            }
            index = end;
            continue;
        }
        if bytes[index..].starts_with(b"/*") {
            let mut depth = 1usize;
            let mut end = index + 2;
            while end < bytes.len() && depth > 0 {
                if bytes[end..].starts_with(b"/*") {
                    depth += 1;
                    end += 2;
                } else if bytes[end..].starts_with(b"*/") {
                    depth -= 1;
                    end += 2;
                } else {
                    end += 1;
                }
            }
            for slot in &mut masked[index..end] {
                if *slot != b'\n' {
                    *slot = b' ';
                }
            }
            index = end;
            continue;
        }
        if let Some((hashes, quote_end)) = match_raw_string(&bytes[index..]) {
            let terminator_len = 1 + hashes;
            let mut end = index + quote_end;
            let mut found = false;
            while end < bytes.len() {
                if bytes[end] == b'"'
                    && bytes[end + 1..].len() >= hashes
                    && bytes[end + 1..end + 1 + hashes].iter().all(|&b| b == b'#')
                {
                    end += terminator_len;
                    found = true;
                    break;
                }
                end += 1;
            }
            if !found {
                end = bytes.len();
            }
            for slot in &mut masked[index..end] {
                if *slot != b'\n' {
                    *slot = b' ';
                }
            }
            index = end;
            continue;
        }
        if bytes[index] == b'\''
            && let Some(len) = char_literal_len(&text[index..])
        {
            masked[index..index + len].fill(b' ');
            index += len;
            continue;
        }
        if bytes[index] == b'"' {
            let mut end = index + 1;
            while end < bytes.len() {
                if bytes[end] == b'\\' {
                    end = (end + 2).min(bytes.len());
                } else if bytes[end] == b'"' {
                    end += 1;
                    break;
                } else {
                    end += 1;
                }
            }
            for slot in &mut masked[index..end] {
                if *slot != b'\n' {
                    *slot = b' ';
                }
            }
            index = end;
            continue;
        }
        index += 1;
    }
    String::from_utf8(masked).expect("masked UTF-8 remains valid UTF-8")
}

/// The length of the char or byte literal at the leading `'` of `slice`;
/// `None` for a lifetime or a label.
fn char_literal_len(slice: &str) -> Option<usize> {
    let body = &slice[1..];
    let mut chars = body.chars();
    let first = chars.next()?;
    if first == '\\' {
        // The character after the backslash may itself be a quote.
        let close = body.as_bytes().get(2..)?.iter().position(|&b| b == b'\'')?;
        Some(close + 4)
    } else {
        (chars.next() == Some('\'')).then(|| first.len_utf8() + 2)
    }
}

fn match_raw_string(slice: &[u8]) -> Option<(usize, usize)> {
    let prefix_len = if slice.starts_with(b"br") {
        2
    } else if slice.starts_with(b"r") {
        1
    } else {
        return None;
    };
    let mut hashes = 0usize;
    while hashes <= 255 && slice.get(prefix_len + hashes) == Some(&b'#') {
        hashes += 1;
    }
    if slice.get(prefix_len + hashes) == Some(&b'"') {
        Some((hashes, prefix_len + hashes + 1))
    } else {
        None
    }
}

fn find_rust_modules(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut pos = 0usize;
    while pos < bytes.len() {
        let line_start = pos;
        let line_end = bytes[pos..]
            .iter()
            .position(|&b| b == b'\n')
            .map_or(bytes.len(), |p| pos + p);
        let mut cursor = line_start;
        while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
            cursor += 1;
        }
        if cursor <= line_end {
            while bytes[cursor..].starts_with(b"#[") {
                let Some(close) = bytes[cursor + 2..]
                    .iter()
                    .position(|&b| b == b']' || b == b'\n')
                else {
                    break;
                };
                if bytes[cursor + 2 + close] == b'\n' {
                    break;
                }
                cursor = cursor + 2 + close + 1;
                while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
                    cursor += 1;
                }
            }
            if bytes[cursor..].starts_with(b"pub") {
                let after_pub = &bytes[cursor + 3..];
                if after_pub.starts_with(b"(") {
                    if let Some(close) = after_pub.iter().position(|&b| b == b')') {
                        let after_vis = &after_pub[close + 1..];
                        if after_vis.first().is_some_and(u8::is_ascii_whitespace) {
                            cursor += 3 + close + 1;
                            while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
                                cursor += 1;
                            }
                        }
                    }
                } else if after_pub.first().is_some_and(u8::is_ascii_whitespace) {
                    cursor += 3;
                    while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
                        cursor += 1;
                    }
                }
            }
            if bytes[cursor..].starts_with(b"mod")
                && bytes.get(cursor + 3).is_some_and(u8::is_ascii_whitespace)
            {
                cursor += 3;
                while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
                    cursor += 1;
                }
                let ident_start = cursor;
                if bytes
                    .get(ident_start)
                    .is_some_and(|b| b.is_ascii_alphabetic() || *b == b'_')
                {
                    cursor += 1;
                    while cursor < bytes.len()
                        && (bytes[cursor].is_ascii_alphanumeric() || bytes[cursor] == b'_')
                    {
                        cursor += 1;
                    }
                    let ident = &text[ident_start..cursor];
                    while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
                        cursor += 1;
                    }
                    if matches!(bytes.get(cursor), Some(b';' | b'{')) {
                        out.push(ident.to_owned());
                    }
                }
            }
        }
        pos = if line_end < bytes.len() {
            line_end + 1
        } else {
            bytes.len()
        };
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::support::{TempDir, repo_root};

    fn write(root: &Path, relative_path: &str, content: &[u8]) {
        let path = root.join(relative_path);
        fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        fs::write(path, content).expect("write");
    }

    fn valid_root(root: &Path) {
        write(
            root,
            "Cargo.toml",
            b"[workspace]\nresolver = \"3\"\nmembers = [\"rust/apps/*\", \"rust/crates/*\"]\n",
        );
        write(
            root,
            "rust/crates/ehviewer-domain/Cargo.toml",
            b"[package]\nname = \"ehviewer-domain\"\n",
        );
        write(
            root,
            "rust/crates/ehviewer-domain/src/lib.rs",
            b"pub mod session;\n",
        );
        write(
            root,
            "rust/crates/ehviewer-domain/src/session/mod.rs",
            b"const EXAMPLE: &str = r#\"\nmod helpers;\n\"#;\n/* mod manager; */\npub struct SessionState;\n",
        );
        write(
            root,
            "rust/crates/ehviewer-ui/Cargo.toml",
            b"[package]\nname = \"ehviewer-ui\"\n",
        );
        write(
            root,
            "rust/crates/ehviewer-ui/src/lib.rs",
            b"pub mod signin;\n",
        );
        write(
            root,
            "rust/apps/ehviewer/Cargo.toml",
            b"[package]\nname = \"ehviewer\"\n",
        );
        write(root, "rust/apps/ehviewer/src/main.rs", b"fn main() {}\n");
    }

    #[test]
    fn accepts_application_packages() {
        let dir = TempDir::new("xtask-names-").expect("temp dir");
        valid_root(dir.path());
        assert_eq!(check_repository(dir.path()).unwrap(), Vec::<String>::new());
    }

    #[test]
    fn accepts_a_manifest_with_a_multi_line_string() {
        let dir = TempDir::new("xtask-names-toml-").expect("temp dir");
        valid_root(dir.path());
        write(
            dir.path(),
            "rust/crates/ehviewer-ui/Cargo.toml",
            b"[package]\nname = \"ehviewer-ui\"\ndescription = \"\"\"\nTwo\nlines\"\"\"\n",
        );
        assert_eq!(check_repository(dir.path()).unwrap(), Vec::<String>::new());
    }

    #[test]
    fn rejects_a_util_module() {
        let dir = TempDir::new("xtask-names-util-").expect("temp dir");
        valid_root(dir.path());
        write(dir.path(), "rust/crates/ehviewer-ui/src/util.rs", b"");
        assert_eq!(
            check_repository(dir.path()).unwrap(),
            vec!["rust/crates/ehviewer-ui/src/util.rs: forbidden catch-all module name \"util\""]
        );
    }

    #[test]
    fn rejects_a_util_module_after_a_quote_char_literal() {
        let dir = TempDir::new("xtask-names-char-").expect("temp dir");
        valid_root(dir.path());
        write(
            dir.path(),
            "rust/crates/ehviewer-ui/src/lib.rs",
            b"const QUOTE: char = '\"';\npub mod utils {}\n",
        );
        assert_eq!(
            check_repository(dir.path()).unwrap(),
            vec!["rust/crates/ehviewer-ui/src/lib.rs: forbidden catch-all module name \"utils\""]
        );
    }

    #[test]
    fn rejects_missing_package_groups() {
        let dir = TempDir::new("xtask-names-empty-").expect("temp dir");
        assert_eq!(
            check_repository(dir.path()).unwrap(),
            vec![
                "rust/crates: package directory is missing",
                "rust/apps: package directory is missing",
            ]
        );
    }

    #[test]
    fn rejects_catch_all_rust_modules_and_wrong_package_name() {
        let dir = TempDir::new("xtask-names-bad-").expect("temp dir");
        valid_root(dir.path());
        write(
            dir.path(),
            "rust/crates/ehviewer-domain/Cargo.toml",
            b"[package]\nname = \"wrong_name\"\n",
        );
        write(
            dir.path(),
            "rust/crates/ehviewer-domain/src/helpers.rs",
            b"pub fn helper() {}\n",
        );
        write(
            dir.path(),
            "rust/crates/ehviewer-domain/src/lib.rs",
            b"#[cfg(test)] pub mod utils;\n",
        );

        let errors = check_repository(dir.path()).unwrap();
        assert!(errors.iter().any(|e| e.contains("forbidden catch-all")));
        assert!(errors.iter().any(|e| e.contains("module name \"utils\"")));
        assert!(errors.contains(
            &"rust/crates/ehviewer-domain/Cargo.toml: package name must be \"ehviewer-domain\", \
              found \"wrong_name\""
                .to_owned()
        ));
    }

    #[test]
    fn reports_missing_manifests_sources_and_unreadable_metadata() {
        let dir = TempDir::new("xtask-names-manifest-").expect("temp dir");
        valid_root(dir.path());
        write(dir.path(), "rust/crates/ehviewer-bare/src/lib.rs", b"");
        write(
            dir.path(),
            "rust/crates/ehviewer-empty/Cargo.toml",
            b"[package]\nname = \"ehviewer-empty\"\n",
        );

        let errors = check_repository(dir.path()).unwrap();
        assert!(errors.contains(&"rust/crates/ehviewer-bare: Cargo.toml is missing".to_owned()));
        assert!(
            errors.contains(&"rust/crates/ehviewer-empty: src directory is missing".to_owned())
        );
        assert!(
            errors
                .iter()
                .any(|e| e.starts_with("cannot read package metadata"))
        );
    }

    #[test]
    fn rejects_bad_package_directory_and_source_names() {
        let dir = TempDir::new("xtask-names-dirs-").expect("temp dir");
        valid_root(dir.path());
        write(
            dir.path(),
            "rust/crates/Other/Cargo.toml",
            b"[package]\nname = \"Other\"\n",
        );
        write(dir.path(), "rust/crates/Other/src/lib.rs", b"");
        write(
            dir.path(),
            "rust/crates/ehviewer-utils/Cargo.toml",
            b"[package]\nname = \"ehviewer-utils\"\n",
        );
        write(dir.path(), "rust/crates/ehviewer-utils/src/lib.rs", b"");
        write(
            dir.path(),
            "rust/crates/ehviewer-domain/src/BadName.rs",
            b"",
        );

        let errors = check_repository(dir.path()).unwrap();
        assert!(
            errors
                .iter()
                .any(|e| e.contains("package directory must be"))
        );
        assert!(
            errors
                .iter()
                .any(|e| e.contains("rust/crates/ehviewer-utils: forbidden"))
        );
        assert!(
            errors
                .iter()
                .any(|e| e.contains("BadName.rs: expected snake_case"))
        );
    }

    #[test]
    fn repository_tree_passes() {
        let root = repo_root().expect("repo root");
        assert_eq!(check_repository(&root).unwrap(), Vec::<String>::new());
    }
}
