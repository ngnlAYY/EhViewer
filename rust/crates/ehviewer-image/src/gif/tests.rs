use image::AnimationDecoder as _;

use super::*;

/// Red, green, blue and white.
const PALETTE: [u8; 12] = [255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255];

/// A frame of `colors`, row by row, with the disposal code `dispose` and
/// color 3 transparent.
fn frame(left: u16, top: u16, width: u16, dispose: u8, colors: &[u8]) -> Vec<u8> {
    let height = u16::try_from(colors.len()).unwrap() / width;
    let mut out = vec![0x21, 0xf9, 4, (dispose << 2) | 1, 7, 0, 3, 0, 0x2c];
    for side in [left, top, width, height] {
        out.extend(side.to_le_bytes());
    }
    out.extend([0, 2]);
    // A clear code before every color keeps the codes three bits wide.
    let mut codes: Vec<u8> = colors.iter().flat_map(|&color| [4, color]).collect();
    codes.push(5);
    let (mut bits, mut filled, mut bytes) = (0_u32, 0, Vec::new());
    for code in codes {
        bits |= u32::from(code) << filled;
        filled += 3;
        while filled >= 8 {
            bytes.push(bits.to_le_bytes()[0]);
            bits >>= 8;
            filled -= 8;
        }
    }
    bytes.push(bits.to_le_bytes()[0]);
    out.push(u8::try_from(bytes.len()).unwrap());
    out.extend(bytes);
    out.push(0);
    out
}

fn gif(frames: &[Vec<u8>]) -> Vec<u8> {
    let mut out = b"GIF89a\x04\0\x03\0\x81\0\0".to_vec();
    out.extend(PALETTE);
    out.extend(b"\x21\xfe\x02hi\0");
    out.extend(frames.concat());
    out.push(0x3b);
    out
}

fn composed(data: Vec<u8>, count: usize) -> Vec<Vec<u8>> {
    let mut decoder = Animation::index(data).unwrap().into_decoder(1024).unwrap();
    (0..count)
        .map(|_| {
            decoder.advance().unwrap();
            decoder.canvas().to_vec()
        })
        .collect()
}

#[test]
fn frames_compose_as_the_image_library_does_for_every_disposal() {
    let data = gif(&[
        frame(0, 0, 4, 1, &[0; 12]),
        frame(1, 0, 2, 2, &[1, 3, 3, 1]),
        frame(0, 1, 2, 3, &[2, 2, 3, 2]),
        // Over the right and lower edges.
        frame(3, 2, 2, 3, &[1, 1, 1, 1]),
        frame(0, 0, 1, 0, &[3]),
        frame(2, 1, 2, 1, &[2, 3, 3, 2]),
    ]);
    let expected: Vec<Vec<u8>> = GifDecoder::new(Cursor::new(data.as_slice()))
        .unwrap()
        .into_frames()
        .map(|frame| frame.unwrap().into_buffer().into_raw())
        .collect();
    let shown = composed(data, 12);
    assert_eq!(shown[..6], expected[..]);
    assert_eq!(
        shown[6..],
        expected[..],
        "the second loop repeats the first"
    );
}

#[test]
fn indexing_reads_the_size_the_delays_and_the_memory_without_decoding() {
    let data = gif(&[frame(0, 0, 4, 1, &[0; 12]), frame(1, 1, 2, 3, &[1, 1])]);
    let length = data.len() as u64;
    let animation = Animation::index(data).unwrap();
    assert_eq!(animation.dimensions(), (4, 3));
    assert_eq!(animation.canvas_bytes(), 48);
    assert_eq!(animation.delays(), [7, 7]);
    let held = animation.decoder_bytes(1024);
    // The file, the canvas, the first raster, the second frame's backup and
    // one frame as a file.
    assert!(held > length + 48 + 48 + 8 && held < 2 * length + 48 + 48 + 8 + 64);
    let decoder = animation.into_decoder(1024).unwrap();
    assert!(format!("{decoder:?}").contains("frames: 2"));
}

#[test]
fn a_cut_or_damaged_tail_ends_the_animation_and_a_bad_frame_keeps_the_canvas() {
    let whole = gif(&[frame(0, 0, 4, 1, &[0; 12]), frame(0, 0, 4, 1, &[1; 12])]);
    let second = whole.len() - 1 - frame(0, 0, 4, 1, &[1; 12]).len();
    for end in [second, second + 5, second + 12] {
        let animation = Animation::index(whole[..end].to_vec()).unwrap();
        assert_eq!(animation.delays().len(), 1, "cut at {end}");
    }
    // The data of the second frame is cut: the codec refuses it.
    let mut decoder = Animation::index(whole[..whole.len() - 8].to_vec())
        .unwrap()
        .into_decoder(1024)
        .unwrap();
    decoder.advance().unwrap();
    let first = decoder.canvas().to_vec();
    assert!(decoder.advance().is_err());
    assert_eq!(decoder.canvas(), first);
    decoder.rewind();
    decoder.advance().unwrap();
}

#[test]
fn a_frame_over_the_limit_is_refused_and_an_empty_one_draws_nothing() {
    let data = gif(&[frame(0, 0, 4, 1, &[0; 12]), frame(0, 0, 1, 1, &[])]);
    let mut decoder = Animation::index(data.clone())
        .unwrap()
        .into_decoder(47)
        .unwrap();
    assert!(decoder.advance().is_err());
    let shown = composed(data, 2);
    assert_eq!(shown[0], shown[1]);
}

#[test]
fn files_without_a_screen_or_a_frame_are_refused() {
    for data in [
        b"GIF".to_vec(),
        b"PNG89a\x01\0\x01\0\0\0\0".to_vec(),
        b"GIF89a\x01\0\x01\0\x87\0\0".to_vec(),
        b"GIF89a\0\0\x01\0\0\0\0;".to_vec(),
        gif(&[]),
    ] {
        assert!(Animation::index(data).is_err());
    }
}
