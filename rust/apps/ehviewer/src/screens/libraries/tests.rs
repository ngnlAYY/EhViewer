use ehviewer_screens::env::Libraries;

use super::{Embedded, library, parse};

#[test]
fn a_line_names_a_library_with_its_licenses_and_page() {
    let both = library("alpha\t1.0.0\tMIT OR Apache-2.0\thttps://a.test").unwrap();
    assert_eq!(both.name, "alpha");
    assert_eq!(both.version, "1.0.0");
    assert_eq!(both.licenses, ["MIT", "Apache-2.0"]);
    assert_eq!(both.website.as_deref(), Some("https://a.test"));

    let slash = library("beta\t2\t(MIT)/Unlicense\t").unwrap();
    assert_eq!(slash.licenses, ["MIT", "Unlicense"]);
    assert_eq!(slash.website, None);
    assert_eq!(
        library("gamma\t3\t\t").unwrap().licenses,
        Vec::<String>::new()
    );
}

#[test]
fn an_expression_shows_each_of_its_identifiers_once_in_its_order() {
    // The expressions of aws-lc-sys and unicode-ident, and one with an exception.
    let cases: [(&str, &[&str]); 3] = [
        (
            "ISC AND (Apache-2.0 OR ISC) AND Apache-2.0 AND MIT AND BSD-3-Clause \
             AND (Apache-2.0 OR ISC OR MIT) AND (Apache-2.0 OR ISC OR MIT-0)",
            &["ISC", "Apache-2.0", "MIT", "BSD-3-Clause", "MIT-0"],
        ),
        (
            "(MIT OR Apache-2.0) AND Unicode-3.0",
            &["MIT", "Apache-2.0", "Unicode-3.0"],
        ),
        (
            "Apache-2.0 WITH LLVM-exception OR Apache-2.0 / MIT",
            &["Apache-2.0 WITH LLVM-exception", "Apache-2.0", "MIT"],
        ),
    ];
    for (expression, identifiers) in cases {
        let line = format!("delta\t1\t{expression}\t");
        assert_eq!(library(&line).unwrap().licenses, identifiers);
    }
}

#[test]
fn malformed_lines_are_skipped() {
    for line in [
        "",
        "name",
        "name\t1\tMIT",
        "\t1\tMIT\t",
        "a\t1\tMIT\t\textra",
    ] {
        assert!(library(line).is_none(), "{line:?}");
    }
    assert_eq!(parse("a\t1\tMIT\t\nbroken\nb\t2\tZlib\t\n").len(), 2);
}

#[test]
fn the_embedded_list_is_sorted_and_every_library_names_a_license() {
    let libraries = Embedded.libraries();
    assert!(libraries.len() > 100);
    assert!(libraries.iter().all(|library| !library.licenses.is_empty()));
    assert!(
        libraries
            .windows(2)
            .all(|pair| pair[0].name.to_lowercase() <= pair[1].name.to_lowercase())
    );
}
