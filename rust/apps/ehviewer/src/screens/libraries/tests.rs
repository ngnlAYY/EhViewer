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
