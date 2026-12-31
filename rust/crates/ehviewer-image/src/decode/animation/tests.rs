use super::*;

const GIF: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../test_data/reader/animated.gif"
));
const WEBP: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../test_data/reader/animated.webp"
));

/// Every frame of `playback`, asked for in order twice and then backwards.
fn played(playback: &Playback) -> Vec<Vec<u8>> {
    let count = playback.durations().len();
    let order = (0..count).chain(0..count).chain((0..count).rev());
    let mut frames = vec![Vec::new(); count];
    for index in order {
        assert!(playback.frame(index, |rgba| {
            if frames[index].is_empty() {
                frames[index] = rgba.to_vec();
            } else {
                assert_eq!(frames[index], rgba, "frame {index}");
            }
        }));
    }
    assert!(!playback.frame(count, |_| panic!("no such frame")));
    frames
}

fn check(kept: Animated, streamed: Animated, held_over: u64) {
    assert!(kept.playback.is_none());
    assert_eq!(streamed.frames, kept.frames[..1]);
    let playback = streamed.playback.unwrap();
    let durations: Vec<Duration> = kept.frames.iter().map(|frame| frame.duration).collect();
    assert_eq!(playback.durations(), durations);
    assert!(playback.held_bytes() > held_over);
    let pixels: Vec<Vec<u8>> = kept.frames.into_iter().map(|frame| frame.rgba).collect();
    assert_eq!(played(&playback), pixels);
}

#[test]
fn a_gif_over_the_keep_budget_plays_the_same_frames_from_a_playback() {
    // Three 8x8 frames take 768 bytes.
    let kept = gif(GIF.to_vec(), 768, 1 << 20).unwrap();
    assert_eq!(kept.frames.len(), 3);
    let streamed = gif(GIF.to_vec(), 767, 1 << 20).unwrap();
    // The file, the canvas and the raster of a frame.
    check(kept, streamed, GIF.len() as u64 + 256);
}

#[test]
fn a_webp_over_the_keep_budget_plays_the_same_frames_from_a_playback() {
    // Six 6x4 frames take 576 bytes.
    let kept = webp(WEBP.to_vec(), 576, 1 << 20).unwrap();
    assert_eq!(kept.frames.len(), 6);
    let streamed = webp(WEBP.to_vec(), 575, 1 << 20).unwrap();
    check(kept, streamed, WEBP.len() as u64 + 96);
}

#[test]
fn a_webp_frame_of_no_duration_shows_for_the_short_delay_replacement() {
    let mut source = WEBP.to_vec();
    let first = source.windows(4).position(|tag| tag == b"ANMF").unwrap();
    // The duration follows the chunk header and the frame's position and size.
    source[first + 8 + 12..first + 8 + 15].fill(0);
    let kept = webp(source, 1 << 20, 1 << 20).unwrap();
    assert_eq!(kept.frames.len(), 6);
    assert_eq!(kept.frames[0].duration, SHORT_DELAY_REPLACEMENT);
    assert_eq!(
        kept.frames[1].duration,
        webp(WEBP.to_vec(), 1 << 20, 1 << 20).unwrap().frames[1].duration
    );
}

#[test]
fn frames_within_the_limit_are_kept_when_a_playback_would_not_fit() {
    // The playback holds the file and three canvases of 256 bytes.
    let moving = gif(GIF.to_vec(), 0, 768).unwrap();
    assert_eq!((moving.frames.len(), moving.playback.is_none()), (3, true));

    let still = [
        b"GIF89a\x01\0\x01\0\x80\0\0\0\0\0\xff\xff\xff".as_slice(),
        b"\x2c\0\0\0\0\x01\0\x01\0\0\x02\x02\x44\x01\0\x3b",
    ]
    .concat();
    let still = gif(still, 0, 4).unwrap();
    assert_eq!((still.frames.len(), still.playback.is_none()), (1, true));
}

#[test]
fn a_canvas_or_a_playback_over_the_limit_is_too_large() {
    for limit in [255, 600] {
        assert!(matches!(
            gif(GIF.to_vec(), 0, limit),
            Err(Error::TooLarge {
                width: 8,
                height: 8
            })
        ));
    }
    for limit in [95, 200] {
        assert!(matches!(
            webp(WEBP.to_vec(), 0, limit),
            Err(Error::TooLarge {
                width: 6,
                height: 4
            })
        ));
    }
}

/// The GIF fixture with the data of its second image damaged.
fn damaged() -> Vec<u8> {
    let mut source = GIF.to_vec();
    let second = source
        .windows(3)
        .enumerate()
        .filter(|(_, window)| *window == [0x21, 0xf9, 0x04])
        .nth(1)
        .unwrap()
        .0;
    // The control extension, then the descriptor and the minimum code size.
    assert_eq!(source[second + 8], 0x2c);
    let flags = source[second + 17];
    let table = if flags & 0x80 == 0 {
        0
    } else {
        3 << ((flags & 7) + 1)
    };
    let size = second + 18 + table;
    // A code size no decoder accepts.
    source[size] = 0x0f;
    source
}

#[test]
fn a_damaged_later_frame_ends_the_kept_frames_and_stops_a_playback() {
    let kept = gif(damaged(), usize::MAX, 1 << 20).unwrap();
    assert_eq!(kept.frames.len(), 1);
    let playback = gif(damaged(), 0, 1 << 20).unwrap().playback.unwrap();
    assert!(!playback.frame(1, |_| panic!("damaged")));
    assert!(!playback.frame(2, |_| panic!("after the damage")));
    assert!(playback.frame(0, |_| {}));
}

#[test]
fn the_play_count_reads_the_loop_extension() {
    assert_eq!(gif_plays(b"x"), Some(1));
    assert_eq!(gif_plays(b"\x21\xff\x0bNETSCAPE2.0\x03\x01"), Some(1));
    assert_eq!(
        gif_plays(b"\x21\xff\x0bNETSCAPE2.0\x03\x01\x00\x00\x00"),
        None
    );
    assert_eq!(
        gif_plays(b"\x21\xff\x0bNETSCAPE2.0\x03\x01\x04\x00\x00"),
        Some(5)
    );
    let commented = b"\x21\xfe\x0bNETSCAPE2.0\0\x21\xff\x0bNETSCAPE2.0\x03\x01\0\0\0";
    assert_eq!(gif_plays(commented), None);
}

#[test]
fn an_animated_webp_with_a_side_over_the_limit_is_too_large() {
    let mut source = WEBP.to_vec();
    // The canvas width less one, in the extended header.
    source[24..27].copy_from_slice(&69_999_u32.to_le_bytes()[..3]);
    for result in [
        webp(source.clone(), 1 << 24, 1 << 24).map(drop),
        webp_first(source).map(drop),
    ] {
        assert!(matches!(
            result,
            Err(Error::TooLarge {
                width: 70_000,
                height: 4
            })
        ));
    }
}

#[test]
fn only_a_webp_with_the_animation_flag_is_animated() {
    assert!(is_animated_webp(WEBP));
    assert!(!is_animated_webp(&WEBP[..20]));
    assert!(!is_animated_webp(b"RIFF"));
}
