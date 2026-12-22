//! Tests for `backtrack` and `backtrack_with`, ported from dart's `test/debug/backtrack_test.dart`,
//! plus our own.
//!
//! Dart shares a parser between choices by using the same object twice. `seq3(.., p.clone(), ..)`
//! would wrap each clone in a new `Rc`, a node of its own with its own frame, so these tests share
//! through the struct literal, `Seq3 { p2: p.clone(), .. }`, instead.

use googletest::prelude::*;
use rust_petitparser::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

fn addr(node: &Rc<dyn HasChildren>) -> *const () {
    Rc::as_ptr(node) as *const ()
}

/// Counts `root`'s repeated calls with `predicate`, and returns the parser and the frames it will
/// report.
fn counted<T: std::fmt::Debug + 'static>(
    root: &Rc<dyn Parser<T>>,
    predicate: impl Fn(&Rc<dyn HasChildren>) -> bool,
) -> (Transformed<T>, Rc<RefCell<Vec<BacktrackFrame>>>) {
    let frames = Rc::new(RefCell::new(Vec::new()));
    let sink = frames.clone();
    let parser = backtrack_with(
        root,
        move |frame| sink.borrow_mut().push(frame.clone()),
        predicate,
    );
    (parser, frames)
}

/// A frame's calls, positions, repeated calls, most calls at one position, and where.
fn numbers(frame: &BacktrackFrame) -> (usize, usize, usize, usize, usize) {
    (
        frame.count,
        frame.unique_positions,
        frame.duplicate_count(),
        frame.max_hits,
        frame.worst_position,
    )
}

#[gtest]
fn linear_parse_produces_no_frames() {
    let root: Rc<dyn Parser<(char, Vec<char>)>> = Rc::new(seq2(letter(), word().star()));
    let (parser, frames) = counted(&root, |_| true);
    assert!(parser.parse("ab123").is_ok());
    assert!(frames.borrow().is_empty());
}

#[gtest]
fn detects_reparsed_shared_subparser() {
    let atom: Rc<dyn Parser<Vec<char>>> = Rc::new(word().plus().labeled("atom"));
    let root: Rc<dyn Parser<()>> = Rc::new(choice_unit!(
        Seq3 {
            p1: Rc::new(char('a')),
            p2: atom.clone(),
            p3: Rc::new(char('!')),
        },
        Seq3 {
            p1: Rc::new(char('a')),
            p2: atom.clone(),
            p3: Rc::new(char('?')),
        },
        Seq2 {
            p1: Rc::new(char('b')),
            p2: atom.clone(),
        },
    ));
    let (parser, frames) = counted(&root, |_| true);
    assert!(parser.parse("a12?").is_ok());

    let atom: Rc<dyn HasChildren> = atom;
    let word = atom.children()[0].children()[0].clone();
    let frames = frames.borrow();
    // `word` was called at 1, 2 and 3 by each of the first two choices.
    assert_eq!(addr(&frames[0].node), addr(&word), "{}", frames[0]);
    assert_eq!(numbers(&frames[0]), (6, 3, 3, 2, 1));

    let atom_frames: Vec<&BacktrackFrame> = frames
        .iter()
        .filter(|f| matches!(f.node.kind(), ParserKind::Labeled { .. }))
        .collect();
    assert_eq!(atom_frames.len(), 1);
    let atom_frame = atom_frames[0];
    assert_eq!(addr(&atom_frame.node), addr(&atom));
    assert_eq!(numbers(atom_frame), (2, 1, 1, 2, 1));
    assert!(
        atom_frame.to_string().starts_with("2\t1\t1\t2@1\t"),
        "{atom_frame}"
    );
}

#[gtest]
fn sorts_by_duplicate_count_then_max_hits_with_predicate() {
    let hot: Rc<dyn Parser<char>> = Rc::new(char('b').labeled("hot"));
    let tie: Rc<dyn Parser<char>> = Rc::new(char('a').labeled("tie"));
    let top: Rc<dyn Parser<char>> = Rc::new(char('z').labeled("top"));
    let two = |first: &Rc<dyn Parser<char>>, then: char| Seq2 {
        p1: first.clone(),
        p2: Rc::new(char(then)),
    };
    let after_a = |middle: &Rc<dyn Parser<char>>, then: char| Seq3 {
        p1: Rc::new(char('a')),
        p2: middle.clone(),
        p3: Rc::new(char(then)),
    };
    let after_ab = |last: &Rc<dyn Parser<char>>, then: char| Seq4 {
        p1: Rc::new(char('a')),
        p2: Rc::new(char('b')),
        p3: last.clone(),
        p4: Rc::new(char(then)),
    };
    // On "ab!":
    // - `top` at 0 four times: 4 calls, 1 position, 3 repeated, 4@0;
    // - `hot` at 1 three times, then at 0 once: 4 calls, 2 positions, 2 repeated, 3@1;
    // - `tie` at 0 twice, then at 2 twice: 4 calls, 2 positions, 2 repeated, and a tie for the
    //   worst position, which goes to 0, the first called at.
    let root: Rc<dyn Parser<()>> = Rc::new(choice_unit!(
        two(&top, '1'),
        two(&top, '2'),
        two(&top, '3'),
        two(&top, '4'),
        after_a(&hot, '1'),
        after_a(&hot, '2'),
        after_a(&hot, '3'),
        two(&hot, '4'),
        two(&tie, 'x'),
        two(&tie, 'y'),
        after_ab(&tie, '1'),
        after_ab(&tie, '2'),
    ));
    let (parser, frames) = counted(&root, |node| {
        matches!(node.kind(), ParserKind::Labeled { .. })
    });
    assert!(parser.parse("ab!").is_err());

    let frames = frames.borrow();
    let expected: [(Rc<dyn HasChildren>, _); 3] = [
        (top, (4, 1, 3, 4, 0)),
        (hot, (4, 2, 2, 3, 1)),
        (tie, (4, 2, 2, 2, 0)),
    ];
    assert_eq!(frames.len(), expected.len());
    for (i, (frame, (node, numbers_expected))) in frames.iter().zip(&expected).enumerate() {
        assert_eq!(addr(&frame.node), addr(node), "frame {i}: {frame}");
        assert_eq!(numbers(frame), *numbers_expected, "frame {i}: {frame}");
    }
}

#[gtest]
fn resets_between_parses() {
    let leaf: Rc<dyn Parser<char>> = Rc::new(char('a'));
    let both = Seq2 {
        p1: leaf.clone(),
        p2: Rc::new(char('b')),
    }
    .map2(|a, _| a);
    let root: Rc<dyn Parser<char>> = Rc::new(ChoiceParser::new(vec![Rc::new(both), leaf.clone()]));
    let (parser, frames) = counted(&root, |_| true);

    assert!(parser.parse("a").is_ok());
    assert_eq!(frames.borrow().len(), 1);
    assert_eq!(frames.borrow()[0].duplicate_count(), 1);

    frames.borrow_mut().clear();
    assert!(parser.parse("a").is_ok());
    let frames = frames.borrow();
    assert_eq!(frames.len(), 1);
    let leaf: Rc<dyn HasChildren> = leaf;
    assert_eq!(addr(&frames[0].node), addr(&leaf));
    // 2, not 4: the counts start again for each parse.
    assert_eq!((frames[0].count, frames[0].duplicate_count()), (2, 1));
}

// ─────────────────────────────────────────────────────────────────────────────
// Ours
// ─────────────────────────────────────────────────────────────────────────────

/// Sharing with `seq3(.., atom.clone(), ..)` wraps each clone in an `Rc` of its own, so each use
/// is its own node, called once, and nothing is reported for the label. The `word` inside is
/// still shared.
#[gtest]
fn sharing_through_seq3_splits_the_frames() {
    let atom: Rc<dyn Parser<Vec<char>>> = Rc::new(word().plus().labeled("atom"));
    let root: Rc<dyn Parser<(char, Vec<char>, char)>> = Rc::new(choice!(
        seq3(char('a'), atom.clone(), char('!')),
        seq3(char('a'), atom.clone(), char('?')),
    ));
    let (parser, frames) = counted(&root, |_| true);
    assert!(parser.parse("a12?").is_ok());
    let frames = frames.borrow();
    assert!(
        !frames
            .iter()
            .any(|f| matches!(f.node.kind(), ParserKind::Labeled { .. })),
        "{}",
        frames
            .iter()
            .map(|f| f.to_string())
            .collect::<Vec<_>>()
            .join("\n")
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

/// `backtrack`'s own predicate skips settables; this checks that a grammar still parses after the
/// original is dropped (its output goes to stdout).
#[gtest]
fn backtrack_parses_a_grammar_after_the_original_is_dropped() {
    let root: Rc<dyn Parser<char>> = Rc::new(NestedGrammar::new());
    let parser = backtrack(&root);
    drop(root);
    assert_that!(parser.parse("((a))").map(|s| s.value), ok(eq(&'a')));
}
