use crate::core::context::{Context, HasContext};
use crate::core::node::{KeyedFn, NodeKind, NodeShape, ParserNode, keyed_fn};
use crate::core::parser::Parser;
use crate::core::quote::{quoted, quoted_char};
use crate::core::result::ParseResult;
use crate::parser::repeater::character::CharacterRepeatingParser;
use crate::reflection::transform::Rebuilder;
use std::fmt::Debug;
use std::range::RangeInclusive;
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum CharKind {
    Any,
    Exact(char),
    ExactCi(char),
    Letter,
    Digit(u32),
    OneOf(Vec<char>),
    OneOfCi(Vec<char>),
    NoneOf(Vec<char>),
    NoneOfCi(Vec<char>),
    Pattern(Vec<RangeInclusive<char>>),
    PatternCi(Vec<RangeInclusive<char>>),
    NegatedPattern(Vec<RangeInclusive<char>>),
    NegatedPatternCi(Vec<RangeInclusive<char>>),
    Range(char, char),
    RangeCi(char, char),
    Lowercase,
    Uppercase,
    Whitespace,
    Word,
}

impl CharKind {
    pub fn matches(&self, c: char) -> bool {
        use CharKind::*;
        match self {
            Any => true,
            Exact(expected) => c == *expected,
            ExactCi(expected) => chars_eq_ignore_case(c, *expected),
            Letter => c.is_alphabetic(),
            Digit(radix) => c.is_digit(*radix),
            OneOf(chars) => chars.contains(&c),
            OneOfCi(chars) => chars.iter().any(|&x| chars_eq_ignore_case(x, c)),
            NoneOf(chars) => !chars.contains(&c),
            NoneOfCi(chars) => !chars.iter().any(|&x| chars_eq_ignore_case(x, c)),
            Pattern(ranges) => ranges.iter().any(|r| r.contains(&c)),
            PatternCi(ranges) => ranges.iter().any(|r| range_contains_ci(r, c)),
            NegatedPattern(ranges) => !ranges.iter().any(|r| r.contains(&c)),
            NegatedPatternCi(ranges) => !ranges.iter().any(|r| range_contains_ci(r, c)),
            Range(start, end) => *start <= c && c <= *end,
            RangeCi(start, end) => range_contains_ci(
                &RangeInclusive {
                    start: *start,
                    last: *end,
                },
                c,
            ),
            Lowercase => c.is_lowercase(),
            Uppercase => c.is_uppercase(),
            Whitespace => c.is_whitespace(),
            Word => c.is_alphanumeric() || c == '_',
        }
    }

    fn default_description(&self) -> String {
        use CharKind::*;
        match self {
            Any => "any character".to_string(),
            Exact(c) => quoted_char(*c),
            ExactCi(c) => format!("{} (case-insensitive)", quoted_char(*c)),
            Letter => "letter".to_string(),
            Digit(radix) => {
                if *radix == 10 {
                    "digit".to_string()
                } else {
                    format!("digit (radix {})", radix)
                }
            }
            OneOf(chars) => format!("any of {}", quoted_chars(chars)),
            OneOfCi(chars) => format!("any of {} (case-insensitive)", quoted_chars(chars)),
            NoneOf(chars) => format!("none of {}", quoted_chars(chars)),
            NoneOfCi(chars) => format!("none of {} (case-insensitive)", quoted_chars(chars)),
            Range(start, end) => format!("[{}-{}]", start, end),
            RangeCi(start, end) => format!("[{}-{}] (case-insensitive)", start, end),
            Lowercase => "lowercase letter".to_string(),
            Uppercase => "uppercase letter".to_string(),
            Pattern(ranges) => ranges_to_string(ranges, false, false),
            PatternCi(ranges) => ranges_to_string(ranges, false, true),
            NegatedPattern(ranges) => ranges_to_string(ranges, true, false),
            NegatedPatternCi(ranges) => ranges_to_string(ranges, true, true),
            Whitespace => "whitespace".to_string(),
            Word => "word character (letter, digit, or `_`)".to_string(),
        }
    }

    /// Whether `self` matches every char that `other` does. This checks every char, which takes a few
    /// milliseconds when the answer is yes, so use it for analysis and not while parsing.
    pub(crate) fn subsumes(&self, other: &CharKind) -> bool {
        ('\0'..=char::MAX).all(|c| !other.matches(c) || self.matches(c))
    }
}

/// The chars of `one_of` and its kin, in backticks.
fn quoted_chars(chars: &[char]) -> String {
    quoted(&chars.iter().collect::<String>())
}

fn ranges_to_string(
    ranges: &[RangeInclusive<char>],
    is_negated: bool,
    is_case_insensitive: bool,
) -> String {
    fn to_string(r: &RangeInclusive<char>) -> String {
        if r.start == r.last {
            format!("{}", r.start)
        } else {
            format!("{}-{}", r.start, r.last)
        }
    }
    let caret = if is_negated { "^" } else { "" };
    let case_insenstive = if is_case_insensitive {
        " (case-insensitive)"
    } else {
        ""
    };
    if ranges.len() == 1 && ranges[0].start == ranges[0].last {
        format!(
            "{}{}{}",
            caret,
            quoted_char(ranges[0].start),
            case_insenstive
        )
    } else {
        let concat_ranges = ranges
            .iter()
            .map(to_string)
            .collect::<Vec<String>>()
            .join("");
        format!("[{}{}]{}", caret, concat_ranges, case_insenstive)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CharParser {
    pub kind: CharKind,
    pub message: Option<String>,
}

impl CharParser {
    fn message_for(&self, found: Option<char>) -> String {
        if let Some(m) = &self.message {
            return m.clone();
        }
        let expected = self.kind.default_description();
        match found {
            Some(c) => format!("expected {}, but found {}", expected, quoted_char(c)),
            None => format!("expected {}, but reached end of input", expected),
        }
    }

    pub fn with_message(self, message: &str) -> Self {
        Self {
            message: Some(message.to_string()),
            ..self
        }
    }

    pub fn rep_string(self, min: usize, max: Option<usize>) -> impl Parser<String> {
        let kind = self.kind.clone();
        CharacterRepeatingParser {
            test: keyed_fn!(move |c: char| kind.matches(c)),
            description: self.kind.default_description(),
            message: self.message,
            min,
            max,
        }
    }

    pub fn star_string(self) -> impl Parser<String> {
        self.rep_string(0, None)
    }

    pub fn plus_string(self) -> impl Parser<String> {
        self.rep_string(1, None)
    }

    pub fn times_string(self, count: usize) -> impl Parser<String> {
        self.rep_string(count, Some(count))
    }
}

impl ParserNode for CharParser {
    fn shape(&self) -> NodeShape {
        NodeShape::Leaf { nullable: false }
    }

    fn kind(&self) -> NodeKind<'_> {
        NodeKind::Char {
            kind: &self.kind,
            message: self.message.as_deref(),
        }
    }
}

impl Parser<char> for CharParser {
    fn parse_on(&self, context: &Context) -> ParseResult<char> {
        let pos = context.position();
        if pos >= context.buffer().len() {
            return context.failure(self.message_for(None));
        }
        let c = context.buffer()[pos];
        if self.kind.matches(c) {
            context.success_with_position(c, pos + 1)
        } else {
            context.failure_with_position(self.message_for(Some(c)), pos)
        }
    }

    fn fast_parse_on(&self, context: &Context) -> Option<usize> {
        let pos = context.position();
        let c = *context.buffer().get(pos)?;
        self.kind.matches(c).then_some(pos + 1)
    }

    fn rebuild(self: Rc<Self>, _r: &mut Rebuilder<'_>) -> Rc<dyn Parser<char>> {
        self
    }
}

#[derive(Clone)]
pub struct PredicateCharParser {
    pub(crate) test: KeyedFn<dyn Fn(char) -> bool>,
    pub description: String,
    pub message: Option<String>,
}

impl PredicateCharParser {
    fn message_for(&self, found: Option<char>) -> String {
        if let Some(m) = &self.message {
            return m.clone();
        }
        match found {
            Some(c) => format!(
                "expected {}, but found {}",
                self.description,
                quoted_char(c)
            ),
            None => format!("expected {}, but reached end of input", self.description),
        }
    }

    pub fn rep_string(self, min: usize, max: Option<usize>) -> impl Parser<String> {
        CharacterRepeatingParser {
            test: self.test,
            description: self.description,
            message: self.message,
            min,
            max,
        }
    }

    pub fn star_string(self) -> impl Parser<String> {
        self.rep_string(0, None)
    }

    pub fn plus_string(self) -> impl Parser<String> {
        self.rep_string(1, None)
    }

    pub fn times_string(self, count: usize) -> impl Parser<String> {
        self.rep_string(count, Some(count))
    }
}

impl Debug for PredicateCharParser {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PredicateCharParser")
            .field("test", &self.test)
            .field("description", &self.description)
            .field("message", &self.message)
            .finish()
    }
}

impl ParserNode for PredicateCharParser {
    fn shape(&self) -> NodeShape {
        NodeShape::Leaf { nullable: false }
    }

    fn kind(&self) -> NodeKind<'_> {
        NodeKind::PredicateChar {
            test: self.test.key,
            message: self.message.as_deref(),
        }
    }
}

impl Parser<char> for PredicateCharParser {
    fn parse_on(&self, context: &Context) -> ParseResult<char> {
        if context.position() >= context.buffer().len() {
            return context.failure(self.message_for(None));
        }
        let c = context.buffer()[context.position()];
        if (self.test.f)(c) {
            context.success_with_position(c, context.position() + 1)
        } else {
            context.failure(self.message_for(Some(c)))
        }
    }

    fn fast_parse_on(&self, context: &Context) -> Option<usize> {
        let pos = context.position();
        let c = *context.buffer().get(pos)?;
        (self.test.f)(c).then_some(pos + 1)
    }

    fn rebuild(self: Rc<Self>, _r: &mut Rebuilder<'_>) -> Rc<dyn Parser<char>> {
        self
    }
}

pub fn any() -> CharParser {
    CharParser {
        kind: CharKind::Any,
        message: None,
    }
}

pub fn char(c: char) -> CharParser {
    CharParser {
        kind: CharKind::Exact(c),
        message: None,
    }
}

pub fn char_ci(c: char) -> CharParser {
    CharParser {
        kind: CharKind::ExactCi(c),
        message: None,
    }
}

pub fn letter() -> CharParser {
    CharParser {
        kind: CharKind::Letter,
        message: None,
    }
}

pub fn digit() -> CharParser {
    digit_with_radix(10)
}

pub fn digit_with_radix(radix: u32) -> CharParser {
    CharParser {
        kind: CharKind::Digit(radix),
        message: None,
    }
}

pub fn one_of(chars: &str) -> CharParser {
    CharParser {
        kind: CharKind::OneOf(chars.chars().collect()),
        message: None,
    }
}

pub fn one_of_ci(chars: &str) -> CharParser {
    CharParser {
        kind: CharKind::OneOfCi(chars.chars().collect()),
        message: None,
    }
}

/// Alias for [`one_of`], matching dart-petitparser's name for programmers coming from there.
pub fn any_of(chars: &str) -> CharParser {
    one_of(chars)
}

/// Alias for [`one_of_ci`], matching dart-petitparser's name for programmers coming from there.
pub fn any_of_ci(chars: &str) -> CharParser {
    one_of_ci(chars)
}

pub fn none_of(chars: &str) -> CharParser {
    CharParser {
        kind: CharKind::NoneOf(chars.chars().collect()),
        message: None,
    }
}

pub fn none_of_ci(chars: &str) -> CharParser {
    CharParser {
        kind: CharKind::NoneOfCi(chars.chars().collect()),
        message: None,
    }
}

pub fn range(start: char, end_inclusive: char) -> CharParser {
    assert!(start <= end_inclusive, "In range, start must be <= end");
    CharParser {
        kind: CharKind::Range(start, end_inclusive),
        message: None,
    }
}

pub fn range_ci(start: char, end_inclusive: char) -> CharParser {
    assert!(start <= end_inclusive, "In range_ci, start must be <= end");
    CharParser {
        kind: CharKind::RangeCi(start, end_inclusive),
        message: None,
    }
}

pub fn lowercase() -> CharParser {
    CharParser {
        kind: CharKind::Lowercase,
        message: None,
    }
}

pub fn uppercase() -> CharParser {
    CharParser {
        kind: CharKind::Uppercase,
        message: None,
    }
}

pub fn pattern(p: &str) -> CharParser {
    let (is_negated, ranges) = parse_pattern(p);
    CharParser {
        kind: {
            if is_negated {
                CharKind::NegatedPattern(ranges)
            } else {
                CharKind::Pattern(ranges)
            }
        },
        message: None,
    }
}

pub fn pattern_ci(p: &str) -> CharParser {
    let (is_negated, ranges) = parse_pattern(p);
    CharParser {
        kind: {
            if is_negated {
                CharKind::NegatedPatternCi(ranges)
            } else {
                CharKind::PatternCi(ranges)
            }
        },
        message: None,
    }
}

fn parse_pattern(pattern: &str) -> (bool, Vec<RangeInclusive<char>>) {
    let p: Vec<char> = pattern.chars().collect();
    let p: &[char] = &p;
    let mut ranges: Vec<RangeInclusive<char>> = Vec::new();
    let is_negated: bool = !p.is_empty() && p[0] == '^';
    let mut current: usize = if is_negated { 1 } else { 0 };
    while current < p.len() {
        if current + 2 < p.len() && p[current + 1] == '-' {
            ranges.push((p[current]..=p[current + 2]).into());
            current += 3;
        } else {
            ranges.push((p[current]..=p[current]).into());
            current += 1;
        }
    }
    (is_negated, ranges)
}

pub fn whitespace() -> CharParser {
    CharParser {
        kind: CharKind::Whitespace,
        message: None,
    }
}

pub fn word() -> CharParser {
    CharParser {
        kind: CharKind::Word,
        message: None,
    }
}

pub fn char_if<F>(test: F, description: impl Into<String>) -> PredicateCharParser
where
    F: Fn(char) -> bool + 'static,
{
    PredicateCharParser {
        test: keyed_fn!(test),
        description: description.into(),
        message: None,
    }
}

pub(crate) fn chars_eq_ignore_case(a: char, b: char) -> bool {
    a == b || a.to_lowercase().eq(b.to_lowercase())
}

fn range_contains_ci(r: &RangeInclusive<char>, c: char) -> bool {
    r.contains(&c)
        || single(c.to_lowercase()).is_some_and(|l| r.contains(&l))
        || single(c.to_uppercase()).is_some_and(|u| r.contains(&u))
}

fn single(mut iter: impl Iterator<Item = char>) -> Option<char> {
    match (iter.next(), iter.next()) {
        (None, _) => None,
        (Some(c), None) => Some(c),
        (Some(_), Some(_)) => None,
    }
}
