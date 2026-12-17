//! PAX and GNU extended header parsing for TAR archives.

use std::collections::BTreeMap;

use super::{MAX_ENTRIES, TarError, account};

#[derive(Default)]
pub(super) struct Extensions {
    pub(super) global: BTreeMap<String, Vec<u8>>,
    pub(super) local: Vec<(String, Vec<u8>)>,
    pub(super) long_name: Option<Vec<u8>>,
    pub(super) pending: bool,
}

impl Extensions {
    pub(super) fn value(&self, key: &str) -> Option<&[u8]> {
        self.local
            .iter()
            .rev()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.as_slice())
            .or_else(|| self.global.get(key).map(Vec::as_slice))
            .filter(|value| !value.is_empty())
    }

    pub(super) fn number(&self, key: &str) -> Result<Option<u64>, TarError> {
        self.value(key).map(decimal).transpose()
    }

    pub(super) fn apply(
        &mut self,
        tag: u8,
        data: Vec<u8>,
        metadata: &mut u64,
    ) -> Result<(), TarError> {
        match tag {
            b'L' => {
                self.long_name = Some(data);
                self.pending = true;
            }
            b'K' => self.pending = true,
            b'x' | b'X' => {
                self.local.extend(pax_records(&data, metadata)?);
                self.pending = true;
            }
            b'g' => {
                for (key, value) in pax_records(&data, metadata)? {
                    if value.is_empty() {
                        self.global.remove(&key);
                    } else {
                        self.global.insert(key, value);
                    }
                }
            }
            _ => unreachable!(),
        }
        Ok(())
    }

    pub(super) fn stored_size(&self) -> Result<Option<u64>, TarError> {
        if self.number("GNU.sparse.major")? == Some(1)
            && let Some(size) = self.number("GNU.sparse.size")?
        {
            return Ok(Some(size));
        }
        self.number("size")
    }

    pub(super) fn reset_local(&mut self) {
        self.local.clear();
        self.long_name = None;
        self.pending = false;
    }
}

pub(super) fn pax_records(
    data: &[u8],
    metadata: &mut u64,
) -> Result<Vec<(String, Vec<u8>)>, TarError> {
    let records = parse_pax(data)?;
    account(metadata, (records.len() as u64) * 96)?;
    Ok(records)
}

pub(super) fn parse_pax(data: &[u8]) -> Result<Vec<(String, Vec<u8>)>, TarError> {
    let mut entries = Vec::new();
    let mut cursor = 0;
    while cursor < data.len() {
        let tail = &data[cursor..];
        let split = tail
            .iter()
            .position(|byte| *byte == b' ')
            .ok_or(TarError::Invalid)?;
        let size = usize::try_from(decimal(&tail[..split])?).map_err(|_| TarError::Limit)?;
        if size <= split + 2 || size > tail.len() || tail[size - 1] != b'\n' {
            return Err(TarError::Invalid);
        }
        let pair = &tail[split + 1..size - 1];
        let equal = pair
            .iter()
            .position(|byte| *byte == b'=')
            .ok_or(TarError::Invalid)?;
        if equal == 0 || equal > 1024 {
            return Err(TarError::Invalid);
        }
        let key = std::str::from_utf8(&pair[..equal])
            .map_err(|_| TarError::Invalid)?
            .to_owned();
        if entries.len() == MAX_ENTRIES {
            return Err(TarError::Limit);
        }
        entries.push((key, pair[equal + 1..].to_vec()));
        cursor += size;
    }
    Ok(entries)
}

pub(super) fn decimal(bytes: &[u8]) -> Result<u64, TarError> {
    if bytes.is_empty() || !bytes.iter().all(u8::is_ascii_digit) {
        return Err(TarError::Invalid);
    }
    std::str::from_utf8(bytes)
        .map_err(|_| TarError::Invalid)?
        .parse()
        .map_err(|_| TarError::Invalid)
}
