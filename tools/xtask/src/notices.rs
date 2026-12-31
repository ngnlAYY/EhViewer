//! The license texts of the linked crates, as their packages carry them.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use crate::licenses::Library;
use crate::support::{relative_posix, walk_files};

const HEADER: &str = "\
Licenses of the Rust libraries linked into EhViewer.

Each text follows the crates and files it comes from. A crate whose package
holds no license file is listed at the end with the expression it declares and
the address of its source. The Mozilla Public License 2.0 is at
https://mozilla.org/MPL/2.0/.
";

const RULE: &str =
    "================================================================================";

/// The first letters of a file that states terms or names their holders.
const PREFIXES: [&str; 6] = [
    "license",
    "licence",
    "unlicense",
    "copying",
    "copyright",
    "notice",
];

/// Extensions of sources that may be named like a license file.
const SOURCES: [&str; 7] = ["c", "h", "rs", "py", "sh", "json", "toml"];

/// A license file: its path below the package and its normalized text.
type Text = (String, String);

/// Every distinct license text of `libraries`, in their order.
///
/// A crate without a file of its own takes the files of a crate with the same
/// repository and license expression.
pub fn render(libraries: &[Library]) -> Result<String, String> {
    let files = libraries
        .iter()
        .map(|library| license_files(&library.directory))
        .collect::<Result<Vec<_>, _>>()?;
    let mut blocks: Vec<(&str, Vec<String>)> = Vec::new();
    let mut places: HashMap<&str, usize> = HashMap::new();
    let mut bare = Vec::new();
    for (library, own) in libraries.iter().zip(&files) {
        let name = format!("{} {}", library.name, library.version);
        let (texts, origin) = if own.is_empty() {
            let sibling = libraries.iter().zip(&files).find(|(other, texts)| {
                !texts.is_empty()
                    && !library.repository.is_empty()
                    && other.repository == library.repository
                    && other.license == library.license
            });
            let Some((other, texts)) = sibling else {
                let source = if library.repository.is_empty() {
                    &library.site
                } else {
                    &library.repository
                };
                bare.push(format!("{name}: {}, {source}", library.license));
                continue;
            };
            (texts, format!(" of {} {}", other.name, other.version))
        } else {
            (own, String::new())
        };
        for (file, text) in texts {
            let place = *places.entry(text.as_str()).or_insert_with(|| {
                blocks.push((text.as_str(), Vec::new()));
                blocks.len() - 1
            });
            blocks[place].1.push(format!("{name}: {file}{origin}"));
        }
    }
    let mut out = String::from(HEADER);
    for (text, owners) in blocks {
        out.push_str(&format!(
            "\n{RULE}\n{}\n{RULE}\n\n{text}",
            owners.join("\n")
        ));
    }
    if !bare.is_empty() {
        out.push_str(&format!(
            "\n{RULE}\nNo license file in the package\n{RULE}\n\n{}\n",
            bare.join("\n")
        ));
    }
    Ok(out)
}

/// The license files anywhere in a package, bundled C libraries included.
fn license_files(directory: &Path) -> Result<Vec<Text>, String> {
    let mut paths = Vec::new();
    walk_files(directory, &mut paths)?;
    let mut texts = Vec::new();
    for path in paths.iter().filter(|path| is_license_file(path)) {
        let bytes = fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        let text = normalize(&String::from_utf8_lossy(&bytes));
        if !text.is_empty() {
            texts.push((relative_posix(path, directory)?, text));
        }
    }
    Ok(texts)
}

fn is_license_file(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    let name = name.to_ascii_lowercase();
    let source = path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| SOURCES.contains(&extension));
    !source && PREFIXES.iter().any(|prefix| name.starts_with(prefix))
}

/// The text with Unix line ends and without the differences in surrounding
/// blank space that would keep equal texts apart.
fn normalize(text: &str) -> String {
    let lines: Vec<&str> = text
        .trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim_end)
        .collect();
    let joined = lines.join("\n");
    let body = joined.trim_matches('\n');
    if body.is_empty() {
        String::new()
    } else {
        format!("{body}\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::support::TempDir;

    fn library(root: &Path, name: &str, repository: &str, files: &[(&str, &str)]) -> Library {
        let directory = root.join(name);
        fs::create_dir_all(&directory).unwrap();
        for (file, text) in files {
            let path = directory.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        Library {
            name: name.to_owned(),
            version: "1".to_owned(),
            license: "MIT".to_owned(),
            site: format!("https://{name}.test"),
            repository: repository.to_owned(),
            directory,
        }
    }

    #[test]
    fn names_every_owner_of_a_text_once() {
        let dir = TempDir::new("xtask-notices-").unwrap();
        let libraries = [
            library(
                dir.path(),
                "a",
                "r",
                &[
                    ("LICENSE", "\u{feff}Shared  \r\ntext\r\n\r\n"),
                    ("bundled/COPYING", "Bundled"),
                    ("NOTICE", " \n"),
                    ("license.rs", "not a text"),
                    ("README.md", "not a text"),
                ],
            ),
            library(
                dir.path(),
                "b",
                "other",
                &[("LICENSE-MIT", "Shared\ntext\n")],
            ),
            library(dir.path(), "c", "r", &[]),
        ];
        let expected = format!(
            "{HEADER}\n{RULE}\na 1: LICENSE\nb 1: LICENSE-MIT\nc 1: LICENSE of a 1\n{RULE}\n\n\
             Shared\ntext\n\
             \n{RULE}\na 1: bundled/COPYING\nc 1: bundled/COPYING of a 1\n{RULE}\n\nBundled\n"
        );
        assert_eq!(render(&libraries).unwrap(), expected);
    }

    #[test]
    fn lists_a_crate_without_any_text_with_what_it_declares() {
        let dir = TempDir::new("xtask-notices-").unwrap();
        let mut other_terms = library(dir.path(), "b", "r", &[]);
        other_terms.license = "Zlib".to_owned();
        let libraries = [
            library(dir.path(), "a", "r", &[("UNLICENSE", "Free")]),
            other_terms,
            library(dir.path(), "c", "", &[]),
        ];
        let text = render(&libraries).unwrap();
        assert!(text.ends_with(&format!(
            "\n{RULE}\nNo license file in the package\n{RULE}\n\n\
             b 1: Zlib, r\nc 1: MIT, https://c.test\n"
        )));
    }

    #[test]
    fn rejects_a_package_that_cannot_be_read() {
        let dir = TempDir::new("xtask-notices-").unwrap();
        let mut gone = library(dir.path(), "a", "", &[]);
        gone.directory = dir.path().join("absent");
        assert!(render(&[gone]).is_err());
    }
}
