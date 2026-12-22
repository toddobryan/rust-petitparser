//! Tests for `profile` and `profile_with`, ported from dart's `test/debug/profile_test.dart`,
//! plus our own.
//!
//! Dart checks each frame's parser with `isShallowEqualTo`; ours are the original nodes, so these
//! tests check them by pointer against the original graph, which is stronger.

use googletest::prelude::*;
use rust_petitparser::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

/// Dart's `letter() & word().star()`.
fn identifier() -> Rc<dyn Parser<(char, Vec<char>)>> {
    Rc::new(seq2(letter(), word().star()))
}

fn addr(node: &Rc<dyn HasChildren>) -> *const () {
    Rc::as_ptr(node) as *const ()
}

fn skips_settables(node: &Rc<dyn HasChildren>) -> bool {
    !matches!(node.kind(), ParserKind::Settable | ParserKind::SettableRef)
}

/// Profiles `root` with `predicate`, and returns the parser and the frames it will report.
fn profiled<T: std::fmt::Debug + 'static>(
    root: &Rc<dyn Parser<T>>,
    predicate: impl Fn(&Rc<dyn HasChildren>) -> bool,
) -> (Transformed<T>, Rc<RefCell<Vec<ProfileFrame>>>) {
    let frames = Rc::new(RefCell::new(Vec::new()));
    let sink = frames.clone();
    let parser = profile_with(
        root,
        move |frame| sink.borrow_mut().push(frame.clone()),
        predicate,
    );
    (parser, frames)
}

/// Checks each frame's node, by pointer, and its calls, successes and failures.
fn check_frames(frames: &[ProfileFrame], expected: &[(&Rc<dyn HasChildren>, usize, usize, usize)]) {
    let lines: Vec<String> = frames.iter().map(|f| f.to_string()).collect();
    assert_eq!(frames.len(), expected.len(), "{}", lines.join("\n"));
    for (i, (frame, (node, count, successes, failures))) in frames.iter().zip(expected).enumerate()
    {
        assert_eq!(addr(&frame.node), addr(node), "frame {i}: {frame}");
        assert_eq!(
            (frame.count, frame.success_count, frame.failure_count()),
            (*count, *successes, *failures),
            "frame {i}: {frame}"
        );
    }
}

#[gtest]
fn success() {
    let root = identifier();
    let (parser, frames) = profiled(&root, |_| true);
    assert!(parser.parse("ab123").is_ok());

    let root: Rc<dyn HasChildren> = root;
    let letter = root.children()[0].clone();
    let star = root.children()[1].clone();
    let word = star.children()[0].clone();
    check_frames(
        &frames.borrow(),
        &[
            (&root, 1, 1, 0),
            (&letter, 1, 1, 0),
            (&star, 1, 1, 0),
            (&word, 5, 4, 1),
        ],
    );
}

#[gtest]
fn labeled() {
    let root: Rc<dyn Parser<(char, Vec<char>)>> = Rc::new(seq2(
        letter().labeled("first"),
        word().star().labeled("remaining"),
    ));
    let (parser, frames) = profiled(&root, |node| {
        matches!(node.kind(), ParserKind::Labeled { .. })
    });
    assert!(parser.parse("ab123").is_ok());

    let root: Rc<dyn HasChildren> = root;
    let first = root.children()[0].clone();
    let remaining = root.children()[1].clone();
    let frames = frames.borrow();
    check_frames(&frames, &[(&first, 1, 1, 0), (&remaining, 1, 1, 0)]);
    assert!(frames[0].to_string().contains("first"), "{}", frames[0]);
    assert!(frames[1].to_string().contains("remaining"), "{}", frames[1]);
}

#[gtest]
fn failure() {
    let root = identifier();
    let (parser, frames) = profiled(&root, |_| true);
    assert!(parser.parse("1").is_err());

    let root: Rc<dyn HasChildren> = root;
    let letter = root.children()[0].clone();
    let star = root.children()[1].clone();
    let word = star.children()[0].clone();
    // The star and the word are reported too, never called: their frames were made with the parser.
    check_frames(
        &frames.borrow(),
        &[
            (&root, 1, 0, 1),
            (&letter, 1, 0, 1),
            (&star, 0, 0, 0),
            (&word, 0, 0, 0),
        ],
    );
}

#[gtest]
fn recursive() {
    let mut rec = SettableParser::<String>::undefined();
    rec.set(choice!(
        seq!(char('('), rec.borrow(), char(')')).input(),
        char('a').input()
    ));
    let root: Rc<dyn Parser<String>> = Rc::new(rec);
    let (parser, frames) = profiled(&root, skips_settables);

    let start = Instant::now();
    let result = parser.parse("((a))");
    let took = start.elapsed();
    assert_that!(result.map(|s| s.value), ok(eq("((a))")));

    // With the settables skipped, the first frame is the rule's body, the choice, which every
    // `.borrow()` of the rule shares.
    let frames = frames.borrow();
    let choice = &frames[0];
    assert!(
        matches!(choice.node.kind(), ParserKind::Choice { .. }),
        "{choice}"
    );
    assert_eq!(
        (choice.count, choice.success_count, choice.failure_count()),
        (3, 3, 0)
    );
    // Dart checks that the stopwatch has stopped; ours is a copy, so check instead that the nested
    // calls weren't timed again on top of the outermost one.
    assert!(choice.elapsed <= took, "{:?} > {took:?}", choice.elapsed);
}

// ─────────────────────────────────────────────────────────────────────────────
// Ours
// ─────────────────────────────────────────────────────────────────────────────

/// The frames are reported once per parse, and their numbers add up over parses.
#[gtest]
fn counts_add_up_over_parses() {
    let root = identifier();
    let (parser, frames) = profiled(&root, |_| true);
    assert!(parser.parse("ab").is_ok());
    assert!(parser.parse("cd").is_ok());

    let frames = frames.borrow();
    assert_eq!(frames.len(), 8, "four frames for each parse");
    let counts: Vec<(usize, usize)> = frames.iter().map(|f| (f.count, f.success_count)).collect();
    assert_eq!(
        counts,
        [
            (1, 1),
            (1, 1),
            (1, 1),
            (2, 1),
            (2, 2),
            (2, 2),
            (2, 2),
            (4, 2)
        ]
    );
}

#[gtest]
fn display_has_the_numbers_then_the_kind() {
    let root = identifier();
    let (parser, frames) = profiled(&root, |_| true);
    assert!(parser.parse("f1").is_ok());
    let lines: Vec<String> = frames
        .borrow()
        .iter()
        .map(|f| {
            // The microseconds vary; leave them out.
            let text = f.to_string();
            let fields: Vec<&str> = text.split('\t').collect();
            format!("{} {} {} {}", fields[0], fields[1], fields[2], fields[4])
        })
        .collect();
    assert_eq!(
        lines,
        [
            "1 1 0 Seq",
            "1 1 0 Char { kind: Letter, message: None }",
            "1 1 0 PossessiveRepeating { min: 0, max: None }",
            "2 1 1 Char { kind: Word, message: None }",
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

/// `profile`'s own predicate skips settables; this checks that a profiled grammar still parses
/// after the original is dropped (its output goes to stdout).
#[gtest]
fn profile_parses_a_grammar_after_the_original_is_dropped() {
    let root: Rc<dyn Parser<char>> = Rc::new(NestedGrammar::new());
    let parser = profile(&root);
    drop(root);
    assert_that!(parser.parse("((a))").map(|s| s.value), ok(eq(&'a')));
}
