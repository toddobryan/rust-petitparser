use googletest::prelude::*;
use rust_petitparser::prelude::*;
use std::cell::Cell;
use std::fmt::Debug;
use std::rc::Rc;

fn keep(_: &Rc<dyn ParserNode>) -> Action {
    Action::Keep
}

fn value<T>(result: ParseResult<T>) -> Option<T> {
    result.ok().map(|success| success.value)
}

#[grammar]
mod nested_grammar {
    pub fn start() -> impl Parser<char> {
        value().end()
    }

    fn value() -> impl Parser<char> {
        choice!(value().skip(char('('), char(')')), lowercase())
    }
}

fn nested() -> Rc<dyn Parser<char>> {
    Rc::new(NestedGrammar::new())
}

/// The copy has its own rules: most of them are reachable only through `.borrow()`s, so without
/// `Transformed` holding them, parsing would panic with "SettableParser owner dropped".
#[gtest]
fn copied_grammar_parses_after_the_original_is_dropped() {
    let grammar = nested();
    let copy = transform(&grammar, keep);
    drop(grammar);

    assert_that!(value(copy.parse("((a))")), some(eq('a')));
    assert_that!(copy.parse("((a)").is_err(), eq(true));
}

/// A replacement deep inside a recursive rule changes what the copy accepts, and leaves the
/// original alone.
#[gtest]
fn replacing_a_leaf_inside_a_grammar() {
    let grammar = nested();
    let digit: Rc<dyn Parser<char>> = Rc::new(digit());
    let copy = transform(&grammar, |node| {
        if node.kind() == lowercase().kind() {
            Action::replace(digit.clone())
        } else {
            Action::Keep
        }
    });

    assert_that!(value(copy.parse("((7))")), some(eq('7')));
    assert_that!(copy.parse("((a))").is_err(), eq(true));
    assert_that!(value(grammar.parse("((a))")), some(eq('a')));
    assert_that!(grammar.parse("((7))").is_err(), eq(true));
}

fn calculator() -> Rc<dyn Parser<f64>> {
    let mut builder: ExpressionBuilder<f64> = ExpressionBuilder::new();
    builder.primitive(
        digit()
            .plus()
            .input()
            .trim()
            .map(|s: String| s.parse::<f64>().unwrap()),
    );
    builder.wrapper(char('(').trim(), char(')').trim(), |_, v, _| v);
    builder
        .group()
        .right(char('^').trim(), |a, _, b| a.powf(*b));
    // Negation is looser than `^`, so `2 ^ -1` goes through a placeholder.
    builder.group().prefix(char('-').trim(), |_, a| -a);
    builder.group().left(char('*').trim(), |a, _, b| a * b);
    builder.group().left(char('+').trim(), |a, _, b| a + b);
    Rc::new(builder.build().end())
}

/// An `ExpressionBuilder` parser refers to its placeholders only through `.borrow()`s.
#[gtest]
fn copied_expression_parser_parses_after_the_original_is_dropped() {
    let calculator = calculator();
    let copy = transform(&calculator, keep);
    drop(calculator);

    assert_that!(value(copy.parse("2 * (3 + 4)")), some(eq(14.0)));
    assert_that!(value(copy.parse("2 * 3 + 4")), some(eq(10.0)));
    assert_that!(value(copy.parse("-2 ^ 2")), some(eq(-4.0)));
    assert_that!(value(copy.parse("2 ^ -1")), some(eq(0.5)));
}

/// `Transformed` is a parser too, and its copy keeps the rules alive after both earlier graphs
/// are dropped.
#[gtest]
fn transforming_a_transformed_parser() {
    let grammar = nested();
    let first: Rc<dyn Parser<char>> = Rc::new(transform(&grammar, keep));
    let second = transform(&first, keep);
    drop((grammar, first));

    assert_that!(value(second.parse("(a)")), some(eq('a')));
}

/// `Transformed` is the same node as its root, so the handler is asked about the two of them once. If
/// it were asked twice, tracing a transformed parser would report its root twice.
#[gtest]
fn transforming_a_transformed_parser_visits_its_root_once() {
    let pair: Rc<dyn Parser<(char, char)>> = Rc::new(seq2(char('a'), char('b')));
    let first: Rc<dyn Parser<(char, char)>> = Rc::new(transform(&pair, keep));
    let calls = Cell::new(0);
    let second = transform(&first, |node| {
        if matches!(node.kind(), NodeKind::Seq) {
            calls.set(calls.get() + 1);
        }
        Action::Keep
    });
    assert_that!(calls.get(), eq(1));
    assert_that!(value(second.parse("ab")), some(eq(('a', 'b'))));
}

/// The analyzer finds the parts of some kinds by their position, so `Transformed`, which has its
/// root's `kind()`, needs its root's children too.
#[gtest]
fn analyzing_a_transformed_parser() {
    fn titles(parser: Rc<dyn ParserNode>) -> Vec<String> {
        let issues = linter(parser, ALL_LINTER_RULES);
        issues.into_iter().map(|issue| issue.title).collect()
    }
    fn check<T: Debug + 'static>(original: impl Parser<T>, children: usize, nullable: bool) {
        let original: Rc<dyn Parser<T>> = Rc::new(original);
        let copy: Rc<dyn ParserNode> = Rc::new(transform(&original, keep));
        assert_that!(copy.children().len(), eq(children));
        assert_that!(Analyzer::new(copy.clone()).is_nullable(&copy), eq(nullable));
        assert_that!(titles(copy), eq(&titles(original)));
    }
    check(char('a').trim(), 3, false); // before, delegate, after
    check(any().star_greedy(char('b')), 2, true); // delegate, limit
}

/// Two `Rc`s around one parser have its identity, so the handler sees it once, and the copy has
/// one node where the original had two wrappers.
#[gtest]
fn wrappers_of_one_parser_become_one_node() {
    let a: Rc<dyn Parser<char>> = Rc::new(char('a'));
    let pair: Rc<dyn Parser<(char, char)>> = Rc::new(seq2(a.clone(), a.clone()));
    let calls = Cell::new(0);
    let copy = transform(&pair, |node| {
        if matches!(node.kind(), NodeKind::Char { .. }) {
            calls.set(calls.get() + 1);
        }
        Action::Keep
    });
    assert_that!(calls.get(), eq(1));
    assert_that!(value(copy.parse("aa")), some(eq(('a', 'a'))));

    let copy: Rc<dyn ParserNode> = Rc::new(copy);
    let kids = copy.children();
    assert!(Rc::ptr_eq(&kids[0], &kids[1]), "one node, used twice");
    // A leaf's `rebuild` returns the leaf, so it's `a` itself.
    assert_that!(kids[0].identity(), eq(a.identity()));
}

/// `rebuild` keeps a `flat_map`'s closure, captures and all: the copy parses as the original does,
/// and its kind has the same `FnKey`.
#[gtest]
fn copied_flat_map_keeps_its_closure() {
    let width = 2;
    let original: Rc<dyn Parser<Vec<char>>> = Rc::new(digit().flat_map::<_, Vec<char>>(move |n| {
        letter().times(n.to_digit(10).unwrap() as usize * width)
    }));
    let copy = transform(&original, keep);
    assert!(copy.kind() == original.kind());
    drop(original);

    assert_that!(
        value(copy.parse("2abcd")),
        some(eq(&vec!['a', 'b', 'c', 'd']))
    );
    assert_that!(copy.parse("2abc").is_err(), eq(true));
}

/// `rebuild` transforms each part of a `SequenceParser`.
#[gtest]
fn replacing_a_part_of_a_sequence_parser() {
    let parts: Vec<Rc<dyn Parser<char>>> = vec![Rc::new(char('a')), Rc::new(char('b'))];
    let original: Rc<dyn Parser<Vec<char>>> = Rc::new(SequenceParser::new(parts));
    let x: Rc<dyn Parser<char>> = Rc::new(char('x'));
    let copy = transform(&original, |node| {
        if node.kind() == char('b').kind() {
            Action::replace(x.clone())
        } else {
            Action::Keep
        }
    });

    assert_that!(value(copy.parse("ax")), some(eq(&vec!['a', 'x'])));
    assert_that!(value(original.parse("ab")), some(eq(&vec!['a', 'b'])));
}
