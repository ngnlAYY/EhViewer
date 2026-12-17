use super::*;
use CommentAction as C;
use Direction::{Down, Up};

#[test]
fn comment_menu_follows_the_flags_for_every_combination() {
    for mask in 0..128_u8 {
        let on = |shift: u8| mask >> shift & 1 == 1;
        let facts = CommentFacts {
            uploader: on(0),
            editable: on(1),
            vote_up_able: on(2),
            vote_up_ed: on(3),
            vote_down_able: on(4),
            vote_down_ed: on(5),
            has_vote_state: on(6),
        };
        let mut expected = vec![C::Copy];
        if !facts.uploader && !facts.editable {
            expected.push(C::Block);
        }
        if facts.editable {
            expected.push(C::Edit);
        }
        if facts.vote_up_able {
            expected.push(if facts.vote_up_ed {
                C::CancelVoteUp
            } else {
                C::VoteUp
            });
        }
        if facts.vote_down_able {
            expected.push(if facts.vote_down_ed {
                C::CancelVoteDown
            } else {
                C::VoteDown
            });
        }
        if facts.has_vote_state {
            expected.push(C::VoteStatus);
        }
        assert_eq!(comment_menu(facts), expected);
    }
}

#[test]
fn vote_values_and_feedback_follow_direction_and_server_vote() {
    assert_eq!(Up.comment_vote(), 1);
    assert_eq!(Down.comment_vote(), -1);
    for (direction, vote, feedback) in [
        (Up, 1, VoteFeedback::VotedUp),
        (Up, -1, VoteFeedback::VotedUp),
        (Up, 0, VoteFeedback::CancelledUp),
        (Down, -1, VoteFeedback::VotedDown),
        (Down, i32::MIN, VoteFeedback::VotedDown),
        (Down, 0, VoteFeedback::CancelledDown),
    ] {
        assert_eq!(vote_feedback(direction, vote), feedback);
    }
}

#[test]
fn tag_menu_uses_the_first_colon_raw_value_and_the_vote_status() {
    use TagAction as T;
    let menu = tag_menu("female:big:x", "big:x", false, None);
    assert_eq!(menu.raw, "big:x");
    assert_eq!(menu.actions, [T::Search, T::Copy, T::Definition, T::Filter]);
    let menu = tag_menu("plain", "翻译", true, None);
    assert_eq!(menu.raw, "plain");
    assert_eq!(
        menu.actions,
        [
            T::Search,
            T::Copy,
            T::CopyTranslation,
            T::Definition,
            T::Filter,
            T::Vote(Up),
            T::Vote(Down)
        ]
    );
    assert_eq!(
        tag_menu("a:b", "b", true, Some(Up)).actions,
        [
            T::Search,
            T::Copy,
            T::Definition,
            T::Filter,
            T::Withdraw(Up)
        ]
    );
    let menu = tag_menu("a:", "x", true, Some(Down));
    assert_eq!(menu.raw, "");
    assert_eq!(
        menu.actions,
        [
            T::Search,
            T::Copy,
            T::CopyTranslation,
            T::Definition,
            T::Filter,
            T::Withdraw(Down)
        ]
    );
    assert_eq!(tag_menu("", "", false, Some(Up)).actions.len(), 4);
}

#[test]
fn tag_votes_send_one_and_withdrawals_send_the_opposite() {
    assert_eq!(TagAction::Vote(Up).vote_value(), Some(1));
    assert_eq!(TagAction::Vote(Down).vote_value(), Some(-1));
    assert_eq!(TagAction::Withdraw(Up).vote_value(), Some(-1));
    assert_eq!(TagAction::Withdraw(Down).vote_value(), Some(1));
    assert_eq!(TagAction::Search.vote_value(), None);
}

fn rows(text: &str) -> Vec<(&str, &str)> {
    vote_status(text)
        .into_iter()
        .map(|row| (row.name, row.vote))
        .collect()
}

#[test]
fn vote_status_rows_keep_empty_segments_and_trim_unicode_whitespace() {
    assert_eq!(rows(""), [("", "")]);
    assert_eq!(rows(","), [("", ""), ("", "")]);
    assert_eq!(rows("alice +1, bob -1"), [("alice", "+1"), ("bob", "-1")]);
    assert_eq!(
        rows("alice +1,bob,"),
        [("alice", "+1"), ("bob", ""), ("", "")]
    );
    assert_eq!(
        rows("  spaced   name   +2  ,\tx\t"),
        [("spaced   name", "+2"), ("x", "")]
    );
    assert_eq!(
        rows("\u{3000}name\u{3000}+1\u{3000}"),
        [("name\u{3000}+1", "")]
    );
    assert_eq!(rows("a\u{a0}+1"), [("a\u{a0}+1", "")]);
    assert_eq!(rows("\u{a0}x\u{a0} y\u{2028}"), [("x", "y")]);
    assert_eq!(rows("one two three"), [("one two", "three")]);
    assert_eq!(rows(" , , "), [("", ""), ("", ""), ("", "")]);
    assert_eq!(rows("trailing "), [("trailing", "")]);
    assert_eq!(rows("\u{1f600} x"), [("\u{1f600}", "x")]);
    assert_eq!(rows("a\u{1c}b\u{85}"), [("a\u{1c}b\u{85}", "")]);
}

#[test]
fn anchors_match_the_first_listed_id_with_any_decimal_digits() {
    let ids = [7, 42, -5, 5, 42, i64::MAX, i64::MIN, 1];
    for (url, expected) in [
        ("#c42", Anchor::Index(1)),
        ("#c+5", Anchor::Index(3)),
        ("#c-5", Anchor::Index(2)),
        ("#c0042", Anchor::Index(1)),
        ("#c9223372036854775807", Anchor::Index(5)),
        ("#c-9223372036854775808", Anchor::Index(6)),
        ("#c9223372036854775808", Anchor::Missing),
        ("#c-9223372036854775809", Anchor::Missing),
        ("#c99999999999999999999", Anchor::Missing),
        ("#c\u{0661}", Anchor::Index(7)),
        ("#c\u{ff15}", Anchor::Index(3)),
        ("#c", Anchor::Missing),
        ("#c+", Anchor::Missing),
        ("#c-", Anchor::Missing),
        ("#c 1", Anchor::Missing),
        ("#c1x", Anchor::Missing),
        ("#cx", Anchor::Missing),
        ("#c8", Anchor::Missing),
        ("#C42", Anchor::NotAnchor),
        (" #c42", Anchor::NotAnchor),
        ("#", Anchor::NotAnchor),
        ("https://e-hentai.org/#c42", Anchor::NotAnchor),
    ] {
        assert_eq!(comment_anchor(url, &ids), expected, "{url}");
    }
    assert_eq!(comment_anchor("#c42", &[]), Anchor::Missing);
}
