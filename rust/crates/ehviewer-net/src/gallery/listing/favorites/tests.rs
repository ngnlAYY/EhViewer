use crate::Error;

use super::{INVALID_RESPONSE, parse};

const RESPONSE: &str = include_str!("../../../../test_data/gallery_favorites.html");
const LIST_RESPONSE: &str = include_str!("../../../../test_data/gallery_list.html");
#[test]
fn parses_the_offline_fixture_and_reuses_the_gallery_list_contract() {
    let result = parse(RESPONSE).expect("checked-in Favorites HTML should parse");
    assert_eq!(
        result.categories,
        [
            "Favorites 0",
            "Favorites & One",
            "Favorites × Two",
            "Favorites 3",
            "Favorites 4",
            "Favorites 5",
            "Favorites 6",
            "Favorites 7",
            "Favorites 8",
            "Favorites 9",
        ]
    );
    assert_eq!(result.counts, (0..10).collect::<Vec<_>>());
    assert_eq!(result.page.previous.as_deref(), Some("10-2"));
    assert_eq!(result.page.next.as_deref(), Some("20"));
    assert_eq!(result.page.items.len(), 2);
    assert_eq!(result.page.items[0].gallery_id, 123_456);
    assert_eq!(
        result.page.items[0].favorite_name.as_deref(),
        Some("Read later")
    );
    assert_eq!(
        result.page.items[0].favorite_note.as_deref(),
        Some("Keep × 2")
    );
}

#[test]
fn preserves_signed_counts_empty_names_and_the_ordinal_ten_skip() {
    let mut rows = valid_rows();
    rows[0] = category_row("   ", &i32::MIN.to_string());
    rows[9] = category_row("Maximum", &i32::MAX.to_string());
    rows.push("<div class=\"fp\">ignored malformed ordinal ten</div>".to_owned());
    let result = parse(&response(&rows, list_body()))
        .expect("complete signed counts and the skipped row should parse");
    assert_eq!(result.categories[0], "");
    assert_eq!(result.categories[9], "Maximum");
    assert_eq!(result.counts[0], i32::MIN);
    assert_eq!(result.counts[9], i32::MAX);
}

#[test]
fn later_valid_rows_replace_filtered_rows_after_the_skipped_ordinal() {
    let mut rows = valid_rows();
    rows[0] = "<div class=\"fp\">malformed</div>".to_owned();
    rows.push(category_row("Always skipped", "10"));
    rows.push(category_row("Late replacement", "11"));
    let result = parse(&response(&rows, list_body()))
        .expect("filtering should accept a valid row after ordinal ten");
    assert_eq!(
        result.categories.first().map(String::as_str),
        Some("Category 1")
    );
    assert_eq!(
        result.categories.last().map(String::as_str),
        Some("Late replacement")
    );
    assert_eq!(result.counts.last(), Some(&11));
}

#[test]
fn rejects_invalid_category_panels_with_one_body_free_error() {
    let secret = "sensitive-favorite-note";
    let invalid_rows = [
        valid_rows()[..9].to_vec(),
        replace_row("<div class=\"fp\">missing direct children</div>"),
        replace_row(&category_row("Bad &unknown; entity", "1")),
        replace_row(&category_row("Whitespace count", " 1")),
        replace_row(&category_row("Comma count", "1,000")),
        replace_row(&category_row("Positive overflow", "2147483648")),
        replace_row(&category_row("Negative overflow", "-2147483649")),
        {
            let mut rows = valid_rows();
            rows.push(category_row("Skipped", "10"));
            rows.push(category_row("Too many", "11"));
            rows
        },
    ];
    for rows in invalid_rows {
        let html = response(&rows, &format!("{secret}{}", list_body()));
        let error = parse(&html).expect_err("invalid Favorites categories should fail");
        assert_eq!(error, Error::Invalid(INVALID_RESPONSE.to_owned()));
        assert!(!error.to_string().contains(secret));
    }
}

#[test]
fn validates_categories_before_preserving_gallery_list_errors() {
    let rows = valid_rows();
    let no_hits = parse(&response(&rows, ""))
        .expect_err("valid categories without gallery rows should report no hits");
    assert_eq!(no_hits, Error::NoHits);

    let no_watched = parse(&response(
        &rows,
        "<div class=\"searchwarn\">You do not have any watched tags</div>",
    ))
    .expect_err("watched-tag warning should retain its typed error");
    assert_eq!(no_watched, Error::NoWatched);

    let warning = parse(&response(
        &rows,
        "<div class=\"searchwarn\">Remote favorites warning</div>",
    ))
    .expect_err("other remote warnings should retain their text");
    assert_eq!(
        warning,
        Error::Invalid("Remote favorites warning".to_owned())
    );

    assert_eq!(parse("blocked"), Err(Error::IpBanned("blocked".to_owned())));
}

fn valid_rows() -> Vec<String> {
    (0..10)
        .map(|index| category_row(&format!("Category {index}"), &index.to_string()))
        .collect()
}

fn replace_row(replacement: &str) -> Vec<String> {
    let mut rows = valid_rows();
    rows[4] = replacement.to_owned();
    rows
}

fn category_row(name: &str, count: &str) -> String {
    format!("<div class=\"fp\"><i></i><b>{count}</b><i></i><i></i><i></i><span>{name}</span></div>")
}

fn response(rows: &[String], body: &str) -> String {
    format!(
        "<!doctype html><html><body>{}{body}</body></html>",
        rows.join("")
    )
}

fn list_body() -> &'static str {
    LIST_RESPONSE
        .strip_prefix("<!doctype html>\n<html>\n  <body>\n")
        .and_then(|html| html.strip_suffix("  </body>\n</html>\n"))
        .expect("checked-in Gallery List fixture should keep its document wrapper")
}
