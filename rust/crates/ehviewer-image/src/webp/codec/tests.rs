use super::*;

const WIDTH: usize = 640;
const HEIGHT: usize = 200;

/// A page wide enough for libwebp's second thread: red grows to the right,
/// green downwards, and blue is flat.
fn ramp() -> Vec<u8> {
    (0..WIDTH * HEIGHT)
        .flat_map(|at| [level(at % WIDTH, WIDTH), level(at / WIDTH, HEIGHT), 90])
        .collect()
}

fn level(at: usize, of: usize) -> u8 {
    u8::try_from(at * 255 / of).unwrap()
}

/// The lossy WebP file of [`ramp`].
fn lossy() -> Vec<u8> {
    let rgb = ramp();
    let side = |side: usize| c_int::try_from(side).unwrap();
    let mut encoded = std::ptr::null_mut();
    #[allow(unsafe_code, reason = "encodes a fixture through libwebp")]
    // SAFETY: `rgb` holds the rows the sides state, and the bytes libwebp
    // returns are copied before it frees them.
    unsafe {
        let length = libwebp_sys::WebPEncodeRGB(
            rgb.as_ptr(),
            side(WIDTH),
            side(HEIGHT),
            side(WIDTH * 3),
            95.0,
            &raw mut encoded,
        );
        assert!(length > 0);
        let file = std::slice::from_raw_parts(encoded, length).to_vec();
        libwebp_sys::WebPFree(encoded.cast());
        file
    }
}

#[test]
fn a_lossy_image_decodes_to_rgb_and_to_opaque_rgba() {
    let file = lossy();
    let expected = Header {
        width: 640,
        height: 200,
        alpha: false,
    };
    assert_eq!(header(&file), Ok(expected));
    let mut rgb = vec![0; WIDTH * HEIGHT * 3];
    decode(&file, Layout::Rgb, &mut rgb).unwrap();
    for (byte, source) in rgb.iter().zip(ramp()) {
        assert!(byte.abs_diff(source) <= 12, "{byte} for {source}");
    }
    let mut rgba = vec![0; WIDTH * HEIGHT * 4];
    decode(&file, Layout::Rgba, &mut rgba).unwrap();
    for (four, three) in rgba.as_chunks::<4>().0.iter().zip(rgb.as_chunks::<3>().0) {
        assert_eq!((&four[..3], four[3]), (three.as_slice(), 255));
    }
}

#[test]
fn a_lossless_image_that_states_no_alpha_is_opaque() {
    let mut file = include_bytes!("../../../../../test_data/reader/static.webp").to_vec();
    let stated = header(&file).unwrap();
    assert_eq!((stated.width, stated.height, stated.alpha), (8, 6, true));
    let mut straight = vec![0; 8 * 6 * 4];
    decode(&file, Layout::Rgba, &mut straight).unwrap();
    assert!(
        straight
            .as_chunks::<4>()
            .0
            .iter()
            .any(|pixel| pixel[3] < 255)
    );

    // The bit after the sides says whether the alpha is used.
    let at = file.windows(4).position(|tag| tag == b"VP8L").unwrap() + 8 + 4;
    file[at] &= !0x10;
    assert!(!header(&file).unwrap().alpha);
    let mut opaque = vec![0; 8 * 6 * 4];
    decode(&file, Layout::Rgba, &mut opaque).unwrap();
    for (opaque, straight) in opaque
        .as_chunks::<4>()
        .0
        .iter()
        .zip(straight.as_chunks::<4>().0)
    {
        assert_eq!((&opaque[..3], opaque[3]), (&straight[..3], 255));
    }
}

#[test]
fn damaged_images_and_wrong_buffers_are_errors() {
    let file = lossy();
    let mut rgb = vec![0; WIDTH * HEIGHT * 3];
    assert_eq!(header(&[]), Err(CodecError::Truncated));
    assert_eq!(header(&file[..20]), Err(CodecError::Truncated));
    assert_eq!(header(b"RIFF\x20\0\0\0WAVEfmt "), Err(CodecError::Damaged));
    for length in [40, file.len() / 2, file.len() - 2] {
        assert!(decode(&file[..length], Layout::Rgb, &mut rgb).is_err());
    }
    for length in [0, rgb.len() - 1] {
        assert_eq!(
            decode(&file, Layout::Rgb, &mut rgb[..length]),
            Err(CodecError::Buffer)
        );
    }
    let animated = include_bytes!("../../../../../test_data/reader/animated.webp");
    let mut canvas = vec![0; 6 * 4 * 4];
    assert_eq!(
        decode(animated, Layout::Rgba, &mut canvas),
        Err(CodecError::Unsupported)
    );
}

#[test]
fn a_file_with_a_wrong_length_or_no_last_padding_byte_still_shows() {
    let file = lossy();
    let mut expected = vec![0; WIDTH * HEIGHT * 3];
    decode(&file, Layout::Rgb, &mut expected).unwrap();
    // The image chunk is the only one; an odd size leaves a padding byte.
    let size = u32::from_le_bytes(file[16..20].try_into().unwrap());
    let end = 20 + size as usize;
    let mut unpadded = file[..end].to_vec();
    if size.is_multiple_of(2) {
        // One byte more than the image needs makes the chunk odd.
        unpadded[16..20].copy_from_slice(&(size + 1).to_le_bytes());
        unpadded.push(0);
    }
    let stated = u32::try_from(file.len() - 8).unwrap();
    let mut files = vec![unpadded];
    for length in [stated - 2, stated + 2, 0, u32::MAX] {
        let mut other = file.clone();
        other[4..8].copy_from_slice(&length.to_le_bytes());
        files.push(other);
    }
    for file in files {
        let mut rgb = vec![0; expected.len()];
        assert_eq!(header(&file).map(|header| header.width), Ok(640));
        decode(&file, Layout::Rgb, &mut rgb).unwrap();
        assert!(rgb == expected);
    }
}

/// Bits packed as a lossless image has them, the lowest first.
#[derive(Default)]
struct Bits {
    bytes: Vec<u8>,
    open: u64,
    count: u32,
}

impl Bits {
    fn put(&mut self, value: u32, count: u32) {
        self.open |= u64::from(value) << self.count;
        self.count += count;
        while self.count >= 8 {
            self.bytes.push(self.open.to_le_bytes()[0]);
            self.open >>= 8;
            self.count -= 8;
        }
    }

    /// The Huffman code of an alphabet of which only the first symbol is used.
    fn put_single(&mut self) {
        self.put(1, 4);
    }

    /// The Huffman code of an alphabet of `symbols` that gives a byte eight bits.
    fn put_bytes(&mut self, symbols: u32) {
        self.put(0, 1);
        self.put(12 - 4, 4);
        // The code lengths 0 and 8 are the only ones used, in the order
        // 17, 18, 0, 1, 2, 3, 4, 5, 16, 6, 7, 8.
        for used in [0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 1] {
            self.put(used, 3);
        }
        self.put(0, 1);
        for symbol in 0..symbols {
            self.put(u32::from(symbol < 256), 1);
        }
    }
}

/// A lossless file of 1024 x 1024 black pixels whose 4 x 4 blocks name
/// `groups` groups of Huffman codes, each with room for a color cache.
fn grouped(groups: u32) -> Vec<u8> {
    let mut bits = Bits::default();
    bits.put(0x2f, 8);
    bits.put(1023, 14);
    bits.put(1023, 14);
    // No alpha, version 0, no transform.
    bits.put(0, 1 + 3 + 1);
    // A color cache of 10 bits; groups, in blocks of 4 x 4.
    bits.put(1, 1);
    bits.put(10, 4);
    bits.put(1, 1);
    bits.put(0, 3);
    // The image that names the group of each block in green and red.
    bits.put(0, 1);
    bits.put_bytes(256 + 24);
    bits.put_bytes(256);
    for _ in 0..3 {
        bits.put_single();
    }
    for block in 0..256 * 256 {
        let [low, high, ..] = (block % groups).to_le_bytes();
        bits.put(low.reverse_bits().into(), 8);
        bits.put(high.reverse_bits().into(), 8);
    }
    for _ in 0..groups * 5 {
        bits.put_single();
    }
    bits.put(0, 32);
    let mut file = b"RIFF\0\0\0\0WEBPVP8L".to_vec();
    file.extend(u32::try_from(bits.bytes.len()).unwrap().to_le_bytes());
    file.extend(bits.bytes);
    file
}

#[test]
fn an_image_cannot_ask_for_more_huffman_tables_than_encoders_write() {
    let mut rgba = vec![1; 1024 * 1024 * 4];
    // libwebp's encoder writes no more groups than this.
    decode(&grouped(2600), Layout::Rgba, &mut rgba).unwrap();
    assert!(
        rgba.as_chunks::<4>()
            .0
            .iter()
            .all(|pixel| *pixel == [0, 0, 0, 255])
    );
    for groups in [5000, 65_536] {
        assert_eq!(
            decode(&grouped(groups), Layout::Rgba, &mut rgba),
            Err(CodecError::Unsupported)
        );
    }
}

#[test]
fn every_status_of_libwebp_has_its_error() {
    for (status, expected) in [
        (VP8StatusCode::VP8_STATUS_OK, Ok(())),
        (
            VP8StatusCode::VP8_STATUS_OUT_OF_MEMORY,
            Err(CodecError::OutOfMemory),
        ),
        (
            VP8StatusCode::VP8_STATUS_SUSPENDED,
            Err(CodecError::Truncated),
        ),
        (
            VP8StatusCode::VP8_STATUS_INVALID_PARAM,
            Err(CodecError::Damaged),
        ),
    ] {
        assert_eq!(checked(status), expected);
    }
}
