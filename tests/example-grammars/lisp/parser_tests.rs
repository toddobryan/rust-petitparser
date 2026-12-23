//! The `Parser` group from dart's `test/lisp_test.dart`.

use std::rc::Rc;

use googletest::prelude::*;
use rust_petitparser::prelude::*;

use super::parser::LispGrammar;
use super::value::{Number, Value};

/// Parses `source` as one atom, which must take all of it, as dart's `isSuccess` checks.
fn atom(source: &str) -> Value {
    LispGrammar::new()
        .atom()
        .end()
        .parse(source)
        .unwrap_or_else(|e| panic!("expected success for {source:?}, got {e:?}"))
        .value
}

fn parse(source: &str) -> Vec<Value> {
    LispGrammar::new()
        .parse(source)
        .unwrap_or_else(|e| panic!("expected success for {source:?}, got {e:?}"))
        .value
}

/// All linter issues except "Duplicate parser", which dart's test leaves out too.
fn lint(parser: Rc<dyn HasChildren>) -> Vec<String> {
    linter(parser, ALL_LINTER_RULES)
        .into_iter()
        .filter(|issue| issue.title != "Duplicate parser")
        .map(|issue| format!("{}: {}", issue.title, issue.description))
        .collect()
}

#[gtest]
fn linter_reports_nothing() {
    expect_that!(lint(Rc::new(LispGrammar::new())), is_empty());
    expect_that!(lint(Rc::new(LispGrammar::new().atom())), is_empty());
}

#[gtest]
fn name() {
    expect_that!(atom("foo"), eq(&Value::name("foo")));
    expect_that!(parse("foo"), elements_are![eq(&Value::name("foo"))]);
}

#[gtest]
fn name_for_operator() {
    expect_that!(atom("+"), eq(&Value::name("+")));
}

#[gtest]
fn name_for_special() {
    expect_that!(atom("set!"), eq(&Value::name("set!")));
}

#[gtest]
fn string() {
    expect_that!(atom("\"foo\""), eq(&Value::string("foo")));
    expect_that!(parse("\"foo\""), elements_are![eq(&Value::string("foo"))]);
}

#[gtest]
fn string_with_escape() {
    expect_that!(atom("\"\\\"\""), eq(&Value::string("\"")));
}

#[gtest]
fn number_integer() {
    expect_that!(atom("123"), eq(&Value::from(123)));
    expect_that!(parse("123"), elements_are![eq(&Value::from(123))]);
}

#[gtest]
fn number_negative_integer() {
    expect_that!(atom("-123"), eq(&Value::from(-123)));
}

#[gtest]
fn number_positive_integer() {
    expect_that!(atom("+123"), eq(&Value::from(123)));
}

#[gtest]
fn number_floating() {
    expect_that!(atom("123.45"), eq(&Value::from(123.45)));
}

#[gtest]
fn number_floating_exponential() {
    expect_that!(atom("1.23e4"), eq(&Value::from(1.23e4)));
}

/// Not in dart, where `equals(123)` can't tell an int from a double either: `num.parse` gives an
/// int when the text is one, and a double otherwise.
#[gtest]
fn number_keeps_ints_apart_from_doubles() {
    let is_int = |value| matches!(value, Value::Number(Number::Int(_)));
    expect_true!(is_int(atom("123")));
    expect_false!(is_int(atom("1.0")));
    expect_false!(is_int(atom("1e2")));
    expect_false!(is_int(atom("99999999999999999999")));
}

#[gtest]
fn list_empty() {
    expect_that!(atom("()"), eq(&Value::Null));
    expect_that!(parse("()"), elements_are![eq(&Value::Null)]);
}

#[gtest]
fn list_empty_square() {
    expect_that!(atom("[]"), eq(&Value::Null));
}

#[gtest]
fn list_empty_curly() {
    expect_that!(atom("{}"), eq(&Value::Null));
}

#[gtest]
fn list_one_element() {
    let one = Value::list([1.into()]);
    expect_that!(atom("(1)"), eq(&one));
    expect_that!(parse("(1)"), elements_are![eq(&one)]);
}

#[gtest]
fn list_two_elements() {
    expect_that!(atom("(1 2)"), eq(&Value::list([1.into(), 2.into()])));
}

#[gtest]
fn list_three_elements() {
    expect_that!(
        atom("(+ 1 2)"),
        eq(&Value::list([Value::name("+"), 1.into(), 2.into()]))
    );
}

/// Not in dart: comments and the reader shorthands.
#[gtest]
fn comments_and_shorthands() {
    expect_that!(
        parse("; a comment\n(a ; another\n b)"),
        elements_are![eq(&Value::list([Value::name("a"), Value::name("b")]))]
    );
    expect_that!(atom("'a").to_string(), eq("'a"));
    expect_that!(atom("`(a)").to_string(), eq("(quasiquote (a))"));
    expect_that!(atom(",(a)").to_string(), eq("(unquote (a))"));
    // `@` can start a name, which comes first, so `@(a)` is two atoms.
    expect_that!(
        parse("@(a)"),
        elements_are![eq(&Value::name("@")), eq(&Value::list([Value::name("a")]))]
    );
}

#[gtest]
fn negative_cases() {
    for source in [
        "(",
        ")",
        "[",
        "]",
        "{",
        "}",
        "(+ 1 2",
        "(+ 1 (+ 2 3)",
        "[+ 1 2",
        "{+ 1 2",
        "(+ 1 2))",
        "\"unterminated",
        r#""escaped \""#,
        "(foo \"bar",
        "'",
        "`",
        ",",
        ",@",
        "`123",
    ] {
        expect_true!(
            LispGrammar::new().parse(source).is_err(),
            "expected {source:?} to fail"
        );
    }
}
