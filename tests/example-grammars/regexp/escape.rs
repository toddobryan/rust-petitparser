//! Dart's `escape.dart`: what `\t` and `\d` and the like mean.

use super::node::Node;

/// The character an escape like `\t` stands for, dart's `escapeChars`.
pub fn escape_char(c: char) -> Option<char> {
    match c {
        't' => Some('\t'),
        'n' => Some('\n'),
        'r' => Some('\r'),
        'f' => Some('\u{c}'),
        'e' => Some('\u{1b}'),
        _ => None,
    }
}

/// The letters of the class escapes, dart's `escapeClasses.keys.join()`.
pub const ESCAPE_CLASS_CHARS: &str = "sSdDwW";

/// The class an escape like `\d` stands for, dart's `escapeClasses`.
pub fn escape_class(c: char) -> Option<Node> {
    match c {
        's' => Some(space_class()),
        'S' => Some(Node::complement(space_class())),
        'd' => Some(digit_class()),
        'D' => Some(Node::complement(digit_class())),
        'w' => Some(word_class()),
        'W' => Some(Node::complement(word_class())),
        _ => None,
    }
}

/// Dart's `reduce(AlternationNode.new)`, which nests to the left.
fn alternatives(nodes: impl IntoIterator<Item = Node>) -> Node {
    nodes
        .into_iter()
        .reduce(Node::alternation)
        .expect("at least one alternative")
}

fn space_class() -> Node {
    alternatives([' ', '\t', '\n', '\r', '\u{c}', '\u{b}'].map(Node::Literal))
}

fn digit_class() -> Node {
    Node::Range('0', '9')
}

fn word_class() -> Node {
    alternatives([
        Node::Range('a', 'z'),
        Node::Range('A', 'Z'),
        Node::Range('0', '9'),
        Node::Literal('_'),
    ])
}
