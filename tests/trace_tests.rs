//! Tests for `trace` and `trace_with`, ported from dart's `test/debug/trace_test.dart`, plus our own.
//!
//! Dart checks each event's parser with `isShallowEqualTo`; ours are the original nodes, so these
//! tests check them by pointer against the original graph, which is stronger.

use googletest::prelude::*;
use rust_petitparser::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

/// Dart's `letter() & word().star()`.
fn identifier() -> Rc<dyn Parser<(char, Vec<char>)>> {
    Rc::new(seq2(letter(), word().star()))
}

fn addr(node: &Rc<dyn HasChildren>) -> *const () {
    Rc::as_ptr(node) as *const ()
}

/// Traces `root` with `predicate`, and returns the traced parser and the events it will collect.
fn traced<T: std::fmt::Debug + 'static>(
    root: &Rc<dyn Parser<T>>,
    predicate: impl Fn(&Rc<dyn HasChildren>) -> bool,
) -> (Transformed<T>, Rc<RefCell<Vec<TraceEvent>>>) {
    let events = Rc::new(RefCell::new(Vec::new()));
    let sink = events.clone();
    let parser = trace_with(
        root,
        move |event| sink.borrow_mut().push(event.clone()),
        predicate,
    );
    (parser, events)
}

/// What a test expects of one event: its node, its level, and its result, if any.
enum Expected<'a> {
    Enter(&'a Rc<dyn HasChildren>, usize),
    /// The node, the level, the end position, and the value's `{:?}` text.
    Success(&'a Rc<dyn HasChildren>, usize, usize, &'a str),
    /// The node, the level, the position, and the message.
    Failure(&'a Rc<dyn HasChildren>, usize, usize, &'a str),
}

fn check_events(events: &[TraceEvent], expected: &[Expected<'_>]) {
    assert_eq!(
        events.len(),
        expected.len(),
        "{}",
        events
            .iter()
            .map(|e| e.to_string())
            .collect::<Vec<_>>()
            .join("\n")
    );
    for (i, (event, expected)) in events.iter().zip(expected).enumerate() {
        let (node, level) = match expected {
            Expected::Enter(node, level) => {
                assert!(
                    event.result.is_none(),
                    "event {i} should be an entry: {event}"
                );
                (node, level)
            }
            Expected::Success(node, level, end, value) => {
                let success = event
                    .result
                    .as_ref()
                    .unwrap()
                    .as_ref()
                    .unwrap_or_else(|failure| panic!("event {i} should be a success: {failure}"));
                assert_eq!(success.position(), *end, "event {i}");
                assert_eq!(success.value, *value, "event {i}");
                (node, level)
            }
            Expected::Failure(node, level, position, message) => {
                let failure = event
                    .result
                    .as_ref()
                    .unwrap()
                    .as_ref()
                    .err()
                    .unwrap_or_else(|| panic!("event {i} should be a failure: {event}"));
                assert_eq!(failure.position(), *position, "event {i}");
                assert_eq!(failure.message, *message, "event {i}");
                (node, level)
            }
        };
        assert_eq!(addr(&event.node), addr(node), "event {i}'s node: {event}");
        assert_eq!(event.level, *level, "event {i}'s level: {event}");
    }
}

const WORD_AT_END: &str =
    "expected word character (letter, digit, or '_'), but reached end of input";

#[gtest]
fn success() {
    let root = identifier();
    let (parser, events) = traced(&root, |_| true);
    assert!(parser.parse("a").is_ok());

    let root: Rc<dyn HasChildren> = root;
    let letter = root.children()[0].clone();
    let star = root.children()[1].clone();
    let word = star.children()[0].clone();
    check_events(
        &events.borrow(),
        &[
            Expected::Enter(&root, 0),
            Expected::Enter(&letter, 1),
            Expected::Success(&letter, 1, 1, "'a'"),
            Expected::Enter(&star, 1),
            Expected::Enter(&word, 2),
            Expected::Failure(&word, 2, 1, WORD_AT_END),
            Expected::Success(&star, 1, 1, "[]"),
            Expected::Success(&root, 0, 1, "('a', [])"),
        ],
    );
}

#[gtest]
fn labeled() {
    let root: Rc<dyn Parser<(char, Vec<char>)>> = Rc::new(seq2(
        letter().labeled("first"),
        word().star().labeled("remaining"),
    ));
    let (parser, events) = traced(&root, |node| {
        matches!(node.kind(), ParserKind::Labeled { .. })
    });
    assert!(parser.parse("ab123").is_ok());

    let root: Rc<dyn HasChildren> = root;
    let first = root.children()[0].clone();
    let remaining = root.children()[1].clone();
    check_events(
        &events.borrow(),
        &[
            Expected::Enter(&first, 0),
            Expected::Success(&first, 0, 1, "'a'"),
            Expected::Enter(&remaining, 0),
            Expected::Success(&remaining, 0, 5, "['b', '1', '2', '3']"),
        ],
    );
}

#[gtest]
fn failure() {
    let root = identifier();
    let (parser, events) = traced(&root, |_| true);
    assert!(parser.parse("1").is_err());

    let root: Rc<dyn HasChildren> = root;
    let letter = root.children()[0].clone();
    let message = "expected letter, but found '1'";
    check_events(
        &events.borrow(),
        &[
            Expected::Enter(&root, 0),
            Expected::Enter(&letter, 1),
            Expected::Failure(&letter, 1, 0, message),
            Expected::Failure(&root, 0, 0, message),
        ],
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// Ours
// ─────────────────────────────────────────────────────────────────────────────

/// The same text as the example in `trace`'s doc comment.
#[gtest]
fn events_display_like_dart() {
    let (parser, events) = traced(&identifier(), |_| true);
    assert!(parser.parse("f1").is_ok());
    let lines: Vec<String> = events.borrow().iter().map(|e| e.to_string()).collect();
    assert_eq!(
        lines,
        [
            "Seq",
            "  Char { kind: Letter, message: None }",
            "  Success[1=1:2]: 'f'",
            "  PossessiveRepeating { min: 0, max: None }",
            "    Char { kind: Word, message: None }",
            "    Success[2=1:3]: '1'",
            "    Char { kind: Word, message: None }",
            &format!("    Failure[2=1:3]: {WORD_AT_END}"),
            "  Success[2=1:3]: ['1']",
            "Success[2=1:3]: ('f', ['1'])",
        ]
    );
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

/// `trace_with` sees the settables, every `.borrow()` of a rule one node, and a traced grammar
/// still parses after the original is dropped.
#[gtest]
fn traced_grammar_reports_settables_to_trace_with() {
    let root: Rc<dyn Parser<char>> = Rc::new(NestedGrammar::new());
    let (parser, events) = traced(&root, |node| {
        matches!(node.kind(), ParserKind::Settable | ParserKind::SettableRef)
    });
    drop(root);
    assert_that!(parser.parse("((a))").map(|s| s.value), ok(eq(&'a')));
    let kinds: Vec<String> = events
        .borrow()
        .iter()
        .filter(|e| e.result.is_none())
        .map(|e| format!("{:?}", e.node.kind()))
        .collect();
    // The grammar itself (whose kind is its start rule's), its start rule, then `value` once for
    // each level of nesting, and once more for the `a`.
    assert_eq!(
        kinds,
        [
            "Settable",
            "Settable",
            "SettableRef",
            "SettableRef",
            "SettableRef"
        ]
    );
}

/// `trace`'s own predicate skips them; this only checks that it parses (its output goes to stdout).
#[gtest]
fn trace_parses_a_grammar() {
    let root: Rc<dyn Parser<char>> = Rc::new(NestedGrammar::new());
    let parser = trace(&root);
    assert_that!(parser.parse("(a)").map(|s| s.value), ok(eq(&'a')));
}

/// A traced parser can be traced again: both sets of hooks report, and the result outlives the
/// original and the first copy.
#[gtest]
fn tracing_a_traced_parser() {
    let root = identifier();
    let (inner, inner_events) = traced(&root, |_| true);
    let inner: Rc<dyn Parser<(char, Vec<char>)>> = Rc::new(inner);
    let (outer, outer_events) = traced(&inner, |node| !matches!(node.kind(), ParserKind::Hooked));
    drop(inner);
    drop(root);
    assert_that!(outer.parse("a").map(|s| s.value), ok(eq(&('a', vec![]))));
    assert_eq!(inner_events.borrow().len(), 8);
    // The same eight: the outer predicate skips the inner hooks, and also the `Transformed` the
    // inner trace returned, whose kind is its root's, `Hooked`.
    assert_eq!(outer_events.borrow().len(), 8);
}
