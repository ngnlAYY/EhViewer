use super::still::crop;

#[test]
fn a_crop_moves_the_region_to_the_front_of_the_buffer() {
    let mut rgba: Vec<u8> = (0..4 * 3 * 4).collect();
    assert_eq!(crop(&mut rgba, 4, [1, 1, 3, 3]), (2, 2));
    assert_eq!(rgba, (20..28).chain(36..44).collect::<Vec<u8>>());
}
