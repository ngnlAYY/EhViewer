use super::Build;

#[test]
fn a_commit_and_its_time_are_read() {
    let build = Build::parse("abc1234", " 1700000000\n", false);
    assert_eq!(build.commit_sha, "abc1234");
    assert_eq!(build.commit_time, 1_700_000_000);
    assert!(build.snapshot);
}

#[test]
fn a_release_is_not_a_snapshot() {
    assert!(!Build::parse("abc1234", "1", true).snapshot);
}

#[test]
fn text_that_is_not_a_commit_or_a_time_is_none() {
    for sha in ["", "abc12", "abc123g", "not a sha"] {
        assert_eq!(Build::parse(sha, "soon", false).commit_sha, "");
    }
    assert_eq!(Build::parse("abc1234", "soon", false).commit_time, 0);
}

#[test]
fn the_running_build_names_a_valid_commit_or_none() {
    let build = Build::current();
    assert!(build.commit_sha.is_empty() || build.commit_sha.len() >= 7);
    assert!(build.commit_time >= 0);
}
