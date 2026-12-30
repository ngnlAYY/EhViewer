use super::*;
use anyhow::bail;
use sha2::{Digest as _, Sha256};

fn open(data: Vec<u8>) -> Result<AnimationDecoder> {
    AnimationDecoder::prepare(data)?.into_decoder()
}

#[test]
fn a_decoder_is_shown_without_its_bytes() {
    let decoder =
        open(include_bytes!("../../../../test_data/reader/animated.webp").to_vec()).unwrap();
    let shown = format!("{decoder:?}");
    assert!(shown.starts_with("AnimationDecoder { info: ImageInfo {"));
    assert!(!shown.contains("data"));
}

#[test]
fn pinned_c_animation_golden_pixels_timing_blend_dispose_and_reset() {
    for (encoded, expected) in [
        (
            include_bytes!("../../../../test_data/reader/animated.webp").as_slice(),
            include_bytes!("test_data/lossless-blend.rgba").as_slice(),
        ),
        (
            include_bytes!("test_data/lossy-alpha.webp").as_slice(),
            include_bytes!("test_data/lossy-alpha.rgba").as_slice(),
        ),
    ] {
        let mut decoder = open(encoded.to_vec()).unwrap();
        assert_eq!(
            decoder.info,
            ImageInfo {
                width: 6,
                height: 4,
                loop_count: 3,
                frame_count: 6
            }
        );
        for (index, t) in [13, 50, 50, 79, 86, 105].into_iter().enumerate() {
            decoder
                .next_frame(|frame, _, time| {
                    assert_eq!(time, t);
                    let reference = &expected[index * 96..(index + 1) * 96];
                    assert_eq!(frame, reference, "frame {index}");
                    Ok(())
                })
                .unwrap();
        }
        decoder.rewind();
        decoder
            .next_frame(|frame, _, t| {
                assert_eq!(t, 13);
                assert_eq!(frame, &expected[..96]);
                Ok(())
            })
            .unwrap();
    }
}
#[test]
fn existing_animation_matches_pinned_c_frame_hashes() {
    let mut decoder = open(hex(include_str!("../../../../test_data/animated.webp.hex"))).unwrap();
    for hash in include_str!("test_data/animated.sha256").lines() {
        decoder
            .next_frame(|frame, _, _| {
                assert_eq!(Sha256::digest(frame).as_slice(), hex(hash).as_slice());
                Ok(())
            })
            .unwrap();
    }
}

fn chunk(tag: [u8; 4], body: &[u8]) -> Vec<u8> {
    let mut result = tag.to_vec();
    result.extend(u32::try_from(body.len()).unwrap().to_le_bytes());
    result.extend(body);
    result.resize(result.len() + body.len() % 2, 0);
    result
}
fn riff(chunks: &[u8]) -> Vec<u8> {
    let mut out = b"RIFF".to_vec();
    out.extend(u32::try_from(chunks.len() + 4).unwrap().to_le_bytes());
    out.extend(b"WEBP");
    out.extend(chunks);
    out
}

#[test]
fn a_frame_of_an_animation_opens_as_a_still_image_of_no_duration() {
    for bytes in [
        include_bytes!("../../../../test_data/reader/animated.webp").as_slice(),
        include_bytes!("test_data/lossy-alpha.webp").as_slice(),
    ] {
        let animation = open(bytes.to_vec()).unwrap();
        let frame = &animation.frames[0];
        let mut decoder = open(riff(&animation.data[frame.payload.clone()])).unwrap();
        assert_eq!(decoder.info.frame_count, 1);
        assert_eq!(decoder.info.loop_count, 1);
        assert_eq!(decoder.next_frame(|_, _, time| Ok(time)).unwrap(), 0);
    }
    let unknown = chunk(*b"JUNK", b"ignored");
    assert!(payload_dimensions(&unknown, 0..unknown.len()).is_err());
    assert!(open(riff(&unknown)).is_err());
}

#[test]
fn a_frame_is_read_past_chunks_the_codec_does_not_know() {
    let bytes = include_bytes!("test_data/lossy-alpha.webp");
    let expected = include_bytes!("test_data/lossy-alpha.rgba");
    let mark = bytes.windows(4).position(|tag| tag == b"ANMF").unwrap();
    let body = mark + 8;
    let length = u32::from_le_bytes(bytes[mark + 4..body].try_into().unwrap());
    let extra = chunk(*b"JUNK", b"ignored");
    let longer = length + u32::try_from(extra.len()).unwrap();
    let mut data = bytes[..mark + 4].to_vec();
    data.extend(longer.to_le_bytes());
    data.extend(&bytes[body..body + 16]);
    data.extend(&extra);
    data.extend(&bytes[body + 16..]);
    let riff_length = u32::try_from(data.len() - 8).unwrap().to_le_bytes();
    data[4..8].copy_from_slice(&riff_length);
    let mut decoder = open(data).unwrap();
    decoder
        .next_frame(|frame, _, _| {
            assert_eq!(frame, &expected[..96]);
            Ok(())
        })
        .unwrap();
}

#[test]
fn exif_data_is_found_behind_the_image_and_not_past_damage() {
    let extended = chunk(*b"VP8X", &[0; 10]);
    let image = chunk(*b"VP8L", b"image");
    let exif_chunk = chunk(*b"EXIF", b"MM\0*");
    let file = riff(&[extended.clone(), image.clone(), exif_chunk.clone()].concat());
    assert_eq!(exif(&file), Some(b"MM\0*".as_slice()));
    assert_eq!(exif(&riff(&[extended, image.clone()].concat())), None);
    assert_eq!(exif(&file[..file.len() - 1]), None);
    assert_eq!(exif(b"RIFF"), None);
    // Only an extended file has metadata.
    assert_eq!(exif(&riff(&[image, exif_chunk].concat())), None);
}

#[test]
fn frame_metadata_chunk_order_and_resource_errors_are_explicit() {
    for data in [
        riff(&chunk(*b"VP8X", &[0; 9])),
        riff(&chunk(*b"ANIM", &[0; 6])),
        riff(&chunk(*b"ANMF", &[0; 16])),
        riff(b"1234"),
        riff(&[b'J', b'U', b'N', b'K', 255, 255, 255, 255]),
    ] {
        assert!(open(data).is_err());
    }
    assert!(open(vec![0; MAX_INPUT_BYTES + 1]).is_err());
    let decoder =
        open(include_bytes!("../../../../test_data/reader/animated.webp").to_vec()).unwrap();
    let frame = &decoder.frames[0];
    let payload = &decoder.data[frame.payload.clone()];
    assert!(validate_payload(payload, 0..payload.len(), 1, 1).is_err());
    let mut duplicated = payload.to_vec();
    duplicated.extend(payload);
    assert!(validate_payload(&duplicated, 0..duplicated.len(), frame.width, frame.height).is_err());
    for tag in [b"ANIM", b"ANMF", b"VP8X"] {
        let data = chunk(*tag, b"test");
        assert!(validate_payload(&data, 0..data.len(), 1, 1).is_err());
    }
    let data = chunk(*b"ALPH", b"");
    assert!(validate_payload(&data, 0..data.len(), 1, 1).is_err());
    let data = chunk(*b"JUNK", b"x");
    assert!(validate_payload(&data, 0..data.len(), 1, 1).is_err());
    assert!(codec_dimensions(*b"VP8L", b"12345").is_err());
    assert!(codec_dimensions(*b"VP8 ", b"1234567890").is_err());
    let mut payload = vec![0x2f, 0, 0, 0, 0xe0];
    assert!(codec_dimensions(*b"VP8L", &payload).is_err());
    payload[4] = 0;
    assert_eq!(codec_dimensions(*b"VP8L", &payload).unwrap(), (1, 1));
}

#[test]
fn a_damaged_frame_and_a_callback_failure_preserve_the_decoder_state() {
    let bytes = include_bytes!("../../../../test_data/reader/animated.webp");
    let mut decoder = open(bytes.to_vec()).unwrap();
    let payload = decoder.frames[0].payload.clone();
    let intact = decoder.data[payload.clone()].to_vec();
    // Past the chunk header and the sides, which were checked before.
    decoder.data[payload.start + 13..payload.end].fill(0xff);
    let error = decoder.next_frame(|_, _, _| Ok(())).unwrap_err();
    assert!(error.is::<CodecError>(), "{error:#}");
    assert_eq!(decoder.next, 0);
    decoder.data[payload].copy_from_slice(&intact);
    assert!(
        decoder
            .next_frame::<()>(|_, _, _| bail!("callback failure"))
            .is_err()
    );
    assert_eq!(decoder.next_frame(|_, _, time| Ok(time)).unwrap(), 50);
}

#[test]
fn truncations_and_deterministic_bit_flips_never_panic() {
    let bytes = include_bytes!("test_data/lossy-alpha.webp");
    for n in [0, 4, 11, 12, 20, 40, bytes.len() - 1] {
        assert!(open(bytes[..n].to_vec()).is_err());
    }
    for index in (12..bytes.len()).step_by(31) {
        let mut data = bytes.to_vec();
        data[index] ^= 0x80;
        if let Ok(mut decoder) = open(data) {
            let _ = decoder.next_frame(|_, _, _| Ok(()));
        }
    }
}

fn hex(value: &str) -> Vec<u8> {
    value
        .split_whitespace()
        .flat_map(|s| {
            s.as_bytes()
                .as_chunks::<2>()
                .0
                .iter()
                .map(|p| u8::from_str_radix(std::str::from_utf8(p).unwrap(), 16).unwrap())
        })
        .collect()
}
#[test]
fn existing_animation_has_exact_timing_reset_and_owned_input() {
    let mut input = hex(include_str!("../../../../test_data/animated.webp.hex"));
    let mut decoder = open(input.clone()).unwrap();
    input.fill(0);
    let info = decoder.info;
    assert_eq!(
        (info.width, info.height, info.frame_count, info.loop_count),
        (400, 400, 10, 0)
    );
    for t in (40..=400).step_by(40) {
        decoder
            .next_frame(|frame, meta, time| {
                assert_eq!(frame.len(), 400 * 400 * 4);
                assert_eq!(meta, info);
                assert_eq!(time, t);
                Ok(())
            })
            .unwrap();
    }
    assert_eq!(decoder.next_frame(|_, _, t| Ok(t)).unwrap(), 40);
    decoder.rewind();
    assert_eq!(decoder.next_frame(|_, _, t| Ok(t)).unwrap(), 40);
}
#[test]
fn malformed_and_size_limits_fail_before_allocation() {
    for input in [b"".as_slice(), b"not a webp", b"RIFF\xFF\xFF\xFF\xFFWEBP"] {
        assert!(open(input.to_vec()).is_err());
    }
    for (w, h) in [
        (0, 1),
        (1, 0),
        (u32::MAX, u32::MAX),
        (u32::try_from(MAX_CANVAS_BYTES).unwrap(), 1),
    ] {
        assert!(frame_length(w, h).is_err());
    }
}

#[test]
fn an_animation_with_a_raster_before_its_extended_header_is_refused() {
    let file = include_bytes!("../../../../test_data/reader/animated.webp");
    let mut chunks = chunk(*b"VP8L", b"image");
    chunks.extend(&file[12..]);
    assert!(open(riff(&chunks)).is_err());
}
