use super::*;

fn utf16(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

#[test]
fn comment_menu_matches_original_order_for_every_flag_combination() {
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
        let mut expected = vec![COMMENT_COPY];
        if !facts.uploader && !facts.editable {
            expected.push(COMMENT_BLOCK);
        }
        if facts.editable {
            expected.push(COMMENT_EDIT);
        }
        if facts.vote_up_able {
            expected.push(if facts.vote_up_ed { 4 } else { 3 });
        }
        if facts.vote_down_able {
            expected.push(if facts.vote_down_ed { 6 } else { 5 });
        }
        if facts.has_vote_state {
            expected.push(COMMENT_VOTE_STATUS);
        }
        assert_eq!(comment_menu(facts), expected);
        let frame: Vec<i32> = (0..7).map(|shift| i32::from(on(shift))).collect();
        assert_eq!(plan(0, &frame).unwrap(), expected);
    }
}

#[test]
fn vote_values_and_feedback_follow_direction_and_server_vote() {
    assert_eq!(plan(1, &[1]).unwrap(), [1]);
    assert_eq!(plan(1, &[0]).unwrap(), [-1]);
    for (up, vote, message) in [
        (1, 1, 0),
        (1, -1, 0),
        (1, 0, 1),
        (0, -1, 2),
        (0, i32::MIN, 2),
        (0, 0, 3),
    ] {
        assert_eq!(plan(2, &[up, vote]).unwrap(), [message]);
    }
}

fn tag_frame(signed_in: i32, vote: i32, tag: &str, translation: &str) -> Vec<i32> {
    let tag = utf16(tag);
    let mut frame = vec![signed_in, vote, i32::try_from(tag.len()).unwrap()];
    frame.extend(tag.iter().map(|unit| i32::from(*unit)));
    frame.extend(utf16(translation).iter().map(|unit| i32::from(*unit)));
    frame
}

#[test]
fn tag_menu_uses_first_colon_raw_value_and_vote_status() {
    let (raw, actions) = tag_menu(&utf16("female:big:x"), &utf16("big:x"), false, 0).unwrap();
    assert_eq!(raw, 7);
    assert_eq!(actions, [[0, 0], [1, 0], [3, 0], [4, 0]]);
    let (raw, actions) = tag_menu(&utf16("plain"), &utf16("翻译"), true, 0).unwrap();
    assert_eq!(raw, 0);
    assert_eq!(
        actions,
        [[0, 0], [1, 0], [2, 0], [3, 0], [4, 0], [5, 1], [6, -1]]
    );
    assert_eq!(
        plan(3, &tag_frame(1, 1, "a:b", "b")).unwrap(),
        [2, 0, 0, 1, 0, 3, 0, 4, 0, 7, -1]
    );
    assert_eq!(
        plan(3, &tag_frame(1, 2, "a:", "x")).unwrap(),
        [2, 0, 0, 1, 0, 2, 0, 3, 0, 4, 0, 7, 1]
    );
    let mut lone = vec![0, 0, 2, 58, 0xd800];
    lone.push(0xd800);
    assert_eq!(plan(3, &lone).unwrap(), [1, 0, 0, 1, 0, 3, 0, 4, 0]);
    assert_eq!(tag_menu(&[], &[], true, 3), Err(InvalidInput));
}

/// Independent oracle: Kotlin `split(',')`, `trim()`, `lastIndexOf(' ')` and substring trims.
fn oracle(text: &[u16], whitespace: &[u16]) -> Vec<usize> {
    let ws = |unit: &u16| whitespace.contains(unit);
    let trim = |mut start: usize, mut end: usize| {
        while start < end && ws(&text[start]) {
            start += 1;
        }
        while end > start && ws(&text[end - 1]) {
            end -= 1;
        }
        [start, end]
    };
    let mut rows = Vec::new();
    let mut start = 0;
    let mut bounds: Vec<usize> = text
        .iter()
        .enumerate()
        .filter(|(_, unit)| **unit == 44)
        .map(|(index, _)| index)
        .collect();
    bounds.push(text.len());
    for end in bounds {
        let [s, e] = trim(start, end);
        if let Some(space) = (s..e).rev().find(|index| text[*index] == 32) {
            rows.extend(trim(s, space));
            rows.extend(trim(space + 1, e));
        } else {
            rows.extend([s, e, e, e]);
        }
        start = end + 1;
    }
    rows
}

#[test]
fn vote_status_rows_keep_empty_segments_and_jvm_whitespace() {
    let whitespace = utf16(" \t\u{3000}\u{a0}");
    for text in [
        "",
        ",",
        "alice +1, bob -1",
        "alice +1,bob,",
        "  spaced   name   +2  ,\tx\t",
        "\u{3000}name\u{3000}+1\u{3000}",
        "a\u{a0}+1",
        "one two three",
        " , , ",
        "trailing ",
        "\u{1f600} x",
    ] {
        let units = utf16(text);
        assert_eq!(
            vote_status(&units, &whitespace).unwrap(),
            oracle(&units, &whitespace),
            "{text:?}"
        );
    }
    let raw = [0xd800, 32, 0xdc00, 44, 0xdbff];
    assert_eq!(
        vote_status(&raw, &whitespace).unwrap(),
        oracle(&raw, &whitespace)
    );
    let units = utf16("alice +1, bob");
    assert_eq!(
        vote_status(&units, &[32]).unwrap(),
        [0, 5, 6, 8, 10, 13, 13, 13]
    );
    let mut frame = vec![i32::try_from(units.len()).unwrap()];
    frame.extend(units.iter().map(|unit| i32::from(*unit)));
    frame.push(32);
    assert_eq!(plan(4, &frame).unwrap(), [0, 5, 6, 8, 10, 13, 13, 13]);
    assert_eq!(vote_status(&vec![65; MAX_TEXT + 1], &[]), Err(InvalidInput));
}

fn digits(text: &[u16]) -> Vec<u8> {
    text.iter()
        .map(|unit| match *unit {
            48..=57 => u8::try_from(unit - 48).unwrap() | 16,
            0x0661 => 1 | 16,
            0xff15 => 5 | 16,
            _ => 15,
        })
        .collect()
}

fn anchor(url: &str, ids: &[i64]) -> i32 {
    let url = utf16(url);
    comment_anchor(&url, &digits(&url), ids).unwrap()
}

#[test]
fn anchors_match_kotlin_to_long_or_null_and_first_index() {
    let ids = [7, 42, -5, 5, 42, i64::MAX, i64::MIN, 1];
    for (url, expected) in [
        ("#c42", 1),
        ("#c+5", 3),
        ("#c-5", 2),
        ("#c0042", 1),
        ("#c9223372036854775807", 5),
        ("#c-9223372036854775808", 6),
        ("#c9223372036854775808", ANCHOR_MISSING),
        ("#c-9223372036854775809", ANCHOR_MISSING),
        ("#c99999999999999999999", ANCHOR_MISSING),
        ("#c\u{0661}", 7),
        ("#c\u{ff15}", 3),
        ("#c", ANCHOR_MISSING),
        ("#c+", ANCHOR_MISSING),
        ("#c-", ANCHOR_MISSING),
        ("#c 1", ANCHOR_MISSING),
        ("#c1x", ANCHOR_MISSING),
        ("#cx", ANCHOR_MISSING),
        ("#c8", ANCHOR_MISSING),
        ("#C42", NOT_ANCHOR),
        (" #c42", NOT_ANCHOR),
        ("#", NOT_ANCHOR),
        ("https://e-hentai.org/#c42", NOT_ANCHOR),
    ] {
        assert_eq!(anchor(url, &ids), expected, "{url}");
    }
    assert_eq!(anchor("#c42", &[]), ANCHOR_MISSING);
}

#[test]
fn malformed_frames_and_observations_fail_closed() {
    for (operation, facts) in [
        (9, vec![]),
        (0, vec![0; 6]),
        (0, vec![0, 0, 0, 0, 0, 0, 2]),
        (1, vec![2]),
        (2, vec![-1, 0]),
        (3, vec![0, 0, -1]),
        (3, vec![0, 0, 3, 65]),
        (3, vec![2, 0, 0]),
        (3, vec![0, 0, 1, 65_536]),
        (3, vec![0, 0, 0, -1]),
        (4, vec![-1]),
        (4, vec![2, 65]),
        (4, vec![1, 65, -1]),
    ] {
        assert_eq!(
            plan(operation, &facts),
            Err(InvalidInput),
            "{operation} {facts:?}"
        );
    }
    assert_eq!(plan(4, &vec![0; MAX_FACTS + 1]), Err(InvalidInput));
    let mut long_tag = vec![0, 0, i32::try_from(MAX_TEXT + 1).unwrap()];
    long_tag.extend(std::iter::repeat_n(65, MAX_TEXT + 1));
    assert_eq!(plan(3, &long_tag), Err(InvalidInput));
    let url = utf16("#c1");
    assert_eq!(comment_anchor(&url, &[15, 15], &[]), Err(InvalidInput));
    assert_eq!(comment_anchor(&url, &[15, 15, 32], &[]), Err(InvalidInput));
    assert_eq!(comment_anchor(&url, &[15, 15, 10], &[]), Err(InvalidInput));
    assert_eq!(
        comment_anchor(&url, &digits(&url), &vec![0; MAX_IDS + 1]),
        Err(InvalidInput)
    );
    let long = vec![65; MAX_TEXT + 1];
    assert_eq!(
        comment_anchor(&long, &vec![15; MAX_TEXT + 1], &[]),
        Err(InvalidInput)
    );
    assert_eq!(InvalidInput.message(), "Invalid gallery action input");
}
