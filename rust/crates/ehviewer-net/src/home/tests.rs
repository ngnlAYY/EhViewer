use ehviewer_domain::contracts::{ArchiveFunds, ImageLimits};

use super::{parse, parse_funds, parse_reset_limits, parse_torrent_key};
use crate::Error;

const LIMITED_PAGE: &str = include_str!("../../test_data/image_limits.html");
#[test]
fn parses_grouped_limited_values_from_offline_html() {
    assert_eq!(
        parse(LIMITED_PAGE),
        Ok(ImageLimits {
            current: 1_234,
            maximum: 5_000,
            reset_cost: 12_345,
        })
    );
}

#[test]
fn preserves_unrestricted_and_restricted_single_value_sentinels() {
    let unrestricted = html("No restrictions on image usage", "<strong>0</strong>");
    assert_eq!(
        parse(&unrestricted),
        Ok(ImageLimits {
            current: 0,
            maximum: 0,
            reset_cost: 0,
        })
    );

    let restricted = html("Image usage is restricted", "<strong>999</strong>");
    assert_eq!(
        parse(&restricted),
        Ok(ImageLimits {
            current: 0,
            maximum: -1,
            reset_cost: 0,
        })
    );
}

#[test]
fn keeps_numeric_filtering_and_source_order() {
    let page = html(
        "Limits",
        concat!(
            "<strong>invalid</strong>",
            "<strong>-2</strong>",
            "<strong>3,000</strong>",
            "<strong>4</strong>",
        ),
    );
    assert_eq!(
        parse(&page),
        Ok(ImageLimits {
            current: -2,
            maximum: 3_000,
            reset_cost: 4,
        })
    );

    let overflow = html(
        "No restrictions",
        "<strong>999999999999999999999</strong><strong>1</strong>",
    );
    assert_eq!(
        parse(&overflow),
        Ok(ImageLimits {
            current: 0,
            maximum: 0,
            reset_cost: 0,
        })
    );
}

#[test]
fn rejects_missing_non_html_and_invalid_value_counts() {
    let cases = [
        ("blocked".to_owned(), "not HTML"),
        (
            "<!doctype html><html><body></body></html>".to_owned(),
            "panel is missing",
        ),
        (html("Limits", ""), "count is invalid"),
        (
            html("Limits", "<strong>1</strong><strong>2</strong>"),
            "count is invalid",
        ),
        (
            html(
                "Limits",
                concat!(
                    "<strong>1</strong><strong>2</strong>",
                    "<strong>3</strong><strong>4</strong>",
                ),
            ),
            "count is invalid",
        ),
    ];
    for (input, expected) in cases {
        let error = parse(&input).expect_err("invalid limit markup must be rejected");
        assert!(error.to_string().contains(expected), "{error}");
    }
}

#[test]
fn parses_reset_torrent_key_and_funds_with_edge_semantics() {
    assert!(parse_reset_limits("reset complete").is_ok());
    assert_eq!(
        parse_reset_limits("prefix Insufficient funds. suffix"),
        Err(Error::InsufficientFunds)
    );
    assert!(parse_reset_limits("Insufficient Funds.").is_ok());

    assert_eq!(
        parse_torrent_key("Your current key is: <strong> raw key </strong>"),
        Ok(ehviewer_domain::contracts::TorrentKey {
            key: " raw key ".to_owned(),
        })
    );
    assert_eq!(
        parse_torrent_key("Your current key is: <b></b>"),
        Ok(ehviewer_domain::contracts::TorrentKey { key: String::new() })
    );

    let html = "Available: 1,234 Credits\nanything\nAvailable: 5,678 kGP";
    assert_eq!(
        parse_funds(html),
        Ok(ArchiveFunds {
            gp: 5_678,
            credit: 1_234,
        })
    );
    assert_eq!(
        parse_funds("Available: 999999999999 Credits Available: 999999999999 kGP"),
        Ok(ArchiveFunds { gp: 0, credit: 0 })
    );
}

#[test]
fn rejects_case_or_shape_drift() {
    assert!(parse_torrent_key("your current key is: <b>key</b>").is_err());
    assert!(parse_funds("Available: 1 credits Available: 2 kGP").is_err());
}

fn html(text: &str, values: &str) -> String {
    format!("<!doctype html><html><body><div class='homebox'>{text}{values}</div></body></html>")
}
