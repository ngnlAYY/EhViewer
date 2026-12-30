use crate::Error;
use ehviewer_domain::contracts::{
    ArchiveDownloadTarget, ArchiveFunds, ArchiveListPage, ArchiveOption,
};

use super::{ERROR_INSUFFICIENT_FUNDS, ERROR_NEED_HATH_CLIENT, parse_list, parse_target};

const ARCHIVE_PAGE: &str = include_str!("../../../../../../test_data/archives_with_funds.html");
#[test]
fn parses_direct_hath_and_fund_values_from_offline_html() {
    let page = parse_list(ARCHIVE_PAGE, true).expect("checked-in archive HTML should parse");
    assert_eq!(
        page,
        ArchiveListPage {
            options: vec![
                ArchiveOption {
                    resolution: "org".to_owned(),
                    name: String::new(),
                    size: "15.47 GiB".to_owned(),
                    cost: "747708 GP".to_owned(),
                    is_hath: false,
                },
                ArchiveOption {
                    resolution: "org".to_owned(),
                    name: "Original".to_owned(),
                    size: "15.47 GiB".to_owned(),
                    cost: "332315 GP".to_owned(),
                    is_hath: true,
                },
            ],
            funds: Some(ArchiveFunds {
                gp: 742_189,
                credit: 1_561_004_772,
            }),
        }
    );
}

#[test]
fn reads_grouped_hath_cells_and_a_gp_balance_past_32_bits() {
    let html = concat!(
        "<!doctype html><html><body><div id='db'><div></div></div>",
        "<p>3,000,000,000 GP [?] &nbsp; 5 Credits [?]</p>",
        "<p><a href=\"#\" onclick=\"return do_hathdl('org')\">Original</a></p>",
        "<p>1,023 MiB</p> <p>1,234 GP</p></body></html>",
    );
    let page = parse_list(html, true).expect("grouped values should parse");
    assert_eq!(page.options[0].size, "1,023 MiB");
    assert_eq!(page.options[0].cost, "1234 GP");
    assert_eq!(
        page.funds,
        Some(ArchiveFunds {
            gp: 3_000_000,
            credit: 5,
        })
    );
}

#[test]
fn omits_funds_when_the_caller_supplies_them_separately() {
    let page = parse_list(ARCHIVE_PAGE, false).expect("archive choices should parse");
    assert_eq!(page.funds, None);
    assert_eq!(page.options.len(), 2);
}

#[test]
fn preserves_skips_and_empty_hath_baseline() {
    let html = concat!(
        "<!doctype html><html><body><div id='db'><div>",
        "<div style='color:#CCCCCC'><form><input value='res'></form></div>",
        "<div style='clear:both'></div>",
        "</div></div></body></html>",
    );
    let page = parse_list(html, false).expect("disabled choices should be ignored");
    assert_eq!(page.options, [] as [_; 0]);
    assert_eq!(page.funds, None);
}

#[test]
fn rejects_missing_archive_markup_or_requested_funds() {
    let missing_choices = parse_list("<!doctype html><html><body></body></html>", false)
        .expect_err("archive choices are required");
    assert!(missing_choices.to_string().contains("choices are missing"));

    let missing_funds = parse_list(
        "<!doctype html><html><body><div id='db'><div></div></div></body></html>",
        true,
    )
    .expect_err("requested funds are required");
    assert!(missing_funds.to_string().contains("funds are missing"));

    assert_eq!(
        parse_list("blocked", false),
        Err(Error::IpBanned("blocked".to_owned()))
    );
}

#[test]
fn parses_safe_targets_and_preserves_unrelated_query_fields() {
    let cases = [
        (
            target_html("https://archive.example/file"),
            "https://archive.example/file?start=1",
        ),
        (
            target_html("https://archive.example/file?token=a%2Fb"),
            "https://archive.example/file?token=a%2Fb&start=1",
        ),
        (
            target_html("https://archive.example/file?token=a%2Fb&amp;server=1"),
            "https://archive.example/file?token=a%2Fb&server=1&start=1",
        ),
        (
            target_html("https://archive.example/file?start=1"),
            "https://archive.example/file?start=1",
        ),
        (
            target_html("https://archive.example/file?st%61rt=%31"),
            "https://archive.example/file?st%61rt=%31",
        ),
    ];
    for (html, expected) in cases {
        assert_eq!(
            parse_target(&html)
                .expect("safe target should parse")
                .url
                .as_deref(),
            Some(expected)
        );
    }
}

#[test]
fn keeps_missing_continue_as_a_successful_pending_target() {
    assert_eq!(
        parse_target("<!doctype html><html><body><p>Preparing</p></body></html>"),
        Ok(ArchiveDownloadTarget { url: None })
    );
}

#[test]
fn maps_established_remote_failures_before_target_extraction() {
    assert_eq!(
        parse_target(ERROR_NEED_HATH_CLIENT),
        Err(Error::NoHathClient)
    );
    assert_eq!(
        parse_target(ERROR_INSUFFICIENT_FUNDS),
        Err(Error::InsufficientFunds)
    );
}

#[test]
fn rejects_unsafe_or_ambiguous_download_targets() {
    let cases = [
        ("http://archive.example/file", "must use HTTPS"),
        ("javascript:alert(1)", "must use HTTPS"),
        ("/relative/file", "malformed"),
        ("https://user:secret@archive.example/file", "credentials"),
        ("https://archive.example/file#fragment", "fragment"),
        ("https://archive.example/file?start=2", "conflicting start"),
        (
            "https://archive.example/file?start=1&start=1",
            "conflicting start",
        ),
        (" https://archive.example/file", "invalid characters"),
        ("https://archive.example/file\n", "invalid characters"),
    ];
    for (href, expected) in cases {
        let error =
            parse_target(&target_html(href)).expect_err("unsafe archive target must be rejected");
        assert!(error.to_string().contains(expected), "{href}: {error}");
    }
}

#[test]
fn rejects_malformed_present_continue_elements() {
    let missing_link =
        parse_target("<!doctype html><html><body><p id='continue'>Preparing</p></body></html>")
            .expect_err("present continue element requires a link");
    assert!(missing_link.to_string().contains("link is missing"));

    let missing_href = parse_target(
        "<!doctype html><html><body><p id='continue'><a>Continue</a></p></body></html>",
    )
    .expect_err("present continue link requires a target");
    assert!(missing_href.to_string().contains("target is missing"));
}

#[test]
fn parses_list_target_and_failures() {
    let list = parse_list(ARCHIVE_PAGE, true).expect("archive list should parse");
    assert_eq!(list.options.len(), 2);

    assert!(parse_target(&target_html("https://archive.example/file")).is_ok());

    assert_eq!(
        parse_target(ERROR_INSUFFICIENT_FUNDS),
        Err(Error::InsufficientFunds)
    );
}

fn target_html(href: &str) -> String {
    format!(
        "<!doctype html><html><body><p id='continue'><a href=\"{href}\">Continue</a></p></body></html>"
    )
}
