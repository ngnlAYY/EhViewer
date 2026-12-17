// The resource compiler's rules for the text of a <string> or plural <item>:
// whitespace, quotes, escapes and the spans that inline markup becomes. The
// build script includes this file to compile every resource.

use std::fmt;

/// One node of the content of a resource element.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Node {
    /// Character data, with entities already resolved.
    Text(String),
    /// An element without namespace (`<b>`): a span named `name`, followed by
    /// `;attribute=value` for each attribute.
    Span {
        /// The span's name.
        name: String,
        /// The content.
        children: Vec<Node>,
    },
    /// An `xliff:g` element: its content is text without a span.
    Group(Vec<Node>),
}

/// A span over the compiled text, in UTF-16 units as Android counts them.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CompiledSpan {
    /// The span's name.
    pub name: String,
    /// The first unit.
    pub first: u32,
    /// The last unit; one before `first` for an empty span.
    pub last: u32,
}

/// A compiled string.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Compiled {
    /// The plain text.
    pub text: String,
    /// The spans, in the order their start tags appear.
    pub spans: Vec<CompiledSpan>,
}

/// Why a resource does not compile.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CompileError {
    /// An apostrophe outside double quotes without a backslash.
    UnescapedApostrophe,
    /// A `\u` escape without four hexadecimal digits, or naming no character.
    InvalidUnicodeEscape,
    /// An `xliff:g` inside another one.
    NestedGroup,
}

impl fmt::Display for CompileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::UnescapedApostrophe => "unescaped apostrophe",
            Self::InvalidUnicodeEscape => "invalid unicode escape sequence",
            Self::NestedGroup => "nested xliff:g",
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
    out: Compiled,
    units: u32,
    quoted: bool,
    after_space: bool,
}

impl Builder {
    fn reset(&mut self) {
        self.quoted = false;
        self.after_space = false;
    }

    fn push(&mut self, c: char) {
        self.out.text.push(c);
        self.units += u32::try_from(c.len_utf16()).unwrap_or(0);
    }

    fn text(&mut self, text: &str) -> Result<(), CompileError> {
        let mut chars = text.chars();
        while let Some(c) = chars.next() {
            if !self.quoted && is_space(c) {
                if !self.after_space {
                    self.push(' ');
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
                        self.push(decoded);
                    }
                }
                '"' => self.quoted = !self.quoted,
                '\'' if !self.quoted => return Err(CompileError::UnescapedApostrophe),
                other => self.push(other),
            }
        }
        Ok(())
    }

    fn nodes(&mut self, nodes: &[Node], texts: &[String]) -> Result<(), CompileError> {
        let mut next = 0;
        self.walk(nodes, texts, &mut next)
    }

    fn walk(
        &mut self,
        nodes: &[Node],
        texts: &[String],
        next: &mut usize,
    ) -> Result<(), CompileError> {
        for node in nodes {
            match node {
                Node::Text(_) => {
                    self.text(&texts[*next])?;
                    *next += 1;
                }
                Node::Span { name, children } => {
                    self.reset();
                    let slot = self.out.spans.len();
                    self.out.spans.push(CompiledSpan {
                        name: name.clone(),
                        first: self.units,
                        last: self.units,
                    });
                    self.walk(children, texts, next)?;
                    self.reset();
                    self.out.spans[slot].last = self.units.wrapping_sub(1);
                }
                Node::Group(children) => self.walk(children, texts, next)?,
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

fn collect<'n>(
    nodes: &'n [Node],
    texts: &mut Vec<&'n str>,
    spans: &mut bool,
    depth: usize,
) -> Result<(), CompileError> {
    for node in nodes {
        match node {
            Node::Text(text) => texts.push(text),
            Node::Span { children, .. } => {
                *spans = true;
                collect(children, texts, spans, depth)?;
            }
            Node::Group(children) => {
                if depth > 0 {
                    return Err(CompileError::NestedGroup);
                }
                collect(children, texts, spans, depth + 1)?;
            }
        }
    }
    Ok(())
}

/// Compiles the content of a resource element.
///
/// Adjacent text merges. Without any span, the first text loses its leading
/// and the last its trailing whitespace. Outside double quotes, runs of
/// whitespace become one space; `\n`, `\t`, `\u` followed by four digits and
/// `\\`, `\'`, `\"`, `\@`, `\?` and `\#` stand for their characters (another
/// escaped character stands for itself); double quotes toggle quoting and
/// disappear. A span or group boundary ends quoting and whitespace state.
///
/// # Errors
///
/// Returns the rule the content breaks.
pub fn compile(nodes: &[Node]) -> Result<Compiled, CompileError> {
    let mut merged: Vec<Node> = Vec::new();
    merge(nodes, &mut merged);
    let mut texts: Vec<&str> = Vec::new();
    let mut spans = false;
    collect(&merged, &mut texts, &mut spans, 0)?;
    let mut owned: Vec<String> = texts.iter().map(|text| (*text).to_owned()).collect();
    if !spans {
        if let Some(first) = owned.first_mut() {
            first.drain(..first.len() - first.trim_start_matches(is_space).len());
        }
        if let Some(last) = owned.last_mut() {
            last.truncate(last.trim_end_matches(is_space).len());
        }
    }
    let mut builder = Builder::default();
    builder.nodes(&merged, &owned)?;
    Ok(builder.out)
}

fn merge(nodes: &[Node], into: &mut Vec<Node>) {
    for node in nodes {
        match (node, into.last_mut()) {
            (Node::Text(text), Some(Node::Text(previous))) => previous.push_str(text),
            (Node::Text(text), _) => into.push(Node::Text(text.clone())),
            (Node::Span { name, children }, _) => {
                let mut inner = Vec::new();
                merge(children, &mut inner);
                into.push(Node::Span {
                    name: name.clone(),
                    children: inner,
                });
            }
            (Node::Group(children), _) => {
                let mut inner = Vec::new();
                merge(children, &mut inner);
                into.push(Node::Group(inner));
            }
        }
    }
}

#[cfg(test)]
mod tests;
