use super::*;

#[test]
fn all_phase_combinations_preserve_write_and_cleanup_conditions() {
    for a in [false, true] {
        for b in [false, true] {
            assert_eq!(uses_downloaded_thumbnail(a, b), a && !b);
            assert_eq!(needs_key_update(a), !a);
            assert_eq!(
                first_action(a),
                if a {
                    Action::LocalDecode
                } else {
                    Action::RemoteRequest
                }
            );
            let step = after_local(a, b);
            assert_eq!(
                step.action,
                if a {
                    Action::ReturnResult
                } else {
                    Action::RemoteRequest
                }
            );
            assert_eq!(step.delete_old, a && b);
            assert_eq!(
                after_remote(a, b),
                if a && b {
                    Action::CacheWrite
                } else {
                    Action::ReturnResult
                }
            );
            assert_eq!(
                after_cache_write(a),
                Step {
                    action: Action::ReturnResult,
                    delete_old: a
                }
            );
        }
    }
}

#[test]
fn last_suffix_preserves_case_spaces_and_unicode_whitespace() {
    for (key, suffix) in [
        ("", None),
        ("nodot", None),
        ("a.", None),
        ("a.\t\u{3000}", None),
        ("a.\u{a0}\u{3000}", None),
        ("a.\u{1c}\u{2028}\u{85}", Some("\u{1c}\u{2028}\u{85}")),
        ("a.jpg", Some("jpg")),
        ("a.b.PNG", Some("PNG")),
        ("a. x ", Some(" x ")),
        ("a.\u{10000}", Some("\u{10000}")),
    ] {
        assert_eq!(file_suffix(key), suffix, "{key:?}");
    }
}
