use super::*;

const BLACK: [u8; 4] = [0, 0, 0, 255];
const WHITE: [u8; 4] = [255, 255, 255, 255];

fn image(width: u32, height: u32, at: impl Fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
    let at = &at;
    (0..height)
        .flat_map(|row| (0..width).flat_map(move |column| at(column, row)))
        .collect()
}

/// A 12 x 10 image whose content is the columns 2 to 9 of the rows 1 to 8.
fn bordered(border: [u8; 4], content: [u8; 4]) -> Vec<u8> {
    image(12, 10, |column, row| {
        if (2..10).contains(&column) && (1..9).contains(&row) {
            content
        } else {
            border
        }
    })
}

#[test]
fn detects_black_and_white_uniform_borders() {
    let content = Some([2, 1, 10, 9]);
    assert_eq!(detect(&bordered(BLACK, WHITE), 12, 10), content);
    assert_eq!(detect(&bordered(WHITE, BLACK), 12, 10), content);
}

#[test]
fn keeps_ambiguous_edges() {
    let mixed = image(4, 4, |column, row| {
        let white =
            ((row == 0 || row == 3) && column == 2) || ((column == 0 || column == 3) && row == 2);
        if white { WHITE } else { BLACK }
    });
    assert_eq!(detect(&mixed, 4, 4), Some([0, 0, 4, 4]));
    assert_eq!(content_rect(&mixed, 4, 4), None);
}

#[test]
fn a_thin_frame_is_cropped() {
    let framed = image(20, 20, |column, row| {
        if (1..19).contains(&column) && (1..19).contains(&row) {
            WHITE
        } else {
            BLACK
        }
    });
    assert_eq!(content_rect(&framed, 20, 20), Some([1, 1, 19, 19]));
}

#[test]
fn elongated_empty_and_short_images_are_kept_whole() {
    assert_eq!(content_rect(&[], 200, 100), None);
    assert_eq!(content_rect(&[], 1, u32::MAX), None);
    assert_eq!(content_rect(&[], 0, 1), None);
    assert_eq!(content_rect(&[], 1, 0), None);
    assert_eq!(content_rect(&[0; 12], 2, 2), None);
}

#[test]
fn the_crop_must_keep_more_than_three_quarters_of_each_side() {
    for (size, rect, expected) in [
        ((100, 199), [0, 0, 76, 150], true),
        ((199, 100), [0, 0, 150, 76], true),
        ((100, 100), [0, 0, 75, 100], false),
        ((100, 100), [0, 0, 100, 75], false),
        ((100, 100), [10, 10, 86, 86], true),
        ((100, 100), [0, 0, 100, 100], false),
        ((100, 100), [90, 0, 10, 100], false),
    ] {
        assert_eq!(accepted(rect, size.0, size.1), expected, "{rect:?}");
    }
}

#[test]
fn a_border_of_a_quarter_is_too_much_on_any_side() {
    for size in [8_u32, 9, 11] {
        let quarter = size.div_ceil(4);
        for side in 0..4 {
            for (lines, cropped) in [(quarter - 1, true), (quarter, false), (size, false)] {
                // The content is noise from line to line in both directions.
                let page = image(size, size, |column, row| {
                    let line = [column, row, size - 1 - column, size - 1 - row][side];
                    if line < lines || (column + row) % 3 == 0 {
                        BLACK
                    } else {
                        WHITE
                    }
                });
                let rect = detect(&page, size, size);
                assert_eq!(rect.is_some(), cropped, "{lines} of {size} at {side}");
                assert!(cropped || content_rect(&page, size, size).is_none());
            }
        }
    }
}
