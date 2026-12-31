//! WebP RIFF container parsing, chunk scanning, and frame validation.

use std::ops::Range;

use anyhow::{Context as _, Result, bail, ensure};

use super::{Frame, ImageInfo, MAX_FRAMES, frame_length};

pub(super) fn index(data: &[u8]) -> Result<(ImageInfo, Vec<Frame>)> {
    ensure!(
        data.len() >= 12 && &data[..4] == b"RIFF" && &data[8..12] == b"WEBP",
        "WebP RIFF header is invalid"
    );
    let end = 8_usize
        .checked_add(u32::from_le_bytes(data[4..8].try_into()?) as usize)
        .context("WebP RIFF length overflow")?;
    ensure!(
        end >= 12 && end <= data.len(),
        "WebP RIFF data is truncated"
    );
    let mut canvas = None;
    let mut animated = false;
    let mut animation = None;
    let mut frames = Vec::new();
    let mut static_payload = None;
    scan_chunks(data, 12..end, |tag, body| {
        match &tag {
            b"VP8X" => {
                ensure!(
                    canvas.is_none() && body.len() >= 10 && frames.is_empty(),
                    "WebP extended header is invalid"
                );
                let header = &data[body];
                let width = read24(&header[4..7]) + 1;
                let height = read24(&header[7..10]) + 1;
                frame_length(width, height)?;
                canvas = Some((width, height));
                animated = header[0] & 2 != 0;
                ensure!(
                    !animated || static_payload.is_none(),
                    "WebP animated image has a top-level raster"
                );
            }
            b"ANIM" => {
                ensure!(
                    animated && animation.is_none() && body.len() >= 6 && frames.is_empty(),
                    "WebP animation header is invalid"
                );
                animation = Some(u32::from(u16::from_le_bytes(
                    data[body.start + 4..body.start + 6].try_into()?,
                )));
            }
            b"ANMF" => {
                ensure!(
                    animated
                        && animation.is_some()
                        && frames.len() < MAX_FRAMES
                        && body.len() >= 16,
                    "WebP frame header is invalid"
                );
                let frame = parse_frame(data, body, canvas.context("WebP canvas is missing")?)?;
                frames.push(frame);
            }
            b"VP8 " | b"VP8L" | b"ALPH" => {
                ensure!(!animated, "WebP animated image has a top-level raster");
                let start = static_payload.unwrap_or(body.start - 8);
                static_payload = Some(start);
            }
            _ => {}
        }
        Ok(true)
    })?;
    let (width, height, loops) = if animated {
        ensure!(!frames.is_empty(), "WebP animation has no frames");
        let (width, height) = canvas.context("WebP canvas is missing")?;
        (
            width,
            height,
            animation.context("WebP animation is missing")?,
        )
    } else {
        let (width, height) = index_static(
            data,
            static_payload.context("WebP raster is missing")?..end,
            canvas,
            &mut frames,
        )?;
        (width, height, 1)
    };
    frame_length(width, height)?;
    let total = frames
        .iter()
        .try_fold(0_u32, |total, frame| total.checked_add(frame.duration))
        .context("WebP animation duration overflow")?;
    ensure!(
        i32::try_from(total).is_ok(),
        "WebP animation duration exceeds the i32 range"
    );
    Ok((
        ImageInfo {
            width,
            height,
            loop_count: loops,
            frame_count: u32::try_from(frames.len())?,
        },
        frames,
    ))
}

fn index_static(
    data: &[u8],
    payload: Range<usize>,
    canvas: Option<(u32, u32)>,
    frames: &mut Vec<Frame>,
) -> Result<(u32, u32)> {
    let end = payload.end;
    let (width, height) = payload_dimensions(data, payload.clone())?;
    ensure!(
        canvas.is_none_or(|size| size == (width, height)),
        "WebP canvas and raster dimensions differ"
    );
    let start = validate_payload(data, payload, width, height)?;
    frames.push(Frame {
        x: 0,
        y: 0,
        width,
        height,
        duration: 0,
        blend: false,
        dispose: false,
        payload: start..end,
    });
    Ok((width, height))
}

fn parse_frame(data: &[u8], body: Range<usize>, canvas: (u32, u32)) -> Result<Frame> {
    let header = &data[body.start..body.start + 16];
    let mut frame = Frame {
        x: read24(&header[..3]) * 2,
        y: read24(&header[3..6]) * 2,
        width: read24(&header[6..9]) + 1,
        height: read24(&header[9..12]) + 1,
        duration: read24(&header[12..15]),
        dispose: header[15] & 1 != 0,
        blend: header[15] & 2 == 0,
        payload: body.start + 16..body.end,
    };
    let (width, height) = canvas;
    ensure!(
        frame
            .x
            .checked_add(frame.width)
            .is_some_and(|right| right <= width)
            && frame
                .y
                .checked_add(frame.height)
                .is_some_and(|bottom| bottom <= height),
        "WebP frame exceeds canvas"
    );
    frame.payload.start = validate_payload(data, frame.payload.clone(), frame.width, frame.height)?;
    Ok(frame)
}

pub(super) fn scan_chunks(
    data: &[u8],
    range: Range<usize>,
    mut visit: impl FnMut([u8; 4], Range<usize>) -> Result<bool>,
) -> Result<()> {
    let mut count = 0_usize;
    let mut offset = range.start;
    while offset < range.end {
        ensure!(
            count < MAX_FRAMES && range.end - offset >= 8,
            "WebP chunk header is truncated or excessive"
        );
        let size = u32::from_le_bytes(data[offset + 4..offset + 8].try_into()?) as usize;
        let end = offset
            .checked_add(8)
            .and_then(|start| start.checked_add(size))
            .context("WebP chunk size overflow")?;
        let next = end
            .checked_add(size % 2)
            .context("WebP chunk padding overflow")?;
        ensure!(next <= range.end, "WebP chunk is truncated");
        let tag = data[offset..offset + 4].try_into()?;
        count += 1;
        if !visit(tag, offset + 8..end)? {
            break;
        }
        offset = next;
    }
    Ok(())
}

/// Checks the chunks of a `width` x `height` still image and returns where
/// the first one the codec reads starts.
pub(super) fn validate_payload(
    data: &[u8],
    range: Range<usize>,
    width: u32,
    height: u32,
) -> Result<usize> {
    frame_length(width, height)?;
    let mut start = None;
    let mut raster = false;
    let mut alpha = false;
    scan_chunks(data, range, |tag, body| {
        match &tag {
            b"VP8 " | b"VP8L" => {
                ensure!(!raster, "WebP frame contains multiple rasters");
                ensure!(
                    tag != *b"VP8L" || !alpha,
                    "WebP lossless frame has an external alpha chunk"
                );
                start = start.or(Some(body.start - 8));
                let dimensions = codec_dimensions(tag, &data[body])?;
                ensure!(
                    dimensions == (width, height),
                    "WebP frame and codec dimensions differ"
                );
                raster = true;
            }
            b"ALPH" => {
                ensure!(
                    !alpha && !raster && !body.is_empty(),
                    "WebP alpha chunk order is invalid"
                );
                start = Some(body.start - 8);
                alpha = true;
            }
            b"ANIM" | b"ANMF" | b"VP8X" => bail!("WebP frame has nested animation metadata"),
            _ => {}
        }
        Ok(true)
    })?;
    start
        .filter(|_| raster)
        .context("WebP frame raster is missing")
}

/// The tags and the stated bodies of the chunks of the WebP file `data`, as far
/// as their headers can be reached; none for data of another kind. A body may
/// end past the data.
fn chunks(data: &[u8]) -> impl Iterator<Item = (&[u8], Range<usize>)> {
    let file = data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WEBP");
    let mut next = file.then_some(12_usize);
    std::iter::from_fn(move || {
        let body = next.take()?.checked_add(8)?;
        let header = data.get(body - 8..body)?;
        let (tag, size) = header.split_at(4);
        let size = u32::from_le_bytes(size.try_into().ok()?) as usize;
        let end = body.checked_add(size)?;
        next = end.checked_add(size % 2);
        Some((tag, body..end))
    })
}

/// The still image of the WebP file `data`, from its alpha chunk, or its image
/// chunk without one, on. The codec reads it without the file header, whose
/// length it would hold against the data: files state a wrong one, or lack the
/// last padding byte. `data` itself when it is no file with a still image.
pub(super) fn image(data: &[u8]) -> &[u8] {
    chunks(data)
        .find(|(tag, _)| matches!(*tag, b"ALPH" | b"VP8 " | b"VP8L"))
        .map_or(data, |(_, body)| &data[body.start - 8..])
}

/// The Exif data of the WebP file `data`, if it has any that can be reached.
#[must_use]
pub fn exif(data: &[u8]) -> Option<&[u8]> {
    metadata(data, *b"EXIF")
}

/// The ICC profile of the WebP file `data`, if it has one that can be reached.
#[must_use]
pub fn profile(data: &[u8]) -> Option<&[u8]> {
    metadata(data, *b"ICCP")
}

/// The body of the chunk `wanted` of an extended file, the only kind with
/// metadata.
fn metadata(data: &[u8], wanted: [u8; 4]) -> Option<&[u8]> {
    let mut chunks = chunks(data);
    chunks.next().filter(|(tag, _)| *tag == b"VP8X")?;
    let (_, body) = chunks.find(|(tag, _)| **tag == wanted)?;
    data.get(body)
}

pub(super) fn payload_dimensions(data: &[u8], range: Range<usize>) -> Result<(u32, u32)> {
    let mut dimensions = None;
    scan_chunks(data, range, |tag, body| {
        if matches!(&tag, b"VP8 " | b"VP8L") {
            dimensions = Some(codec_dimensions(tag, &data[body])?);
            return Ok(false);
        }
        Ok(true)
    })?;
    dimensions.context("WebP raster is missing")
}

pub(super) fn codec_dimensions(tag: [u8; 4], body: &[u8]) -> Result<(u32, u32)> {
    if tag == *b"VP8L" {
        ensure!(
            body.len() >= 5 && body[0] == 0x2f,
            "WebP lossless header is invalid"
        );
        let bits = u32::from_le_bytes(body[1..5].try_into()?);
        ensure!(bits >> 29 == 0, "WebP lossless version is unsupported");
        Ok(((bits & 0x3fff) + 1, ((bits >> 14) & 0x3fff) + 1))
    } else {
        ensure!(
            body.len() >= 10 && body[0] & 1 == 0 && body[3..6] == [0x9d, 0x01, 0x2a],
            "WebP lossy header is invalid"
        );
        Ok((
            u32::from(u16::from_le_bytes(body[6..8].try_into()?) & 0x3fff),
            u32::from(u16::from_le_bytes(body[8..10].try_into()?) & 0x3fff),
        ))
    }
}

fn read24(bytes: &[u8]) -> u32 {
    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], 0])
}
