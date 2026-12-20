use googletest::prelude::*;
use rust_petitparser::prelude::*;
use rust_petitparser::{assert_failure, assert_success};

#[gtest]
fn choice_macro_dispatches_to_choice2() {
    let p = choice!(char('a'), char('b'));
    assert_success!(p, "a", 'a', 1);
    assert_success!(p, "b", 'b', 1);
}

#[gtest]
fn choice_macro_dispatches_to_choice3() {
    let p = choice!(char('a'), char('b'), char('c'));
    assert_success!(p, "c", 'c', 1);
}

#[gtest]
fn choice_macro_dispatches_to_choice4() {
    let p = choice!(char('a'), char('b'), char('c'), char('d'));
    assert_success!(p, "d", 'd', 1);
}

#[gtest]
fn choice_macro_dispatches_to_choice5() {
    let p = choice!(char('a'), char('b'), char('c'), char('d'), char('e'));
    assert_success!(p, "e", 'e', 1);
}

#[gtest]
fn choice_macro_dispatches_to_choice6() {
    let p = choice!(
        char('a'),
        char('b'),
        char('c'),
        char('d'),
        char('e'),
        char('f')
    );
    assert_success!(p, "f", 'f', 1);
}

#[gtest]
fn choice_macro_dispatches_to_choice7() {
    let p = choice!(
        char('a'),
        char('b'),
        char('c'),
        char('d'),
        char('e'),
        char('f'),
        char('g')
    );
    assert_success!(p, "g", 'g', 1);
}

#[gtest]
fn choice_macro_dispatches_to_choice8() {
    let p = choice!(
        char('a'),
        char('b'),
        char('c'),
        char('d'),
        char('e'),
        char('f'),
        char('g'),
        char('h')
    );
    assert_success!(p, "h", 'h', 1);
}

#[gtest]
fn choice_macro_dispatches_to_choice9() {
    let p = choice!(
        char('a'),
        char('b'),
        char('c'),
        char('d'),
        char('e'),
        char('f'),
        char('g'),
        char('h'),
        char('i')
    );
    assert_success!(p, "i", 'i', 1);
}

#[gtest]
fn choice_macro_dispatches_to_choice10() {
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
        char('j')
    );
    assert_success!(p, "j", 'j', 1);
}

#[gtest]
fn choice_macro_dispatches_to_choice11() {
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
        char('k')
    );
    assert_success!(p, "k", 'k', 1);
}

#[gtest]
fn choice_macro_fails_when_no_alternative_matches() {
    let p = choice!(char('a'), char('b'), char('c'));
    assert_failure!(p, "x", "expected 'c', but found 'x'", 0);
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
    let expected = choice2(char('a').unit(), string("bc").unit());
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
