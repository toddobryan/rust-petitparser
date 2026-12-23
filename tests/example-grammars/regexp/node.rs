//! Dart's `node.dart`: the regular expression AST, and its compilation to an NFA (Thompson's
//! construction).

use std::fmt::{self, Debug, Display, Formatter};
use std::ops::RangeInclusive;
use std::rc::Rc;

use rust_petitparser::prelude::*;

use super::nfa::{Nfa, NfaBuilder, StateId};
use super::parser::RegexpGrammar;

/// A regular expression. Dart has one class per kind of node; the children here are `Rc`s, so the
/// expression builder's callbacks, which get references, can share them instead of copying.
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Node {
    /// Matches the empty string.
    Empty,
    /// `.`: any one character.
    Dot,
    Literal(char),
    /// Any character from the first to the second, inclusive. Build one with [`Node::range`],
    /// which checks the order.
    Range(char, char),
    Concatenation(Rc<Node>, Rc<Node>),
    /// `|`
    Alternation(Rc<Node>, Rc<Node>),
    /// `&`, which the NFA doesn't support.
    Intersection(Rc<Node>, Rc<Node>),
    /// The child repeated `min` to `max` times, or without limit when `max` is `None`. Build one
    /// with [`Node::quantification`], which checks the bounds.
    Quantification {
        child: Rc<Node>,
        min: usize,
        max: Option<usize>,
    },
    /// `!` and `[^..]`: any one character the child can't match as a single character.
    Complement(Rc<Node>),
    /// `^`: the start of the input.
    StartAnchor,
    /// `$`: the end of the input.
    EndAnchor,
}

/// What dart throws while parsing or compiling a regular expression.
#[derive(Debug)]
pub enum RegexpError {
    /// The expression doesn't parse: dart's `ParserException`.
    Parse(Failure),
    /// A range whose start is after its end: dart's `ArgumentError`.
    InvalidRange { start: char, end: char },
    /// A maximum below the minimum: dart's `RangeError`. Dart also rejects a negative minimum,
    /// which a `usize` can't be.
    InvalidQuantification { min: usize, max: usize },
    /// Compiling a node the NFA can't run, an intersection: dart's `UnsupportedError`.
    Unsupported(String),
}

impl Display for RegexpError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            RegexpError::Parse(failure) => write!(f, "{failure}"),
            RegexpError::InvalidRange { start, end } => {
                write!(f, "Start must be less than or equal to end: {start}-{end}")
            }
            RegexpError::InvalidQuantification { min, max } => {
                write!(
                    f,
                    "Maximum must be greater than or equal to minimum ({min}): {max}"
                )
            }
            RegexpError::Unsupported(node) => write!(f, "Unsupported operation: {node}"),
        }
    }
}

impl std::error::Error for RegexpError {}

impl Node {
    /// Parses a regular expression. The parser builds ranges and quantifications without
    /// checking them, since a `map` can't fail, so this checks the tree afterwards; dart's
    /// constructors throw during the parse.
    pub fn from_string(regexp: &str) -> Result<Node, RegexpError> {
        let node = RegexpGrammar::new()
            .parse(regexp)
            .map_err(RegexpError::Parse)?
            .value;
        node.validate()?;
        Ok(node)
    }

    pub fn range(start: char, end: char) -> Result<Node, RegexpError> {
        let node = Node::Range(start, end);
        node.validate()?;
        Ok(node)
    }

    pub fn quantification(
        child: Node,
        min: usize,
        max: Option<usize>,
    ) -> Result<Node, RegexpError> {
        let node = Node::Quantification {
            child: Rc::new(child),
            min,
            max,
        };
        node.validate()?;
        Ok(node)
    }

    pub fn concatenation(left: Node, right: Node) -> Node {
        Node::Concatenation(Rc::new(left), Rc::new(right))
    }

    pub fn alternation(left: Node, right: Node) -> Node {
        Node::Alternation(Rc::new(left), Rc::new(right))
    }

    pub fn intersection(left: Node, right: Node) -> Node {
        Node::Intersection(Rc::new(left), Rc::new(right))
    }

    pub fn complement(child: Node) -> Node {
        Node::Complement(Rc::new(child))
    }

    /// Checks every range and quantification in the tree.
    fn validate(&self) -> Result<(), RegexpError> {
        match self {
            Node::Range(start, end) if start > end => Err(RegexpError::InvalidRange {
                start: *start,
                end: *end,
            }),
            Node::Quantification { child, min, max } => match max {
                Some(max) if max < min => Err(RegexpError::InvalidQuantification {
                    min: *min,
                    max: *max,
                }),
                _ => child.validate(),
            },
            Node::Concatenation(left, right)
            | Node::Alternation(left, right)
            | Node::Intersection(left, right) => {
                left.validate()?;
                right.validate()
            }
            Node::Complement(child) => child.validate(),
            _ => Ok(()),
        }
    }

    /// Compiles this node into an NFA.
    pub fn to_nfa(&self) -> Result<Nfa, RegexpError> {
        let mut builder = NfaBuilder::default();
        let (start, _) = self.build(&mut builder)?;
        Ok(builder.finish(start))
    }

    /// Adds this node's states to `b`, returning its start and its end, the only state of its
    /// own that accepts.
    fn build(&self, b: &mut NfaBuilder) -> Result<(StateId, StateId), RegexpError> {
        Ok(match self {
            Node::Empty => {
                let (start, end) = b.fragment();
                b[start].epsilons.push(end);
                (start, end)
            }
            Node::Dot => {
                let (start, end) = b.fragment();
                b[start].dots.push(end);
                (start, end)
            }
            Node::Literal(c) => {
                let (start, end) = b.fragment();
                b[start].transitions.push((*c..=*c, end));
                (start, end)
            }
            Node::Range(first, last) => {
                let (start, end) = b.fragment();
                b[start].transitions.push((*first..=*last, end));
                (start, end)
            }
            Node::Concatenation(left, right) => {
                let (left_start, left_end) = left.build(b)?;
                let (right_start, right_end) = right.build(b)?;
                b.chain(left_end, right_start);
                (left_start, right_end)
            }
            Node::Alternation(left, right) => {
                let (start, end) = b.fragment();
                for side in [left, right] {
                    let (side_start, side_end) = side.build(b)?;
                    b[start].epsilons.push(side_start);
                    b.chain(side_end, end);
                }
                (start, end)
            }
            Node::Intersection(..) => return Err(RegexpError::Unsupported(self.to_string())),
            Node::Quantification { child, min, max } => build_quantification(b, child, *min, *max)?,
            Node::Complement(child) => {
                let (child_start, child_end) = child.build(b)?;
                let accepted = b.accepted_chars(child_start, child_end);
                let (start, end) = b.fragment();
                for range in complement(accepted) {
                    b[start].transitions.push((range, end));
                }
                (start, end)
            }
            Node::StartAnchor => {
                let (start, end) = b.fragment();
                b[start].start_anchors.push(end);
                (start, end)
            }
            Node::EndAnchor => {
                let (start, end) = b.fragment();
                b[start].end_anchors.push(end);
                (start, end)
            }
        })
    }
}

/// Dart's `QuantificationNode.toNfa`: loops for `*` and `?`, and otherwise `min` copies of the
/// child followed by a `*`, or by `max - min` `?`s.
fn build_quantification(
    b: &mut NfaBuilder,
    child: &Node,
    min: usize,
    max: Option<usize>,
) -> Result<(StateId, StateId), RegexpError> {
    if min == 0 && (max.is_none() || max == Some(1)) {
        let (start, end) = b.fragment();
        let (child_start, child_end) = child.build(b)?;
        b[start].epsilons.push(end);
        b[start].epsilons.push(child_start);
        b.chain(child_end, end);
        if max.is_none() {
            b[child_end].epsilons.push(child_start);
        }
        return Ok((start, end));
    }
    let mut parts = vec![];
    for _ in 0..min {
        parts.push(child.build(b)?);
    }
    match max {
        None => parts.push(build_quantification(b, child, 0, None)?),
        Some(max) => {
            for _ in min..max {
                parts.push(build_quantification(b, child, 0, Some(1))?);
            }
        }
    }
    if parts.is_empty() {
        let (start, end) = b.fragment();
        b[start].epsilons.push(end);
        return Ok((start, end));
    }
    for pair in parts.windows(2) {
        b.chain(pair[0].1, pair[1].0);
    }
    Ok((parts[0].0, parts[parts.len() - 1].1))
}

/// The characters outside `ranges`, which must be sorted and must not overlap or touch.
fn complement(ranges: Vec<RangeInclusive<char>>) -> Vec<RangeInclusive<char>> {
    let mut result = vec![];
    let mut next = Some(char::MIN);
    for range in ranges {
        if let Some(from) = next
            && from < *range.start()
        {
            result.push(from..=previous_char(*range.start()));
        }
        next = next_char(*range.end());
    }
    if let Some(from) = next {
        result.push(from..=char::MAX);
    }
    result
}

/// The next `char`, skipping the surrogates, which aren't `char`s.
pub fn next_char(c: char) -> Option<char> {
    match c {
        '\u{D7FF}' => Some('\u{E000}'),
        c => char::from_u32(c as u32 + 1),
    }
}

fn previous_char(c: char) -> char {
    match c {
        '\u{E000}' => '\u{D7FF}',
        c => char::from_u32(c as u32 - 1).expect("not the first char"),
    }
}

/// Dart's `toString`, which the tests compare.
impl Display for Node {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Node::Empty => write!(f, "EmptyNode()"),
            Node::Dot => write!(f, "DotNode()"),
            Node::Literal(c) => write!(f, "LiteralNode({c})"),
            Node::Range(start, end) => write!(f, "RangeNode({start}-{end})"),
            Node::Concatenation(left, right) => write!(f, "ConcatenationNode({left}, {right})"),
            Node::Alternation(left, right) => write!(f, "AlternationNode({left}, {right})"),
            Node::Intersection(left, right) => write!(f, "IntersectionNode({left}, {right})"),
            Node::Quantification { child, min, max } => match max {
                Some(max) => write!(f, "QuantifierNode({child}, {min}, {max})"),
                None => write!(f, "QuantifierNode({child}, {min}, null)"),
            },
            Node::Complement(child) => write!(f, "ComplementNode({child})"),
            Node::StartAnchor => write!(f, "StartAnchorNode()"),
            Node::EndAnchor => write!(f, "EndAnchorNode()"),
        }
    }
}

impl Debug for Node {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{self}")
    }
}
