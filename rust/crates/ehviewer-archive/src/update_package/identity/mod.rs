//! The application id an APK declares, read from its binary manifest.
//!
//! The manifest is the compiled `AndroidManifest.xml` member: a chunk file
//! with a string pool and the element tree. Only the root element's
//! `package` attribute is read; every length and index is checked.

use std::io::{Read, Seek};

use super::UpdatePackageError;
use crate::production_zip::{self, ZipScan};

/// The member that holds the compiled manifest.
const MANIFEST: &str = "AndroidManifest.xml";
/// The largest manifest read, in bytes.
const MAX_MANIFEST_BYTES: u64 = 8 * 1024 * 1024;

const FILE_CHUNK: u16 = 0x0003;
const STRING_POOL_CHUNK: u16 = 0x0001;
const START_ELEMENT_CHUNK: u16 = 0x0102;
const UTF8_POOL: u32 = 0x100;
const STRING_TYPE: u8 = 0x03;
const NONE: u32 = u32::MAX;

/// The application id of the APK `source`.
///
/// # Errors
/// The errors of reading the ZIP, and [`UpdatePackageError::Manifest`] when
/// the manifest is missing, too large, malformed or has no `package`
/// attribute on its first element.
pub fn package_name<R: Read + Seek>(source: &mut R) -> Result<String, UpdatePackageError> {
    let ZipScan::Complete(members) = production_zip::scan(source, None, false)? else {
        return Err(UpdatePackageError::InvalidEntry);
    };
    let member = members
        .iter()
        .find(|member| member.name == MANIFEST)
        .ok_or(UpdatePackageError::Manifest)?;
    if !member.regular || member.encrypted || member.size > MAX_MANIFEST_BYTES {
        return Err(UpdatePackageError::Manifest);
    }
    let mut manifest = Vec::new();
    production_zip::extract(source, None, member, &mut manifest)?;
    parse(&manifest).ok_or(UpdatePackageError::Manifest)
}

/// A little-endian cursor over a chunk.
struct Cursor<'a> {
    bytes: &'a [u8],
}

impl<'a> Cursor<'a> {
    fn at(&self, offset: usize) -> Option<Self> {
        Some(Self {
            bytes: self.bytes.get(offset..)?,
        })
    }

    fn u8(&self, offset: usize) -> Option<u8> {
        self.bytes.get(offset).copied()
    }

    fn u16(&self, offset: usize) -> Option<u16> {
        Some(u16::from_le_bytes(
            self.bytes
                .get(offset..offset.checked_add(2)?)?
                .try_into()
                .ok()?,
        ))
    }

    fn u32(&self, offset: usize) -> Option<u32> {
        Some(u32::from_le_bytes(
            self.bytes
                .get(offset..offset.checked_add(4)?)?
                .try_into()
                .ok()?,
        ))
    }

    fn slice(&self, offset: usize, length: usize) -> Option<&'a [u8]> {
        self.bytes.get(offset..offset.checked_add(length)?)
    }
}

fn index(value: u32) -> Option<usize> {
    usize::try_from(value).ok()
}

fn parse(manifest: &[u8]) -> Option<String> {
    let file = Cursor { bytes: manifest };
    if file.u16(0)? != FILE_CHUNK {
        return None;
    }
    let mut pool = None;
    let mut offset = usize::from(file.u16(2)?);
    while offset < manifest.len() {
        let chunk = file.at(offset)?;
        let size = index(chunk.u32(4)?)?;
        if size < 8 {
            return None;
        }
        let body = Cursor {
            bytes: chunk.slice(0, size)?,
        };
        match body.u16(0)? {
            STRING_POOL_CHUNK => pool = Some(body),
            START_ELEMENT_CHUNK => return package_of(&body, &pool?),
            _ => {}
        }
        offset = offset.checked_add(size)?;
    }
    None
}

/// The `package` attribute of the start element `element` when it is the root
/// `manifest` element.
fn package_of(element: &Cursor<'_>, pool: &Cursor<'_>) -> Option<String> {
    let header = usize::from(element.u16(2)?);
    let name = string(pool, element.u32(header.checked_add(4)?)?)?;
    if name != "manifest" {
        return None;
    }
    let start = header.checked_add(usize::from(element.u16(header.checked_add(8)?)?))?;
    let width = usize::from(element.u16(header.checked_add(10)?)?);
    let count = usize::from(element.u16(header.checked_add(12)?)?);
    if width < 20 {
        return None;
    }
    for attribute in 0..count {
        let at = start.checked_add(attribute.checked_mul(width)?)?;
        if element.u32(at)? != NONE || string(pool, element.u32(at.checked_add(4)?)?)? != "package"
        {
            continue;
        }
        let raw = element.u32(at.checked_add(8)?)?;
        let value = if raw == NONE {
            (element.u8(at.checked_add(15)?)? == STRING_TYPE)
                .then(|| element.u32(at.checked_add(16)?))
                .flatten()?
        } else {
            raw
        };
        return string(pool, value);
    }
    None
}

/// The string `number` of the pool chunk `pool`.
fn string(pool: &Cursor<'_>, number: u32) -> Option<String> {
    let count = pool.u32(8)?;
    if number >= count {
        return None;
    }
    let utf8 = pool.u32(16)? & UTF8_POOL != 0;
    let table = usize::from(pool.u16(2)?).checked_add(index(number)?.checked_mul(4)?)?;
    let at = index(pool.u32(20)?)?.checked_add(index(pool.u32(table)?)?)?;
    let text = pool.at(at)?;
    if utf8 {
        let (_, characters) = length8(&text, 0)?;
        let (length, bytes) = length8(&text, characters)?;
        let start = characters.checked_add(bytes)?;
        String::from_utf8(text.slice(start, length)?.to_vec()).ok()
    } else {
        let first = usize::from(text.u16(0)?);
        let (units, start) = if first & 0x8000 == 0 {
            (first, 2)
        } else {
            (((first & 0x7fff) << 16) | usize::from(text.u16(2)?), 4)
        };
        let raw = text.slice(start, units.checked_mul(2)?)?;
        let units: Vec<u16> = raw
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        String::from_utf16(&units).ok()
    }
}

/// A UTF-8 pool length at `offset`: its value and the bytes it takes (one, or
/// two when the first has its high bit set).
fn length8(text: &Cursor<'_>, offset: usize) -> Option<(usize, usize)> {
    let first = usize::from(text.u8(offset)?);
    if first & 0x80 == 0 {
        Some((first, 1))
    } else {
        Some((
            ((first & 0x7f) << 8) | usize::from(text.u8(offset.checked_add(1)?)?),
            2,
        ))
    }
}

#[cfg(test)]
mod tests;
