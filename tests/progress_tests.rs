//! Tests for `progress` and `progress_with`, ported from dart's `test/debug/progress_test.dart`,
//! plus our own.
//!
//! Dart checks each frame's parser with `isShallowEqualTo`; ours are the original nodes, so these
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

/// Reports `root`'s progress with `predicate`, and returns the parser and the frames it will collect.
fn with_progress<T: std::fmt::Debug + 'static>(
    root: &Rc<dyn Parser<T>>,
    predicate: impl Fn(&Rc<dyn HasChildren>) -> bool,
) -> (Transformed<T>, Rc<RefCell<Vec<ProgressFrame>>>) {
    let frames = Rc::new(RefCell::new(Vec::new()));
    let sink = frames.clone();
    let parser = progress_with(
        root,
        move |frame| sink.borrow_mut().push(frame.clone()),
        predicate,
    );
    (parser, frames)
}

/// Checks each frame's node, by pointer, and its position, and that its line starts with one `*`
/// more than the position.
fn check_frames(frames: &[ProgressFrame], expected: &[(&Rc<dyn HasChildren>, usize)]) {
    let lines: Vec<String> = frames.iter().map(|f| f.to_string()).collect();
    assert_eq!(frames.len(), expected.len(), "{}", lines.join("\n"));
    for (i, (frame, (node, position))) in frames.iter().zip(expected).enumerate() {
        assert_eq!(addr(&frame.node), addr(node), "frame {i}: {frame}");
        assert_eq!(frame.position(), *position, "frame {i}: {frame}");
        let stars = format!("{} ", "*".repeat(position + 1));
        assert!(lines[i].starts_with(&stars), "frame {i}: {frame}");
    }
}

#[gtest]
fn success() {
    let root = identifier();
    let (parser, frames) = with_progress(&root, |_| true);
    assert!(parser.parse("ab123").is_ok());

    let root: Rc<dyn HasChildren> = root;
    let letter = root.children()[0].clone();
    let star = root.children()[1].clone();
    let word = star.children()[0].clone();
    check_frames(
        &frames.borrow(),
        &[
            (&root, 0),
            (&letter, 0),
            (&star, 1),
            (&word, 1),
            (&word, 2),
            (&word, 3),
            (&word, 4),
            (&word, 5),
        ],
    );
}

#[gtest]
fn labeled() {
    let root: Rc<dyn Parser<(char, Vec<char>)>> = Rc::new(seq2(
        letter().labeled("first"),
        word().star().labeled("remaining"),
    ));
    let (parser, frames) = with_progress(&root, |node| {
        matches!(node.kind(), ParserKind::Labeled { .. })
    });
    assert!(parser.parse("ab123").is_ok());

    let root: Rc<dyn HasChildren> = root;
    let first = root.children()[0].clone();
    let remaining = root.children()[1].clone();
    let frames = frames.borrow();
    check_frames(&frames, &[(&first, 0), (&remaining, 1)]);
    assert!(frames[0].to_string().contains("first"), "{}", frames[0]);
    assert!(frames[1].to_string().contains("remaining"), "{}", frames[1]);
}

#[gtest]
fn failure() {
    let root = identifier();
    let (parser, frames) = with_progress(&root, |_| true);
    assert!(parser.parse("1").is_err());

    let root: Rc<dyn HasChildren> = root;
    let letter = root.children()[0].clone();
    check_frames(&frames.borrow(), &[(&root, 0), (&letter, 0)]);
}

// ─────────────────────────────────────────────────────────────────────────────
// Ours
// ─────────────────────────────────────────────────────────────────────────────

/// The same text as the example in `progress`'s doc comment.
#[gtest]
fn frames_display_like_dart() {
    let (parser, frames) = with_progress(&identifier(), |_| true);
    assert!(parser.parse("f123").is_ok());
    let lines: Vec<String> = frames.borrow().iter().map(|f| f.to_string()).collect();
    assert_eq!(
        lines,
        [
            "* Seq",
            "* Char { kind: Letter, message: None }",
            "** PossessiveRepeating { min: 0, max: None }",
            "** Char { kind: Word, message: None }",
            "*** Char { kind: Word, message: None }",
            "**** Char { kind: Word, message: None }",
            "***** Char { kind: Word, message: None }",
        ]
    );
}

/// Backtracking shows as a frame at an earlier position than the one before it.
#[gtest]
fn backtracking_goes_back() {
    let root: Rc<dyn Parser<String>> = Rc::new(choice!(string("abc"), string("abd")));
    let (parser, frames) = with_progress(&root, |node| {
        matches!(node.kind(), ParserKind::String { .. })
    });
    assert!(parser.parse("abd").is_ok());
    let positions: Vec<usize> = frames.borrow().iter().map(|f| f.position()).collect();
    assert_eq!(positions, [0, 0]);

    let root: Rc<dyn Parser<(char, char)>> = Rc::new(choice!(
        seq2(char('a'), char('b')),
        seq2(char('a'), char('c'))
    ));
    let (parser, frames) =
        with_progress(&root, |node| matches!(node.kind(), ParserKind::Char { .. }));
    assert!(parser.parse("ac").is_ok());
    let positions: Vec<usize> = frames.borrow().iter().map(|f| f.position()).collect();
    assert_eq!(positions, [0, 1, 0, 1]);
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

/// `progress`'s own predicate skips settables; this checks that a grammar with progress still
/// parses after the original is dropped (its output goes to stdout).
#[gtest]
fn progress_parses_a_grammar_after_the_original_is_dropped() {
    let root: Rc<dyn Parser<char>> = Rc::new(NestedGrammar::new());
    let parser = progress(&root);
    drop(root);
    assert_that!(parser.parse("((a))").map(|s| s.value), ok(eq(&'a')));
}
