//! Tests for `diagnose` and `diagnose_with`, ported from dart's `test/debug/diagnose_test.dart`,
//! plus our own.
//!
//! Two differences from dart change what these tests expect: our `labeled` replaces the failure's
//! message with the label, where dart's only names the parser, and our choices keep the farthest
//! failure, where dart's keep the last.

use googletest::prelude::*;
use rust_petitparser::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

fn addr(node: &Rc<dyn HasChildren>) -> *const () {
    Rc::as_ptr(node) as *const ()
}

/// Diagnoses `root` with `predicate`, and returns the parser and the frames it will report.
fn diagnosed<T: std::fmt::Debug + 'static>(
    root: &Rc<dyn Parser<T>>,
    predicate: impl Fn(&Rc<dyn HasChildren>) -> bool,
) -> (Transformed<T>, Rc<RefCell<Vec<DiagnosticFrame>>>) {
    let frames = Rc::new(RefCell::new(Vec::new()));
    let sink = frames.clone();
    let parser = diagnose_with(
        root,
        move |frame| sink.borrow_mut().push(frame.clone()),
        predicate,
    );
    (parser, frames)
}

/// Checks a frame's node, position, message and stack, all nodes by pointer.
fn check_frame(
    frame: &DiagnosticFrame,
    node: &Rc<dyn HasChildren>,
    position: usize,
    message: &str,
    stack: &[&Rc<dyn HasChildren>],
) {
    assert_eq!(addr(&frame.node), addr(node), "{frame}");
    assert_eq!(frame.position(), position, "{frame}");
    assert_eq!(frame.failure.message, message, "{frame}");
    let actual: Vec<*const ()> = frame.stack.iter().map(addr).collect();
    let expected: Vec<*const ()> = stack.iter().map(|node| addr(node)).collect();
    assert_eq!(actual, expected, "{frame}");
}

#[gtest]
fn success() {
    let root: Rc<dyn Parser<(char, Vec<char>)>> = Rc::new(seq2(letter(), word().star()));
    let (parser, frames) = diagnosed(&root, |_| true);
    assert!(parser.parse("ab123").is_ok());
    assert!(frames.borrow().is_empty());
}

#[gtest]
fn deep_failure_hidden_by_outer_choice() {
    let inner = seq3(char('('), digit().plus(), char(')')).labeled("group");
    let root: Rc<dyn Parser<()>> = Rc::new(choice_unit!(inner, char('a')).labeled("root"));
    let (parser, frames) = diagnosed(&root, |_| true);
    let failure = parser.parse("(12x)").unwrap_err();
    // Dart's is `"a" expected` at 0: its choice keeps the last failure, and its label doesn't
    // change the message.
    assert_eq!((failure.position(), failure.message.as_str()), (3, "root"));

    let root: Rc<dyn HasChildren> = root;
    let choice = root.children()[0].clone();
    let unit = choice.children()[0].clone();
    let group = unit.children()[0].clone();
    let seq = group.children()[0].clone();
    let plus = seq.children()[1].clone();
    let digit = plus.children()[0].clone();
    let close = seq.children()[2].clone();
    let frames = frames.borrow();
    assert_eq!(frames.len(), 2);
    check_frame(
        &frames[0],
        &digit,
        3,
        "expected digit, but found 'x'",
        &[&root, &choice, &unit, &group, &seq, &plus, &digit],
    );
    check_frame(
        &frames[1],
        &close,
        3,
        "expected ')', but found 'x'",
        &[&root, &choice, &unit, &group, &seq, &close],
    );
    assert_eq!(frames[1].location().to_string(), "1:4");
    let text = frames[1].to_string();
    assert!(
        text.starts_with("1:4: expected ')', but found 'x' ("),
        "{text}"
    );
    assert!(text.contains("root") && text.contains("group"), "{text}");
}

#[gtest]
fn multiple_failures_at_farthest_position() {
    let left: Rc<dyn Parser<(char, char)>> = Rc::new(seq2(char('a'), char('b')));
    let right: Rc<dyn Parser<(char, char)>> = Rc::new(seq2(char('a'), char('c')));
    let choice: Rc<dyn Parser<(char, char)>> =
        Rc::new(ChoiceParser::new(vec![left.clone(), right.clone()]));
    let root: Rc<dyn Parser<(char, char)>> = Rc::new(choice.clone().end());
    let (parser, frames) = diagnosed(&root, |_| true);
    assert!(parser.parse("ax").is_err());

    let root: Rc<dyn HasChildren> = root;
    // `end()` is a skip, whose children are before, delegate and after; the delegate is a wrapper
    // round `choice`, which the handler sees as a node of its own.
    let wrapper = root.children()[1].clone();
    let left: Rc<dyn HasChildren> = left;
    let right: Rc<dyn HasChildren> = right;
    let b = left.children()[1].clone();
    let c = right.children()[1].clone();
    let frames = frames.borrow();
    assert_eq!(frames.len(), 2);
    check_frame(
        &frames[0],
        &b,
        1,
        "expected 'b', but found 'x'",
        &[&root, &wrapper, &left, &b],
    );
    check_frame(
        &frames[1],
        &c,
        1,
        "expected 'c', but found 'x'",
        &[&root, &wrapper, &right, &c],
    );
}

#[gtest]
fn labeled_predicate() {
    let block = seq2(seq2(char('a'), char('\n')).labeled("prefix"), char('b')).labeled("block");
    let root: Rc<dyn Parser<()>> = Rc::new(choice_unit!(block, char('z').labeled("alt")));
    let (parser, frames) = diagnosed(&root, |node| {
        matches!(node.kind(), ParserKind::Labeled { .. })
    });
    assert!(parser.parse("a\nx").is_err());

    let frames = frames.borrow();
    assert_eq!(frames.len(), 1);
    let frame = &frames[0];
    assert_eq!(frame.position(), 2);
    assert_eq!(frame.location().to_string(), "2:1");
    assert_eq!(frame.stack.len(), 1);
    assert!(format!("{:?}", frame.stack[0].kind()).contains("block"));
    // Dart's message is `"b" expected`; ours is the label.
    assert!(frame.to_string().starts_with("2:1: block ("), "{frame}");
}

#[gtest]
fn resets_between_parses() {
    let root: Rc<dyn Parser<(char, char, char)>> = Rc::new(seq3(char('a'), char('b'), char('c')));
    let (parser, frames) = diagnosed(&root, |_| true);

    assert!(parser.parse("abx").is_err());
    assert_eq!(frames.borrow().len(), 1);
    assert_eq!(frames.borrow()[0].position(), 2);

    frames.borrow_mut().clear();
    assert!(parser.parse("ax").is_err());
    let frames = frames.borrow();
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].position(), 1);
}

// ─────────────────────────────────────────────────────────────────────────────
// Ours
// ─────────────────────────────────────────────────────────────────────────────

#[grammar]
mod nested_grammar {
    pub fn start() -> impl Parser<char> {
        value().end()
    }
    fn value() -> impl Parser<char> {
        choice!(value().skip(char('('), char(')')), lowercase())
    }
}

/// Settables are skipped by `diagnose`'s own predicate, so the stack is the rules' bodies; this
/// checks that a grammar still parses and fails after the original is dropped.
#[gtest]
fn diagnose_parses_a_grammar_after_the_original_is_dropped() {
    let root: Rc<dyn Parser<char>> = Rc::new(NestedGrammar::new());
    let parser = diagnose(&root);
    drop(root);
    assert_that!(parser.parse("((a))").map(|s| s.value), ok(eq(&'a')));
    assert!(parser.parse("((a)").is_err());
}
