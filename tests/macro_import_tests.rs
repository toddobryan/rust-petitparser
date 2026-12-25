//! The macros have to work without the prelude's glob import, so nothing here may use it: every
//! module imports only the names its own code uses. A bare name in a macro's output doesn't compile
//! here, though it would in every test that imports `prelude::*`.

use googletest::prelude::*;
use rust_petitparser::prelude::Parser;

mod grammars {
    // No `Parser`, because the generated code shouldn't need it in scope. `Borrow` is here because
    // its `borrow()` would be the one called on `start`, which is an `Rc`, if the generated code
    // used a plain method call.
    #[allow(unused_imports)]
    use std::borrow::Borrow;

    use rust_petitparser::prelude::{ParserExt, char, choice, digit, grammar, seq};

    #[grammar]
    pub mod nested_grammar {
        pub fn start() -> impl Parser<usize> {
            nested().end()
        }

        pub fn nested() -> impl Parser<usize> {
            choice!(
                seq!(char('('), nested(), char(')') => |_, depth, _| depth + 1),
                digit().map(|_| 0)
            )
        }
    }
}

mod parsers {
    // No traits, because `=>` and `choice_unit!` call trait methods.
    use rust_petitparser::prelude::{char, choice, choice_unit, digit, seq};

    pub fn pair() -> impl super::Parser<(char, char)> {
        seq!(char('a'), char('b'))
    }

    pub fn mapped() -> impl super::Parser<String> {
        seq!(char('a'), char('b') => |a, b| format!("{b}{a}"))
    }

    pub fn either() -> impl super::Parser<char> {
        choice!(char('a'), digit())
    }

    pub fn either_unit() -> impl super::Parser<()> {
        choice_unit!(seq!(char('a'), char('b')), digit())
    }
}

/// The value and the end position of a successful parse, by both `parse` and `fast_parse_on`.
fn parsed<T: std::fmt::Debug + 'static>(parser: impl Parser<T>, input: &str) -> Option<(T, usize)> {
    use rust_petitparser::prelude::{Context, HasContext};

    let result = parser.parse(input).ok().map(|s| {
        let position = s.position();
        (s.value, position)
    });
    let fast = parser.fast_parse_on(&Context::new(input, 0));
    assert_that!(fast, eq(result.as_ref().map(|(_, position)| *position)));
    result
}

#[gtest]
fn grammar_needs_only_what_its_rules_use() {
    let grammar = grammars::NestedGrammar::new();
    assert_that!(parsed(grammar.nested(), "((7))!"), eq(Some((2, 5))));
    assert_that!(parsed(grammar.start(), "((7))!"), none());
    assert_that!(parsed(grammar, "((7))"), eq(Some((2, 5))));
}

#[gtest]
fn seq_needs_no_imports() {
    assert_that!(parsed(parsers::pair(), "ab"), eq(Some((('a', 'b'), 2))));
    assert_that!(
        parsed(parsers::mapped(), "ab"),
        eq(&Some(("ba".to_string(), 2)))
    );
}

#[gtest]
fn choice_needs_no_imports() {
    assert_that!(parsed(parsers::either(), "4"), eq(Some(('4', 1))));
    assert_that!(parsed(parsers::either_unit(), "ab"), eq(Some(((), 2))));
}
