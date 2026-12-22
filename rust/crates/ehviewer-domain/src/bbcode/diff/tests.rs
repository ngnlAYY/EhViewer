use super::*;
fn text(codepoints: &str) -> String {
    codepoints
        .split(' ')
        .filter(|c| !c.is_empty())
        .map(|c| char::from_u32(u32::from_str_radix(c, 16).unwrap()).unwrap())
        .collect()
}
#[test]
fn diff_positions_are_exact_including_astral_characters_and_repetitions() {
    for line in include_str!("../test_data/diff_cases.tsv").lines() {
        let fields = line.split('\t').collect::<Vec<_>>();
        let actual = classify(&text(fields[0]), &text(fields[1]));
        let expected = match fields[2] {
            "O" => EditPlan::Original,
            "S" => EditPlan::Splice(TextEdit {
                source_start: fields[3].parse().unwrap(),
                source_end: fields[4].parse().unwrap(),
                target_start: fields[5].parse().unwrap(),
                target_end: fields[6].parse().unwrap(),
            }),
            _ => EditPlan::Target,
        };
        assert_eq!(actual, expected, "{line}");
    }
}
#[test]
fn resource_exhaustion_returns_target_not_a_partial_edit() {
    for (work, nodes) in [(0, 1), (100, 0), (100, 1), (100, 2), (1, 100)] {
        assert!(matches!(
            bounded(&['a', 'b', 'c'], &['d', 'e', 'f'], work, nodes),
            Outcome::Target
        ));
    }
    assert!(matches!(bounded(&['a'], &['a'], 0, 0), Outcome::Original));
    let arena = Arena {
        nodes: vec![
            Node {
                i: 0,
                j: 0,
                snake: false,
                bootstrap: false,
                previous: None,
            },
            Node {
                i: 1,
                j: 0,
                snake: false,
                bootstrap: false,
                previous: Some(0),
            },
        ],
        limit: 2,
    };
    assert_eq!(arena.previous_snake(1), Some(0));
}
