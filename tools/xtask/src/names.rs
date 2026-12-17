//! Naming and module-path gate (1:1 port of `check_names.py`).

use std::fs;
use std::path::Path;

use crate::support::{relative_posix, walk_files};

const FORBIDDEN_MODULES: &[&str] = &["common", "helpers", "manager", "misc", "utils"];

pub fn run(root: &Path) -> Result<(), String> {
    let errors = check_repository(root)?;
    if !errors.is_empty() {
        eprintln!("Rust rewrite naming check failed:");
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
        }
    }
    Ok(errors)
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
    let manifest_rel = relative_posix(&manifest, root)?;
    let text = match fs::read_to_string(&manifest) {
        Ok(text) => text,
        Err(error) => {
            errors.push(format!(
                "{manifest_rel}: cannot read package metadata: {error}"
            ));
            return Ok(());
        }
    };
    let package_name = match parse_package_name_from_toml(&text) {
        Ok(Some(name)) => Some(name),
        Ok(None) => {
            errors.push(format!(
                "{manifest_rel}: package metadata must be a TOML table"
            ));
            return Ok(());
        }
        Err(error) => {
            errors.push(format!(
                "{manifest_rel}: cannot read package metadata: {error}"
            ));
            return Ok(());
        }
    };
    let dir_name = package_dir
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("");
    if package_name.as_deref() != Some(dir_name) {
        errors.push(format!(
            "{manifest_rel}: package name must be {dir_name:?}, found {:?}",
            package_name.as_deref()
        ));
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
            // Skip repeated #[...] attributes separated by whitespace.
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

/// Minimal strict TOML check for `Cargo.toml` extracting `[package].name`.
fn parse_package_name_from_toml(text: &str) -> Result<Option<String>, String> {
    let bytes = text.as_bytes();
    let mut pos = 0usize;
    let mut section = String::new();
    let mut package_is_table = false;
    let mut package_name: Option<String> = None;

    while pos < bytes.len() {
        skip_toml_ws_and_comments(bytes, &mut pos);
        if pos >= bytes.len() {
            break;
        }
        if bytes[pos] == b'\n' || bytes[pos] == b'\r' {
            pos += 1;
            continue;
        }
        if bytes[pos] == b'[' {
            pos += 1;
            let double = bytes.get(pos) == Some(&b'[');
            if double {
                pos += 1;
            }
            let start = pos;
            while pos < bytes.len() && bytes[pos] != b']' && bytes[pos] != b'\n' {
                pos += 1;
            }
            if pos >= bytes.len() || bytes[pos] != b']' {
                return Err("unclosed TOML table header".to_owned());
            }
            let header = text[start..pos].trim();
            pos += 1;
            if double {
                if bytes.get(pos) != Some(&b']') {
                    return Err("unclosed TOML array-of-tables header".to_owned());
                }
                pos += 1;
            }
            if header.is_empty() {
                return Err("empty TOML table header".to_owned());
            }
            skip_toml_ws_and_comments(bytes, &mut pos);
            if pos < bytes.len() && !matches!(bytes[pos], b'\n' | b'\r') {
                return Err("unexpected trailing tokens after TOML header".to_owned());
            }
            section = header.to_owned();
            if section == "package" && !double {
                package_is_table = true;
            }
            continue;
        }

        // Key = Value
        let key_start = pos;
        while pos < bytes.len() && bytes[pos] != b'=' && bytes[pos] != b'\n' && bytes[pos] != b'[' {
            pos += 1;
        }
        if pos >= bytes.len() || bytes[pos] != b'=' {
            return Err("expected '=' in TOML key/value".to_owned());
        }
        let key = text[key_start..pos].trim();
        if key.is_empty() {
            return Err("empty TOML key".to_owned());
        }
        pos += 1; // skip '='
        let val = parse_toml_value(bytes, &mut pos)?;
        skip_toml_ws_and_comments(bytes, &mut pos);
        if pos < bytes.len() && !matches!(bytes[pos], b'\n' | b'\r') {
            return Err("unexpected trailing tokens on TOML line".to_owned());
        }
        if section.is_empty() && key == "package" {
            if matches!(val, TomlVal::Table) {
                package_is_table = true;
            } else {
                return Ok(None);
            }
        } else if section == "package" && key == "name" {
            if let TomlVal::Str(s) = val {
                package_name = Some(s);
            } else {
                return Ok(None);
            }
        }
    }

    if !package_is_table {
        return Ok(None);
    }
    Ok(package_name)
}

enum TomlVal {
    Str(String),
    Table,
    Other,
}

fn skip_toml_ws_and_comments(bytes: &[u8], pos: &mut usize) {
    while *pos < bytes.len() {
        match bytes[*pos] {
            b' ' | b'\t' => *pos += 1,
            b'#' => {
                while *pos < bytes.len() && bytes[*pos] != b'\n' {
                    *pos += 1;
                }
                break;
            }
            _ => break,
        }
    }
}

fn parse_toml_value(bytes: &[u8], pos: &mut usize) -> Result<TomlVal, String> {
    while *pos < bytes.len() && matches!(bytes[*pos], b' ' | b'\t') {
        *pos += 1;
    }
    if *pos >= bytes.len() || matches!(bytes[*pos], b'\n' | b'\r' | b'#') {
        return Err("missing TOML value".to_owned());
    }
    match bytes[*pos] {
        b'"' => {
            *pos += 1;
            let mut out = String::new();
            while *pos < bytes.len() {
                let b = bytes[*pos];
                *pos += 1;
                if b == b'"' {
                    return Ok(TomlVal::Str(out));
                }
                if b == b'\\' {
                    if *pos >= bytes.len() {
                        return Err("unterminated escape in TOML string".to_owned());
                    }
                    let esc = bytes[*pos];
                    *pos += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        _ => return Err("unsupported escape in TOML string".to_owned()),
                    }
                } else if b == b'\n' {
                    return Err("unterminated TOML string".to_owned());
                } else {
                    out.push(char::from(b));
                }
            }
            Err("unterminated TOML string".to_owned())
        }
        b'\'' => {
            *pos += 1;
            let start = *pos;
            while *pos < bytes.len() && bytes[*pos] != b'\'' && bytes[*pos] != b'\n' {
                *pos += 1;
            }
            if *pos >= bytes.len() || bytes[*pos] != b'\'' {
                return Err("unterminated literal TOML string".to_owned());
            }
            let s = std::str::from_utf8(&bytes[start..*pos])
                .map_err(|e| format!("invalid UTF-8: {e}"))?
                .to_owned();
            *pos += 1;
            Ok(TomlVal::Str(s))
        }
        b'[' => skip_balanced(bytes, pos, b'[', b']').map(|()| TomlVal::Other),
        b'{' => skip_balanced(bytes, pos, b'{', b'}').map(|()| TomlVal::Table),
        _ => {
            while *pos < bytes.len() && !matches!(bytes[*pos], b'\n' | b'\r' | b'#') {
                *pos += 1;
            }
            Ok(TomlVal::Other)
        }
    }
}

fn skip_balanced(bytes: &[u8], pos: &mut usize, open: u8, close: u8) -> Result<(), String> {
    let mut depth = 0usize;
    while *pos < bytes.len() {
        let b = bytes[*pos];
        *pos += 1;
        if b == b'"' {
            while *pos < bytes.len() {
                if bytes[*pos] == b'\\' {
                    *pos += 2;
                } else if bytes[*pos] == b'"' {
                    *pos += 1;
                    break;
                } else {
                    *pos += 1;
                }
            }
            continue;
        }
        if b == open {
            depth += 1;
        } else if b == close {
            depth -= 1;
            if depth == 0 {
                return Ok(());
            }
        }
    }
    Err("unclosed TOML bracketed value".to_owned())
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
        write(
            dir.path(),
            "rust/crates/ehviewer-empty/Cargo.toml",
            b"[package]\nname = \"ehviewer-empty\"\n",
        );
        write(
            dir.path(),
            "rust/crates/ehviewer-broken/Cargo.toml",
            b"not valid toml = [\n",
        );
        write(
            dir.path(),
            "rust/crates/ehviewer-scalar/Cargo.toml",
            b"package = \"ehviewer-scalar\"\n",
        );
        write(
            dir.path(),
            "rust/crates/ehviewer-encoded/Cargo.toml",
            b"\xff",
        );

        let errors = check_repository(dir.path()).unwrap();
        assert!(
            errors
                .iter()
                .any(|e| e.contains("'ehviewer-domain'") || e.contains("\"ehviewer-domain\""))
        );
        assert!(errors.iter().any(|e| e.contains("forbidden catch-all")));
        assert!(errors.iter().any(|e| e.contains("module name \"utils\"")));
        assert!(
            errors
                .iter()
                .any(|e| e.contains("src directory is missing"))
        );
        assert!(
            errors
                .iter()
                .any(|e| e.contains("cannot read package metadata"))
        );
        assert!(
            errors
                .iter()
                .any(|e| e.contains("ehviewer-encoded/Cargo.toml: cannot read package metadata"))
        );
        assert!(
            errors
                .iter()
                .any(|e| e.contains("package metadata must be"))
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
