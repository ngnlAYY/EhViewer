use super::*;

#[test]
fn an_orientation_round_trips_its_stored_value() {
    for orientation in Orientation::ALL {
        assert_eq!(
            Orientation::from_preference(orientation.preference()),
            orientation
        );
    }
}

#[test]
fn an_unknown_stored_orientation_is_the_default() {
    assert_eq!(Orientation::from_preference(7), Orientation::Default);
    assert_eq!(Orientation::from_preference(-1), Orientation::Default);
}

#[test]
fn an_orientation_names_the_platform_value_it_requests() {
    let requested: Vec<i32> = Orientation::ALL
        .iter()
        .map(|orientation| orientation.requested_orientation())
        .collect();
    assert_eq!(requested, [-1, -1, 7, 6, 1, 0, 9]);
}

#[test]
fn a_tap_inversion_names_the_swapped_pairs() {
    let swapped: Vec<_> = (0..=3)
        .map(|value| {
            let inversion = TapInversion::from_preference(value).unwrap();
            (inversion.horizontal(), inversion.vertical())
        })
        .collect();
    assert_eq!(
        swapped,
        [(false, false), (true, false), (false, true), (true, true)]
    );
    assert_eq!(TapInversion::from_preference(4), None);
    assert_eq!(TapInversion::from_preference(-1), None);
}
