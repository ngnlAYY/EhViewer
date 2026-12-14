use super::*;

#[test]
fn debug_output_hides_both_values() {
    let credentials = Credentials::new("alice", "s3cret");
    let text = format!("{credentials:?} {credentials:#?}");
    assert!(!text.contains("alice"));
    assert!(!text.contains("s3cret"));
    assert!(text.contains("<redacted>"));
}

#[test]
fn the_transport_reads_the_values() {
    let credentials = Credentials::new("alice", "s3cret");
    assert_eq!(credentials.username(), "alice");
    assert_eq!(credentials.password(), "s3cret");
}
