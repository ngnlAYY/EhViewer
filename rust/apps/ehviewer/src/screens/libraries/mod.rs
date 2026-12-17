//! The licenses page's side of the host: the libraries the application is
//! built from, from the list `scripts/export_licenses.py` writes.

use ehviewer_screens::env::{Libraries, Library};

const LIST: &str = include_str!("../../../licenses.tsv");

/// The embedded list of libraries.
pub(super) struct Embedded;

/// The library a line of the list names; `None` for a malformed line.
fn library(line: &str) -> Option<Library> {
    let mut fields = line.split('\t');
    let (name, version, expression, website) = (
        fields.next()?,
        fields.next()?,
        fields.next()?,
        fields.next()?,
    );
    if name.is_empty() || fields.next().is_some() {
        return None;
    }
    Some(Library {
        name: name.to_owned(),
        version: version.to_owned(),
        licenses: expression
            .replace('/', " OR ")
            .split(" OR ")
            .map(|license| license.trim_matches(['(', ')', ' ']).to_owned())
            .filter(|license| !license.is_empty())
            .collect(),
        website: (!website.is_empty()).then(|| website.to_owned()),
    })
}

fn parse(list: &str) -> Vec<Library> {
    list.lines().filter_map(library).collect()
}

impl Libraries for Embedded {
    fn libraries(&self) -> Vec<Library> {
        parse(LIST)
    }
}

#[cfg(test)]
mod tests;
