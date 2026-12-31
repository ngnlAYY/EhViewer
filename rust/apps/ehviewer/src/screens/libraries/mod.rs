//! The licenses page's side of the host: the libraries the application is
//! built from, from the list `cargo xtask licenses` writes.

use ehviewer_screens::env::{Libraries, Library};

const LIST: &str = include_str!("../../../licenses.tsv");

pub(super) struct Embedded;

/// The licenses an SPDX expression names, each once, in its order; an exception
/// stays with its license. A slash separates licenses as `OR` does.
fn identifiers(expression: &str) -> Vec<String> {
    let mut identifiers: Vec<String> = Vec::new();
    for identifier in expression
        .replace(['(', ')'], "")
        .replace('/', " OR ")
        .replace(" AND ", " OR ")
        .split(" OR ")
        .map(str::trim)
    {
        if !identifier.is_empty() && !identifiers.iter().any(|named| named == identifier) {
            identifiers.push(identifier.to_owned());
        }
    }
    identifiers
}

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
        licenses: identifiers(expression),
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
