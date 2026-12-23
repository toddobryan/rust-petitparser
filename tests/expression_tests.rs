use googletest::prelude::*;
use rust_petitparser::prelude::*;
use rust_petitparser::{assert_failure, assert_success};
use std::rc::Rc;

/// The untyped structural result dart's `ExpressionBuilder<Object>` produces via literal
/// list expressions like `[left, value, right]` — `Leaf` for primitives/operators, `List`
/// for anything built by a prefix/postfix/infix/wrapper callback.
#[derive(Debug, Clone, PartialEq)]
enum Node {
    Leaf(String),
    List(Vec<Node>),
}

fn leaf(s: impl std::fmt::Display) -> Node {
    Node::Leaf(s.to_string())
}

fn list(items: Vec<Node>) -> Node {
    Node::List(items)
}

fn build_parser() -> impl Parser<Node> {
    let mut builder: ExpressionBuilder<Node> = ExpressionBuilder::new();
    builder.primitive(
        seq2(digit().plus(), seq2(char('.'), digit().plus()).opt())
            .input_with_message("number expected".to_string())
            .trim()
            .map(leaf),
    );
    builder.wrapper(char('(').trim(), char(')').trim(), |l, v, r| {
        list(vec![leaf(l), v, leaf(r)])
    });
    builder.wrapper(string("sqrt(").trim(), char(')').trim(), |l, v, r| {
        list(vec![leaf(l), v, leaf(r)])
    });
    {
        let group = builder.group();
        group.postfix(string("++").trim(), |a, op| list(vec![a.clone(), leaf(op)]));
        group.postfix(string("--").trim(), |a, op| list(vec![a.clone(), leaf(op)]));
    }
    builder.group().right(char('^').trim(), |a, op, b| {
        list(vec![a.clone(), leaf(*op), b.clone()])
    });
    builder
        .group()
        .prefix(char('-').trim(), |op, a| list(vec![leaf(*op), a.clone()]));
    {
        let group = builder.group();
        group.left(char('*').trim(), |a, op, b| {
            list(vec![a.clone(), leaf(*op), b.clone()])
        });
        group.left(char('/').trim(), |a, op, b| {
            list(vec![a.clone(), leaf(*op), b.clone()])
        });
    }
    {
        let group = builder.group();
        group.left(char('+').trim(), |a, op, b| {
            list(vec![a.clone(), leaf(*op), b.clone()])
        });
        group.left(char('-').trim(), |a, op, b| {
            list(vec![a.clone(), leaf(*op), b.clone()])
        });
    }
    builder.build().end()
}

fn build_evaluator() -> impl Parser<f64> {
    let mut builder: ExpressionBuilder<f64> = ExpressionBuilder::new();
    builder.primitive(
        seq2(digit().plus(), seq2(char('.'), digit().plus()).opt())
            .input_with_message("number expected".to_string())
            .trim()
            .map(|s| s.parse::<f64>().unwrap()),
    );
    builder.wrapper(char('(').trim(), char(')').trim(), |_, v, _| v);
    builder.wrapper(string("sqrt(").trim(), char(')').trim(), |_, v, _| v.sqrt());
    {
        let group = builder.group();
        group.postfix(string("++").trim(), |a, _| *a + 1.0);
        group.postfix(string("--").trim(), |a, _| *a - 1.0);
    }
    builder
        .group()
        .right(char('^').trim(), |a, _, b| a.powf(*b));
    builder.group().prefix(char('-').trim(), |_, a| -*a);
    {
        let group = builder.group();
        group.left(char('*').trim(), |a, _, b| *a * *b);
        group.left(char('/').trim(), |a, _, b| *a / *b);
    }
    {
        let group = builder.group();
        group.left(char('+').trim(), |a, _, b| *a + *b);
        group.left(char('-').trim(), |a, _, b| *a - *b);
    }
    builder.build().end()
}

const EPSILON: f64 = 1e-5;

fn close_to(actual: f64, expected: f64) {
    assert_that!(
        (actual - expected).abs(),
        le(EPSILON),
        "expected {} to be close to {}",
        actual,
        expected
    );
}

macro_rules! assert_evaluates_to {
    ($evaluator:expr, $input:expr, $expected:expr) => {
        let result = $evaluator.parse($input);
        let success = result.unwrap_or_else(|f| panic!("expected success, got {:?}", f));
        close_to(success.value, $expected);
    };
}

/// Checks only where `$parser` fails, as upstream's `isFailure.position.equals(..)` does, on both
/// paths.
macro_rules! assert_fails_at {
    ($parser:expr, $input:expr, $position:expr) => {
        let failure = $parser
            .parse($input)
            .expect_err(&format!("expected {:?} to fail", $input));
        assert_that!(failure.position(), eq($position), "input {:?}", $input);
        assert_that!($parser.fast_parse_on(&Context::new($input, 0)), eq(None));
    };
}

/// The issues upstream's `linter(parser)` reports, which leaves out `LinterType::Info`.
fn lint<P: HasChildren + 'static>(parser: &Rc<P>) -> Vec<String> {
    linter(parser.clone(), ALL_LINTER_RULES)
        .into_iter()
        .filter(|issue| issue.severity != LinterType::Info)
        .map(|issue| format!("{}: {}", issue.title, issue.description))
        .collect()
}

/// The `NestedChoice` issues, which are `Info`, so `lint` leaves them out.
fn nested_choices<P: HasChildren + 'static>(parser: &Rc<P>) -> Vec<String> {
    linter(parser.clone(), &[&NestedChoice])
        .into_iter()
        .map(|issue| issue.description)
        .collect()
}

// --- add ---

#[gtest]
fn add_parser() {
    let parser = build_parser();
    assert_success!(
        parser,
        "1 + 2",
        &list(vec![leaf("1"), leaf("+"), leaf("2")])
    );
    assert_success!(
        parser,
        "1 + 2 + 3",
        &list(vec![
            list(vec![leaf("1"), leaf("+"), leaf("2")]),
            leaf("+"),
            leaf("3"),
        ])
    );
}

#[gtest]
fn add_evaluator() {
    let evaluator = build_evaluator();
    assert_evaluates_to!(evaluator, "1 + 2", 3.0);
    assert_evaluates_to!(evaluator, "2 + 1", 3.0);
    assert_evaluates_to!(evaluator, "1 + 2.3", 3.3);
    assert_evaluates_to!(evaluator, "2.3 + 1", 3.3);
    assert_evaluates_to!(evaluator, "1 + -2", -1.0);
    assert_evaluates_to!(evaluator, "-2 + 1", -1.0);
}

#[gtest]
fn add_evaluator_many() {
    let evaluator = build_evaluator();
    assert_evaluates_to!(evaluator, "1", 1.0);
    assert_evaluates_to!(evaluator, "1 + 2", 3.0);
    assert_evaluates_to!(evaluator, "1 + 2 + 3", 6.0);
    assert_evaluates_to!(evaluator, "1 + 2 + 3 + 4", 10.0);
    assert_evaluates_to!(evaluator, "1 + 2 + 3 + 4 + 5", 15.0);
}

#[gtest]
fn add_error() {
    let evaluator = build_evaluator();
    assert_failure!(evaluator, "1 +", "end of input expected", 2);
    assert_failure!(evaluator, "1 + 2 +", "end of input expected", 6);
}

// --- sub ---

#[gtest]
fn sub_parser() {
    let parser = build_parser();
    assert_success!(
        parser,
        "1 - 2",
        &list(vec![leaf("1"), leaf("-"), leaf("2")])
    );
    assert_success!(
        parser,
        "1 - 2 - 3",
        &list(vec![
            list(vec![leaf("1"), leaf("-"), leaf("2")]),
            leaf("-"),
            leaf("3"),
        ])
    );
}

#[gtest]
fn sub_evaluator() {
    let evaluator = build_evaluator();
    assert_evaluates_to!(evaluator, "1 - 2", -1.0);
    assert_evaluates_to!(evaluator, "1.2 - 1.2", 0.0);
    assert_evaluates_to!(evaluator, "1 - -2", 3.0);
    assert_evaluates_to!(evaluator, "-1 - -2", 1.0);
}

#[gtest]
fn sub_evaluator_many() {
    let evaluator = build_evaluator();
    assert_evaluates_to!(evaluator, "1", 1.0);
    assert_evaluates_to!(evaluator, "1 - 2", -1.0);
    assert_evaluates_to!(evaluator, "1 - 2 - 3", -4.0);
    assert_evaluates_to!(evaluator, "1 - 2 - 3 - 4", -8.0);
    assert_evaluates_to!(evaluator, "1 - 2 - 3 - 4 - 5", -13.0);
}

#[gtest]
fn sub_error() {
    let evaluator = build_evaluator();
    assert_failure!(evaluator, "1 -", "end of input expected", 2);
    assert_failure!(evaluator, "1 - 2 -", "end of input expected", 6);
}

// --- mul ---

#[gtest]
fn mul_parser() {
    let parser = build_parser();
    assert_success!(
        parser,
        "1 * 2",
        &list(vec![leaf("1"), leaf("*"), leaf("2")])
    );
    assert_success!(
        parser,
        "1 * 2 * 3",
        &list(vec![
            list(vec![leaf("1"), leaf("*"), leaf("2")]),
            leaf("*"),
            leaf("3"),
        ])
    );
}

#[gtest]
fn mul_evaluator() {
    let evaluator = build_evaluator();
    assert_evaluates_to!(evaluator, "2 * 3", 6.0);
    assert_evaluates_to!(evaluator, "2 * -4", -8.0);
}

#[gtest]
fn mul_evaluator_many() {
    let evaluator = build_evaluator();
    assert_evaluates_to!(evaluator, "1 * 2", 2.0);
    assert_evaluates_to!(evaluator, "1 * 2 * 3", 6.0);
    assert_evaluates_to!(evaluator, "1 * 2 * 3 * 4", 24.0);
    assert_evaluates_to!(evaluator, "1 * 2 * 3 * 4 * 5", 120.0);
}

#[gtest]
fn mul_error() {
    let evaluator = build_evaluator();
    assert_failure!(evaluator, "1 *", "end of input expected", 2);
    assert_failure!(evaluator, "1 * 2 *", "end of input expected", 6);
}

// --- div ---

#[gtest]
fn div_parser() {
    let parser = build_parser();
    assert_success!(
        parser,
        "1 / 2",
        &list(vec![leaf("1"), leaf("/"), leaf("2")])
    );
    assert_success!(
        parser,
        "1 / 2 / 3",
        &list(vec![
            list(vec![leaf("1"), leaf("/"), leaf("2")]),
            leaf("/"),
            leaf("3"),
        ])
    );
}

#[gtest]
fn div_evaluator() {
    let evaluator = build_evaluator();
    assert_evaluates_to!(evaluator, "12 / 3", 4.0);
    assert_evaluates_to!(evaluator, "-16 / -4", 4.0);
}

#[gtest]
fn div_evaluator_many() {
    let evaluator = build_evaluator();
    assert_evaluates_to!(evaluator, "100 / 2", 50.0);
    assert_evaluates_to!(evaluator, "100 / 2 / 2", 25.0);
    assert_evaluates_to!(evaluator, "100 / 2 / 2 / 5", 5.0);
    assert_evaluates_to!(evaluator, "100 / 2 / 2 / 5 / 5", 1.0);
}

#[gtest]
fn div_error() {
    let evaluator = build_evaluator();
    assert_failure!(evaluator, "1 /", "end of input expected", 2);
    assert_failure!(evaluator, "1 / 2 /", "end of input expected", 6);
}

// --- pow ---

#[gtest]
fn pow_parser() {
    let parser = build_parser();
    assert_success!(
        parser,
        "1 ^ 2",
        &list(vec![leaf("1"), leaf("^"), leaf("2")])
    );
    assert_success!(
        parser,
        "1 ^ 2 ^ 3",
        &list(vec![
            leaf("1"),
            leaf("^"),
            list(vec![leaf("2"), leaf("^"), leaf("3")]),
        ])
    );
    assert_success!(
        parser,
        "-1 ^ 2",
        &list(vec![leaf("-"), list(vec![leaf("1"), leaf("^"), leaf("2")])])
    );
    assert_success!(
        parser,
        "(-1) ^ 2",
        &list(vec![
            list(vec![leaf("("), list(vec![leaf("-"), leaf("1")]), leaf(")")]),
            leaf("^"),
            leaf("2"),
        ])
    );
    assert_success!(
        parser,
        "2 ^ -3",
        &list(vec![leaf("2"), leaf("^"), list(vec![leaf("-"), leaf("3")])])
    );
    assert_success!(
        parser,
        "2 ^ -3 ^ 2",
        &list(vec![
            leaf("2"),
            leaf("^"),
            list(vec![leaf("-"), list(vec![leaf("3"), leaf("^"), leaf("2")])]),
        ])
    );
}

#[gtest]
fn pow_evaluator() {
    let evaluator = build_evaluator();
    assert_evaluates_to!(evaluator, "2 ^ 3", 8.0);
    assert_evaluates_to!(evaluator, "-2 ^ 2", -4.0);
    assert_evaluates_to!(evaluator, "(-2) ^ 2", 4.0);
    assert_evaluates_to!(evaluator, "-2 ^ 3", -8.0);
    assert_evaluates_to!(evaluator, "(-2) ^ 3", -8.0);
    assert_evaluates_to!(evaluator, "-2 ^ (-3)", -0.125);
    assert_evaluates_to!(evaluator, "(-2) ^ (-3)", -0.125);
    assert_evaluates_to!(evaluator, "2 ^ -3", 0.125);
    assert_evaluates_to!(evaluator, "-2 ^ -3", -0.125);
    assert_evaluates_to!(evaluator, "2 ^ --3", 8.0);
    assert_evaluates_to!(evaluator, "2 ^ -2 ^ 3", 2f64.powi(-8));
}

#[gtest]
fn pow_evaluator_many() {
    let evaluator = build_evaluator();
    assert_evaluates_to!(evaluator, "4 ^ 3", 64.0);
    assert_evaluates_to!(evaluator, "4 ^ 3 ^ 2", 262144.0);
    assert_evaluates_to!(evaluator, "4 ^ 3 ^ 2 ^ 1", 262144.0);
    assert_evaluates_to!(evaluator, "4 ^ 3 ^ 2 ^ 1 ^ 0", 262144.0);
}

#[gtest]
fn pow_error() {
    let evaluator = build_evaluator();
    assert_failure!(evaluator, "1 ^", "end of input expected", 2);
    assert_failure!(evaluator, "1 ^ 2 ^", "end of input expected", 6);
    assert_failure!(evaluator, "2 ^ -", "end of input expected", 2);
}

// --- parens ---

#[gtest]
fn parens_parser() {
    let parser = build_parser();
    assert_success!(parser, "(1)", &list(vec![leaf("("), leaf("1"), leaf(")")]));
    assert_success!(
        parser,
        "(1 + 2)",
        &list(vec![
            leaf("("),
            list(vec![leaf("1"), leaf("+"), leaf("2")]),
            leaf(")"),
        ])
    );
    assert_success!(
        parser,
        "((1))",
        &list(vec![
            leaf("("),
            list(vec![leaf("("), leaf("1"), leaf(")")]),
            leaf(")"),
        ])
    );
    assert_success!(
        parser,
        "((1 + 2))",
        &list(vec![
            leaf("("),
            list(vec![
                leaf("("),
                list(vec![leaf("1"), leaf("+"), leaf("2")]),
                leaf(")"),
            ]),
            leaf(")"),
        ])
    );
    assert_success!(
        parser,
        "2 * (3 + 4)",
        &list(vec![
            leaf("2"),
            leaf("*"),
            list(vec![
                leaf("("),
                list(vec![leaf("3"), leaf("+"), leaf("4")]),
                leaf(")"),
            ]),
        ])
    );
    assert_success!(
        parser,
        "(2 + 3) * 4",
        &list(vec![
            list(vec![
                leaf("("),
                list(vec![leaf("2"), leaf("+"), leaf("3")]),
                leaf(")"),
            ]),
            leaf("*"),
            leaf("4"),
        ])
    );
    assert_success!(
        parser,
        "6 / (2 + 4)",
        &list(vec![
            leaf("6"),
            leaf("/"),
            list(vec![
                leaf("("),
                list(vec![leaf("2"), leaf("+"), leaf("4")]),
                leaf(")"),
            ]),
        ])
    );
    assert_success!(
        parser,
        "(2 + 6) / 2",
        &list(vec![
            list(vec![
                leaf("("),
                list(vec![leaf("2"), leaf("+"), leaf("6")]),
                leaf(")"),
            ]),
            leaf("/"),
            leaf("2"),
        ])
    );
}

#[gtest]
fn parens_evaluator() {
    let evaluator = build_evaluator();
    assert_evaluates_to!(evaluator, "(1)", 1.0);
    assert_evaluates_to!(evaluator, "(1 + 2)", 3.0);
    assert_evaluates_to!(evaluator, "((1))", 1.0);
    assert_evaluates_to!(evaluator, "((1 + 2))", 3.0);
    assert_evaluates_to!(evaluator, "2 * (3 + 4)", 14.0);
    assert_evaluates_to!(evaluator, "(2 + 3) * 4", 20.0);
    assert_evaluates_to!(evaluator, "6 / (2 + 4)", 1.0);
    assert_evaluates_to!(evaluator, "(2 + 6) / 2", 4.0);
}

#[gtest]
fn parens_error() {
    let evaluator = build_evaluator();
    assert_failure!(evaluator, "(", "number expected", 0);
    assert_failure!(evaluator, "()", "number expected", 0);
    assert_failure!(evaluator, "(1", "number expected", 0);
    assert_failure!(evaluator, "((", "number expected", 0);
    assert_failure!(evaluator, "((2", "number expected", 0);
    assert_failure!(evaluator, "((2)", "number expected", 0);
}

// --- sqrt ---

#[gtest]
fn sqrt_parser() {
    let parser = build_parser();
    assert_success!(
        parser,
        "sqrt(4)",
        &list(vec![leaf("sqrt("), leaf("4"), leaf(")")])
    );
    assert_success!(
        parser,
        "sqrt(1 + 3)",
        &list(vec![
            leaf("sqrt("),
            list(vec![leaf("1"), leaf("+"), leaf("3")]),
            leaf(")"),
        ])
    );
    assert_success!(
        parser,
        "1 + sqrt(16)",
        &list(vec![
            leaf("1"),
            leaf("+"),
            list(vec![leaf("sqrt("), leaf("16"), leaf(")")]),
        ])
    );
    assert_success!(
        parser,
        "sqrt(sqrt(16))",
        &list(vec![
            leaf("sqrt("),
            list(vec![leaf("sqrt("), leaf("16"), leaf(")")]),
            leaf(")"),
        ])
    );
}

#[gtest]
fn sqrt_evaluator() {
    let evaluator = build_evaluator();
    assert_evaluates_to!(evaluator, "sqrt(4)", 2.0);
    assert_evaluates_to!(evaluator, "sqrt(1 + 3)", 2.0);
    assert_evaluates_to!(evaluator, "1 + sqrt(16)", 5.0);
    assert_evaluates_to!(evaluator, "sqrt(sqrt(16))", 2.0);
}

#[gtest]
fn sqrt_error() {
    let evaluator = build_evaluator();
    assert_failure!(evaluator, "sqrt(", "number expected", 0);
    assert_failure!(evaluator, "sqrt()", "number expected", 0);
    assert_failure!(evaluator, "sqrt(1", "number expected", 0);
    assert_failure!(evaluator, "sqrt(sqrt(", "number expected", 0);
    assert_failure!(evaluator, "sqrt(sqrt(1", "number expected", 0);
    assert_failure!(evaluator, "sqrt(sqrt(1)", "number expected", 0);
}

// --- postfix add ---

#[gtest]
fn postfix_add_parser() {
    let parser = build_parser();
    assert_success!(parser, "0++", &list(vec![leaf("0"), leaf("++")]));
    assert_success!(
        parser,
        "0++++",
        &list(vec![list(vec![leaf("0"), leaf("++")]), leaf("++")])
    );
    assert_success!(
        parser,
        "0++++++",
        &list(vec![
            list(vec![list(vec![leaf("0"), leaf("++")]), leaf("++")]),
            leaf("++"),
        ])
    );
    assert_success!(
        parser,
        "0+++1",
        &list(vec![
            list(vec![leaf("0"), leaf("++")]),
            leaf("+"),
            leaf("1"),
        ])
    );
    assert_success!(
        parser,
        "0+++++1",
        &list(vec![
            list(vec![list(vec![leaf("0"), leaf("++")]), leaf("++")]),
            leaf("+"),
            leaf("1"),
        ])
    );
    assert_success!(
        parser,
        "0+++++++1",
        &list(vec![
            list(vec![
                list(vec![list(vec![leaf("0"), leaf("++")]), leaf("++")]),
                leaf("++"),
            ]),
            leaf("+"),
            leaf("1"),
        ])
    );
}

#[gtest]
fn postfix_add_evaluator() {
    let evaluator = build_evaluator();
    assert_evaluates_to!(evaluator, "0++", 1.0);
    assert_evaluates_to!(evaluator, "0++++", 2.0);
    assert_evaluates_to!(evaluator, "0++++++", 3.0);
    assert_evaluates_to!(evaluator, "0+++1", 2.0);
    assert_evaluates_to!(evaluator, "0+++++1", 3.0);
    assert_evaluates_to!(evaluator, "0+++++++1", 4.0);
}

#[gtest]
fn postfix_add_error() {
    let evaluator = build_evaluator();
    assert_failure!(evaluator, "++", "number expected", 0);
    assert_failure!(evaluator, "0+++", "end of input expected", 3);
}

// --- postfix sub ---

#[gtest]
fn postfix_sub_parser() {
    let parser = build_parser();
    assert_success!(parser, "0--", &list(vec![leaf("0"), leaf("--")]));
    assert_success!(
        parser,
        "0----",
        &list(vec![list(vec![leaf("0"), leaf("--")]), leaf("--")])
    );
    assert_success!(
        parser,
        "0------",
        &list(vec![
            list(vec![list(vec![leaf("0"), leaf("--")]), leaf("--")]),
            leaf("--"),
        ])
    );
    assert_success!(
        parser,
        "0---1",
        &list(vec![
            list(vec![leaf("0"), leaf("--")]),
            leaf("-"),
            leaf("1"),
        ])
    );
    assert_success!(
        parser,
        "0-----1",
        &list(vec![
            list(vec![list(vec![leaf("0"), leaf("--")]), leaf("--")]),
            leaf("-"),
            leaf("1"),
        ])
    );
    assert_success!(
        parser,
        "0-------1",
        &list(vec![
            list(vec![
                list(vec![list(vec![leaf("0"), leaf("--")]), leaf("--")]),
                leaf("--"),
            ]),
            leaf("-"),
            leaf("1"),
        ])
    );
}

#[gtest]
fn postfix_sub_evaluator() {
    let evaluator = build_evaluator();
    assert_evaluates_to!(evaluator, "1--", 0.0);
    assert_evaluates_to!(evaluator, "2----", 0.0);
    assert_evaluates_to!(evaluator, "3------", 0.0);
    assert_evaluates_to!(evaluator, "2---1", 0.0);
    assert_evaluates_to!(evaluator, "3-----1", 0.0);
    assert_evaluates_to!(evaluator, "4-------1", 0.0);
}

#[gtest]
fn postfix_sub_error() {
    let evaluator = build_evaluator();
    assert_failure!(evaluator, "--", "number expected", 2);
    assert_failure!(evaluator, "0---", "end of input expected", 3);
}

// --- negate ---

#[gtest]
fn negate_parser() {
    let parser = build_parser();
    assert_success!(parser, "1", &leaf("1"));
    assert_success!(parser, "-1", &list(vec![leaf("-"), leaf("1")]));
    assert_success!(
        parser,
        "--1",
        &list(vec![leaf("-"), list(vec![leaf("-"), leaf("1")])])
    );
    assert_success!(
        parser,
        "---1",
        &list(vec![
            leaf("-"),
            list(vec![leaf("-"), list(vec![leaf("-"), leaf("1")])]),
        ])
    );
}

#[gtest]
fn negate_evaluator() {
    let evaluator = build_evaluator();
    assert_evaluates_to!(evaluator, "1", 1.0);
    assert_evaluates_to!(evaluator, "-1", -1.0);
    assert_evaluates_to!(evaluator, "--1", 1.0);
    assert_evaluates_to!(evaluator, "---1", -1.0);
}

#[gtest]
fn negate_error() {
    let evaluator = build_evaluator();
    assert_failure!(evaluator, "-", "number expected", 1);
    assert_failure!(evaluator, "--", "number expected", 2);
    assert_failure!(evaluator, "+2", "number expected", 0);
}

// --- number ---

#[gtest]
fn number_parser() {
    let parser = build_parser();
    assert_success!(parser, "0", &leaf("0"));
    assert_success!(parser, "0.1", &leaf("0.1"));
    assert_success!(parser, "-1", &list(vec![leaf("-"), leaf("1")]));
}

#[gtest]
fn number_evaluator() {
    let evaluator = build_evaluator();
    assert_evaluates_to!(evaluator, "0", 0.0);
    assert_evaluates_to!(evaluator, "0.0", 0.0);
    assert_evaluates_to!(evaluator, "1", 1.0);
    assert_evaluates_to!(evaluator, "1.2", 1.2);
    assert_evaluates_to!(evaluator, "34", 34.0);
    assert_evaluates_to!(evaluator, "34.7", 34.7);
    assert_evaluates_to!(evaluator, "56.78", 56.78);
}

#[gtest]
fn number_error() {
    let evaluator = build_evaluator();
    assert_failure!(evaluator, "", "number expected", 0);
    assert_failure!(evaluator, "-", "number expected", 1);
    assert_failure!(evaluator, "(", "number expected", 0);
    assert_failure!(evaluator, "0.", "end of input expected", 1);
}

// --- priority ---

#[gtest]
fn priority_parser() {
    let parser = build_parser();
    assert_success!(
        parser,
        "2 * 3 + 4",
        &list(vec![
            list(vec![leaf("2"), leaf("*"), leaf("3")]),
            leaf("+"),
            leaf("4"),
        ])
    );
    assert_success!(
        parser,
        "2 + 3 * 4",
        &list(vec![
            leaf("2"),
            leaf("+"),
            list(vec![leaf("3"), leaf("*"), leaf("4")]),
        ])
    );
    assert_success!(
        parser,
        "-2 ^ 2",
        &list(vec![leaf("-"), list(vec![leaf("2"), leaf("^"), leaf("2")])])
    );
    assert_success!(
        parser,
        "(-2) ^ 2",
        &list(vec![
            list(vec![leaf("("), list(vec![leaf("-"), leaf("2")]), leaf(")")]),
            leaf("^"),
            leaf("2"),
        ])
    );
    assert_success!(
        parser,
        "2 ^ -3 * 4",
        &list(vec![
            list(vec![leaf("2"), leaf("^"), list(vec![leaf("-"), leaf("3")])]),
            leaf("*"),
            leaf("4"),
        ])
    );
    assert_success!(
        parser,
        "2 ^ -3++",
        &list(vec![
            leaf("2"),
            leaf("^"),
            list(vec![leaf("-"), list(vec![leaf("3"), leaf("++")])]),
        ])
    );
    assert_success!(
        parser,
        "2 ^ 3 ^ -4 ^ 5 ^ -6",
        &list(vec![
            leaf("2"),
            leaf("^"),
            list(vec![
                leaf("3"),
                leaf("^"),
                list(vec![
                    leaf("-"),
                    list(vec![
                        leaf("4"),
                        leaf("^"),
                        list(vec![leaf("5"), leaf("^"), list(vec![leaf("-"), leaf("6")])]),
                    ]),
                ]),
            ]),
        ])
    );
}

#[gtest]
fn priority_evaluator() {
    let evaluator = build_evaluator();
    assert_evaluates_to!(evaluator, "2 * 3 + 4", 10.0);
    assert_evaluates_to!(evaluator, "2 + 3 * 4", 14.0);
    assert_evaluates_to!(evaluator, "6 / 3 + 4", 6.0);
    assert_evaluates_to!(evaluator, "2 + 6 / 2", 5.0);
    assert_evaluates_to!(evaluator, "-2 ^ 2", -4.0);
    assert_evaluates_to!(evaluator, "(-2) ^ 2", 4.0);
    assert_evaluates_to!(evaluator, "2 ^ -3 * 4", 0.5);
    assert_evaluates_to!(evaluator, "2 ^ -3++", 0.0625);
    assert_evaluates_to!(evaluator, "-2++", -3.0);
    assert_evaluates_to!(evaluator, "(-2)++", -1.0);
}

#[gtest]
fn priority_multiple_prefix_levels() {
    let mut builder: ExpressionBuilder<Node> = ExpressionBuilder::new();
    builder.primitive(digit().trim().map(leaf));
    builder.wrapper(char('(').trim(), char(')').trim(), |_, v, _| v);
    builder
        .group()
        .prefix(char('~').trim(), |op, a| list(vec![leaf(op), a.clone()]));
    builder.group().right(char('^').trim(), |a, op, b| {
        list(vec![a.clone(), leaf(op), b.clone()])
    });
    builder
        .group()
        .prefix(char('-').trim(), |op, a| list(vec![leaf(op), a.clone()]));
    let parser = Rc::new(builder.build().end());

    expect_that!(lint(&parser), is_empty());
    assert_success!(
        parser,
        "~2 ^ 3",
        &list(vec![list(vec![leaf("~"), leaf("2")]), leaf("^"), leaf("3"),])
    );
    assert_success!(
        parser,
        "-2 ^ 3",
        &list(vec![leaf("-"), list(vec![leaf("2"), leaf("^"), leaf("3")]),])
    );
    assert_success!(
        parser,
        "2 ^ ~3 ^ 4",
        &list(vec![
            leaf("2"),
            leaf("^"),
            list(vec![list(vec![leaf("~"), leaf("3")]), leaf("^"), leaf("4"),]),
        ])
    );
    assert_success!(
        parser,
        "2 ^ -3 ^ 4",
        &list(vec![
            leaf("2"),
            leaf("^"),
            list(vec![leaf("-"), list(vec![leaf("3"), leaf("^"), leaf("4")]),]),
        ])
    );
    assert_success!(
        parser,
        "-~2",
        &list(vec![leaf("-"), list(vec![leaf("~"), leaf("2")])])
    );
    assert_fails_at!(parser, "~-2 ^ 3", 1);
    assert_success!(
        parser,
        "~(-2 ^ 3)",
        &list(vec![
            leaf("~"),
            list(vec![leaf("-"), list(vec![leaf("2"), leaf("^"), leaf("3")]),]),
        ])
    );
}

#[gtest]
fn priority_same_group_prefixes_below_right() {
    let mut builder: ExpressionBuilder<Node> = ExpressionBuilder::new();
    builder.primitive(digit().trim().map(leaf));
    builder.group().right(char('^').trim(), |a, op, b| {
        list(vec![a.clone(), leaf(op), b.clone()])
    });
    {
        let group = builder.group();
        group.prefix(char('~').trim(), |op, a| list(vec![leaf(op), a.clone()]));
        group.prefix(char('-').trim(), |op, a| list(vec![leaf(op), a.clone()]));
    }
    let parser = Rc::new(builder.build().end());

    expect_that!(lint(&parser), is_empty());
    assert_success!(
        parser,
        "~-2 ^ 3",
        &list(vec![
            leaf("~"),
            list(vec![leaf("-"), list(vec![leaf("2"), leaf("^"), leaf("3")]),]),
        ])
    );
    assert_success!(
        parser,
        "2 ^ ~-3 ^ 4",
        &list(vec![
            leaf("2"),
            leaf("^"),
            list(vec![
                leaf("~"),
                list(vec![leaf("-"), list(vec![leaf("3"), leaf("^"), leaf("4")]),]),
            ]),
        ])
    );
}

#[gtest]
fn priority_left_above_prefix() {
    let mut builder: ExpressionBuilder<String> = ExpressionBuilder::new();
    builder.primitive(digit().map(|c| c.to_string()));
    builder
        .group()
        .left(char('*'), |a, op, b| format!("({a}{op}{b})"));
    builder
        .group()
        .prefix(char('-'), |op, a: &String| format!("({op}{a})"));
    builder
        .group()
        .left(char('+'), |a, op, b| format!("({a}{op}{b})"));
    let parser = Rc::new(builder.build().end());

    expect_that!(lint(&parser), is_empty());
    assert_success!(parser, "-2*3", "(-(2*3))");
    assert_success!(parser, "2*-3", "(2*(-3))");
    assert_success!(parser, "2*3*-4", "((2*3)*(-4))");
    assert_success!(parser, "2*-3*4", "(2*(-(3*4)))");
    assert_success!(parser, "1+2*-3*4+5", "((1+(2*(-(3*4))))+5)");
    assert_fails_at!(parser, "2*-", 1);
}

#[gtest]
fn priority_interleaved_infix_and_prefix_groups() {
    let mut builder: ExpressionBuilder<String> = ExpressionBuilder::new();
    builder.primitive(digit().map(|c| c.to_string()));
    builder
        .group()
        .right(char('^'), |a, op, b| format!("({a}{op}{b})"));
    builder
        .group()
        .left(char('*'), |a, op, b| format!("({a}{op}{b})"));
    builder
        .group()
        .prefix(char('-'), |op, a: &String| format!("({op}{a})"));
    builder
        .group()
        .right(char('='), |a, op, b| format!("({a}{op}{b})"));
    builder
        .group()
        .prefix(char('~'), |op, a: &String| format!("({op}{a})"));
    let parser = Rc::new(builder.build().end());

    expect_that!(lint(&parser), is_empty());
    expect_that!(nested_choices(&parser), is_empty());
    assert_success!(parser, "2^-3*4", "(2^(-(3*4)))");
    assert_success!(parser, "2*~3=4", "(2*(~(3=4)))");
    assert_success!(parser, "2^-3=~4", "((2^(-3))=(~4))");
    assert_success!(parser, "2^~-3^4", "(2^(~(-(3^4))))");
    assert_success!(parser, "-2^~3=4", "(-(2^(~(3=4))))");
}

#[gtest]
fn priority_same_group_right_and_left_above_prefix() {
    let mut builder: ExpressionBuilder<String> = ExpressionBuilder::new();
    builder.primitive(digit().map(|c| c.to_string()));
    {
        let group = builder.group();
        group.right(char('^'), |a, op, b| format!("({a}{op}{b})"));
        group.left(char('*'), |a, op, b| format!("({a}{op}{b})"));
    }
    builder
        .group()
        .prefix(char('-'), |op, a: &String| format!("({op}{a})"));
    let parser = Rc::new(builder.build().end());

    expect_that!(lint(&parser), is_empty());
    assert_success!(parser, "2*3^-4", "(2*(3^(-4)))");
    assert_success!(parser, "2^-3*4", "(2^(-(3*4)))");
    assert_success!(parser, "2*-3^4", "(2*(-(3^4)))");
}

#[gtest]
fn priority_same_group_prefixes_postfix_right_and_left() {
    let mut builder: ExpressionBuilder<String> = ExpressionBuilder::new();
    builder.primitive(letter().map(|c| c.to_string()));
    {
        let group = builder.group();
        group.prefix(char('!'), |op, v: &String| format!("{op}({v})"));
        group.prefix(char('~'), |op, v: &String| format!("{op}({v})"));
        group.postfix(char('?'), |v: &String, op| format!("({v}){op}"));
        group.right(char('^'), |a, op, b| format!("({a}{op}{b})"));
        group.left(char('+'), |a, op, b| format!("({a}{op}{b})"));
    }
    let parser = Rc::new(builder.build().end());

    expect_that!(lint(&parser), is_empty());
    assert_success!(parser, "!~a?", "(!(~(a)))?");
    assert_success!(parser, "~!a^!b", "(~(!(a))^!(b))");
    assert_success!(parser, "a+!~b^~c?", "(a+(!(~(b))^(~(c))?))");
}

// --- stratification with intermediate groups ---

#[gtest]
fn stratification_postfix_postfix_prefix() {
    let mut builder: ExpressionBuilder<String> = ExpressionBuilder::new();
    builder.primitive(letter().map(|c| c.to_string()));
    builder
        .group()
        .postfix(char('!'), |v: &String, op| format!("({v}{op})"));
    builder
        .group()
        .postfix(char('?'), |v: &String, op| format!("({v}{op})"));
    builder
        .group()
        .prefix(char('-'), |op, v: &String| format!("({op}{v})"));
    let parser = Rc::new(builder.build().end());

    expect_that!(lint(&parser), is_empty());
    assert_success!(parser, "-a!?", "(-((a!)?))");
    assert_fails_at!(parser, "a?!", 2);
    assert_fails_at!(parser, "-a?!", 3);
}

#[gtest]
fn stratification_right_postfix_prefix() {
    let mut builder: ExpressionBuilder<String> = ExpressionBuilder::new();
    builder.primitive(digit().map(|c| c.to_string()));
    builder
        .group()
        .right(char('^'), |a, op, b| format!("({a}{op}{b})"));
    builder
        .group()
        .postfix(char('!'), |v: &String, op| format!("({v}{op})"));
    builder
        .group()
        .prefix(char('-'), |op, v: &String| format!("({op}{v})"));
    let parser = Rc::new(builder.build().end());

    expect_that!(lint(&parser), is_empty());
    assert_fails_at!(parser, "2!^3", 2);
    assert_fails_at!(parser, "-2!^3", 3);
    assert_success!(parser, "2^-3!", "(2^(-(3!)))");
    assert_fails_at!(parser, "2^-3!^4", 5);
}

#[gtest]
fn stratification_left_postfix_prefix() {
    let mut builder: ExpressionBuilder<String> = ExpressionBuilder::new();
    builder.primitive(digit().map(|c| c.to_string()));
    builder
        .group()
        .left(char('*'), |a, op, b| format!("({a}{op}{b})"));
    builder
        .group()
        .postfix(char('!'), |v: &String, op| format!("({v}{op})"));
    builder
        .group()
        .prefix(char('-'), |op, v: &String| format!("({op}{v})"));
    let parser = Rc::new(builder.build().end());

    expect_that!(lint(&parser), is_empty());
    assert_fails_at!(parser, "2!*3", 2);
    assert_fails_at!(parser, "-2!*3", 3);
    assert_success!(parser, "2*-3!", "(2*(-(3!)))");
    assert_fails_at!(parser, "2*-3!*4", 5);
}

#[gtest]
fn stratification_right_optional_prefix() {
    let mut builder: ExpressionBuilder<String> = ExpressionBuilder::new();
    builder.primitive(digit().map(|c| c.to_string()));
    builder
        .group()
        .right(char('^'), |a, op, b| format!("({a}{op}{b})"));
    builder.group().optional("0".to_string());
    builder
        .group()
        .prefix(char('-'), |op, v: &String| format!("({op}{v})"));
    let parser = builder.build().end();

    assert_fails_at!(parser, "^2", 0);
    assert_fails_at!(parser, "-^2", 1);
    assert_success!(parser, "-", "(-0)");
    assert_success!(parser, "2^-", "(2^(-0))");
}

// --- backward compatibility ---

#[gtest]
fn compatibility_overlapping_prefixes_keep_outer_precedence() {
    let mut builder: ExpressionBuilder<String> = ExpressionBuilder::new();
    builder.primitive(digit().map(|c| c.to_string()));
    builder
        .group()
        .prefix(char('-'), |_, v: &String| format!("neg({v})"));
    builder
        .group()
        .prefix(string("--"), |_, v: &String| format!("dec({v})"));
    let parser = builder.build().end();

    assert_success!(parser, "-1", "neg(1)");
    assert_success!(parser, "--1", "dec(1)");
    assert_success!(parser, "---1", "dec(neg(1))");
}

#[gtest]
fn compatibility_signed_number_literal_workaround() {
    let mut builder: ExpressionBuilder<String> = ExpressionBuilder::new();
    builder.primitive(
        seq2(char('-').opt(), digit())
            .input()
            .map(|s| format!("Num({s})")),
    );
    builder.primitive(char('x').map(|c| format!("Var({c})")));
    builder
        .group()
        .right(char('^'), |l, _, r| format!("Pow({l},{r})"));
    builder
        .group()
        .prefix(char('-'), |_, v: &String| format!("Neg({v})"));
    let parser = builder.build().end();

    assert_success!(parser, "-2", "Neg(Num(2))");
    assert_success!(parser, "-2^3", "Neg(Pow(Num(2),Num(3)))");
    assert_success!(parser, "2^-3", "Pow(Num(2),Num(-3))");
    assert_success!(parser, "2^-3^2", "Pow(Num(2),Pow(Num(-3),Num(2)))");
    assert_success!(parser, "2^-x^2", "Pow(Num(2),Neg(Pow(Var(x),Num(2))))");
}

#[gtest]
fn compatibility_negation_in_the_exponent_operator_workaround() {
    let mut builder: ExpressionBuilder<String> = ExpressionBuilder::new();
    builder.primitive(digit().map(|c| c.to_string()));
    builder.group().right(
        seq2(char('^'), char('-').star()),
        |l, op: &(char, Vec<char>), r: &String| {
            let right = op.1.iter().fold(r.clone(), |v, _| format!("Neg({v})"));
            format!("Pow({l},{right})")
        },
    );
    builder
        .group()
        .prefix(char('-'), |_, v: &String| format!("Neg({v})"));
    let parser = builder.build().end();

    assert_success!(parser, "-2^3", "Neg(Pow(2,3))");
    assert_success!(parser, "2^-3", "Pow(2,Neg(3))");
    assert_success!(parser, "2^--3", "Pow(2,Neg(Neg(3)))");
    assert_success!(parser, "2^-3^2", "Pow(2,Neg(Pow(3,2)))");
}

#[gtest]
fn compatibility_failure_positions_with_trimmed_or_multi_token_prefixes() {
    let mut trimmed: ExpressionBuilder<String> = ExpressionBuilder::new();
    trimmed.primitive(digit().map(|c| c.to_string()));
    trimmed
        .group()
        .prefix(char('-').trim(), |_, v: &String| format!("(-{v})"));
    let parser = trimmed.build().end();
    assert_failure!(parser, "   x", "expected digit, but found ` `", 0);

    let mut multi_token: ExpressionBuilder<String> = ExpressionBuilder::new();
    multi_token.primitive(digit().map(|c| c.to_string()));
    multi_token
        .group()
        .prefix(seq2(char('-'), char('>')), |_, v: &String| {
            format!("(->{v})")
        });
    let parser = multi_token.build().end();
    assert_failure!(parser, "-1", "expected digit, but found `-`", 0);
}

// Upstream's version calls the deprecated `group.wrapper`, which forwards to `builder.wrapper`. We
// deleted `group.wrapper`, so this checks the same parsers built with `builder.wrapper`.
#[gtest]
fn compatibility_wrappers_with_a_lower_prefix() {
    let mut nested: ExpressionBuilder<String> = ExpressionBuilder::new();
    nested.primitive(digit().map(|c| c.to_string()));
    nested.wrapper(char('['), char(']'), |_, v: String, _| {
        format!("single({v})")
    });
    nested.wrapper(string("[["), string("]]"), |_, v: String, _| {
        format!("double({v})")
    });
    let parser = nested.build().end();
    assert_success!(parser, "[1]", "single(1)");
    assert_success!(parser, "[[1]]", "single(single(1))");

    let mut builder: ExpressionBuilder<String> = ExpressionBuilder::new();
    builder.primitive(digit().map(|c| c.to_string()));
    builder.wrapper(char('<'), char('>'), |_, v: String, _| format!("<{v}>"));
    builder
        .group()
        .right(char('^'), |l, _, r| format!("({l}^{r})"));
    builder.wrapper(char('('), char(')'), |_, v: String, _| format!("[{v}]"));
    builder
        .group()
        .prefix(char('-'), |_, v: &String| format!("(-{v})"));
    let parser = Rc::new(builder.build().end());

    expect_that!(nested_choices(&parser), is_empty());
    assert_success!(parser, "2^-(3)", "(2^(-[3]))");
    assert_success!(parser, "(1)^2", "([1]^2)");
    assert_success!(parser, "<1>^2", "(<1>^2)");
}

// --- builder ---

#[gtest]
#[should_panic(expected = "At least one primitive parser required")]
fn builder_empty() {
    let builder: ExpressionBuilder<String> = ExpressionBuilder::new();
    builder.build();
}

#[gtest]
#[should_panic(expected = "At least one primitive parser required")]
fn builder_no_primitive() {
    let mut builder: ExpressionBuilder<String> = ExpressionBuilder::new();
    builder.wrapper(char('('), char(')'), |_, v: String, _| format!("[{}]", v));
    builder.build();
}

// Upstream also checks that no `SettableParser` is left in the built parser. Ours keeps `loopback`,
// so these two check only the parse and the lints.
#[gtest]
fn builder_primitive_only_and_empty_group() {
    let mut primitive_only: ExpressionBuilder<String> = ExpressionBuilder::new();
    primitive_only.primitive(digit().map(|c| c.to_string()));
    let parser = primitive_only.build().end();
    assert_success!(parser, "5", "5");

    let mut empty_group: ExpressionBuilder<String> = ExpressionBuilder::new();
    empty_group.primitive(digit().map(|c| c.to_string()));
    let _ = empty_group.group();
    let parser = empty_group.build().end();
    assert_success!(parser, "5", "5");
}

#[gtest]
fn builder_wrapper_only() {
    let mut builder: ExpressionBuilder<String> = ExpressionBuilder::new();
    builder.primitive(digit().map(|c| c.to_string()));
    builder.wrapper(char('('), char(')'), |_, v: String, _| format!("[{v}]"));
    let parser = Rc::new(builder.build().end());
    let issues = linter(parser.clone(), ALL_LINTER_RULES);
    expect_that!(issues, is_empty());
    assert_success!(parser, "1", "1");
    assert_success!(parser, "((1))", "[[1]]");
}

#[gtest]
fn builder_loopback() {
    let mut builder: ExpressionBuilder<String> = ExpressionBuilder::new();
    let recursive = seq2(char('a'), builder.loopback.borrow()).input();
    builder.primitive(recursive);
    builder.primitive(char('b').map(|c| c.to_string()));
    let parser = builder.build();
    assert_success!(parser, "b", "b");
    assert_success!(parser, "ab", "ab");
    assert_success!(parser, "aab", "aab");
}

// Ported from upstream 114f3fb ('repeated build calls remain independent'). Dart calls `build()`
// twice on one builder; ours is used up by `build()` and can't be cloned, so a function sets up a
// new builder for each parser.
#[gtest]
fn builders_from_one_function_are_independent() {
    fn addition() -> ExpressionBuilder<String> {
        let mut builder = ExpressionBuilder::new();
        builder.primitive(digit().map(|c| c.to_string()));
        builder.wrapper(char('('), char(')'), |_, v: String, _| format!("({v})"));
        builder
            .group()
            .left(char('+'), |l, _, r| format!("[{l}+{r}]"));
        builder
    }

    let first = addition().build().end();
    let mut builder = addition();
    builder
        .group()
        .left(char('-'), |l, _, r| format!("[{l}-{r}]"));
    let second = builder.build().end();

    assert_success!(first, "1+2", "[1+2]");
    assert_success!(first, "(1+2)", "([1+2])");
    assert_that!(first.accept("1-2"), eq(false));
    assert_success!(second, "(1+2)-3", "[([1+2])-3]");
    assert_success!(second, "(1-2)+3", "[([1-2])+3]");
}

// Ported from upstream's 'loopback in operators across repeated build calls'. As above, a function
// sets up a new builder for each parser.
#[gtest]
fn builder_loopback_in_operators() {
    fn base() -> ExpressionBuilder<String> {
        let mut builder = ExpressionBuilder::new();
        builder.primitive(digit().map(|c| c.to_string()));
        let loopback = builder.loopback.borrow();
        builder.primitive(seq2(char('@'), loopback).map2(|_, v| format!("@({v})")));
        builder.wrapper(char('('), char(')'), |_, v: String, _| format!("({v})"));
        let index = seq3(char('['), builder.loopback.borrow(), char(']'));
        builder
            .group()
            .postfix(index, |a: &String, op: &(char, String, char)| {
                format!("{a}[{}]", op.1)
            });
        builder
            .group()
            .right(char('^'), |l, _, r| format!("({l}^{r})"));
        builder
            .group()
            .prefix(char('-'), |_, v: &String| format!("(-{v})"));
        builder
    }

    let first = Rc::new(base().build().end());
    let mut builder = base();
    builder
        .group()
        .left(char('+'), |l, _, r| format!("({l}+{r})"));
    let second = Rc::new(builder.build().end());

    expect_that!(lint(&first), is_empty());
    expect_that!(lint(&second), is_empty());
    assert_success!(first, "2^-@1[0]", "(2^(-@(1[0])))");
    assert_fails_at!(first, "1+2", 1);
    assert_success!(second, "1+2^-@1[0+1]", "(1+(2^(-@(1[(0+1)]))))");
}

// Ported from upstream's 'repeated build calls with prefix and right remain independent'.
#[gtest]
fn builders_with_prefix_and_right_are_independent() {
    fn base() -> ExpressionBuilder<Node> {
        let mut builder = ExpressionBuilder::new();
        builder.primitive(digit().map(leaf));
        builder.group().right(char('^'), |a, op, b| {
            list(vec![a.clone(), leaf(op), b.clone()])
        });
        builder
            .group()
            .prefix(char('-'), |op, a| list(vec![leaf(op), a.clone()]));
        builder
    }

    let first = base().build().end();
    let mut builder = base();
    builder.group().left(char('+'), |a, op, b| {
        list(vec![a.clone(), leaf(op), b.clone()])
    });
    let second = builder.build().end();

    assert_success!(
        first,
        "2^-3",
        &list(vec![leaf("2"), leaf("^"), list(vec![leaf("-"), leaf("3")]),])
    );
    assert_fails_at!(first, "1+2", 1);
    assert_success!(
        second,
        "1+2^-3",
        &list(vec![
            leaf("1"),
            leaf("+"),
            list(vec![leaf("2"), leaf("^"), list(vec![leaf("-"), leaf("3")]),]),
        ])
    );
}

// Upstream also checks that no `SettableParser` is left, which doesn't apply to ours.
#[gtest]
fn builder_prefix_only_with_wrapper() {
    let mut builder: ExpressionBuilder<Node> = ExpressionBuilder::new();
    builder.primitive(digit().map(leaf));
    builder.wrapper(char('('), char(')'), |l, v, r| {
        list(vec![leaf(l), v, leaf(r)])
    });
    builder
        .group()
        .prefix(char('-'), |op, a| list(vec![leaf(op), a.clone()]));
    let parser = Rc::new(builder.build().end());

    expect_that!(lint(&parser), is_empty());
    assert_success!(parser, "1", &leaf("1"));
    assert_success!(parser, "-1", &list(vec![leaf("-"), leaf("1")]));
    assert_success!(
        parser,
        "--1",
        &list(vec![leaf("-"), list(vec![leaf("-"), leaf("1")])])
    );
    assert_success!(
        parser,
        "-(-1)",
        &list(vec![
            leaf("-"),
            list(vec![leaf("("), list(vec![leaf("-"), leaf("1")]), leaf(")"),]),
        ])
    );
    assert_failure!(parser, "-", "expected digit, but reached end of input", 1);
}

#[gtest]
fn builder_epsilon_primitive() {
    let mut builder: ExpressionBuilder<String> = ExpressionBuilder::new();
    builder.primitive(none_of("()").map(|c| c.to_string()));
    builder.primitive(epsilon_with("*".to_string()));
    builder.wrapper(char('('), char(')'), |_, v: String, _| format!("[{}]", v));
    let parser = builder.build().end();
    assert_success!(parser, "", "*");
    assert_success!(parser, "a", "a");
    assert_success!(parser, "(a)", "[a]");
    assert_success!(parser, "((a))", "[[a]]");
    assert_success!(parser, "()", "[*]");
    assert_success!(parser, "(())", "[[*]]");
}

#[gtest]
fn builder_epsilon_left() {
    let mut builder: ExpressionBuilder<String> = ExpressionBuilder::new();
    builder.primitive(any().map(|c| c.to_string()));
    builder
        .group()
        .left(epsilon_with(()), |a: &String, _, b: &String| {
            format!("[{}{}]", a, b)
        });
    let parser = builder.build().end();
    assert_failure!(
        parser,
        "",
        "expected any character, but reached end of input",
        0
    );
    assert_success!(parser, "a", "a");
    assert_success!(parser, "ab", "[ab]");
    assert_success!(parser, "abc", "[[ab]c]");
    assert_success!(parser, "abcd", "[[[ab]c]d]");
}

#[gtest]
fn builder_epsilon_right() {
    let mut builder: ExpressionBuilder<String> = ExpressionBuilder::new();
    builder.primitive(any().map(|c| c.to_string()));
    builder
        .group()
        .right(epsilon_with(()), |a: &String, _, b: &String| {
            format!("[{}{}]", a, b)
        });
    let parser = builder.build().end();
    assert_failure!(
        parser,
        "",
        "expected any character, but reached end of input",
        0
    );
    assert_success!(parser, "a", "a");
    assert_success!(parser, "ab", "[ab]");
    assert_success!(parser, "abc", "[a[bc]]");
    assert_success!(parser, "abcd", "[a[b[cd]]]");
}

#[gtest]
fn builder_optional_basic() {
    let mut builder: ExpressionBuilder<String> = ExpressionBuilder::new();
    builder.primitive(digit().map(|c| c.to_string()));
    {
        let group = builder.group();
        group.optional("∅".to_string());
    }
    builder.wrapper(char('('), char(')'), |_, v: String, _| format!("({})", v));
    let parser = builder.build().end();
    assert_success!(parser, "", "∅");
    assert_success!(parser, "()", "(∅)");
    assert_success!(parser, "1", "1");
    assert_success!(parser, "(1)", "(1)");
}

#[gtest]
fn builder_optional_before_prefix() {
    let mut builder: ExpressionBuilder<String> = ExpressionBuilder::new();
    builder.primitive(digit().map(|c| c.to_string()));
    builder.group().optional("∅".to_string());
    builder
        .group()
        .prefix(char('-'), |_, v: &String| format!("(-{v})"));
    let parser = builder.build().end();

    assert_success!(parser, "", "∅");
    assert_success!(parser, "1", "1");
    assert_success!(parser, "-", "(-∅)");
    assert_success!(parser, "--", "(-(-∅))");
    assert_success!(parser, "-1", "(-1)");
}

#[gtest]
fn builder_optional_with_prefix_before_left() {
    let mut builder: ExpressionBuilder<String> = ExpressionBuilder::new();
    builder.primitive(digit().map(|c| c.to_string()));
    {
        let group = builder.group();
        group.prefix(char('-'), |_, v: &String| format!("(-{v})"));
        group.optional("∅".to_string());
    }
    builder
        .group()
        .left(char('+'), |l, _, r| format!("({l}+{r})"));
    let parser = builder.build().end();

    assert_success!(parser, "", "∅");
    assert_success!(parser, "1", "1");
    assert_fails_at!(parser, "-", 0);
    assert_success!(parser, "-1", "(-1)");
    assert_success!(parser, "+", "(∅+∅)");
    assert_success!(parser, "1+-2", "(1+(-2))");
}

#[gtest]
#[should_panic(expected = "At most one optional value expected")]
fn builder_optional_repeated() {
    let mut builder: ExpressionBuilder<String> = ExpressionBuilder::new();
    let group = builder.group();
    group.optional("foo".to_string());
    group.optional("bar".to_string());
}

// --- examples ---

#[gtest]
fn examples_regex() {
    let mut builder: ExpressionBuilder<String> = ExpressionBuilder::new();
    builder.primitive(none_of(")").map(|c| c.to_string()));
    builder.wrapper(char('('), char(')'), |_, v: String, _| format!("({})", v));
    {
        let group = builder.group();
        group.prefix(char('!'), |_, v: &String| format!("!({})", v));
        group.postfix(char('?'), |v: &String, _| format!("({})?", v));
        group.left(char('|'), |l: &String, _, r: &String| {
            format!("({}|{})", l, r)
        });
        group.right(char('&'), |l: &String, _, r: &String| {
            format!("({}&{})", l, r)
        });
    }
    {
        let group = builder.group();
        group.left(epsilon_with(()), |a: &String, _, b: &String| {
            format!("[{}{}]", a, b)
        });
        group.optional("∅".to_string());
    }
    let parser = builder.build().end();
    assert_success!(parser, "", "∅");
    assert_success!(parser, "a", "a");
    assert_success!(parser, "ab", "[ab]");
    assert_success!(parser, "abc", "[[ab]c]");
    assert_success!(parser, "a&b", "(a&b)");
    assert_success!(parser, "a&b&c", "(a&(b&c))");
    assert_success!(parser, "a|b", "(a|b)");
    assert_success!(parser, "a|b|c", "((a|b)|c)");
    assert_success!(parser, "a?", "(a)?");
    assert_success!(parser, "a??", "((a)?)?");
    assert_success!(parser, "!a", "!(a)");
    assert_success!(parser, "!!a", "!(!(a))");
    assert_success!(parser, "!a?", "(!(a))?");
    assert_success!(parser, "!a|b", "(!(a)|b)");
    assert_success!(parser, "a&!b", "(a&!(b))");
    assert_fails_at!(parser, "!", 0);
    assert_fails_at!(parser, "!!", 0);
    assert_fails_at!(parser, "(!)", 1);
    assert_fails_at!(parser, "a!", 1);
    assert_fails_at!(parser, "a|!", 2);
    assert_success!(parser, "()", "(∅)");
    assert_success!(parser, "(a)", "(a)");
    assert_success!(parser, "(ab)", "([ab])");
    assert_success!(parser, "(abc)", "([[ab]c])");
}

/// The builder for upstream's 'indexing' and 'indexing assignment' examples, without a prefix group.
fn indexing_builder() -> ExpressionBuilder<String> {
    let mut builder = ExpressionBuilder::new();
    builder.primitive(word().plus_string().trim());
    builder.primitive(
        builder
            .loopback
            .borrow()
            .star_sep(char(',').trim(), Trailing::Disallowed)
            .skip(char('[').trim(), char(']').trim())
            .map(|list| format!("[{}]", list.join(", "))),
    );
    builder.wrapper(char('(').trim(), char(')').trim(), |_, v: String, _| {
        format!("({v})")
    });
    let index = builder
        .loopback
        .borrow()
        .skip(char('[').trim(), char(']').trim());
    let call = builder
        .loopback
        .borrow()
        .star_sep(char(',').trim(), Trailing::Disallowed)
        .skip(char('(').trim(), char(')').trim());
    let group = builder.group();
    group.postfix(index, |target: &String, index: &String| {
        format!("index({target}, {index})")
    });
    group.postfix(call, |target: &String, args: &Vec<String>| {
        format!("call({target}, [{}])", args.join(", "))
    });
    builder
}

#[gtest]
fn examples_indexing() {
    let mut builder = indexing_builder();
    builder
        .group()
        .prefix(char('-').trim(), |_, v: &String| format!("(-{v})"));
    builder
        .group()
        .left(char('+').trim(), |l, _, r| format!("({l} + {r})"));
    let parser = Rc::new(builder.build().end());

    expect_that!(lint(&parser), is_empty());
    assert_success!(parser, "a[0]", "index(a, 0)");
    assert_success!(parser, "a[0][1]", "index(index(a, 0), 1)");
    assert_success!(parser, "[1, 2, 3][0]", "index([1, 2, 3], 0)");
    assert_success!(
        parser,
        "[[1, 2], 1][0][0]",
        "index(index([[1, 2], 1], 0), 0)"
    );
    assert_success!(parser, "f()[3]", "index(call(f, []), 3)");
    assert_success!(
        parser,
        "f(1, 2)[0](3)",
        "call(index(call(f, [1, 2]), 0), [3])"
    );
    assert_success!(parser, "a[1 + 2]", "index(a, (1 + 2))");
    assert_success!(parser, "-a[0]", "(-index(a, 0))");
    assert_success!(parser, "[]", "[]");
    assert_fails_at!(parser, "a[", 1);
    assert_fails_at!(parser, "a[]", 1);
}

// `only_if_with_message` takes a `fn(&T) -> bool`, and `T` is `String` here.
#[allow(clippy::ptr_arg)]
fn is_assignable(expression: &String) -> bool {
    !expression.starts_with('(') && !expression.starts_with("call(") && !expression.starts_with('[')
}

#[gtest]
fn examples_indexing_assignment() {
    let mut builder = indexing_builder();
    builder
        .group()
        .left(char('+').trim(), |l, _, r| format!("({l} + {r})"));
    let expression = Rc::new(builder.build());
    let assignment = seq2(
        expression
            .clone()
            .only_if_with_message(is_assignable, "assignable target expected".to_string()),
        expression.clone().skip_left(char('=').trim()),
    )
    .map2(|target, value| format!("assign({target}, {value})"));
    let statement = choice!(assignment, expression.clone()).end();

    assert_success!(statement, "a = 1", "assign(a, 1)");
    assert_success!(statement, "a[0] = 1", "assign(index(a, 0), 1)");
    assert_success!(statement, "f()[3] = 1", "assign(index(call(f, []), 3), 1)");
    assert_success!(
        statement,
        "[a, b, c][1][0] = 3",
        "assign(index(index([a, b, c], 1), 0), 3)"
    );
    assert_failure!(statement, "a + 2 = 1", "end of input expected", 6);
    assert_failure!(statement, "f() = 1", "end of input expected", 4);
    assert_failure!(statement, "[1, 2] = 1", "end of input expected", 7);
}

#[gtest]
fn examples_ternary() {
    let mut builder: ExpressionBuilder<String> = ExpressionBuilder::new();
    builder.primitive(word().plus_string().trim());
    builder.wrapper(char('(').trim(), char(')').trim(), |_, v: String, _| {
        format!("({v})")
    });
    builder
        .group()
        .left(char('+').trim(), |l, _, r| format!("({l} + {r})"));
    let then = builder
        .loopback
        .borrow()
        .skip(char('?').trim(), char(':').trim());
    builder.group().right(then, |condition, then, otherwise| {
        format!("({condition} ? {then} : {otherwise})")
    });
    builder
        .group()
        .left(char(',').trim(), |l, _, r| format!("({l}, {r})"));
    let parser = Rc::new(builder.build().end());

    expect_that!(lint(&parser), is_empty());
    assert_success!(parser, "a ? b : c", "(a ? b : c)");
    assert_success!(parser, "a ? b : c ? d : e", "(a ? b : (c ? d : e))");
    assert_success!(parser, "a ? b ? c : d : e", "(a ? (b ? c : d) : e)");
    assert_success!(
        parser,
        "a + b ? c + d : e + f",
        "((a + b) ? (c + d) : (e + f))"
    );
    assert_success!(parser, "a ? b : c, d", "((a ? b : c), d)");
    assert_success!(parser, "a ? b, c : d", "(a ? (b, c) : d)");
    assert_failure!(parser, "a ? b", "end of input expected", 2);
    assert_failure!(parser, "a ? b :", "end of input expected", 2);
}

#[gtest]
fn examples_ternary_with_assignment_and_left_associative() {
    let mut right: ExpressionBuilder<String> = ExpressionBuilder::new();
    right.primitive(word().plus_string().trim());
    let then = right
        .loopback
        .borrow()
        .skip(char('?').trim(), char(':').trim());
    {
        let group = right.group();
        group.right(then, |condition, then, otherwise| {
            format!("({condition} ? {then} : {otherwise})")
        });
        group.right(char('=').trim(), |l, _, r| format!("({l} = {r})"));
    }
    let right = Rc::new(right.build().end());

    expect_that!(lint(&right), is_empty());
    assert_success!(right, "x = a ? b : c", "(x = (a ? b : c))");
    assert_success!(right, "a ? b : x = c", "(a ? b : (x = c))");
    assert_success!(right, "x = a ? b : y = c", "(x = (a ? b : (y = c)))");

    let mut left: ExpressionBuilder<String> = ExpressionBuilder::new();
    left.primitive(word().plus_string().trim());
    let then = left
        .loopback
        .borrow()
        .skip(char('?').trim(), char(':').trim());
    left.group().left(then, |condition, then, otherwise| {
        format!("({condition} ? {then} : {otherwise})")
    });
    let left = Rc::new(left.build().end());

    expect_that!(lint(&left), is_empty());
    assert_success!(left, "a ? b : c ? d : e", "((a ? b : c) ? d : e)");
    assert_success!(left, "a ? b ? c : d : e", "(a ? (b ? c : d) : e)");
}

// --- linter and accept ---

#[gtest]
fn shared_builders_pass_the_linter() {
    let parser = Rc::new(build_parser());
    let evaluator = Rc::new(build_evaluator());
    expect_that!(lint(&parser), is_empty());
    expect_that!(lint(&evaluator), is_empty());
    expect_that!(nested_choices(&parser), is_empty());
    expect_that!(nested_choices(&evaluator), is_empty());
}

#[gtest]
fn accept_agrees_with_parse_on_failing_inputs() {
    let evaluator = build_evaluator();
    for input in ["", "-", "--", "(", "(1", "sqrt(", "2 ^ -", "1 + -"] {
        expect_that!(evaluator.accept(input), eq(false), "input {:?}", input);
    }
    for input in ["1", "-1", "2 ^ -3", "2 ^ -2 ^ 3", "2 ^ -3++"] {
        expect_that!(evaluator.accept(input), eq(true), "input {:?}", input);
    }
}
