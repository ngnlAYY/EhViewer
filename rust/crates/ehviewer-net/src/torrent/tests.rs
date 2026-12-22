use ehviewer_domain::contracts::{TorrentEntry, TorrentListPage};

use super::{extract_info_hash, parse};

const HASH: &str = "0123456789abcdef0123456789abcdef01234567";
const UPPER_HASH: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

#[test]
fn parses_normal_and_outdated_rows_from_offline_html() {
    let page = parse(include_str!("../../test_data/torrent_list.html"))
        .expect("offline torrent fixture should parse");
    assert_eq!(
        page,
        TorrentListPage {
            torrents: vec![
                TorrentEntry {
                    outdated: false,
                    posted: "2026-08-03".to_owned(),
                    size: "1.5 MiB".to_owned(),
                    seeds: 12,
                    peers: 3,
                    downloads: 45,
                    uploader: "Alice".to_owned(),
                    info_hash: HASH.to_owned(),
                    name: "First & More".to_owned(),
                },
                TorrentEntry {
                    outdated: true,
                    posted: "2025-01-02".to_owned(),
                    size: "2 GiB".to_owned(),
                    seeds: 0,
                    peers: 1,
                    downloads: 2,
                    uploader: "Bob".to_owned(),
                    info_hash: UPPER_HASH.to_ascii_lowercase(),
                    name: "Old × Copy".to_owned(),
                },
            ],
        }
    );
}

#[test]
fn skips_expunged_malformed_unsafe_and_individually_invalid_rows() {
    let input = [
        row("", "1", "2", "3", HASH, "kept"),
        row("", "1", "2", "3", "short.torrent", "bad hash"),
        row("", "1", "2", "3", HASH, "bad &unknown; name"),
        row("", "2147483648", "2", "3", HASH, "overflow"),
        "<table>Expunged</table>".to_owned(),
        "<table>not a torrent row</table>".to_owned(),
    ]
    .join("");
    let page = parse(&input).expect("mixed rows should parse");
    assert_eq!(page.torrents.len(), 1);
    assert_eq!(page.torrents[0].name, "kept");
}

#[test]
fn validates_only_the_final_hash_filename_without_assuming_a_host() {
    assert_eq!(
        extract_info_hash(&format!("{HASH}.torrent")),
        Some(HASH.to_owned())
    );
    assert_eq!(
        extract_info_hash(&format!("/relative/path/{UPPER_HASH}.torrent")),
        Some(UPPER_HASH.to_ascii_lowercase())
    );
    assert_eq!(
        extract_info_hash(&format!("https://dynamic.example/get/{HASH}.torrent")),
        Some(HASH.to_owned())
    );
    for invalid in [
        "short.torrent",
        "gggggggggggggggggggggggggggggggggggggggg.torrent",
        "0123456789abcdef0123456789abcdef01234567.TORRENT",
        "0123456789abcdef0123456789abcdef01234567.torrent?key=1",
        "0123456789abcdef0123456789abcdef01234567.torrent#fragment",
        "0123456789abcdef0123456789abcdef012345678.torrent",
    ] {
        assert_eq!(extract_info_hash(invalid), None, "accepted {invalid}");
    }
}

#[test]
fn empty_and_non_html_inputs_are_successful_empty_pages() {
    for input in ["", "not html", "<div>no tables</div>"] {
        assert_eq!(
            parse(input).expect("empty input should succeed"),
            TorrentListPage {
                torrents: Vec::new()
            }
        );
    }
}

fn row(
    style: &str,
    seeds: &str,
    peers: &str,
    downloads: &str,
    hash_file_name: &str,
    name: &str,
) -> String {
    format!(
        "<table><tr><td><span{style}>2026-08-03 12:34</span></td><td><span>x</span> 1.5 MiB</td><td><span>x</span> {seeds}</td><td><span>x</span> {peers}</td><td><span>x</span> {downloads}</td><td><span>x</span> uploader</td><td><a onclick=\"document.location='/get/{hash_file_name}.torrent'; return false\">{name}</a></td></tr></table>"
    )
}

#[test]
fn a_table_whose_end_the_parser_misses_keeps_its_row() {
    let kept = row("", "1", "2", "3", HASH, "kept");
    // An open element inside the table, or no end at all.
    for input in [
        kept.replace("<tr>", "<p><tr>"),
        kept.replace("</table>", ""),
    ] {
        let page = parse(&input).expect("a damaged table should parse");
        assert_eq!(page.torrents.len(), 1, "{input}");
        assert_eq!(page.torrents[0].name, "kept");
    }
}

#[test]
fn deep_and_nested_damage_parses_on_a_small_stack() {
    let deep = format!("<!doctype html><table>{}", "<div>".repeat(50_000));
    let closed = format!(
        "<!doctype html><table>{}{}</table>",
        "<div>".repeat(50_000),
        "</div>".repeat(50_000)
    );
    let nested = "<table><tr><td>abcdefghij".repeat(2_000);
    let parsed = std::thread::Builder::new()
        .stack_size(1 << 20)
        .spawn(move || {
            for input in [deep, closed, nested] {
                assert_eq!(parse(&input).expect("damage").torrents, Vec::new());
            }
        })
        .expect("a thread")
        .join();
    assert!(parsed.is_ok());
}
