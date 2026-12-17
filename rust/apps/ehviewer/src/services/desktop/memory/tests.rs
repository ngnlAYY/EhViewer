use super::{mem_total_bytes, total_bytes, total_bytes_in};

#[test]
fn the_total_is_the_mem_total_line_in_bytes() {
    let listing = "MemFree:         100 kB\nMemTotal:       16384 kB\nSwapTotal: 5 kB\n";
    assert_eq!(mem_total_bytes(listing), Some(16_384 * 1024));
}

#[test]
fn a_listing_without_a_readable_total_has_none() {
    assert_eq!(mem_total_bytes(""), None);
    assert_eq!(mem_total_bytes("MemTotal: many kB"), None);
    assert_eq!(mem_total_bytes("MemTotal: 5"), None);
    assert_eq!(mem_total_bytes("MemTotal: 9223372036854775807 kB"), None);
    assert_eq!(mem_total_bytes("no colon"), None);
}

#[test]
fn an_unreadable_listing_is_minus_one() {
    let directory = tempfile::tempdir().unwrap();
    assert_eq!(total_bytes_in(&directory.path().join("missing")), -1);
}

#[test]
fn a_readable_listing_gives_its_total() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("meminfo");
    std::fs::write(&path, "MemTotal: 2 kB\n").unwrap();
    assert_eq!(total_bytes_in(&path), 2048);
    assert!(total_bytes() == -1 || total_bytes() > 0);
}
