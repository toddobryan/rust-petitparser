//! Dart's `parser.dart`: regular expression syntax to a [`Node`], with an `ExpressionBuilder` for
//! the operators.

use std::rc::Rc;

use rust_petitparser::prelude::*;

use super::escape::{ESCAPE_CLASS_CHARS, escape_char, escape_class};
use super::node::Node;

/// Dart's `items.reduce(AlternationNode.new)`.
fn alternatives(items: Vec<Node>) -> Node {
    items
        .into_iter()
        .reduce(Node::alternation)
        .expect("plus() gives at least one item")
}

/// Supports literal characters, character classes (`[...]`), ranges (`[a-z]`), complements
/// (`[^...]` and `!`), wildcards (`.`), anchors (`^`, `$`), quantification (`*`, `+`, `?`,
/// `{min,max}`), concatenation, alternation (`|`) and intersection (`&`). Ranges and
/// quantifications aren't checked here; [`Node::from_string`] checks them.
#[grammar]
pub mod regexp_grammar {
    pub fn start() -> impl Parser<Node> {
        let mut builder = ExpressionBuilder::new();
        builder.primitive(dot());
        builder.primitive(start_anchor());
        builder.primitive(end_anchor());
        builder.primitive(char_class());
        builder.primitive(escape());
        builder.primitive(other());

        builder.wrapper(char('('), char(')'), |_, value, _| value);

        let group = builder.group();
        group.prefix(char('!'), |_, exp| Node::Complement(Rc::new(exp.clone())));
        group.postfix(char('*'), |exp, _| quantify(exp, 0, None));
        group.postfix(char('+'), |exp, _| quantify(exp, 1, None));
        group.postfix(char('?'), |exp, _| quantify(exp, 0, Some(1)));
        group.postfix(range(), |exp, &(min, max)| quantify(exp, min, max));

        let group = builder.group();
        group.left(epsilon(), |left, _, right| {
            Node::Concatenation(Rc::new(left.clone()), Rc::new(right.clone()))
        });
        group.optional(Node::Empty);

        let group = builder.group();
        group.left(char('|'), |left, _, right| {
            Node::Alternation(Rc::new(left.clone()), Rc::new(right.clone()))
        });
        group.left(char('&'), |left, _, right| {
            Node::Intersection(Rc::new(left.clone()), Rc::new(right.clone()))
        });

        builder.build().end()
    }

    pub fn escape() -> impl Parser<Node> {
        any()
            .skip_left(char('\\'))
            .map(|c| escape_class(c).unwrap_or_else(|| Node::Literal(escape_char(c).unwrap_or(c))))
    }

    fn dot() -> impl Parser<Node> {
        char('.').map(|_| Node::Dot)
    }

    fn start_anchor() -> impl Parser<Node> {
        char('^').map(|_| Node::StartAnchor)
    }

    fn end_anchor() -> impl Parser<Node> {
        char('$').map(|_| Node::EndAnchor)
    }

    fn other() -> impl Parser<Node> {
        none_of("()!|&").map(Node::Literal)
    }

    pub fn char_class() -> impl Parser<Node> {
        seq!(char('^').opt(), char_class_items() => |negate, items| match negate {
            Some(_) => Node::Complement(Rc::new(items)),
            None => items,
        })
        .skip(char('['), char(']'))
    }

    fn char_class_items() -> impl Parser<Node> {
        char_class_item().plus().map(alternatives)
    }

    fn char_class_escape_class() -> impl Parser<Node> {
        one_of(ESCAPE_CLASS_CHARS)
            .skip_left(char('\\'))
            .map(|c| escape_class(c).unwrap_or(Node::Literal(c)))
    }

    fn char_class_char() -> impl Parser<char> {
        choice!(
            any()
                .skip_left(char('\\'))
                .map(|c| escape_char(c).unwrap_or(c)),
            none_of("]"),
        )
    }

    fn char_class_range() -> impl Parser<Node> {
        seq!(char_class_char(), char('-'), char_class_char() => |start, _, end| {
            Node::Range(start, end)
        })
    }

    fn char_class_item() -> impl Parser<Node> {
        choice!(
            char_class_escape_class(),
            char_class_range(),
            char_class_char().map(Node::Literal),
        )
    }

    fn integer() -> impl Parser<usize> {
        // Dart's `int.parse` throws on a number too large for an int; this saturates.
        digit()
            .plus_string()
            .trim()
            .map(|text| text.parse().unwrap_or(usize::MAX))
    }

    /// `{min,max}`, `{n}`, `{min,}` or `{,max}`, as `(min, max)`. The prelude's `range()` takes
    /// two arguments, so this rule's name doesn't hide it at any call here.
    pub fn range() -> impl Parser<(usize, Option<usize>)> {
        seq!(integer().opt(), char(',').trim().opt(), integer().opt())
            .skip(char('{'), char('}'))
            .map3(|min, comma, max| {
                let min_or_zero = min.unwrap_or(0);
                let max = match (max, comma) {
                    (Some(max), _) => Some(max),
                    (None, None) => Some(min_or_zero),
                    (None, Some(_)) => None,
                };
                (min_or_zero, max)
            })
    }
}

/// A quantification without checking its bounds; `Node::from_string` checks them.
fn quantify(child: &Node, min: usize, max: Option<usize>) -> Node {
    Node::Quantification {
        child: Rc::new(child.clone()),
        min,
        max,
    }
}
