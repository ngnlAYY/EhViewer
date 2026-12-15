//! Generates the typed keys and the compiled tables from `resources/`.
//!
//! Every directory of `resources/` holds a `strings.xml` and optionally a
//! `plurals.xml`; `base` defines the keys. The text of each resource passes
//! through the resource compiler's rules (`src/compile`) and each template
//! through the format checks (`src/template`); a resource that breaks a rule
//! fails the build.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;
use std::{env, fs};

use quick_xml::escape::resolve_xml_entity;
use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};

use compile::Node;
use template::{ArgKind, Placeholder};

#[allow(
    dead_code,
    reason = "the library uses the same file for more than the build needs"
)]
mod compile {
    include!("src/compile/mod.rs");
}

#[allow(
    dead_code,
    reason = "the library uses the same file for more than the build needs"
)]
mod template {
    include!("src/template/mod.rs");
}

const QUANTITIES: [(&str, &str); 6] = [
    ("zero", "Zero"),
    ("one", "One"),
    ("two", "Two"),
    ("few", "Few"),
    ("many", "Many"),
    ("other", "Other"),
];

struct Resource {
    name: String,
    translatable: bool,
    nodes: Vec<Node>,
}

struct Plural {
    name: String,
    items: Vec<(String, Vec<Node>)>,
}

#[derive(Default)]
struct Parsed {
    strings: Vec<Resource>,
    plurals: Vec<Plural>,
}

struct Open {
    name: String,
    attributes: Vec<(String, String)>,
    children: Vec<Node>,
    items: Vec<(String, Vec<Node>)>,
}

fn attribute<'a>(open: &'a Open, name: &str) -> Option<&'a str> {
    open.attributes
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.as_str())
}

fn open(start: &BytesStart<'_>, path: &str) -> Open {
    let name = String::from_utf8_lossy(start.name().as_ref()).into_owned();
    let attributes = start
        .attributes()
        .map(|attribute| {
            let attribute = attribute.unwrap_or_else(|error| panic!("{path}: {error}"));
            let key = String::from_utf8_lossy(attribute.key.as_ref()).into_owned();
            let value = attribute
                .normalized_value(XmlVersion::Implicit1_0)
                .unwrap_or_else(|error| panic!("{path}: {error}"))
                .into_owned();
            (key, value)
        })
        .collect();
    Open {
        name,
        attributes,
        children: Vec::new(),
        items: Vec::new(),
    }
}

fn push_text(stack: &mut [Open], text: &str, path: &str) {
    let Some(parent) = stack.last_mut() else {
        return;
    };
    if stack_depth_is_content(&parent.name) {
        match parent.children.last_mut() {
            Some(Node::Text(previous)) => previous.push_str(text),
            _ => parent.children.push(Node::Text(text.to_owned())),
        }
    } else {
        assert!(
            text.trim().is_empty(),
            "{path}: plain text is not allowed in <{}>",
            parent.name
        );
    }
}

fn stack_depth_is_content(name: &str) -> bool {
    !matches!(name, "resources" | "plurals")
}

fn close(stack: &mut [Open], closed: Open, parsed: &mut Parsed, path: &str) {
    let Some(parent) = stack.last_mut() else {
        return;
    };
    match (parent.name.as_str(), closed.name.as_str()) {
        ("resources", "string") => {
            let name = attribute(&closed, "name")
                .unwrap_or_else(|| panic!("{path}: a string has no name"));
            let translatable = match attribute(&closed, "translatable") {
                None | Some("true") => true,
                Some("false") => false,
                Some(other) => panic!("{path}: {name}: translatable=\"{other}\""),
            };
            parsed.strings.push(Resource {
                name: name.to_owned(),
                translatable,
                nodes: closed.children,
            });
        }
        ("resources", "plurals") => {
            let name = attribute(&closed, "name")
                .unwrap_or_else(|| panic!("{path}: a plurals has no name"));
            parsed.plurals.push(Plural {
                name: name.to_owned(),
                items: closed.items,
            });
        }
        ("plurals", "item") => {
            let quantity = attribute(&closed, "quantity")
                .unwrap_or_else(|| panic!("{path}: an item has no quantity"));
            parent.items.push((quantity.to_owned(), closed.children));
        }
        ("resources" | "plurals", other) => panic!("{path}: unexpected <{other}>"),
        _ => {
            let node = if closed.name == "xliff:g" {
                Node::Group(closed.children)
            } else {
                let mut name = closed.name.clone();
                assert!(!name.contains(':'), "{path}: unsupported element <{name}>");
                for (key, value) in &closed.attributes {
                    write!(name, ";{key}={value}").expect("writing to a string");
                }
                Node::Span {
                    name,
                    children: closed.children,
                }
            };
            parent.children.push(node);
        }
    }
}

fn read(path: &Path) -> Parsed {
    let label = path.display().to_string();
    let source = fs::read_to_string(path).unwrap_or_else(|error| panic!("{label}: {error}"));
    let mut reader = Reader::from_str(&source);
    let mut stack: Vec<Open> = Vec::new();
    let mut parsed = Parsed::default();
    loop {
        match reader
            .read_event()
            .unwrap_or_else(|error| panic!("{label}: {error}"))
        {
            Event::Start(start) => stack.push(open(&start, &label)),
            Event::Empty(start) => {
                let closed = open(&start, &label);
                close(&mut stack, closed, &mut parsed, &label);
            }
            Event::End(_) => {
                let closed = stack
                    .pop()
                    .unwrap_or_else(|| panic!("{label}: unbalanced end tag"));
                close(&mut stack, closed, &mut parsed, &label);
            }
            Event::Text(text) => {
                let text = text
                    .decode()
                    .unwrap_or_else(|error| panic!("{label}: {error}"));
                push_text(&mut stack, &text, &label);
            }
            Event::CData(data) => {
                let text = data
                    .decode()
                    .unwrap_or_else(|error| panic!("{label}: {error}"));
                push_text(&mut stack, &text, &label);
            }
            Event::GeneralRef(reference) => {
                let name = reference
                    .decode()
                    .unwrap_or_else(|error| panic!("{label}: {error}"));
                let text = match reference
                    .resolve_char_ref()
                    .unwrap_or_else(|error| panic!("{label}: {error}"))
                {
                    Some(c) => c.to_string(),
                    None => resolve_xml_entity(&name)
                        .unwrap_or_else(|| panic!("{label}: unknown entity &{name};"))
                        .to_owned(),
                };
                push_text(&mut stack, &text, &label);
            }
            Event::Eof => break,
            _ => {}
        }
    }
    assert!(stack.is_empty(), "{label}: unclosed element");
    parsed
}

fn compiled(nodes: &[Node], label: &str) -> compile::Compiled {
    compile::compile(nodes).unwrap_or_else(|error| panic!("{label}: {error}"))
}

/// The arguments of a text. A text that ends inside a conversion (`5%`) is
/// plain text without arguments.
fn placeholders(text: &str, label: &str) -> Vec<Placeholder> {
    match template::placeholders(text) {
        Ok(found) => found,
        Err(template::ParseError::Truncated) => Vec::new(),
        Err(error) => panic!("{label}: {error}"),
    }
}

fn variant(name: &str) -> String {
    assert!(
        name.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'),
        "{name}: resource names are lowercase words joined by underscores"
    );
    let variant: String = name
        .split('_')
        .filter(|word| !word.is_empty())
        .map(|word| word[..1].to_ascii_uppercase() + &word[1..])
        .collect();
    assert!(
        !variant.is_empty() && !variant.as_bytes()[0].is_ascii_digit(),
        "{name}: not a variant name"
    );
    variant
}

fn kind(kind: ArgKind) -> &'static str {
    match kind {
        ArgKind::Text => "ArgKind::Text",
        ArgKind::Int => "ArgKind::Int",
        ArgKind::Float => "ArgKind::Float",
    }
}

fn entry(out: &mut String, value: &compile::Compiled) {
    write!(out, "Entry {{ text: {:?}, spans: &[", value.text).expect("writing to a string");
    for span in &value.spans {
        write!(
            out,
            "Span {{ name: {:?}, first: {}, last: {} }},",
            span.name, span.first, span.last
        )
        .expect("writing to a string");
    }
    out.push_str("] }");
}

fn keys(out: &mut String, enum_name: &str, doc: &str, names: &[&str]) {
    let variants: Vec<String> = names.iter().map(|name| variant(name)).collect();
    let mut seen = BTreeMap::new();
    for (name, variant) in names.iter().zip(&variants) {
        if let Some(other) = seen.insert(variant.clone(), name) {
            panic!("{name} and {other} are both {variant}");
        }
    }
    writeln!(out, "/// {doc}\n#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]\npub enum {enum_name} {{")
        .expect("writing to a string");
    for (name, variant) in names.iter().zip(&variants) {
        writeln!(out, "    /// The resource `{name}`.\n    {variant},")
            .expect("writing to a string");
    }
    writeln!(
        out,
        "}}\n\nimpl {enum_name} {{\n    /// Every key, in the order of the base resources."
    )
    .expect("writing to a string");
    writeln!(out, "    pub const ALL: [Self; {}] = [", names.len()).expect("writing to a string");
    for variant in &variants {
        writeln!(out, "        Self::{variant},").expect("writing to a string");
    }
    out.push_str("    ];\n\n    /// The resource's name.\n    #[must_use]\n    pub const fn name(self) -> &'static str {\n        match self {\n");
    for (name, variant) in names.iter().zip(&variants) {
        writeln!(out, "            Self::{variant} => {name:?},").expect("writing to a string");
    }
    out.push_str("        }\n    }\n");
}

fn expect_write<T>(result: Result<T, std::fmt::Error>) {
    result.expect("writing to a string");
}

/// The base's argument lists, checked, by resource name.
fn signatures(base: &Parsed) -> BTreeMap<&str, Vec<Placeholder>> {
    let mut signatures = BTreeMap::new();
    for resource in &base.strings {
        let label = format!("base: {}", resource.name);
        let text = compiled(&resource.nodes, &label);
        let found = placeholders(&text.text, &label);
        for (position, placeholder) in found.iter().enumerate() {
            assert_eq!(
                placeholder.index,
                position + 1,
                "{label}: arguments are numbered without gaps"
            );
        }
        assert!(
            !resource.translatable || template::positions_are_explicit(&text.text),
            "{label}: several arguments need explicit positions"
        );
        signatures.insert(resource.name.as_str(), found);
    }
    signatures
}

fn emit_keys(out: &mut String, base: &Parsed, signatures: &BTreeMap<&str, Vec<Placeholder>>) {
    let string_names: Vec<&str> = base.strings.iter().map(|s| s.name.as_str()).collect();
    let plural_names: Vec<&str> = base.plurals.iter().map(|p| p.name.as_str()).collect();
    keys(
        out,
        "Str",
        "A string resource of the base locale.",
        &string_names,
    );
    let fixed: Vec<String> = base
        .strings
        .iter()
        .filter(|r| !r.translatable)
        .map(|r| format!("Self::{}", variant(&r.name)))
        .collect();
    expect_write(write!(
        out,
        "\n    /// Whether translations may define the string.\n    #[must_use]\n    pub const fn is_translatable(self) -> bool {{\n        !matches!(self, {})\n    }}",
        fixed.join(" | ")
    ));
    out.push_str("\n\n    /// The arguments the string's template takes, by position.\n    #[must_use]\n    pub const fn arguments(self) -> &'static [ArgKind] {\n        match self {\n");
    for resource in &base.strings {
        let found = &signatures[resource.name.as_str()];
        if !found.is_empty() {
            let kinds: Vec<&str> = found.iter().map(|p| kind(p.kind)).collect();
            expect_write(writeln!(
                out,
                "            Self::{} => &[{}],",
                variant(&resource.name),
                kinds.join(", ")
            ));
        }
    }
    out.push_str("            _ => &[],\n        }\n    }\n}\n\n");
    keys(
        out,
        "Plural",
        "A plural resource of the base locale.",
        &plural_names,
    );
    out.push_str("}\n\n");
}

fn emit_strings(
    out: &mut String,
    directory: &str,
    locale: &Parsed,
    base: &Parsed,
    signatures: &BTreeMap<&str, Vec<Placeholder>>,
) {
    let mut seen = BTreeSet::new();
    let mut rows: Vec<(usize, String)> = Vec::new();
    for resource in &locale.strings {
        let label = format!("{directory}: {}", resource.name);
        let position = base
            .strings
            .iter()
            .position(|known| known.name == resource.name)
            .unwrap_or_else(|| panic!("{label}: the base has no such string"));
        assert!(seen.insert(position), "{label}: defined twice");
        let value = compiled(&resource.nodes, &label);
        if directory != "base" {
            assert!(
                base.strings[position].translatable && resource.translatable,
                "{label}: not translatable"
            );
            assert_eq!(
                placeholders(&value.text, &label),
                signatures[resource.name.as_str()],
                "{label}: the arguments differ from the base"
            );
            assert!(
                template::positions_are_explicit(&value.text),
                "{label}: several arguments need explicit positions"
            );
        }
        let mut row = String::new();
        entry(&mut row, &value);
        rows.push((position, row));
    }
    rows.sort_by_key(|(position, _)| *position);
    for (position, row) in rows {
        expect_write(writeln!(out, "            ({position}, {row}),"));
    }
}

fn emit_plurals(out: &mut String, directory: &str, locale: &Parsed, base: &Parsed) {
    let mut plurals: Vec<(usize, &Plural)> = locale
        .plurals
        .iter()
        .map(|plural| {
            let position = base
                .plurals
                .iter()
                .position(|known| known.name == plural.name)
                .unwrap_or_else(|| panic!("{directory}: the base has no plural {}", plural.name));
            (position, plural)
        })
        .collect();
    plurals.sort_by_key(|(position, _)| *position);
    for pair in plurals.windows(2) {
        assert!(
            pair[0].0 != pair[1].0,
            "{directory}: {} is defined twice",
            pair[0].1.name
        );
    }
    for (position, plural) in plurals {
        expect_write(write!(out, "            ({position}, &["));
        let mut quantities = Vec::new();
        for (quantity, nodes) in &plural.items {
            let label = format!("{directory}: {}[{quantity}]", plural.name);
            let category = QUANTITIES
                .iter()
                .find(|(name, _)| name == quantity)
                .unwrap_or_else(|| panic!("{label}: unknown quantity"))
                .1;
            assert!(!quantities.contains(&category), "{label}: defined twice");
            quantities.push(category);
            let value = compiled(nodes, &label);
            for found in placeholders(&value.text, &label) {
                assert!(
                    found.index == 1 && found.kind == ArgKind::Int,
                    "{label}: a plural takes the count as its one %d argument"
                );
            }
            expect_write(write!(out, "(Category::{category}, "));
            entry(out, &value);
            out.push_str("), ");
        }
        assert!(
            quantities.contains(&"Other"),
            "{directory}: {} has no other",
            plural.name
        );
        out.push_str("]),\n");
    }
}

fn main() {
    let root =
        Path::new(&env::var("CARGO_MANIFEST_DIR").expect("cargo sets the manifest directory"))
            .join("resources");
    println!("cargo:rerun-if-changed=resources");
    println!("cargo:rerun-if-changed=build.rs");
    let mut directories: Vec<String> = fs::read_dir(&root)
        .expect("resources/ exists")
        .map(|entry| {
            entry
                .expect("a directory entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    directories.sort();
    assert_eq!(
        directories.first().map(String::as_str),
        Some("base"),
        "resources/base is the first directory"
    );
    let locales: Vec<Parsed> = directories
        .iter()
        .map(|directory| {
            let mut parsed = read(&root.join(directory).join("strings.xml"));
            let plurals = root.join(directory).join("plurals.xml");
            if plurals.exists() {
                parsed.plurals = read(&plurals).plurals;
            }
            parsed
        })
        .collect();
    let base = &locales[0];
    let signatures = signatures(base);
    let mut out = String::new();
    emit_keys(&mut out, base, &signatures);
    expect_write(writeln!(
        out,
        "/// The resource directories, in the order of the tables.\n#[cfg(test)]\npub(crate) const DIRECTORIES: [&str; {}] = {:?};\n",
        directories.len(),
        directories
    ));
    expect_write(writeln!(
        out,
        "pub(crate) static LOCALES: [LocaleData; {}] = [",
        directories.len()
    ));
    for (directory, locale) in directories.iter().zip(&locales) {
        out.push_str("    LocaleData {\n        strings: &[\n");
        emit_strings(&mut out, directory, locale, base, &signatures);
        out.push_str("        ],\n        plurals: &[\n");
        emit_plurals(&mut out, directory, locale, base);
        out.push_str("        ],\n    },\n");
    }
    out.push_str("];\n");
    let target = Path::new(&env::var("OUT_DIR").expect("cargo sets the output directory"))
        .join("resources.rs");
    fs::write(target, out).expect("the output directory is writable");
}
