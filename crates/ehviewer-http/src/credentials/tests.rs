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
fn a_bearer_token_is_hidden_and_read_by_the_transport() {
    let credentials = Credentials::bearer("t0ken");
    let text = format!("{credentials:?}");
    assert!(!text.contains("t0ken"));
    assert!(text.contains("<redacted>"));
    assert_eq!(credentials.bearer_token(), Some("t0ken"));
    assert_eq!(credentials.username(), "");
    assert_eq!(Credentials::new("a", "b").bearer_token(), None);
}

#[test]
fn the_transport_reads_the_values() {
    let credentials = Credentials::new("alice", "s3cret");
    assert_eq!(credentials.username(), "alice");
    assert_eq!(credentials.password(), "s3cret");
}
