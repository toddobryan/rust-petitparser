use googletest::prelude::*;
use rust_petitparser::prelude::*;
use rust_petitparser::{assert_failure, assert_success};

#[gtest]
fn choice_macro_tries_each_parser_in_order() {
    let p = choice!(string("a"), string("bc"), string("b"), string("bcd"));
    assert_success!(p, "ab", &"a".to_string(), 1);
    // "bcd" matches too, but an earlier alternative wins.
    assert_success!(p, "bcd", &"bc".to_string(), 2);
    assert_success!(p, "bd", &"b".to_string(), 1);
}

#[gtest]
fn choice_macro_takes_many_parsers() {
    // There used to be a limit of 11.
    let p = choice!(
        char('a'),
        char('b'),
        char('c'),
        char('d'),
        char('e'),
        char('f'),
        char('g'),
        char('h'),
        char('i'),
        char('j'),
        char('k'),
        char('l'),
        char('m'), // the trailing comma is allowed
    );
    for c in 'a'..='m' {
        assert_success!(p, &c.to_string(), c, 1);
    }
    assert_failure!(p, "n", "expected `m`, but found `n`", 0);
}

#[gtest]
fn choice_macro_fails_when_no_alternative_matches() {
    let p = choice!(char('a'), char('b'), char('c'));
    assert_failure!(p, "x", "expected `c`, but found `x`", 0);
}

#[gtest]
fn choice_unit_accepts_alternatives_of_different_types() {
    let p = choice_unit!(
        char('a'),
        digit().plus(),
        seq!(char('('), char(')')),
        epsilon(), // already gives ()
    );
    assert_success!(p, "ab", (), 1);
    assert_success!(p, "12", (), 2);
    assert_success!(p, "()", (), 2);
    assert_success!(p, "x", (), 0);
}

#[gtest]
fn choice_unit_fails_when_no_alternative_matches() {
    let p = choice_unit!(char('a'), string("bc"));
    let expected = choice!(char('a').unit(), string("bc").unit());
    let message = expected.parse("x").unwrap_err().message;
    assert_failure!(p, "x", message.as_str(), 0);
}

#[grammar]
mod nested_grammar {
    fn start() -> impl Parser<()> {
        item().end()
    }
    fn item() -> impl Parser<()> {
        choice_unit!(number(), seq!(char('['), item(), char(']')))
    }
    fn number() -> impl Parser<String> {
        digit().plus_string()
    }
}

#[gtest]
fn choice_unit_works_inside_a_grammar() {
    let p = NestedGrammar::new();
    assert_success!(p, "12", ());
    assert_success!(p, "[[12]]", ());
    expect_true!(p.parse("[12").is_err());
}
