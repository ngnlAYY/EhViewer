//! `kotlin.io.encoding.Base64.Default` from Kotlin 2.4.0, the codec of Ktor's
//! `BASE64_ENCODING` cookies: standard alphabet, padding required.

use super::{CookieError, CookieErrorKind};

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const PAD: u8 = b'=';
const BITS_PER_BYTE: i32 = 8;
const BITS_PER_SYMBOL: i32 = 6;

/// `Base64.encode(bytes)`.
pub(super) fn encode(bytes: &[u8]) -> String {
    let mut output = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for group in bytes.chunks(3) {
        let bits = group
            .iter()
            .enumerate()
            .fold(0_u32, |bits, (index, &byte)| {
                bits | (u32::from(byte) << (16 - 8 * index))
            });
        for index in 0..4 {
            if index <= group.len() {
                let symbol = (bits >> (18 - 6 * index)) & 0x3f;
                output.push(char::from(ALPHABET[symbol as usize]));
            } else {
                output.push(char::from(PAD));
            }
        }
    }
    output
}

/// The decode map entry: the symbol's bits, -2 for the pad, -1 otherwise.
fn symbol_bits(symbol: u8) -> i32 {
    if symbol == PAD {
        return -2;
    }
    ALPHABET
        .iter()
        .position(|&letter| letter == symbol)
        .map_or(-1, |bits| i32::try_from(bits).unwrap_or(-1))
}

fn illegal(message: String) -> CookieError {
    CookieError::new(CookieErrorKind::IllegalArgument, message)
}

/// `Base64.decode(text)`. On the JVM a `String` reaches the decoder through
/// ISO-8859-1, so every code point above U+00FF becomes one `?`.
pub(super) fn decode(text: &str) -> Result<Vec<u8>, CookieError> {
    let source: Vec<u8> = text
        .chars()
        .map(|c| u8::try_from(u32::from(c)).unwrap_or(b'?'))
        .collect();
    if source.len() == 1 {
        return Err(illegal(
            "Input should have at least 2 symbols for Base64 decoding, startIndex: 0, endIndex: 1"
                .to_owned(),
        ));
    }
    // `decodeSize` sizes the array exactly; decoding without an error always
    // fills it, so the stdlib's closing size check cannot fail.
    let mut destination = Vec::new();
    let mut payload: i32 = 0;
    let mut byte_start = -BITS_PER_BYTE;
    let mut index = 0;
    let end = source.len();
    let mut has_padding = false;
    while index < end {
        if byte_start == -BITS_PER_BYTE && index + 3 < end {
            let bits = (symbol_bits(source[index]) << 18)
                | (symbol_bits(source[index + 1]) << 12)
                | (symbol_bits(source[index + 2]) << 6)
                | symbol_bits(source[index + 3]);
            if let Ok(bits) = u32::try_from(bits) {
                destination.extend_from_slice(&bits.to_be_bytes()[1..]);
                index += 4;
                continue;
            }
        }
        let symbol = source[index];
        let bits = symbol_bits(symbol);
        if bits == -2 {
            has_padding = true;
            index = padding(&source, index, byte_start)?;
            break;
        }
        if bits < 0 {
            return Err(illegal(format!(
                "Invalid symbol '{}'({symbol:o}) at index {index}",
                char::from(symbol)
            )));
        }
        index += 1;
        payload = (payload << BITS_PER_SYMBOL) | bits;
        byte_start += BITS_PER_SYMBOL;
        if byte_start >= 0 {
            destination.push(((payload >> byte_start) & 0xff).to_le_bytes()[0]);
            payload &= (1 << byte_start) - 1;
            byte_start -= BITS_PER_BYTE;
        }
    }
    if byte_start == -BITS_PER_BYTE + BITS_PER_SYMBOL {
        return Err(illegal(
            "The last unit of input does not have enough bits".to_owned(),
        ));
    }
    if byte_start != -BITS_PER_BYTE && !has_padding {
        return Err(illegal(
            "The padding option is set to PRESENT, but the input is not properly padded".to_owned(),
        ));
    }
    if payload != 0 {
        return Err(illegal("The pad bits must be zeros".to_owned()));
    }
    if let Some(&symbol) = source.get(index) {
        return Err(illegal(format!(
            "Symbol '{}'({symbol:o}) at index {} is prohibited after the pad character",
            char::from(symbol),
            index - 1
        )));
    }
    Ok(destination)
}

/// `handlePaddingSymbol`: the index after the padding, or the refusal.
fn padding(source: &[u8], pad_index: usize, byte_start: i32) -> Result<usize, CookieError> {
    match byte_start {
        -8 => Err(illegal(format!(
            "Redundant pad character at index {pad_index}"
        ))),
        -4 => {
            let second = pad_index + 1;
            if source.get(second) == Some(&PAD) {
                Ok(second + 1)
            } else {
                Err(illegal(format!(
                    "Missing one pad character at index {second}"
                )))
            }
        }
        // -2 (one dangling symbol) and -6 (three symbols): one pad ends the input.
        _ => Ok(pad_index + 1),
    }
}

#[cfg(test)]
mod tests;
