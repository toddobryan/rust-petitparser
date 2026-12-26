//! Tests for `Analyzer::all_children` / `find_path` / `find_all_paths` / `first_set` / `follow_set`,
//! ported from dart-petitparser's `reflection_test.dart` (`allChildren`, `findPath`, `first-set` and
//! `follow-set` groups).
//!
//! Key divergence from dart: dart's parsers are shared object references, so the same terminal
//! can appear at multiple positions in a graph and be compared by identity. Our combinators wrap
//! every argument in a fresh `Rc::new(..)`, so "the same" sub-parser passed twice becomes two
//! distinct nodes (the divergence documented by `linter_tests::parsers_raw_rc_share_does_not_dedupe`).
//! Where dart relies on a shared terminal reachable by two paths, we either navigate to the real
//! graph node via `children()` and compare with `Rc::ptr_eq`, or use a `kind()`-predicate that
//! matches several distinct nodes — noted at each such site.

use googletest::prelude::*;
use rust_petitparser::prelude::*;
use std::fmt::Debug;
use std::{cell::Cell, collections::BTreeSet, rc::Rc};

/// Thin data-pointer identity of a node, for order-independent set membership.
fn addr(p: &Rc<dyn ParserNode>) -> *const () {
    p.identity()
}

fn contains(nodes: &[Rc<dyn ParserNode>], target: &Rc<dyn ParserNode>) -> bool {
    nodes.iter().any(|n| Rc::ptr_eq(n, target))
}

// ─────────────────────────────────────────────────────────────────────────────
// allChildren
// ─────────────────────────────────────────────────────────────────────────────

#[gtest]
fn all_children_single() {
    // dart: inner = char('a'); parser = inner.plus(); allChildren(parser) == {inner}; allChildren(inner) empty.
    let parser: Rc<dyn ParserNode> = Rc::new(char('a').plus());
    let a = Analyzer::new(parser.clone());
    let inner = parser.children()[0].clone(); // the char('a') node as it lives in the graph
    let kids = a.all_children(&parser);
    assert_that!(kids.len(), eq(1));
    assert!(Rc::ptr_eq(&kids[0], &inner));
    assert_that!(a.all_children(&inner).len(), eq(0));
}

#[gtest]
fn all_children_multiple() {
    // dart: parser = inner1 & inner2; allChildren(parser) == {inner1, inner2}.
    let parser: Rc<dyn ParserNode> = Rc::new(seq2(char('a'), char('b')));
    let a = Analyzer::new(parser.clone());
    let inner1 = parser.children()[0].clone();
    let inner2 = parser.children()[1].clone();
    let kids = a.all_children(&parser);
    assert_that!(kids.len(), eq(2));
    assert!(contains(&kids, &inner1));
    assert!(contains(&kids, &inner2));
    assert_that!(a.all_children(&inner1).len(), eq(0));
    assert_that!(a.all_children(&inner2).len(), eq(0));
}

#[gtest]
fn all_children_repeated_distinct_instances_not_deduped() {
    // dart's 'repeated': `inner1 | inner2 | inner2` with inner2 the SAME object twice dedups to
    // {inner1, inner2} (2). Our combinators re-wrap each arg in Rc::new, so the two char('b')
    // arms are distinct nodes -> 3, not 2. Same re-wrap divergence as parsers_raw_rc_share.
    let parser: Rc<dyn ParserNode> = Rc::new(choice!(char('a'), char('b'), char('b')));
    let a = Analyzer::new(parser.clone());
    assert_that!(a.all_children(&parser).len(), eq(3));
}

#[gtest]
fn all_children_self_reference_terminates() {
    // dart's 'self reference': undefined set to itself; allChildren(parser) == {parser}. Ours is a
    // SettableParser whose delegate is its own weak ref; all_children must terminate on the cycle
    // (per-walk visited-set) and report the reachable node(s).
    let mut s: SettableParser<()> = SettableParser::undefined();
    let s_ref = s.borrow();
    s.set(s_ref);
    let root: Rc<dyn ParserNode> = Rc::new(s);
    let a = Analyzer::new(root.clone());
    let kids = a.all_children(&root);
    assert_that!(kids.is_empty(), is_false());
    // The cycle is closed through the weak ref, so the reachable set is finite (no infinite loop).
    assert_that!(kids.len(), le(2));
}

#[gtest]
fn all_children_recursive_terminates_over_cycle() {
    // dart's 'recursive': inner2 = undefined; parser = [inner1, inner2].toChoiceParser();
    // inner2.set(parser); allChildren(parser) contains {inner1, inner2, parser} — parser itself
    // included because it's reachable from its own children via the cycle.
    //
    // Divergence: `cap.set(x)` internally does `Rc::new(x)`, so our cycle closes through a *fresh
    // wrapper* of the choice rather than `root` itself. Hence `root` is NOT in its own
    // all_children (we see the re-wrapped copy instead), but the traversal still goes all the way
    // around the cycle — reaching the char leaf beyond the constant — and terminates.
    let mut cap: SettableParser<()> = SettableParser::undefined();
    let parser: Rc<dyn Parser<()>> = Rc::new(choice!(char('a').constant(()), cap.borrow()));
    cap.set(parser.clone());
    let root: Rc<dyn ParserNode> = parser.clone();
    let a = Analyzer::new(root.clone());
    let kids = a.all_children(&root);

    // Terminated with a non-empty, all-distinct set.
    assert_that!(kids.is_empty(), is_false());
    let mut addrs: Vec<*const ()> = kids.iter().map(addr).collect();
    addrs.sort();
    addrs.dedup();
    assert_that!(addrs.len(), eq(kids.len()));

    // The traversal reached around the cycle far enough to find the char('a') leaf.
    assert!(
        kids.iter()
            .any(|k| matches!(k.kind(), NodeKind::Char { .. }))
    );

    // Re-wrap divergence: root itself is not in its own transitive children (the cycle closes
    // through a fresh Rc wrapper of the choice, not `root`).
    assert!(!contains(&kids, &root));
}

// ─────────────────────────────────────────────────────────────────────────────
// findPath / findAllPaths
// ─────────────────────────────────────────────────────────────────────────────

#[gtest]
fn find_path_simple() {
    // dart: parser = char('a'); findPathTo(parser, parser) -> [parser], indexes empty.
    let root: Rc<dyn ParserNode> = Rc::new(char('a'));
    let a = Analyzer::new(root.clone());
    let is_root = |p: &ParserPath| Rc::ptr_eq(&p.target(), &root);

    let path = a.find_path(&root, &is_root).unwrap();
    assert!(Rc::ptr_eq(&path.source(), &root));
    assert!(Rc::ptr_eq(&path.target(), &root));
    assert_that!(path.parsers.len(), eq(1));
    assert_that!(path.indexes.len(), eq(0));

    let paths: Vec<_> = a.find_all_paths(&root, &is_root).collect();
    assert_that!(paths.len(), eq(1));
    assert_that!(paths[0].parsers.len(), eq(1));
    assert_that!(paths[0].indexes.len(), eq(0));
}

#[gtest]
fn find_path_choice() {
    // dart: parser = terminal | terminal (shared terminal) -> 2 paths to the one terminal. Our
    // arms are distinct, so: a path to a *specific* arm is unique ([parser, arm], index [0]); and
    // a kind()-predicate matching any char finds *both* arms -> 2 paths.
    let parser: Rc<dyn ParserNode> = Rc::new(choice!(char('a'), char('b')));
    let a = Analyzer::new(parser.clone());
    let arm0 = parser.children()[0].clone();

    let path = a
        .find_path(&parser, &|p| Rc::ptr_eq(&p.target(), &arm0))
        .unwrap();
    assert!(Rc::ptr_eq(&path.source(), &parser));
    assert!(Rc::ptr_eq(&path.target(), &arm0));
    assert_eq!(path.parsers.len(), 2);
    assert_eq!(path.indexes, vec![0]);

    let is_char = |p: &ParserPath| matches!(p.target().kind(), NodeKind::Char { .. });
    let paths: Vec<_> = a.find_all_paths(&parser, &is_char).collect();
    assert_that!(paths.len(), eq(2));
    assert_eq!(paths[0].indexes, vec![0]);
    assert_eq!(paths[1].indexes, vec![1]);
}

#[gtest]
fn find_path_finds_shortest() {
    // dart's 'length': a shared terminal reachable directly (len 2) and via a repeater (len 3);
    // findPath returns the shortest. Reproduced with a kind()-predicate over distinct chars:
    // seq2(char('a'), char('b').star()) has a char at depth 1 (first arm) and depth 2 (star child).
    let parser: Rc<dyn ParserNode> = Rc::new(seq2(char('a'), char('b').star()));
    let a = Analyzer::new(parser.clone());
    let is_char = |p: &ParserPath| matches!(p.target().kind(), NodeKind::Char { .. });

    let all: Vec<_> = a.find_all_paths(&parser, &is_char).collect();
    assert_that!(all.len(), eq(2)); // [parser, char('a')] and [parser, star, char('b')]

    let shortest = a.find_path(&parser, &is_char).unwrap();
    assert_that!(shortest.parsers.len(), eq(2)); // the direct arm, not the one through the star
}

#[gtest]
fn find_all_paths_false_predicate_is_empty_and_terminates() {
    // dart's 'recursive grammar' / 'self reference': findAllPaths with a never-matching predicate
    // must fully explore a cyclic graph and return empty without looping (per-path cycle guard).
    let mut s: SettableParser<()> = SettableParser::undefined();
    let s_ref = s.borrow();
    s.set(s_ref);
    let root: Rc<dyn ParserNode> = Rc::new(s);
    let a = Analyzer::new(root.clone());
    let paths: Vec<_> = a.find_all_paths(&root, |_: &ParserPath| false).collect();
    assert_that!(paths.is_empty(), is_true());
}

#[gtest]
fn find_path_to_itself() {
    let root: Rc<dyn ParserNode> = Rc::new(char('a').star());
    let a = Analyzer::new(root.clone());
    let path = a.find_path_to(&root, &root).unwrap();
    assert!(Rc::ptr_eq(&path.source(), &root));
    assert!(Rc::ptr_eq(&path.target(), &root));
    assert_eq!(path.parsers.len(), 1);
    assert!(path.indexes.is_empty());
}

#[gtest]
fn find_path_to_child() {
    // seq2(char('a'), char('b').star()): the 'b' is child 0 of child 1.
    let root: Rc<dyn ParserNode> = Rc::new(seq2(char('a'), char('b').star()));
    let a = Analyzer::new(root.clone());
    let star = root.children()[1].clone();
    let b = star.children()[0].clone();
    let path = a.find_path_to(&root, &b).unwrap();
    assert_eq!(path.parsers.len(), 3);
    assert!(Rc::ptr_eq(&path.parsers[0], &root));
    assert!(Rc::ptr_eq(&path.parsers[1], &star));
    assert!(Rc::ptr_eq(&path.parsers[2], &b));
    assert_eq!(path.indexes, vec![1, 0]);
}

#[gtest]
fn find_path_to_finds_shortest() {
    // dart's 'length', where one terminal is reachable directly and through a repeater. Our shared
    // node is a rule's body, which both references lead to. The longer route is child 0, so a
    // depth-first search would find it first.
    let mut rule: SettableParser<char> = SettableParser::undefined();
    rule.set(char('a'));
    let root: Rc<dyn ParserNode> = Rc::new(seq2(rule.borrow().star(), rule.borrow()));
    let a = Analyzer::new(root.clone());
    let path = a.find_path_to(&root, &body(&rule)).unwrap();
    assert_eq!(path.parsers.len(), 3); // [root, reference, body], not [root, star, reference, body]
    assert_eq!(path.indexes, vec![1, 0]);
}

#[gtest]
fn find_all_paths_to_finds_every_route() {
    // The same graph as above, where both routes lead to the rule's body.
    let mut rule: SettableParser<char> = SettableParser::undefined();
    rule.set(char('a'));
    let root: Rc<dyn ParserNode> = Rc::new(seq2(rule.borrow().star(), rule.borrow()));
    let a = Analyzer::new(root.clone());
    let target = body(&rule);
    let paths: Vec<_> = a.find_all_paths_to(&root, &target).collect();
    assert_eq!(paths.len(), 2);
    assert!(paths.iter().all(|p| Rc::ptr_eq(&p.target(), &target)));
    assert_eq!(paths[0].indexes, vec![0, 0, 0]); // [root, star, reference, body]
    assert_eq!(paths[1].indexes, vec![1, 0]); // [root, reference, body]
}

#[gtest]
fn find_path_to_unreachable_target_is_none() {
    // Paths only go down, from a parser to its children.
    let root: Rc<dyn ParserNode> = Rc::new(choice!(char('a'), char('b')));
    let a = Analyzer::new(root.clone());
    let children = root.children();
    assert!(a.find_path_to(&children[0], &root).is_none());
    assert!(a.find_path_to(&children[0], &children[1]).is_none());
}

#[gtest]
fn find_path_terminates_on_a_cycle() {
    // s = s: the only child of the reference is itself.
    let mut s: SettableParser<()> = SettableParser::undefined();
    let s_ref = s.borrow();
    s.set(s_ref);
    let s_body = body(&s);
    let root: Rc<dyn ParserNode> = Rc::new(s);
    let a = Analyzer::new(root.clone());
    assert!(a.find_path(&root, &|_| false).is_none());
    assert!(a.find_path_to(&s_body, &root).is_none());
}

#[gtest]
fn find_path_deep_diamond() {
    // 25 nested choices, each with the same parser as both children, so there are 2^25 paths to the
    // leaf. Collecting them all to pick the shortest hangs; a breadth-first search doesn't. choice!
    // wraps each child in its own Rc, but both have the identity of the node below, so a level is one
    // node, as in dart.
    let mut node: Rc<dyn Parser<char>> = Rc::new(char('x'));
    for _ in 0..25 {
        node = Rc::new(choice!(node.clone(), node));
    }
    let root: Rc<dyn ParserNode> = node;
    let mut leaf = root.clone();
    while let Some(child) = leaf.children().first() {
        leaf = child.clone();
    }
    let a = Analyzer::new(root.clone());

    let path = a.find_path_to(&root, &leaf).unwrap();
    assert_eq!(path.len(), 26);
    assert!(Rc::ptr_eq(&path.target(), &leaf));

    let second = root.children()[1].clone();
    let path = a
        .find_path(&root, &|p| Rc::ptr_eq(&p.target(), &second))
        .unwrap();
    assert_eq!(path.indexes, vec![1]);
}

/// `find_all_paths` finds each path only when asked: on the deep diamond above, with its 2^25 paths
/// to the leaf, taking the first two checks only the parsers on the way to them.
#[gtest]
fn find_all_paths_is_lazy() {
    let mut node: Rc<dyn Parser<char>> = Rc::new(char('x'));
    for _ in 0..25 {
        node = Rc::new(choice!(node.clone(), node));
    }
    let root: Rc<dyn ParserNode> = node;
    let a = Analyzer::new(root.clone());
    let calls = Cell::new(0);
    let is_char = |p: &ParserPath| {
        calls.set(calls.get() + 1);
        matches!(p.target().kind(), NodeKind::Char { .. })
    };

    let mut paths = a.find_all_paths(&root, is_char);
    let first = paths.next().unwrap();
    assert_eq!(first.len(), 26);
    assert_eq!(first.indexes, vec![0; 25]);
    assert_eq!(calls.get(), 26); // the root, 24 choices and the leaf

    // Back up one level, then down the other way to the leaf again.
    let second = paths.next().unwrap();
    let mut expected = vec![0; 25];
    expected[24] = 1;
    assert_eq!(second.indexes, expected);
    assert_eq!(calls.get(), 27);
}

#[gtest]
#[should_panic(expected = "source is not part of this analyzer")]
fn find_path_unknown_source_panics() {
    let a = Analyzer::new(Rc::new(char('a')));
    let other: Rc<dyn ParserNode> = Rc::new(char('b'));
    a.find_path(&other, &|_| true);
}

#[gtest]
#[should_panic(expected = "target is not part of this analyzer")]
fn find_path_to_unknown_target_panics() {
    let root: Rc<dyn ParserNode> = Rc::new(char('a'));
    let a = Analyzer::new(root.clone());
    let other: Rc<dyn ParserNode> = Rc::new(char('b'));
    a.find_path_to(&root, &other);
}

#[gtest]
#[should_panic(expected = "indexes invalid")]
fn parser_path_rejects_an_index_to_the_wrong_child() {
    // Ported from upstream 319fdd9. `choice!` wraps each alternative in its own `Rc`, so `a` is
    // taken from the choice's children rather than built beforehand.
    let parent: Rc<dyn ParserNode> = Rc::new(choice!(char('a'), char('b')));
    let a = parent.children()[0].clone();
    ParserPath::new(vec![parent, a], vec![1]);
}

// ─────────────────────────────────────────────────────────────────────────────
// first-set (the cases upstream a57b1ad adds; the rest of dart's group is in `linter_tests.rs`)
// ─────────────────────────────────────────────────────────────────────────────

/// The first set of `p` as labels, like [`follow`]: "" stands for "can match the empty input".
fn first(analyzer: &Analyzer, p: &Rc<dyn ParserNode>) -> BTreeSet<String> {
    let mut labels: BTreeSet<String> = analyzer.first_set(p).iter().map(label).collect();
    if analyzer.is_nullable(p) {
        labels.insert(String::new());
    }
    labels
}

/// The analyzer keeps one `Rc` for each node, which may be a wrapper, but it finds the caller's own
/// `Rc` by its identity.
#[gtest]
fn analyzer_takes_the_callers_rc_for_a_wrapped_parser() {
    let a: Rc<dyn Parser<char>> = Rc::new(char('a'));
    let root: Rc<dyn ParserNode> = Rc::new(seq2(a.clone(), char('b')));
    let analyzer = Analyzer::new(root.clone());
    let a: Rc<dyn ParserNode> = a;

    let first_set = analyzer.first_set(&a);
    assert_that!(first_set.len(), eq(1));
    assert_that!(addr(&first_set[0]), eq(addr(&a)));
    // The analyzer's `Rc` is `seq2`'s wrapper, so `Rc::ptr_eq` can't tell they're one node.
    assert!(!Rc::ptr_eq(&first_set[0], &a));

    let follow: Vec<String> = analyzer.follow_set(&a).iter().map(label).collect();
    assert_that!(follow, elements_are![eq("b")]);
    let path = analyzer.find_path_to(&root, &a).expect("a is reachable");
    assert_that!(path.parsers.len(), eq(2));
}

#[gtest]
fn first_set_empty_string() {
    // It is a leaf, so it's in its own first set, like epsilon().
    let parser: Rc<dyn ParserNode> = Rc::new(string(""));
    let analyzer = Analyzer::new(parser.clone());
    let first_set = analyzer.first_set(&parser);
    assert_that!(first_set.len(), eq(1));
    assert!(Rc::ptr_eq(&first_set[0], &parser));
    assert_that!(analyzer.is_nullable(&parser), is_true());
}

#[gtest]
fn first_set_trimming_non_nullable_delegate() {
    // The delegate has to consume, so the right trimmer can't come first.
    let parser: Rc<dyn ParserNode> = Rc::new(char('a').trim_with(char(' '), char('!')));
    let analyzer = Analyzer::new(parser.clone());
    assert_that!(first(&analyzer, &parser), eq(&labels(&[" ", "a"])));
}

#[gtest]
fn first_set_trimming_nullable_delegate() {
    let parser: Rc<dyn ParserNode> = Rc::new(char('a').opt().trim_with(char(' '), char('!')));
    let analyzer = Analyzer::new(parser.clone());
    assert_that!(first(&analyzer, &parser), eq(&labels(&[" ", "a", "!", ""])));
}

#[gtest]
fn first_set_separated_non_nullable_element() {
    // Not in dart: the element has to consume, so the separator can't come first.
    let parser: Rc<dyn ParserNode> = Rc::new(char('a').plus_sep(char(','), Trailing::Disallowed));
    let analyzer = Analyzer::new(parser.clone());
    assert_that!(first(&analyzer, &parser), eq(&labels(&["a"])));
}

#[gtest]
fn first_set_separated_nullable_element() {
    // The first half of dart's 'separated repeating (nullable element)'. An epsilon() member would
    // be labelled by its Debug, so this also checks that it's filtered out.
    let parser: Rc<dyn ParserNode> = Rc::new(epsilon().plus_sep(char(','), Trailing::Disallowed));
    let analyzer = Analyzer::new(parser.clone());
    assert_that!(first(&analyzer, &parser), eq(&labels(&[",", ""])));
}

#[gtest]
fn first_set_separated_nullable_element_with_required_separator() {
    // Not in dart, which calls both of these nullable: the element can match empty, but two elements
    // need a separator between them, and a required trailing one is needed even after a single
    // element. (`plus_sep` with a required trailing separator wouldn't do here: with this element it
    // takes every separator for itself and always fails.)
    let two: Rc<dyn ParserNode> = Rc::new(char('a').opt().times_with_sep(
        2,
        char(','),
        Trailing::Disallowed,
    ));
    let trailing: Rc<dyn ParserNode> = Rc::new(char('a').opt().times_with_sep(
        1,
        char(','),
        Trailing::Required,
    ));
    for parser in [two, trailing] {
        let analyzer = Analyzer::new(parser.clone());
        assert_that!(first(&analyzer, &parser), eq(&labels(&["a", ","])));
    }
}

#[gtest]
fn first_set_limited_repeater() {
    // dart's 'limited repeating', plus the greedy repeaters. The delegate has to run at least once
    // in a plus, so its limit can't come first.
    let plus_lazy: Rc<dyn ParserNode> = Rc::new(char('a').plus_lazy(char('b')));
    let plus_greedy: Rc<dyn ParserNode> = Rc::new(char('a').plus_greedy(char('b')));
    for parser in [plus_lazy, plus_greedy] {
        let analyzer = Analyzer::new(parser.clone());
        assert_that!(first(&analyzer, &parser), eq(&labels(&["a"])));
    }

    let star_lazy: Rc<dyn ParserNode> = Rc::new(char('a').star_lazy(char('b')));
    let star_greedy: Rc<dyn ParserNode> = Rc::new(char('a').star_greedy(char('b')));
    for parser in [star_lazy, star_greedy] {
        let analyzer = Analyzer::new(parser.clone());
        assert_that!(first(&analyzer, &parser), eq(&labels(&["a", "b", ""])));
    }
}

#[gtest]
fn first_set_lookahead() {
    // What a positive lookahead looks for has to come next, so nothing after it is in the first set,
    // even though it's nullable. What a negative one looks for can't come next, so it's left out (not
    // in dart, which treats both alike).
    let and: Rc<dyn ParserNode> = Rc::new(seq2(char('a').and(), char('z')));
    let not: Rc<dyn ParserNode> = Rc::new(seq2(char('a').not(), char('z')));
    for (parser, lookahead_first, sequence_first) in [
        (and, labels(&["a", ""]), labels(&["a"])),
        (not, labels(&[""]), labels(&["z"])),
    ] {
        let analyzer = Analyzer::new(parser.clone());
        assert_that!(
            first(&analyzer, &parser.children()[0]),
            eq(&lookahead_first)
        );
        assert_that!(first(&analyzer, &parser), eq(&sequence_first));
    }

    // Matches empty when an 'a' comes next, so it's nullable, but it can't start with a 'z'.
    let parser: Rc<dyn ParserNode> = Rc::new(seq2(char('a').and(), char('z').opt()));
    let analyzer = Analyzer::new(parser.clone());
    assert_that!(first(&analyzer, &parser), eq(&labels(&["a", ""])));
}

// ─────────────────────────────────────────────────────────────────────────────
// follow-set (dart's 'follow-set' group, including the cases upstream a57b1ad adds)
// ─────────────────────────────────────────────────────────────────────────────

/// The follow set of `p` as labels, standing in for dart's `expectTerminals`. Dart runs each member
/// as a parser over every printable char and ""; ours are type-erased, so they're labelled by
/// `kind()` instead: an exact char parser is that char, and "can be followed by the end of input"
/// is "". Any other member shows up by its `Debug`, so an unexpected one fails visibly.
fn follow(analyzer: &Analyzer, p: &Rc<dyn ParserNode>) -> BTreeSet<String> {
    let mut labels: BTreeSet<String> = analyzer.follow_set(p).iter().map(label).collect();
    if analyzer.is_followed_by_end(p) {
        labels.insert(String::new());
    }
    labels
}

fn label(p: &Rc<dyn ParserNode>) -> String {
    match p.kind() {
        NodeKind::Char {
            kind: CharKind::Exact(c),
            ..
        } => c.to_string(),
        other => format!("{other:?}"),
    }
}

fn labels(expected: &[&str]) -> BTreeSet<String> {
    expected.iter().map(|s| s.to_string()).collect()
}

/// The node a rule's references lead to: the parser `set` stored. Each `.borrow()` of a rule is its
/// own node in our graph, with its own follow set, so dart's follow set of the rule is the one on
/// this node, which every reference shares.
fn body<T: Debug + 'static>(rule: &SettableParser<T>) -> Rc<dyn ParserNode> {
    ParserNode::children(rule)[0].clone()
}

#[gtest]
fn follow_set_plus() {
    let parser: Rc<dyn ParserNode> = Rc::new(char('a').plus());
    let analyzer = Analyzer::new(parser.clone());
    assert_that!(follow(&analyzer, &parser), eq(&labels(&[""])));
    assert_that!(
        follow(&analyzer, &parser.children()[0]),
        eq(&labels(&["a", ""]))
    );
}

#[gtest]
fn follow_set_star() {
    let parser: Rc<dyn ParserNode> = Rc::new(char('a').star());
    let analyzer = Analyzer::new(parser.clone());
    assert_that!(follow(&analyzer, &parser), eq(&labels(&[""])));
    assert_that!(
        follow(&analyzer, &parser.children()[0]),
        eq(&labels(&["a", ""]))
    );
}

#[gtest]
fn follow_set_optional() {
    let parser: Rc<dyn ParserNode> = Rc::new(char('a').opt());
    let analyzer = Analyzer::new(parser.clone());
    let delegate = parser.children()[0].clone();
    assert_that!(follow(&analyzer, &parser), eq(&labels(&[""])));
    assert_that!(follow(&analyzer, &delegate), eq(&labels(&[""])));
}

#[gtest]
fn follow_set_choice() {
    let parser: Rc<dyn ParserNode> = Rc::new(choice!(char('a'), char('b')));
    let analyzer = Analyzer::new(parser.clone());
    let children = parser.children();
    assert_that!(follow(&analyzer, &parser), eq(&labels(&[""])));
    assert_that!(follow(&analyzer, &children[0]), eq(&labels(&[""])));
    assert_that!(follow(&analyzer, &children[1]), eq(&labels(&[""])));
}

#[gtest]
fn follow_set_epsilon_choice() {
    let parser: Rc<dyn ParserNode> = Rc::new(choice!(char('a').constant(()), epsilon()));
    let analyzer = Analyzer::new(parser.clone());
    let children = parser.children();
    assert_that!(follow(&analyzer, &parser), eq(&labels(&[""])));
    assert_that!(follow(&analyzer, &children[0]), eq(&labels(&[""])));
    assert_that!(follow(&analyzer, &children[1]), eq(&labels(&[""])));
}

#[gtest]
fn follow_set_sequence() {
    let parser: Rc<dyn ParserNode> = Rc::new(seq2(char('a'), char('b')));
    let analyzer = Analyzer::new(parser.clone());
    let children = parser.children();
    assert_that!(follow(&analyzer, &parser), eq(&labels(&[""])));
    assert_that!(follow(&analyzer, &children[0]), eq(&labels(&["b"])));
    assert_that!(follow(&analyzer, &children[1]), eq(&labels(&[""])));
}

#[gtest]
fn follow_set_epsilon_sequence() {
    let parser: Rc<dyn ParserNode> = Rc::new(seq2(epsilon(), char('a')));
    let analyzer = Analyzer::new(parser.clone());
    let children = parser.children();
    assert_that!(follow(&analyzer, &parser), eq(&labels(&[""])));
    assert_that!(follow(&analyzer, &children[0]), eq(&labels(&["a"])));
    assert_that!(follow(&analyzer, &children[1]), eq(&labels(&[""])));
}

#[gtest]
fn follow_set_optional_sequence() {
    let parser: Rc<dyn ParserNode> = Rc::new(seq2(char('a'), char('b').opt()));
    let analyzer = Analyzer::new(parser.clone());
    let children = parser.children();
    assert_that!(follow(&analyzer, &parser), eq(&labels(&[""])));
    assert_that!(follow(&analyzer, &children[0]), eq(&labels(&["b", ""])));
    assert_that!(follow(&analyzer, &children[1]), eq(&labels(&[""])));
}

#[gtest]
fn follow_set_uebersetzerbau_grammar() {
    // S = A B c d; A = a | B; B = b | e, with e = epsilon(). Dart shares plain parsers here; we
    // make every symbol a rule so that each is one node we can ask about (see `body`).
    let mut s = SettableParser::<()>::undefined();
    let mut rule_a = SettableParser::<()>::undefined();
    let mut rule_b = SettableParser::<()>::undefined();
    let mut a = SettableParser::<()>::undefined();
    let mut b = SettableParser::<()>::undefined();
    let mut c = SettableParser::<()>::undefined();
    let mut d = SettableParser::<()>::undefined();
    let mut e = SettableParser::<()>::undefined();
    a.set(char('a').constant(()));
    b.set(char('b').constant(()));
    c.set(char('c').constant(()));
    d.set(char('d').constant(()));
    e.set(epsilon());
    rule_b.set(choice!(b.borrow(), e.borrow()));
    rule_a.set(choice!(a.borrow(), rule_b.borrow()));
    s.set(seq4(rule_a.borrow(), rule_b.borrow(), c.borrow(), d.borrow()).constant(()));
    let s_body = body(&s);
    let analyzer = Analyzer::new(Rc::new(s));
    assert_that!(follow(&analyzer, &s_body), eq(&labels(&[""])));
    assert_that!(follow(&analyzer, &body(&rule_a)), eq(&labels(&["b", "c"])));
    assert_that!(follow(&analyzer, &body(&rule_b)), eq(&labels(&["b", "c"])));
    assert_that!(follow(&analyzer, &body(&a)), eq(&labels(&["b", "c"])));
    assert_that!(follow(&analyzer, &body(&b)), eq(&labels(&["b", "c"])));
    assert_that!(follow(&analyzer, &body(&c)), eq(&labels(&["d"])));
    assert_that!(follow(&analyzer, &body(&d)), eq(&labels(&[""])));
    assert_that!(follow(&analyzer, &body(&e)), eq(&labels(&["b", "c"])));
}

#[gtest]
fn follow_set_dragon_grammar() {
    // E = T E'; E' = ('+' T E')?; T = F T'; T' = ('*' F T')?; F = '(' E ')' | 'i'
    let mut e = SettableParser::<()>::undefined();
    let mut ep = SettableParser::<()>::undefined();
    let mut t = SettableParser::<()>::undefined();
    let mut tp = SettableParser::<()>::undefined();
    let mut f = SettableParser::<()>::undefined();
    e.set(seq2(t.borrow(), ep.borrow()).constant(()));
    ep.set(
        seq3(char('+').constant(()), t.borrow(), ep.borrow())
            .opt()
            .constant(()),
    );
    t.set(seq2(f.borrow(), tp.borrow()).constant(()));
    tp.set(
        seq3(char('*').constant(()), f.borrow(), tp.borrow())
            .opt()
            .constant(()),
    );
    f.set(choice!(
        seq3(char('(').constant(()), e.borrow(), char(')').constant(())).constant(()),
        char('i').constant(()),
    ));
    let e_body = body(&e);
    let analyzer = Analyzer::new(Rc::new(e));
    assert_that!(follow(&analyzer, &e_body), eq(&labels(&[")", ""])));
    assert_that!(follow(&analyzer, &body(&ep)), eq(&labels(&[")", ""])));
    assert_that!(follow(&analyzer, &body(&t)), eq(&labels(&[")", "+", ""])));
    assert_that!(follow(&analyzer, &body(&tp)), eq(&labels(&[")", "+", ""])));
    assert_that!(
        follow(&analyzer, &body(&f)),
        eq(&labels(&[")", "+", "*", ""]))
    );
}

#[gtest]
fn follow_set_ambiguous_grammar() {
    // S = A B | a; A = S B | b; B = B A | a
    let mut s = SettableParser::<()>::undefined();
    let mut rule_a = SettableParser::<()>::undefined();
    let mut rule_b = SettableParser::<()>::undefined();
    let mut a = SettableParser::<()>::undefined();
    let mut b = SettableParser::<()>::undefined();
    s.set(choice!(
        seq2(rule_a.borrow(), rule_b.borrow()).constant(()),
        a.borrow(),
    ));
    rule_a.set(choice!(
        seq2(s.borrow(), rule_b.borrow()).constant(()),
        b.borrow(),
    ));
    a.set(char('a').constant(()));
    rule_b.set(choice!(
        seq2(rule_b.borrow(), rule_a.borrow()).constant(()),
        a.borrow(),
    ));
    b.set(char('b').constant(()));
    let s_body = body(&s);
    let analyzer = Analyzer::new(Rc::new(s));
    assert_that!(follow(&analyzer, &s_body), eq(&labels(&["a", ""])));
    assert_that!(
        follow(&analyzer, &body(&rule_a)),
        eq(&labels(&["a", "b", ""]))
    );
    assert_that!(
        follow(&analyzer, &body(&rule_b)),
        eq(&labels(&["a", "b", ""]))
    );
    assert_that!(follow(&analyzer, &body(&a)), eq(&labels(&["a", "b", ""])));
    assert_that!(follow(&analyzer, &body(&b)), eq(&labels(&["a", "b", ""])));
}

#[gtest]
fn follow_set_recursive_grammar() {
    // S = P | p; P = S '+' S
    let mut s = SettableParser::<()>::undefined();
    let mut rule_p = SettableParser::<()>::undefined();
    let mut p = SettableParser::<()>::undefined();
    let mut plus = SettableParser::<()>::undefined();
    s.set(choice!(rule_p.borrow(), p.borrow()));
    rule_p.set(seq3(s.borrow(), plus.borrow(), s.borrow()).constant(()));
    p.set(char('p').constant(()));
    plus.set(char('+').constant(()));
    let s_body = body(&s);
    let analyzer = Analyzer::new(Rc::new(s));
    assert_that!(follow(&analyzer, &s_body), eq(&labels(&["+", ""])));
    assert_that!(follow(&analyzer, &body(&rule_p)), eq(&labels(&["+", ""])));
    assert_that!(follow(&analyzer, &body(&p)), eq(&labels(&["+", ""])));
}

#[gtest]
fn follow_set_self_reference() {
    // The reference's only child is itself, so its follow set is copied into itself.
    let mut s = SettableParser::<()>::undefined();
    let s_ref = s.borrow();
    s.set(s_ref);
    let s_body = body(&s);
    let analyzer = Analyzer::new(Rc::new(s));
    assert_that!(follow(&analyzer, &s_body), eq(&labels(&[""])));
}

#[gtest]
fn follow_set_trimming_non_nullable_delegate() {
    let parser: Rc<dyn ParserNode> =
        Rc::new(seq2(char('a').trim_with(char(' '), char('!')), char('z')));
    let analyzer = Analyzer::new(parser.clone());
    let trim = parser.children()[0].children(); // [left, delegate, right]
    assert_that!(follow(&analyzer, &trim[0]), eq(&labels(&[" ", "a"])));
    assert_that!(follow(&analyzer, &trim[1]), eq(&labels(&["!", "z"])));
    assert_that!(follow(&analyzer, &trim[2]), eq(&labels(&["!", "z"])));
}

#[gtest]
fn follow_set_trimming_nullable_delegate() {
    let parser: Rc<dyn ParserNode> = Rc::new(seq2(
        char('a').opt().trim_with(char(' '), char('!')),
        char('z'),
    ));
    let analyzer = Analyzer::new(parser.clone());
    let trim = parser.children()[0].children(); // [left, delegate, right]
    assert_that!(
        follow(&analyzer, &trim[0]),
        eq(&labels(&[" ", "a", "!", "z"]))
    );
    assert_that!(follow(&analyzer, &trim[1]), eq(&labels(&["!", "z"])));
    assert_that!(follow(&analyzer, &trim[2]), eq(&labels(&["!", "z"])));
}

#[gtest]
fn follow_set_separated() {
    let parser: Rc<dyn ParserNode> = Rc::new(seq2(
        char('a').plus_with_sep(char(','), Trailing::Disallowed),
        char('z'),
    ));
    let analyzer = Analyzer::new(parser.clone());
    let separated = parser.children()[0].children(); // [element, separator]
    assert_that!(follow(&analyzer, &separated[0]), eq(&labels(&[",", "z"])));
    assert_that!(follow(&analyzer, &separated[1]), eq(&labels(&["a"])));
}

#[gtest]
fn follow_set_separated_nullable_element() {
    // Dart's test also checks the first set; that half is `first_set_separated_nullable_element`.
    let parser: Rc<dyn ParserNode> =
        Rc::new(epsilon().plus_with_sep(char(','), Trailing::Disallowed));
    let analyzer = Analyzer::new(parser.clone());
    let separator = parser.children()[1].clone();
    assert_that!(follow(&analyzer, &separator), eq(&labels(&[",", ""])));
}

#[gtest]
fn follow_set_separated_trailing_allowed() {
    // Not in dart, which has no trailing separators: the last separator can end the list.
    let parser: Rc<dyn ParserNode> = Rc::new(seq2(
        char('a').plus_with_sep(char(','), Trailing::Allowed),
        char('z'),
    ));
    let analyzer = Analyzer::new(parser.clone());
    let separated = parser.children()[0].children(); // [element, separator]
    assert_that!(follow(&analyzer, &separated[0]), eq(&labels(&[",", "z"])));
    assert_that!(follow(&analyzer, &separated[1]), eq(&labels(&["a", "z"])));
}

#[gtest]
fn follow_set_separated_trailing_required() {
    // Not in dart: every element, the last one included, is followed by a separator.
    let parser: Rc<dyn ParserNode> = Rc::new(seq2(
        char('a').plus_with_sep(char(','), Trailing::Required),
        char('z'),
    ));
    let analyzer = Analyzer::new(parser.clone());
    let separated = parser.children()[0].children(); // [element, separator]
    assert_that!(follow(&analyzer, &separated[0]), eq(&labels(&[","])));
    assert_that!(follow(&analyzer, &separated[1]), eq(&labels(&["a", "z"])));
}

#[gtest]
fn follow_set_separated_running_once() {
    // Not in dart, which ignores `max`: a single element has no separator after it unless a trailing
    // one is required, and then nothing but the rest of the input follows that separator.
    for (trailing, after_element, after_separator) in [
        (Trailing::Disallowed, labels(&["z"]), labels(&[])),
        (Trailing::Required, labels(&[","]), labels(&["z"])),
    ] {
        let parser: Rc<dyn ParserNode> = Rc::new(seq2(
            char('a').times_with_sep(1, char(','), trailing),
            char('z'),
        ));
        let analyzer = Analyzer::new(parser.clone());
        let separated = parser.children()[0].children(); // [element, separator]
        assert_that!(follow(&analyzer, &separated[0]), eq(&after_element));
        assert_that!(follow(&analyzer, &separated[1]), eq(&after_separator));
    }
}

#[gtest]
fn follow_set_separated_nullable_element_running_twice() {
    // Not in dart, which ignores `max`: there's only one separator, so it can't follow itself, even
    // though the element after it can match empty.
    let parser: Rc<dyn ParserNode> = Rc::new(seq2(
        char('a')
            .opt()
            .times_with_sep(2, char(','), Trailing::Disallowed),
        char('z'),
    ));
    let analyzer = Analyzer::new(parser.clone());
    let separated = parser.children()[0].children(); // [element, separator]
    assert_that!(follow(&analyzer, &separated[0]), eq(&labels(&[",", "z"])));
    assert_that!(follow(&analyzer, &separated[1]), eq(&labels(&["a", "z"])));
}

#[gtest]
fn follow_set_repeater_that_never_runs() {
    // Not in dart: with max 0 nothing follows the delegate, and what comes before the repeater is
    // followed by what comes after it.
    let parser: Rc<dyn ParserNode> = Rc::new(seq3(char('x'), char('a').rep(0, Some(0)), char('z')));
    let analyzer = Analyzer::new(parser.clone());
    let children = parser.children(); // [x, repeater, z]
    assert_that!(follow(&analyzer, &children[0]), eq(&labels(&["z"])));
    assert_that!(
        follow(&analyzer, &children[1].children()[0]),
        eq(&labels(&[]))
    );
}

#[gtest]
fn follow_set_repeater_running_at_most_once() {
    // Not in dart: with max 1 the delegate isn't followed by itself.
    let parser: Rc<dyn ParserNode> = Rc::new(char('a').rep(0, Some(1)));
    let analyzer = Analyzer::new(parser.clone());
    assert_that!(follow(&analyzer, &parser.children()[0]), eq(&labels(&[""])));
}

#[gtest]
fn follow_set_limited_repeater_running_at_most_once() {
    // Not in dart: with max 1 the delegate isn't followed by itself, but still by the limit.
    let lazy: Rc<dyn ParserNode> = Rc::new(char('a').rep_lazy(char('b'), 0, Some(1)));
    let greedy: Rc<dyn ParserNode> = Rc::new(char('a').rep_greedy(char('b'), 0, Some(1)));
    for parser in [lazy, greedy] {
        let analyzer = Analyzer::new(parser.clone());
        let children = parser.children(); // [delegate, limit]
        assert_that!(follow(&analyzer, &children[0]), eq(&labels(&["b"])));
        assert_that!(follow(&analyzer, &children[1]), eq(&labels(&[""])));
    }
}

#[gtest]
fn follow_set_lookahead() {
    // What comes before a positive lookahead is followed by its delegate. The delegate of a negative
    // one is what can't come next, so what comes before it is followed by what comes after it.
    let and: Rc<dyn ParserNode> = Rc::new(seq3(char('x'), char('a').and(), char('z')));
    let not: Rc<dyn ParserNode> = Rc::new(seq3(char('x'), char('a').not(), char('z')));
    for (parser, after_x) in [(and, labels(&["a"])), (not, labels(&["z"]))] {
        let analyzer = Analyzer::new(parser.clone());
        let children = parser.children(); // [x, lookahead, z]
        assert_that!(follow(&analyzer, &children[0]), eq(&after_x));
        assert_that!(follow(&analyzer, &children[1]), eq(&labels(&["z"])));
        // The lookahead's delegate is followed by whatever follows the lookahead.
        assert_that!(
            follow(&analyzer, &children[1].children()[0]),
            eq(&labels(&["z"]))
        );
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// SequenceParser is a sequence to the analyzer, as a `SeqN` is
// ─────────────────────────────────────────────────────────────────────────────

fn sequence<T: Debug + 'static>(parts: Vec<Rc<dyn Parser<T>>>) -> Rc<dyn ParserNode> {
    Rc::new(SequenceParser::new(parts))
}

#[gtest]
fn sequence_parser_first_set_and_nullability() {
    let required = sequence::<char>(vec![Rc::new(char('a')), Rc::new(char('b'))]);
    let analyzer = Analyzer::new(required.clone());
    assert_that!(first(&analyzer, &required), eq(&labels(&["a"])));
    assert_that!(analyzer.is_nullable(&required), is_false());

    let optional_first =
        sequence::<Option<char>>(vec![Rc::new(char('a').opt()), Rc::new(char('b').map(Some))]);
    let analyzer = Analyzer::new(optional_first.clone());
    assert_that!(first(&analyzer, &optional_first), eq(&labels(&["a", "b"])));
    assert_that!(analyzer.is_nullable(&optional_first), is_false());

    let all_optional =
        sequence::<Option<char>>(vec![Rc::new(char('a').opt()), Rc::new(char('b').opt())]);
    let analyzer = Analyzer::new(all_optional.clone());
    assert_that!(
        first(&analyzer, &all_optional),
        eq(&labels(&["", "a", "b"]))
    );
    assert_that!(analyzer.always_succeeds(&all_optional), is_true());
}

#[gtest]
fn sequence_parser_empty_is_nullable_and_always_succeeds() {
    let empty = sequence::<char>(vec![]);
    let analyzer = Analyzer::new(empty.clone());
    assert_that!(analyzer.is_nullable(&empty), is_true());
    assert_that!(analyzer.always_succeeds(&empty), is_true());
    // With no children it's a terminal, as dart's `isTerminal` says, so like `epsilon()` it's in
    // its own first set.
    assert_that!(first(&analyzer, &empty), eq(&labels(&["", "Seq"])));
}

#[gtest]
fn sequence_parser_left_recursion() {
    let left_recursive = |first_is_rule: bool| {
        let mut rule = SettableParser::<Vec<()>>::undefined();
        let mut parts: Vec<Rc<dyn Parser<()>>> =
            vec![Rc::new(char('a').unit()), Rc::new(rule.borrow().unit())];
        if first_is_rule {
            parts.reverse();
        }
        rule.set(
            SequenceParser::new(parts)
                .opt()
                .map(Option::unwrap_or_default),
        );
        // The kinds of the parsers reported. Like dart, it reports every member of the cycle.
        let kinds: Vec<String> = linter(Rc::new(rule.clone()), &[&LeftRecursion])
            .into_iter()
            .map(|issue| label(&issue.parser))
            .collect();
        kinds
    };
    let reported = left_recursive(true);
    assert!(reported.iter().any(|kind| kind == "Seq"), "{reported:?}");
    assert_that!(left_recursive(false), is_empty());
}
