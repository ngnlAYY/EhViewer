use super::resample::Region;
use super::still::crop;
use crate::picture::Size;

#[test]
fn a_crop_moves_the_region_to_the_front_of_the_buffer() {
    let mut rgba: Vec<u8> = (0..4 * 3 * 4).collect();
    let region = Region {
        image: Size {
            width: 4,
            height: 3,
        },
        corner: (1, 1),
        size: Size {
            width: 2,
            height: 2,
        },
    };
    crop(&mut rgba, region);
    assert_eq!(rgba, (20..28).chain(36..44).collect::<Vec<u8>>());
}
