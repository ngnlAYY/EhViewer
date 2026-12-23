// The resource compiler's rules for the text of a <string> or plural <item>:
// whitespace, quotes and escapes. The
// build script includes this file to compile every resource.

use std::fmt;

/// Why a resource does not compile.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CompileError {
    /// An apostrophe outside double quotes without a backslash.
    UnescapedApostrophe,
    /// A `\u` escape without four hexadecimal digits, or naming no character.
    InvalidUnicodeEscape,
}

impl fmt::Display for CompileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::UnescapedApostrophe => "unescaped apostrophe",
            Self::InvalidUnicodeEscape => "invalid unicode escape sequence",
        })
    }
}

impl std::error::Error for CompileError {}

/// The C library's `isspace` in the C locale: the characters outside quotes
/// that collapse and trim.
fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r')
}

#[derive(Default)]
struct Builder {
    out: String,
    quoted: bool,
    after_space: bool,
}

impl Builder {
    fn text(&mut self, text: &str) -> Result<(), CompileError> {
        let mut chars = text.chars();
        while let Some(c) = chars.next() {
            if !self.quoted && is_space(c) {
                if !self.after_space {
                    self.out.push(' ');
                    self.after_space = true;
                }
                continue;
            }
            self.after_space = false;
            match c {
                '\\' => {
                    if let Some(escaped) = chars.next() {
                        let decoded = match escaped {
                            't' => '\t',
                            'n' => '\n',
                            'u' => unicode_escape(&mut chars)?,
                            other => other,
                        };
                        self.out.push(decoded);
                    }
                }
                '"' => self.quoted = !self.quoted,
                '\'' if !self.quoted => return Err(CompileError::UnescapedApostrophe),
                other => self.out.push(other),
            }
        }
        Ok(())
    }
}

/// Reads the four hexadecimal digits after `\u`; fewer at the end of the text
/// still make a character.
fn unicode_escape(chars: &mut std::str::Chars<'_>) -> Result<char, CompileError> {
    let mut code = 0u32;
    for _ in 0..4 {
        let mut ahead = chars.clone();
        let Some(next) = ahead.next() else { break };
        let digit = next
            .to_digit(16)
            .ok_or(CompileError::InvalidUnicodeEscape)?;
        code = (code << 4) | digit;
        *chars = ahead;
    }
    char::from_u32(code).ok_or(CompileError::InvalidUnicodeEscape)
}

/// Compiles the text of a resource element.
///
/// The text loses its leading and trailing whitespace. Outside double quotes,
/// runs of whitespace become one space; `\n`, `\t`, `\u` followed by four
/// digits and `\\`, `\'`, `\"`, `\@`, `\?` and `\#` stand for their characters
/// (another escaped character stands for itself); double quotes toggle quoting
/// and disappear.
///
/// # Errors
///
/// Returns the rule the text breaks.
pub fn compile(text: &str) -> Result<String, CompileError> {
    let mut builder = Builder::default();
    builder.text(text.trim_matches(is_space))?;
    Ok(builder.out)
}

#[cfg(test)]
mod tests;
