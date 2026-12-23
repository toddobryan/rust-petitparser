//! Dart's `field.dart` and `node.dart`: the nodes a BibTeX file is read into.

use std::cell::OnceCell;
use std::fmt::{self, Display, Formatter};
use std::hash::{Hash, Hasher};

use super::normalize::normalize_field_value;

/// A single field of an entry, as written in the source. The lowercase key and the normalized
/// value are worked out on first use and kept, as Dart's `late final` fields are.
#[derive(Clone, Debug)]
pub struct BibTeXField {
    pub raw_key: String,
    pub raw_value: String,
    key: OnceCell<String>,
    value: OnceCell<String>,
}

impl BibTeXField {
    pub fn new(raw_key: impl Into<String>, raw_value: impl Into<String>) -> Self {
        BibTeXField {
            raw_key: raw_key.into(),
            raw_value: raw_value.into(),
            key: OnceCell::new(),
            value: OnceCell::new(),
        }
    }

    /// The key in lowercase.
    pub fn key(&self) -> &str {
        self.key.get_or_init(|| self.raw_key.to_lowercase())
    }

    /// The value with its outer delimiters removed and its LaTeX decoded.
    pub fn value(&self) -> &str {
        self.value
            .get_or_init(|| normalize_field_value(&self.raw_value, Some(self.key())))
    }
}

// Equal when the source is, as in Dart: the cached key and value follow from it.
impl PartialEq for BibTeXField {
    fn eq(&self, other: &Self) -> bool {
        self.raw_key == other.raw_key && self.raw_value == other.raw_value
    }
}

impl Eq for BibTeXField {}

impl Hash for BibTeXField {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.raw_key.hash(state);
        self.raw_value.hash(state);
    }
}

impl Display for BibTeXField {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{} = {}", self.raw_key, self.raw_value)
    }
}

/// A top-level node of a BibTeX file: Dart's sealed `BibTeXNode`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum BibTeXNode {
    Entry(BibTeXEntry),
    String(BibTeXString),
    Preamble(BibTeXPreamble),
    Comment(BibTeXComment),
}

impl BibTeXNode {
    pub fn as_entry(&self) -> Option<&BibTeXEntry> {
        match self {
            BibTeXNode::Entry(entry) => Some(entry),
            _ => None,
        }
    }
}

impl Display for BibTeXNode {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            BibTeXNode::Entry(entry) => entry.fmt(f),
            BibTeXNode::String(string) => string.fmt(f),
            BibTeXNode::Preamble(preamble) => preamble.fmt(f),
            BibTeXNode::Comment(comment) => comment.fmt(f),
        }
    }
}

/// An entry such as `@article{key, title = {...}}`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct BibTeXEntry {
    pub r#type: String,
    pub key: String,
    pub fields: Vec<BibTeXField>,
}

impl BibTeXEntry {
    pub fn new(
        r#type: impl Into<String>,
        key: impl Into<String>,
        fields: Vec<BibTeXField>,
    ) -> Self {
        BibTeXEntry {
            r#type: r#type.into(),
            key: key.into(),
            fields,
        }
    }

    /// The normalized value of the field called `name`: Dart's `operator []`.
    pub fn get(&self, name: &str) -> Option<&str> {
        self.get_field(name).map(BibTeXField::value)
    }

    /// The value of the field called `name`, as written.
    pub fn get_raw(&self, name: &str) -> Option<&str> {
        self.get_field(name).map(|field| field.raw_value.as_str())
    }

    pub fn contains_field(&self, name: &str) -> bool {
        self.get_field(name).is_some()
    }

    /// The first field called `name`, ignoring case.
    pub fn get_field(&self, name: &str) -> Option<&BibTeXField> {
        let lower = name.to_lowercase();
        self.fields.iter().find(|field| field.key() == lower)
    }
}

impl Display for BibTeXEntry {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "@{}{{{}", self.r#type, self.key)?;
        for field in &self.fields {
            write!(f, ",\n\t{field}")?;
        }
        write!(f, "}}")
    }
}

/// A `@string{name = value}` macro.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct BibTeXString {
    pub field: BibTeXField,
}

impl BibTeXString {
    pub fn new(field: BibTeXField) -> Self {
        BibTeXString { field }
    }
}

impl Display for BibTeXString {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "@string{{{}}}", self.field)
    }
}

/// A `@preamble{...}` directive, with the text inside its delimiters.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct BibTeXPreamble {
    pub value: String,
}

impl BibTeXPreamble {
    pub fn new(value: impl Into<String>) -> Self {
        BibTeXPreamble {
            value: value.into(),
        }
    }
}

impl Display for BibTeXPreamble {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "@preamble{{{}}}", self.value)
    }
}

/// A comment: `@comment{...}`, a `%` line, or text between entries.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct BibTeXComment {
    pub text: String,
}

impl BibTeXComment {
    pub fn new(text: impl Into<String>) -> Self {
        BibTeXComment { text: text.into() }
    }
}

impl Display for BibTeXComment {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}
