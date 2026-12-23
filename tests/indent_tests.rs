//! Tests for `Indent`, ported from dart's `test/indent/indent_test.dart` at `v7.3.0`, minus the
//! deprecated `increase` and `decrease`, which we don't have.

use googletest::prelude::*;
use rust_petitparser::prelude::*;
use std::rc::Rc;

/// The linter's warnings and errors. Dart's `linter` ignores rules of type info by default.
fn lint(parser: Rc<dyn HasChildren>) -> Vec<String> {
    linter(parser, ALL_LINTER_RULES)
        .into_iter()
        .filter(|issue| issue.severity != LinterType::Info)
        .map(|issue| format!("{}: {}", issue.title, issue.description))
        .collect()
}

/// Checks that `indent` is back where it started.
fn assert_clean<T: std::fmt::Debug>(indent: &Indent<T>) {
    assert_that!(indent.current(), eq(""));
    assert_that!(indent.stack(), is_empty());
}

// ─────────────────────────────────────────────────────────────────────────────
// definition
// ─────────────────────────────────────────────────────────────────────────────

/// Dart's values are strings, and maps from a key to a list (a block) or a string (inline).
#[derive(Clone, Debug, PartialEq)]
enum Item {
    Line(String),
    Block(String, Vec<Item>),
    Inline(String, String),
}

fn line(text: &str) -> Item {
    Item::Line(text.to_string())
}

fn block(key: &str, items: Vec<Item>) -> Item {
    Item::Block(key.to_string(), items)
}

fn inline(key: &str, value: &str) -> Item {
    Item::Inline(key.to_string(), value.to_string())
}

/// Dart's `IndentList` grammar: lines, and keys followed by a value on the same line or by an
/// indented block of the same.
struct IndentList {
    indent: Indent,
    parser: Rc<dyn Parser<Vec<Item>>>,
}

impl IndentList {
    fn new() -> Self {
        let indent = Indent::new();
        let mut things = SettableParser::<Vec<Item>>::undefined();

        let whitespaces: Rc<dyn Parser<Vec<char>>> = Rc::new(indent.parser.clone().star());
        let newlines: Rc<dyn Parser<()>> =
            Rc::new(seq2(whitespaces.clone(), newline()).plus().unit());
        let text: Rc<dyn Parser<String>> = Rc::new(
            seq2(
                newline()
                    .neg()
                    .plus()
                    .input_with_message("line expected".to_string()),
                newlines.clone().opt(),
            )
            .map2(|text, _| text),
        );
        let key = seq4(
            pattern("^ \t\r\n:").plus_string(),
            indent.parser.clone().star(),
            char(':'),
            indent.parser.clone().star(),
        )
        .map4(|key, _, _, _| key);
        let body = seq2(newlines.clone(), indent.during(things.borrow())).map2(|_, things| things);
        let object = seq2(
            key,
            choice!(
                body.map(|items| (Some(items), None)),
                text.clone().map(|value| (None, Some(value)))
            ),
        )
        .map2(|key, value| match value {
            (Some(items), _) => Item::Block(key, items),
            (_, Some(value)) => Item::Inline(key, value),
            (None, None) => unreachable!(),
        });
        things.set(
            seq2(indent.same(), choice!(object, text.map(Item::Line)))
                .map2(|_, item| item)
                .plus(),
        );
        let parser = seq4(
            newlines.clone().opt(),
            things.clone().opt(),
            newlines.opt(),
            eof(),
        )
        .map4(|_, things, _, _| things.unwrap_or_default());

        Self {
            indent,
            parser: Rc::new(parser),
        }
    }

    /// Parses `input`, then checks that the indentation is back where it started, as dart's
    /// `tearDown` does.
    fn parse(&self, input: &str) -> ParseResult<Vec<Item>> {
        let result = self.parser.parse(input);
        assert_clean(&self.indent);
        result
    }

    /// Parses all of `input` into `expected`.
    fn check(&self, input: &str, expected: Vec<Item>) {
        let success = self
            .parse(input)
            .unwrap_or_else(|failure| panic!("{input:?}: {failure}"));
        assert_that!(success.position(), eq(input.chars().count()), "{input:?}");
        assert_that!(success.value, eq(&expected), "{input:?}");
    }

    /// Fails to parse `input` at `position`.
    fn check_failure(&self, input: &str, position: usize) {
        let failure = self.parse(input).expect_err(input);
        assert_that!(failure.position(), eq(position), "{input:?}: {failure}");
    }
}

#[gtest]
fn definition_linter() {
    let definition = IndentList::new();
    assert_that!(lint(definition.parser.clone()), is_empty());
}

#[gtest]
fn definition_empty() {
    let definition = IndentList::new();
    for input in ["", "\n", "\n\r", "\r", "\n\n", "\n\r\n\r", "\r\r"] {
        definition.check(input, vec![]);
    }
}

#[gtest]
fn definition_newline_before() {
    let definition = IndentList::new();
    for input in ["\na", "\n\ra", "\ra", "\n\na", "\n\r\n\ra", "\r\ra"] {
        definition.check(input, vec![line("a")]);
    }
}

#[gtest]
fn definition_newline_after() {
    let definition = IndentList::new();
    for input in ["a\n", "a\n\r", "a\r", "a\n\n", "a\n\r\n\r", "a\r\r"] {
        definition.check(input, vec![line("a")]);
    }
}

#[gtest]
fn definition_single_indent() {
    let definition = IndentList::new();
    for input in ["a:\n b", "a:\n\tb", "a:\n \tb", "a:\n\t b"] {
        definition.check(input, vec![block("a", vec![line("b")])]);
    }
}

#[gtest]
fn definition_same_indent() {
    let definition = IndentList::new();
    for input in [
        "a:\n b\n c",
        "a:\n\tb\n\tc",
        "a:\n \tb\n \tc",
        "a:\n\t b\n\t c",
    ] {
        definition.check(input, vec![block("a", vec![line("b"), line("c")])]);
    }
}

#[gtest]
fn definition_different_indent() {
    let definition = IndentList::new();
    definition.check_failure("a:\n b\n\tc", 6);
    definition.check_failure("a:\n\tb\n c", 6);
}

#[gtest]
fn definition_missing_indent() {
    let definition = IndentList::new();
    definition.check("a:\nb", vec![line("a:"), line("b")]);
}

#[gtest]
fn definition_unexpected_indent() {
    let definition = IndentList::new();
    definition.check_failure("a\n b", 2);
}

#[gtest]
fn definition_same_level() {
    let definition = IndentList::new();
    definition.check("a\nb\nc", vec![line("a"), line("b"), line("c")]);
}

#[gtest]
fn definition_inlined_values() {
    let definition = IndentList::new();
    definition.check(
        "a:1\nb: 2\nc :3",
        vec![inline("a", "1"), inline("b", "2"), inline("c", "3")],
    );
}

#[gtest]
fn definition_increasing() {
    let definition = IndentList::new();
    definition.check(
        "a:\n  b:\n    c",
        vec![block("a", vec![block("b", vec![line("c")])])],
    );
}

#[gtest]
fn definition_decreasing() {
    let definition = IndentList::new();
    definition.check("a:\n\tb\nc", vec![block("a", vec![line("b")]), line("c")]);
}

// ─────────────────────────────────────────────────────────────────────────────
// during
// ─────────────────────────────────────────────────────────────────────────────

#[gtest]
fn during_success_restores_indentation() {
    let indent = Indent::new();
    let inner = seq2(indent.same(), char('a')).map2(|indent, c| format!("{indent}{c}"));
    let parser = indent.during(inner);

    assert_success!(parser, " a", &" a".to_string(), 2);
    assert_clean(&indent);
}

#[gtest]
fn during_failure_rolls_back_indentation() {
    let indent = Indent::new();
    let parser = indent.during(seq2(indent.same(), char('a')));

    assert_failure!(parser, " b", "expected 'a', but found 'b'", 1);
    assert_clean(&indent);
}

#[gtest]
fn during_nested_failure_rolls_back_each_level() {
    let indent = Indent::new();
    let inner = indent.during(seq2(indent.same(), char('b')));
    let outer = indent.during(seq2(indent.same(), seq2(char('\n'), inner)));

    assert_failure!(outer, " \n  c", "expected 'b', but found 'c'", 4);
    assert_clean(&indent);
}

#[gtest]
fn during_choice_rollback_allows_alternate_path() {
    let indent = Indent::new();
    let parser = choice!(
        indent.during(seq2(indent.same(), char('a'))),
        indent.during(seq2(indent.same(), char('b'))),
    );

    assert_success!(parser, " b", &(" ".to_string(), 'b'), 2);
    assert_clean(&indent);
}

#[gtest]
fn during_linter() {
    let indent = Indent::new();
    let parser = indent.during(seq2(indent.same(), char('a')));
    assert_that!(lint(Rc::new(parser)), is_empty());
}

#[gtest]
fn during_increase_failure_leaves_state_unchanged() {
    let indent = Indent::new();
    let parser = indent.during(seq2(indent.same(), char('a')));

    assert_failure!(parser, "a", "expected indentation", 0);
    assert_clean(&indent);
}

#[gtest]
fn during_restores_non_empty_parent_indentation_on_success() {
    let indent = Indent::new();
    let inner = indent.during(seq2(indent.same(), char('b')));
    let parser = indent.during(seq2(indent.same(), seq2(char('a'), inner)));

    assert_that!(parser.accept("  a   b"), eq(true));
    assert_that!(parser.parse("  a   b").map(|s| s.position()), ok(eq(&7)));
    assert_clean(&indent);
}

#[gtest]
fn during_consecutive_blocks_at_the_same_level() {
    let indent = Indent::new();
    let first = indent.during(seq2(indent.same(), char('a')));
    let second = indent.during(seq2(indent.same(), char('b')));
    let parser = seq2(first, second);

    assert_that!(parser.parse(" a b").map(|s| s.position()), ok(eq(&4)));
    assert_clean(&indent);
}

#[gtest]
fn during_accept_on_success_and_failure() {
    let indent = Indent::new();
    let parser = indent.during(seq2(indent.same(), char('a')));

    assert_that!(parser.accept(" a"), eq(true));
    assert_clean(&indent);
    assert_that!(parser.accept(" b"), eq(false));
    assert_clean(&indent);
}

// ─────────────────────────────────────────────────────────────────────────────
// Ours
// ─────────────────────────────────────────────────────────────────────────────

/// `with_parser` takes any step, here two spaces, so one space isn't an indentation.
#[gtest]
fn with_parser_takes_any_step() {
    let indent = Indent::with_parser(string("  "), "expected two spaces");
    let parser = indent.during(seq2(indent.same(), char('a')));

    assert_success!(parser, "    a", &("    ".to_string(), 'a'), 5);
    assert_clean(&indent);
    assert_failure!(parser, " a", "expected two spaces", 0);
    assert_clean(&indent);
    assert_that!(lint(Rc::new(parser)), is_empty());
}

/// A traced copy shares the original's state, and leaves it clean too.
#[gtest]
fn traced_during_restores_indentation() {
    let indent = Indent::new();
    let parser: Rc<dyn Parser<(String, char)>> =
        Rc::new(indent.during(seq2(indent.same(), char('a'))));
    let traced = trace_with(&parser, |_| {}, |_| true);

    assert!(traced.parse(" a").is_ok());
    assert_clean(&indent);
    assert!(traced.parse(" b").is_err());
    assert_clean(&indent);
}
