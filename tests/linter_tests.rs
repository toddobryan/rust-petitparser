//! Tests for the reflection / linter infrastructure.
//!
//! Covers:
//! - `Analyzer` graph traversal (parsers collection, deduplication)
//! - `Analyzer::is_nullable` (simple and composite grammars)
//! - `Analyzer::always_succeeds`, checked against real parses
//! - `Analyzer::first_set` (count- and nullability-based assertions)
//! - `Analyzer::cycle_set` (acyclic → empty, cyclic → non-empty)
//! - `linter()` runner and individual rules: `NullableRepeater`, `UnresolvedSettable`

use googletest::prelude::*;
use rust_petitparser::prelude::*;
use std::fmt::Debug;
use std::rc::Rc;

// ─────────────────────────────────────────────────────────────────────────────
// Helpers
// ─────────────────────────────────────────────────────────────────────────────

fn assert_no_issues(root: Rc<dyn ParserNode>, rules: &[&dyn LinterRule]) {
    let issues = linter(root, rules);
    assert!(
        issues.is_empty(),
        "expected no issues but got: {:?}",
        issues.iter().map(|i| i.title.as_str()).collect::<Vec<_>>()
    );
}

fn assert_one_issue(root: Rc<dyn ParserNode>, rules: &[&dyn LinterRule], expected_title: &str) {
    let issues = linter(root, rules);
    assert_eq!(
        issues.len(),
        1,
        "expected 1 issue ({expected_title}) but got {}: {:?}",
        issues.len(),
        issues.iter().map(|i| i.title.as_str()).collect::<Vec<_>>()
    );
    assert_eq!(issues[0].title, expected_title);
}

// ─────────────────────────────────────────────────────────────────────────────
// Graph traversal — Analyzer::parsers
// ─────────────────────────────────────────────────────────────────────────────

#[gtest]
fn parsers_single_leaf() {
    let p: Rc<dyn ParserNode> = Rc::new(char('a'));
    let a = Analyzer::new(p);
    assert_that!(a.parsers.len(), eq(1));
}

#[gtest]
fn parsers_nested() {
    // star(char('a')) → 2 nodes: the star + char('a')
    let p: Rc<dyn ParserNode> = Rc::new(char('a').star());
    let a = Analyzer::new(p);
    assert_that!(a.parsers.len(), eq(2));
}

#[gtest]
fn parsers_branched() {
    // choice!(char('a'), char('b')) → 3 nodes
    let p: Rc<dyn ParserNode> = Rc::new(choice!(char('a'), char('b')));
    let a = Analyzer::new(p);
    assert_that!(a.parsers.len(), eq(3));
}

#[gtest]
fn parsers_rc_share_dedupes() {
    // seq2(a, a) where a is the same Rc. seq2 wraps each argument in an Rc of its own, but a
    // wrapper has the identity of the parser inside it (`ParserNode::identity`), so the
    // analyzer sees 2 nodes, seq2 and the char, as dart's `allParser` 'duplicated' test does
    // (`parser2.seq(parser2)` -> {parser1, parser2}).
    let a: Rc<dyn Parser<char>> = Rc::new(char('a'));
    let p: Rc<dyn ParserNode> = Rc::new(seq2(a.clone(), a.clone()));
    let a = Analyzer::new(p);
    assert_that!(a.parsers.len(), eq(2));
}

#[gtest]
fn duplicate_parser_ignores_a_shared_rc() {
    // Before wrappers took their parser's identity, each wrapper was a node of its own, equal to
    // the other, so DuplicateParser reported 2 instances of a parser that was already shared.
    let a: Rc<dyn Parser<char>> = Rc::new(char('a'));
    let p: Rc<dyn ParserNode> = Rc::new(seq2(a.clone(), a.clone()));
    assert_no_issues(p, &[&DuplicateParser]);
}

#[grammar]
mod shared_rule_grammar {
    // `shared()` is called twice from `start()`'s body; the #[grammar] macro rewrites both
    // call sites to `shared.borrow()` (a SettableParserRef weak ref into the same
    // SettableParser slot), so the *underlying* `char('a')` leaf is the same Rc both times.
    pub fn start() -> impl Parser<(char, char)> {
        seq2(shared(), shared())
    }
    fn shared() -> impl Parser<char> {
        char('a')
    }
}

#[gtest]
fn parsers_grammar_shared_rule_dedupes() {
    // Mirrors dart's `allParser` 'duplicated' test intent: a rule referenced twice should
    // contribute its leaf parser to the graph exactly once, not once per call site. The two
    // `shared.borrow()` call sites still produce two distinct SettableParserRef wrapper
    // nodes (an unavoidable Weak-ref indirection cost, same as the self-referential case
    // above) -- but both resolve through the same underlying SettableParser slot, so the
    // `char('a')` leaf itself is not duplicated.
    let g = SharedRuleGrammar::new();
    let root: Rc<dyn ParserNode> = Rc::new(g);
    let analyzer = Analyzer::new(root);
    let char_leaf_count = analyzer
        .parsers
        .iter()
        .filter(|p| {
            matches!(
                p.kind(),
                NodeKind::Char { .. } | NodeKind::PredicateChar { .. }
            )
        })
        .count();
    assert_that!(char_leaf_count, eq(1));
}

#[gtest]
fn parsers_self_referential_terminates_without_infinite_loop() {
    // s.set(s.borrow()): SettableParser whose delegate is its own weak ref.
    // The seen-set stops the DFS from looping.
    // Yields 2 nodes: SettableParser (root) + SettableParserRef (the borrow).
    let mut s: SettableParser<()> = SettableParser::undefined();
    let s_ref = s.borrow();
    s.set(s_ref);
    let root: Rc<dyn ParserNode> = Rc::new(s);
    let a = Analyzer::new(root);
    assert_that!(a.parsers.len(), eq(2));
}

// ─────────────────────────────────────────────────────────────────────────────
// is_nullable — simple parsers
// ─────────────────────────────────────────────────────────────────────────────

#[gtest]
fn is_nullable_char_is_false() {
    let p: Rc<dyn ParserNode> = Rc::new(char('a'));
    let a = Analyzer::new(p.clone());
    assert_that!(a.is_nullable(&p), is_false());
}

#[gtest]
fn is_nullable_epsilon_is_true() {
    let p: Rc<dyn ParserNode> = Rc::new(epsilon());
    let a = Analyzer::new(p.clone());
    assert_that!(a.is_nullable(&p), is_true());
}

#[gtest]
fn is_nullable_plus_is_false() {
    let p: Rc<dyn ParserNode> = Rc::new(char('a').plus());
    let a = Analyzer::new(p.clone());
    assert_that!(a.is_nullable(&p), is_false());
}

#[gtest]
fn is_nullable_star_is_true() {
    let p: Rc<dyn ParserNode> = Rc::new(char('a').star());
    let a = Analyzer::new(p.clone());
    assert_that!(a.is_nullable(&p), is_true());
}

#[gtest]
fn is_nullable_opt_is_true() {
    let opt: Rc<dyn ParserNode> = Rc::new(char('a').opt());
    let opt_with: Rc<dyn ParserNode> = Rc::new(char('a').opt_with('!'));
    for p in [opt, opt_with] {
        let a = Analyzer::new(p.clone());
        assert_that!(a.is_nullable(&p), is_true());
    }
}

#[gtest]
fn is_nullable_choice_of_non_nullables_is_false() {
    let p: Rc<dyn ParserNode> = Rc::new(choice!(char('a'), char('b')));
    let a = Analyzer::new(p.clone());
    assert_that!(a.is_nullable(&p), is_false());
}

#[gtest]
fn is_nullable_choice_with_epsilon_is_true() {
    let p: Rc<dyn ParserNode> = Rc::new(choice!(char('a').constant(()), epsilon()));
    let a = Analyzer::new(p.clone());
    assert_that!(a.is_nullable(&p), is_true());
}

#[gtest]
fn is_nullable_sequence_of_non_nullables_is_false() {
    let p: Rc<dyn ParserNode> = Rc::new(seq2(char('a'), char('b')).map(|_| ()));
    let a = Analyzer::new(p.clone());
    assert_that!(a.is_nullable(&p), is_false());
}

#[gtest]
fn is_nullable_sequence_nullable_first_nonnullable_second_is_false() {
    // seq2(epsilon, char('a')): first is nullable but second is not → not nullable
    let p: Rc<dyn ParserNode> =
        Rc::new(seq2(epsilon().map(|_| ()), char('a').constant(())).map(|_| ()));
    let a = Analyzer::new(p.clone());
    assert_that!(a.is_nullable(&p), is_false());
}

#[gtest]
fn is_nullable_sequence_both_nullable_is_true() {
    // seq2(epsilon, star(char('a'))): both children nullable → sequence is nullable
    let p: Rc<dyn ParserNode> =
        Rc::new(seq2(epsilon().map(|_| ()), char('a').star().map(|_| ())).map(|_| ()));
    let a = Analyzer::new(p.clone());
    assert_that!(a.is_nullable(&p), is_true());
}

#[gtest]
fn is_nullable_empty_string_is_true() {
    let p: Rc<dyn ParserNode> = Rc::new(string(""));
    let a = Analyzer::new(p.clone());
    assert_that!(a.is_nullable(&p), is_true());

    let p: Rc<dyn ParserNode> = Rc::new(string("a"));
    let a = Analyzer::new(p.clone());
    assert_that!(a.is_nullable(&p), is_false());
}

#[gtest]
fn is_nullable_trimming_follows_its_delegate() {
    let p: Rc<dyn ParserNode> = Rc::new(char('a').trim_with(char(' '), char('!')));
    let a = Analyzer::new(p.clone());
    assert_that!(a.is_nullable(&p), is_false());

    let p: Rc<dyn ParserNode> = Rc::new(char('a').opt().trim_with(char(' '), char('!')));
    let a = Analyzer::new(p.clone());
    assert_that!(a.is_nullable(&p), is_true());
}

// ─────────────────────────────────────────────────────────────────────────────
// is_nullable — composite / transitive
// ─────────────────────────────────────────────────────────────────────────────

#[gtest]
fn is_nullable_limited_repeater_ignores_its_limit() {
    // dart's 'limited repeating'. The limit is only a lookahead, so a nullable one doesn't make the
    // repeater nullable: only `min: 0` or a nullable delegate does.
    let cases: [(Rc<dyn ParserNode>, bool); 6] = [
        (Rc::new(char('a').plus_lazy(epsilon())), false),
        (Rc::new(char('a').opt().plus_lazy(char('b'))), true),
        (Rc::new(char('a').star_lazy(char('b'))), true),
        (Rc::new(char('a').plus_greedy(epsilon())), false),
        (Rc::new(char('a').opt().plus_greedy(char('b'))), true),
        (Rc::new(char('a').star_greedy(char('b'))), true),
    ];
    for (p, nullable) in cases {
        let a = Analyzer::new(p.clone());
        assert_eq!(a.is_nullable(&p), nullable, "{p:?}");
    }
}

#[gtest]
fn is_nullable_transitive_through_choice() {
    // B = b | epsilon → nullable; A = a | B → nullable transitively via B.
    //
    // NOTE: seq2/choice! wrap every argument in Rc::new(), so passing a
    // Rc<dyn Parser<()>> creates a new wrapper allocation. The node for B
    // that the Analyzer actually stores is that wrapper, NOT cap_b's own
    // allocation — so we find parsers by traversing analyzer.parsers rather
    // than by looking up the original Rc handles.
    let b_char = char('b').constant(());
    let e = epsilon();
    let cap_b = choice!(b_char, e); // nullable via epsilon branch
    let a_char = char('a').constant(());
    let cap_a = choice!(a_char, cap_b); // nullable via cap_b branch

    let root: Rc<dyn ParserNode> = Rc::new(cap_a);
    let analyzer = Analyzer::new(root.clone());

    // Root (cap_a) is directly in parsers[0] and can be looked up by its ptr.
    assert_that!(analyzer.is_nullable(&root), is_true());

    // Find the inner cap_b node by looking it up in analyzer.parsers: it should
    // be a Choice node (is_choice) among the non-root parsers that is nullable.
    let nullable_inner_choices: Vec<_> = analyzer
        .parsers
        .iter()
        .skip(1)
        .filter(|p| matches!(p.kind(), NodeKind::Choice { .. }) && analyzer.is_nullable(p))
        .collect();
    assert_that!(nullable_inner_choices.len(), eq(1));
}

#[gtest]
fn is_nullable_sequence_stops_propagating_at_nonnullable_child() {
    // Übersetzerbau-style: S = A B c d, A = a | B, B = b | ε.
    // A and B are nullable but c is not → S is not nullable.
    let b_char: Rc<dyn Parser<()>> = Rc::new(char('b').constant(()));
    let c_char: Rc<dyn Parser<()>> = Rc::new(char('c').constant(()));
    let d_char: Rc<dyn Parser<()>> = Rc::new(char('d').constant(()));
    let a_char: Rc<dyn Parser<()>> = Rc::new(char('a').constant(()));
    let e: Rc<dyn Parser<()>> = Rc::new(epsilon());
    let cap_b: Rc<dyn Parser<()>> = Rc::new(choice!(b_char, e));
    let cap_a: Rc<dyn Parser<()>> = Rc::new(choice!(a_char, cap_b.clone()));
    let s: Rc<dyn Parser<()>> =
        Rc::new(seq4(cap_a.clone(), cap_b.clone(), c_char, d_char).map(|_| ()));

    let s_hc: Rc<dyn ParserNode> = s.clone();
    let analyzer = Analyzer::new(s_hc.clone());
    assert_that!(analyzer.is_nullable(&s_hc), is_false());
}

// ─────────────────────────────────────────────────────────────────────────────
// always_succeeds
// ─────────────────────────────────────────────────────────────────────────────

fn always_succeeds<T: Debug + 'static>(p: impl Parser<T>) -> bool {
    let p: Rc<dyn ParserNode> = Rc::new(p);
    Analyzer::new(p.clone()).always_succeeds(&p)
}

/// Checks the analysis, and that `p` really does succeed on a few inputs.
fn expect_always_succeeds<T: Debug + 'static>(p: impl Parser<T>) {
    for input in ["", "a", "ab", "1", "1,", "1,2", ";", " "] {
        expect_true!(p.parse(input).is_ok(), "{p:?} fails on {input:?}");
    }
    let name = format!("{p:?}");
    expect_true!(always_succeeds(p), "{name}");
}

/// Checks the analysis, and that `p` really does fail on `input`.
fn expect_can_fail<T: Debug + 'static>(p: impl Parser<T>, input: &str) {
    expect_true!(p.parse(input).is_err(), "{p:?} succeeds on {input:?}");
    let name = format!("{p:?}");
    expect_false!(always_succeeds(p), "{name}");
}

#[gtest]
fn always_succeeds_for_parsers_without_a_delegate() {
    expect_always_succeeds(epsilon());
    expect_always_succeeds(success(1));
    expect_always_succeeds(position());
    expect_always_succeeds(string(""));
    expect_always_succeeds(digit().star_string());

    expect_can_fail(char('a'), "b");
    expect_can_fail(string("a"), "b");
    expect_can_fail(digit().plus_string(), "a");
    expect_can_fail(eof(), "a");
    expect_can_fail(failure_unit(), "a");
}

#[gtest]
fn always_succeeds_for_optional_and_repeated_parsers() {
    expect_always_succeeds(char('a').opt());
    expect_always_succeeds(char('a').opt_with('!'));
    expect_always_succeeds(digit().star());
    expect_always_succeeds(digit().star_sep(char(','), Trailing::Disallowed));
    expect_always_succeeds(digit().star_sep(char(','), Trailing::Allowed));

    expect_can_fail(digit().plus(), "a");
    expect_can_fail(digit().plus_sep(char(','), Trailing::Allowed), "a");
}

#[gtest]
fn always_succeeds_for_limited_repeaters_depends_on_the_limit() {
    expect_always_succeeds(any().star_lazy(char(';').opt()));
    expect_always_succeeds(any().star_greedy(epsilon()));

    expect_can_fail(any().plus_lazy(epsilon()), "");
    expect_can_fail(any().plus_greedy(epsilon()), "");
}

#[gtest]
fn always_succeeds_is_false_for_nullable_parsers_that_can_fail() {
    fn expect_nullable_but_can_fail<T: Debug + 'static>(p: impl Parser<T>, input: &str) {
        let p = Rc::new(p);
        let node: Rc<dyn ParserNode> = p.clone();
        expect_true!(Analyzer::new(node.clone()).is_nullable(&node), "{p:?}");
        expect_can_fail(p, input);
    }
    expect_nullable_but_can_fail(any().star_lazy(char(';')), "abc");
    expect_nullable_but_can_fail(any().star_greedy(char(';')), "abc");
    expect_nullable_but_can_fail(digit().star().only_if(|v| v.len() < 2), "123");
    expect_nullable_but_can_fail(digit().star_sep(char(','), Trailing::Required), "1");
    expect_nullable_but_can_fail(epsilon().not(), "");
}

#[gtest]
fn always_succeeds_for_choices_and_sequences() {
    expect_always_succeeds(choice!(char('a').constant(()), epsilon()));
    expect_always_succeeds(seq2(char('a').opt(), digit().star()));
    expect_always_succeeds(digit().star().skip(char('a').opt(), char(',').opt()));

    expect_can_fail(choice!(char('a'), digit()), "b");
    expect_can_fail(seq2(char('a').opt(), digit()), "a");
    expect_can_fail(digit().star().skip_left(char('(')), "1");
    expect_can_fail(digit().star().skip_right(char(')')), "1");
}

#[gtest]
fn always_succeeds_follows_the_delegate() {
    // The trimmers can fail to match, but that only ends the trimming.
    expect_always_succeeds(digit().star().trim());
    expect_always_succeeds(digit().star().and());
    expect_always_succeeds(digit().star().map(|v| v.len()));
    expect_always_succeeds(digit().star().constant(1));
    expect_always_succeeds(digit().star().unit());
    expect_always_succeeds(digit().star().input());
    expect_always_succeeds(digit().star().token());
    expect_always_succeeds(digit().star().labeled("digits"));

    expect_can_fail(digit().trim(), "a");
    expect_can_fail(digit().and(), "a");
    expect_can_fail(digit().map(|_| 1), "a");
    expect_can_fail(digit().not(), "1");
}

#[gtest]
fn always_succeeds_in_recursive_rules() {
    let mut nested = SettableParser::<()>::undefined();
    let parens = nested.borrow().skip(char('('), char(')'));
    nested.set(choice!(parens, epsilon()));
    expect_always_succeeds(nested);

    let mut list = SettableParser::<String>::undefined();
    list.set(seq2(char('a'), list.borrow().opt()).input());
    expect_can_fail(list, "b");

    // Never parsed: this rule would recurse forever.
    let mut itself = SettableParser::<()>::undefined();
    itself.set(itself.borrow());
    expect_false!(always_succeeds(itself));
}

// ─────────────────────────────────────────────────────────────────────────────
// first_set — count- and nullability-based assertions
// ─────────────────────────────────────────────────────────────────────────────

#[gtest]
fn first_set_leaf_has_one_terminal_and_is_not_nullable() {
    let p: Rc<dyn ParserNode> = Rc::new(char('a'));
    let a = Analyzer::new(p.clone());
    assert_that!(a.first_set(&p).len(), eq(1));
    assert_that!(a.is_nullable(&p), is_false());
}

#[gtest]
fn first_set_star_has_one_terminal_and_is_nullable() {
    // star(char('a')): first_set = {char('a')}, nullable because min == 0
    let p: Rc<dyn ParserNode> = Rc::new(char('a').star());
    let a = Analyzer::new(p.clone());
    assert_that!(a.first_set(&p).len(), eq(1));
    assert_that!(a.is_nullable(&p), is_true());
}

#[gtest]
fn first_set_choice_accumulates_both_branches() {
    let p: Rc<dyn ParserNode> = Rc::new(choice!(char('a'), char('b')));
    let a = Analyzer::new(p.clone());
    assert_that!(a.first_set(&p).len(), eq(2));
    assert_that!(a.is_nullable(&p), is_false());
}

#[gtest]
fn first_set_choice_with_epsilon_is_nullable_one_terminal() {
    // choice!(char('a').constant(()), epsilon()): epsilon is a leaf, so it gets added
    // to its own first_set as a "start parser" (just like char), AND contributes the
    // nullable sentinel. When propagated into the choice, both char('a').constant(())
    // and epsilon() appear as non-sentinel terminals → 2 entries. The choice is also
    // nullable because of the epsilon branch.
    let p: Rc<dyn ParserNode> = Rc::new(choice!(char('a').constant(()), epsilon()));
    let a = Analyzer::new(p.clone());
    assert_that!(a.first_set(&p).len(), eq(2));
    assert_that!(a.is_nullable(&p), is_true());
}

#[gtest]
fn first_set_sequence_stops_at_nonnullable_first_child() {
    // seq2(char('a'), char('b')): char('a') not nullable → first_set = {char('a')}
    let p: Rc<dyn ParserNode> = Rc::new(seq2(char('a'), char('b')).map(|_| ()));
    let a = Analyzer::new(p.clone());
    assert_that!(a.first_set(&p).len(), eq(1));
    assert_that!(a.is_nullable(&p), is_false());
}

#[gtest]
fn first_set_sequence_looks_past_nullable_first_child() {
    // seq2(epsilon().map(|_| ()), char('a').constant(())): the first child's first_set is
    // epsilon (as a leaf "start parser") + the nullable sentinel. The sequence looks past that
    // nullable child to the second one, but drops nullable members, epsilon included, as dart's
    // `addAllNonNullable` does. So: 1 terminal {char_a}, not nullable (the second child char('a')
    // is not nullable, so the whole sequence isn't).
    let p: Rc<dyn ParserNode> =
        Rc::new(seq2(epsilon().map(|_| ()), char('a').constant(())).map(|_| ()));
    let a = Analyzer::new(p.clone());
    assert_that!(a.first_set(&p).len(), eq(1));
    assert_that!(a.is_nullable(&p), is_false());
}

// ─────────────────────────────────────────────────────────────────────────────
// cycle_set
// ─────────────────────────────────────────────────────────────────────────────

#[gtest]
fn cycle_set_acyclic_grammar_all_empty() {
    // star(char('a')): no left-recursive cycle anywhere in the graph
    let p: Rc<dyn ParserNode> = Rc::new(char('a').star());
    let a = Analyzer::new(p);
    for parser in &a.parsers {
        assert_that!(a.cycle_set(parser).len(), eq(0));
    }
}

#[gtest]
fn cycle_set_no_false_positive_for_acyclic_choice() {
    let p: Rc<dyn ParserNode> = Rc::new(choice!(char('a'), char('b')));
    let a = Analyzer::new(p);
    for parser in &a.parsers {
        assert_that!(a.cycle_set(parser).is_empty(), is_true());
    }
}

#[gtest]
fn cycle_set_self_reference_detected() {
    // s.set(s.borrow()): the SettableParserRef cycles back through the same slot
    let mut s: SettableParser<()> = SettableParser::undefined();
    let s_ref = s.borrow();
    s.set(s_ref);
    let root: Rc<dyn ParserNode> = Rc::new(s);
    let a = Analyzer::new(root);
    // parsers[0] = SettableParser, parsers[1] = SettableParserRef (the borrow)
    // The ref's children() re-resolves to itself → cycle
    assert_that!(a.cycle_set(&a.parsers[1]).len(), gt(0));
}

#[gtest]
fn cycle_set_starts_at_the_parser_it_was_computed_from() {
    // Dart seeds the search stack with the starting parser, so a cycle through it is listed
    // starting there. The root here is the rule's body (the choice that `set` stored), which is
    // on the cycle body -> ref -> body; the owner `s` isn't, so it must stay alive but can't be
    // the root.
    let mut s: SettableParser<char> = SettableParser::undefined();
    let s_ref = s.borrow();
    s.set(choice!(s_ref, char('x')));
    let body = ParserNode::children(&s)[0].clone();
    let a = Analyzer::new(body.clone());
    let cycle = a.cycle_set(&body);
    assert_that!(cycle.len(), eq(2));
    assert!(
        Rc::ptr_eq(&cycle[0], &body),
        "cycle starts at {:?}",
        cycle[0]
    );
}

#[gtest]
fn cycle_set_mutual_recursion_detected() {
    // P = S '+' S; S = P | 'p'  — mutually left-recursive through choice
    let mut s_par: SettableParser<()> = SettableParser::undefined();
    let mut p_par: SettableParser<()> = SettableParser::undefined();
    let s_for_p1 = s_par.borrow();
    let s_for_p2 = s_par.borrow();
    let p_for_s = p_par.borrow();
    p_par.set(seq3(s_for_p1, char('+').constant(()), s_for_p2).map(|_| ()));
    s_par.set(choice!(p_for_s, char('p').constant(())));
    let root: Rc<dyn ParserNode> = Rc::new(s_par);
    // Keep p_par alive: its inner RefCell is referenced by the weak borrows above
    let _p_alive: Rc<dyn ParserNode> = Rc::new(p_par);
    let a = Analyzer::new(root);
    let has_cycle = a.parsers.iter().any(|p| !a.cycle_set(p).is_empty());
    assert_that!(has_cycle, is_true());
}

#[gtest]
fn cycle_set_overlapping_cycles() {
    // dart's 'overlapping strongly connected components': c = b | 'c', b = c | a, a = b | 'a'. Both
    // c <-> b and b <-> a are cycles, so all three can reach each other. Each rule's shared node is
    // its body, and every reference between them is a node of its own.
    let mut a: SettableParser<char> = SettableParser::undefined();
    let mut b: SettableParser<char> = SettableParser::undefined();
    let mut c: SettableParser<char> = SettableParser::undefined();
    c.set(choice!(b.borrow(), char('c')));
    b.set(choice!(c.borrow(), a.borrow()));
    a.set(choice!(b.borrow(), char('a')));
    let bodies = [&a, &b, &c].map(|rule| ParserNode::children(rule)[0].clone());
    let analyzer = Analyzer::new(bodies[2].clone());
    for parser in &bodies {
        let cycle = analyzer.cycle_set(parser);
        assert_that!(cycle.len(), eq(7)); // three bodies and four references
        for member in &bodies {
            assert!(cycle.iter().any(|p| Rc::ptr_eq(p, member)));
        }
    }
}

#[gtest]
fn cycle_set_keeps_separate_cycles_apart() {
    // outer = inner | inner | outer, inner = inner | 'i'. outer reaches inner but not the other way
    // round, so they are two cycles. The second reference to inner is on neither, though it leads to
    // a parser that has already been visited.
    let mut inner: SettableParser<char> = SettableParser::undefined();
    let inner_ref = inner.borrow();
    inner.set(choice!(inner_ref, char('i')));
    let mut outer: SettableParser<char> = SettableParser::undefined();
    let outer_ref = outer.borrow();
    outer.set(choice!(inner.borrow(), inner.borrow(), outer_ref));

    let inner_body = ParserNode::children(&inner)[0].clone();
    let outer_body = ParserNode::children(&outer)[0].clone();
    let analyzer = Analyzer::new(outer_body.clone());
    for body in [&inner_body, &outer_body] {
        let cycle = analyzer.cycle_set(body);
        assert_that!(cycle.len(), eq(2)); // the body and its reference to itself
        assert!(cycle.iter().any(|p| Rc::ptr_eq(p, body)));
    }
    let references = outer_body.children();
    assert!(analyzer.cycle_set(&references[0]).is_empty());
    assert!(analyzer.cycle_set(&references[1]).is_empty());
}

#[gtest]
fn cycle_set_limited_repeater() {
    // dart's 'limited repeating left recursion': with plus, the 'a' consumes input before the limit
    // recurses; with star, the limit can come first.
    let mut rec: SettableParser<Vec<char>> = SettableParser::undefined();
    let rec_ref = rec.borrow();
    rec.set(char('a').plus_lazy(rec_ref));
    let plus = ParserNode::children(&rec)[0].clone();
    assert!(Analyzer::new(plus.clone()).cycle_set(&plus).is_empty());

    let mut rec: SettableParser<Vec<char>> = SettableParser::undefined();
    let rec_ref = rec.borrow();
    rec.set(char('a').star_lazy(rec_ref));
    let star = ParserNode::children(&rec)[0].clone();
    let a = Analyzer::new(star.clone());
    assert!(a.cycle_set(&star).iter().any(|p| Rc::ptr_eq(p, &star)));
}

#[gtest]
fn cycle_set_trimming_left_recursion() {
    // rec = 'a' trimmed by rec on the left: rec runs first, so this is left recursion.
    let mut rec: SettableParser<char> = SettableParser::undefined();
    let rec_ref = rec.borrow();
    rec.set(char('a').trim_with(rec_ref, char('b')));
    let trimmed = ParserNode::children(&rec)[0].clone();
    let a = Analyzer::new(trimmed.clone());
    assert!(
        a.cycle_set(&trimmed)
            .iter()
            .any(|p| Rc::ptr_eq(p, &trimmed))
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// Linter: UnresolvedSettable
// ─────────────────────────────────────────────────────────────────────────────

#[gtest]
fn unresolved_settable_flags_undefined_settable() {
    let s: SettableParser<()> = SettableParser::undefined();
    let root: Rc<dyn ParserNode> = Rc::new(s);
    assert_one_issue(root, &[&UnresolvedSettable], "Unresolved settable");
}

#[gtest]
fn unresolved_settable_no_issue_after_set() {
    let mut s: SettableParser<()> = SettableParser::undefined();
    s.set(char('a').constant(()));
    let root: Rc<dyn ParserNode> = Rc::new(s);
    assert_no_issues(root, &[&UnresolvedSettable]);
}

#[gtest]
fn unresolved_settable_no_issue_for_non_settable_parser() {
    let root: Rc<dyn ParserNode> = Rc::new(char('a').star());
    assert_no_issues(root, &[&UnresolvedSettable]);
}

#[gtest]
fn unresolved_settable_no_issue_for_choice() {
    let root: Rc<dyn ParserNode> = Rc::new(choice!(char('a'), char('b')));
    assert_no_issues(root, &[&UnresolvedSettable]);
}

// ─────────────────────────────────────────────────────────────────────────────
// Linter: NullableLimit
// ─────────────────────────────────────────────────────────────────────────────

/// Checks that `rule` reports `p`, and nothing else, as a warning called `title`. Returns the
/// description.
fn warning_for<T: Debug + 'static>(
    p: impl Parser<T>,
    rule: &dyn LinterRule,
    title: &str,
) -> String {
    let root: Rc<dyn ParserNode> = Rc::new(p);
    let mut issues = linter(root.clone(), &[rule]);
    assert_eq!(issues.len(), 1, "{root:?}");
    let issue = issues.remove(0);
    assert_eq!(issue.title, title);
    assert_eq!(issue.severity, LinterType::Warning);
    assert!(Rc::ptr_eq(&issue.parser, &root));
    issue.description
}

#[gtest]
fn nullable_limit_flags_lazy_repeater() {
    let warning = |p| warning_for(p, &NullableLimit, "Nullable limit");
    let limit = || char('a').opt();
    expect_that!(
        warning(any().rep_lazy(limit(), 0, None)),
        contains_substring("always stops after 0 element(s)")
    );
    expect_that!(
        warning(any().rep_lazy(limit(), 2, Some(5))),
        contains_substring("always stops after 2 element(s)")
    );
    // What the messages say is what happens.
    assert_success!(any().rep_lazy(limit(), 0, None), "bcde", &vec![], 0);
    assert_success!(
        any().rep_lazy(limit(), 2, Some(5)),
        "bcde",
        &vec!['b', 'c'],
        2
    );
}

#[gtest]
fn nullable_limit_flags_greedy_repeater() {
    let parser = || any().star_greedy(epsilon());
    expect_that!(
        warning_for(parser(), &NullableLimit, "Nullable limit"),
        contains_substring("never backtracks")
    );
    assert_success!(parser(), "bcd", &vec!['b', 'c', 'd'], 3);
}

#[gtest]
fn nullable_limit_no_issue_when_the_limit_can_fail() {
    assert_no_issues(Rc::new(any().star_lazy(char('a'))), &[&NullableLimit]);
    assert_no_issues(Rc::new(any().star_greedy(char('a'))), &[&NullableLimit]);
    // The limit is nullable but can fail. Dart reports this one.
    let limit = any().star_lazy(char(';'));
    assert_no_issues(Rc::new(digit().star_lazy(limit)), &[&NullableLimit]);
    // Other repeaters have no limit, and a separator isn't one.
    assert_no_issues(Rc::new(digit().star()), &[&NullableLimit]);
    assert_no_issues(
        Rc::new(digit().star_sep(char(',').opt(), Trailing::Disallowed)),
        &[&NullableLimit],
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// Linter: NullableLookahead
// ─────────────────────────────────────────────────────────────────────────────

#[gtest]
fn nullable_lookahead_flags_and() {
    expect_that!(
        warning_for(
            char('a').opt().and(),
            &NullableLookahead,
            "Nullable lookahead"
        ),
        contains_substring("always succeeds too")
    );
}

#[gtest]
fn nullable_lookahead_flags_not() {
    expect_that!(
        warning_for(epsilon().not(), &NullableLookahead, "Nullable lookahead"),
        contains_substring("always fails")
    );
}

#[gtest]
fn nullable_lookahead_no_issue_when_the_delegate_can_fail() {
    assert_no_issues(Rc::new(char('a').and()), &[&NullableLookahead]);
    assert_no_issues(Rc::new(char('a').not()), &[&NullableLookahead]);
    // These ask whether there is a ';' ahead. Dart reports both.
    let to_semicolon = || any().star_lazy(char(';'));
    assert_no_issues(Rc::new(to_semicolon().and()), &[&NullableLookahead]);
    assert_no_issues(Rc::new(to_semicolon().not()), &[&NullableLookahead]);
}

// ─────────────────────────────────────────────────────────────────────────────
// Linter: NullableRepeater
// ─────────────────────────────────────────────────────────────────────────────

#[gtest]
fn nullable_repeater_flags_star_of_star() {
    // outer star's child (inner star) is nullable (min=0) → flagged
    let root: Rc<dyn ParserNode> = Rc::new(char('a').star().star());
    assert_one_issue(root, &[&NullableRepeater], "Nullable repeater");
}

#[gtest]
fn nullable_repeater_flags_star_of_epsilon() {
    let root: Rc<dyn ParserNode> = Rc::new(epsilon().star());
    assert_one_issue(root, &[&NullableRepeater], "Nullable repeater");
}

#[gtest]
fn nullable_repeater_flags_plus_of_epsilon() {
    let root: Rc<dyn ParserNode> = Rc::new(epsilon().plus());
    assert_one_issue(root, &[&NullableRepeater], "Nullable repeater");
}

#[gtest]
fn nullable_repeater_flags_repeated_lookahead() {
    // Not in dart, which thinks a lookahead consumes what its delegate does. Each round would
    // succeed at the same position, so these panic with "must always consume".
    let and: Rc<dyn ParserNode> = Rc::new(char('a').and().star());
    assert_one_issue(and, &[&NullableRepeater], "Nullable repeater");
    let not: Rc<dyn ParserNode> = Rc::new(char('a').not().star());
    assert_one_issue(not, &[&NullableRepeater], "Nullable repeater");
}

#[gtest]
fn nullable_repeater_no_issue_for_star_of_char() {
    let root: Rc<dyn ParserNode> = Rc::new(char('a').star());
    assert_no_issues(root, &[&NullableRepeater]);
}

#[gtest]
fn nullable_repeater_no_issue_for_plus_of_char() {
    let root: Rc<dyn ParserNode> = Rc::new(char('a').plus());
    assert_no_issues(root, &[&NullableRepeater]);
}

#[gtest]
fn nullable_repeater_separated_nullable_element_nonnullable_sep_no_issue() {
    // epsilon element, any() separator (not nullable) → the separated-repeater exemption
    // applies: only flag when the *separator* is also nullable.
    let root: Rc<dyn ParserNode> = Rc::new(epsilon().star_with_sep(any(), Trailing::Disallowed));
    assert_no_issues(root, &[&NullableRepeater]);
}

#[gtest]
fn nullable_repeater_separated_nullable_element_nullable_sep_flagged() {
    // epsilon element AND epsilon separator → exemption does not apply, issue raised
    let root: Rc<dyn ParserNode> =
        Rc::new(epsilon().star_with_sep(epsilon(), Trailing::Disallowed));
    assert_one_issue(root, &[&NullableRepeater], "Nullable repeater");
}

#[gtest]
fn nullable_repeater_nonnullable_element_and_sep_no_issue() {
    let root: Rc<dyn ParserNode> = Rc::new(any().star_with_sep(any(), Trailing::Disallowed));
    assert_no_issues(root, &[&NullableRepeater]);
}

#[gtest]
fn nullable_repeater_no_issue_for_skip_with_one_nullable_part() {
    // skip_left(q) is skip(q, epsilon()). A skip is a sequence, so it can match empty only if all
    // three parts can; the epsilon() alone must not make it nullable.
    let root: Rc<dyn ParserNode> = Rc::new(char('a').skip_left(char('b')).star());
    assert_no_issues(root, &[&NullableRepeater]);
}

#[gtest]
fn nullable_repeater_flags_skip_with_all_parts_nullable() {
    let root: Rc<dyn ParserNode> = Rc::new(epsilon().skip(epsilon(), epsilon()).star());
    assert_one_issue(root, &[&NullableRepeater], "Nullable repeater");
}

#[gtest]
fn nullable_repeater_flags_star_of_empty_string() {
    let root: Rc<dyn ParserNode> = Rc::new(string("").star());
    assert_one_issue(root, &[&NullableRepeater], "Nullable repeater");
}

#[gtest]
fn nullable_repeater_no_issue_for_opt_of_a_nullable_parser() {
    // opt() isn't a repeater: it runs its delegate once, so an empty match is fine.
    let root: Rc<dyn ParserNode> = Rc::new(char('a').star().opt());
    assert_no_issues(root, &[&NullableRepeater]);
}

// Ported from upstream 114f3fb ('trimming with nullable trimmer triggers issue'). A trimmer is
// repeated until it fails, so one that can match empty panics with "must always consume".
#[gtest]
fn nullable_repeater_flags_nullable_trimmer() {
    let before: Rc<dyn ParserNode> = Rc::new(char('a').trim_with(epsilon(), char(' ')));
    assert_one_issue(before, &[&NullableRepeater], "Nullable repeater");

    let after: Rc<dyn ParserNode> = Rc::new(char('a').trim_with(char(' '), epsilon()));
    assert_one_issue(after, &[&NullableRepeater], "Nullable repeater");

    // One issue for the parser, not one for each trimmer.
    let both: Rc<dyn ParserNode> = Rc::new(char('a').trim_with(epsilon(), epsilon()));
    assert_one_issue(both, &[&NullableRepeater], "Nullable repeater");
}

#[gtest]
fn nullable_repeater_no_issue_for_trimming_a_nullable_parser() {
    // Only the trimmers are repeated, so the parser between them can match empty.
    let root: Rc<dyn ParserNode> = Rc::new(char('a').opt().trim());
    assert_no_issues(root, &[&NullableRepeater]);
}

// ─────────────────────────────────────────────────────────────────────────────
// Linter: LeftRecursion
// ─────────────────────────────────────────────────────────────────────────────

#[gtest]
fn left_recursion_flags_self_reference() {
    // s.set(s.borrow()): dart's equivalent fixture (`createSelfReference`) sets a settable's
    // delegate to itself directly, since dart parsers are plain object references. We have no
    // such single-object self-reference: `.borrow()` is required to close the cycle without a
    // strong Rc cycle, so the delegate is a *distinct* SettableParserRef node, not `s` itself
    // (see cycle_set_self_reference_detected above -- cycle_set(s) is empty, only
    // cycle_set(s.borrow()) is non-empty). linter() walks every node in the graph, so this still
    // yields exactly one issue: the SettableParserRef is the only node with a non-empty cycle_set.
    let mut s: SettableParser<()> = SettableParser::undefined();
    let s_ref = s.borrow();
    s.set(s_ref);
    let root: Rc<dyn ParserNode> = Rc::new(s);
    assert_one_issue(root, &[&LeftRecursion], "Left recursion");
}

#[gtest]
fn left_recursion_flags_every_rule_on_overlapping_cycles() {
    // r = u | v, u = r | 'u', v = u | 'v'. v is left recursive through u and r, but by the time a
    // search from r gets to v, it has already been through u.
    let mut r: SettableParser<char> = SettableParser::undefined();
    let mut u: SettableParser<char> = SettableParser::undefined();
    let mut v: SettableParser<char> = SettableParser::undefined();
    r.set(choice!(u.borrow(), v.borrow()));
    u.set(choice!(r.borrow(), char('u')));
    v.set(choice!(u.borrow(), char('v')));
    let [r, u, v] = [&r, &u, &v].map(|rule| ParserNode::children(rule)[0].clone());
    let issues = linter(r.clone(), &[&LeftRecursion]);
    for (name, body) in [("r", r), ("u", u), ("v", v)] {
        assert!(
            issues.iter().any(|i| Rc::ptr_eq(&i.parser, &body)),
            "no issue for {name}"
        );
    }
}

#[gtest]
fn left_recursion_no_issue_for_non_recursive_parser() {
    let root: Rc<dyn ParserNode> = Rc::new(digit());
    assert_no_issues(root, &[&LeftRecursion]);
}

#[gtest]
fn left_recursion_no_issue_for_recursion_inside_skip() {
    // s = '(' s ')' | 'x'. The '(' consumes input before s recurses, so this is not left
    // recursion: the analyzer must stop at the skip's first non-nullable part.
    let mut s: SettableParser<char> = SettableParser::undefined();
    let s_ref = s.borrow();
    s.set(choice!(s_ref.skip(char('('), char(')')), char('x')));
    let root: Rc<dyn ParserNode> = Rc::new(s);
    assert_no_issues(root, &[&LeftRecursion]);
}

#[gtest]
fn left_recursion_flags_recursion_inside_skip_with_nullable_before() {
    // Same shape, but the skip's `before` is epsilon(), so s recurses without consuming input.
    // Every parser on the cycle (choice, skip, ref) gets its own issue, so check for at least one
    // rather than exactly one.
    let mut s: SettableParser<char> = SettableParser::undefined();
    let s_ref = s.borrow();
    s.set(choice!(s_ref.skip(epsilon(), epsilon()), char('x')));
    let root: Rc<dyn ParserNode> = Rc::new(s);
    let issues = linter(root, &[&LeftRecursion]);
    let titles: Vec<&str> = issues.iter().map(|i| i.title.as_str()).collect();
    assert_that!(titles, not(is_empty()));
    assert!(titles.iter().all(|t| *t == "Left recursion"), "{titles:?}");
}

#[gtest]
fn left_recursion_flags_recursion_after_a_lookahead() {
    // Not in dart, which thinks a lookahead consumes what its delegate does. The lookahead leaves
    // the position alone, so s recurses without consuming input.
    fn titles<T: Debug + 'static>(lookahead: impl Parser<T>) -> Vec<String> {
        let mut s: SettableParser<()> = SettableParser::undefined();
        let s_ref = s.borrow();
        s.set(seq2(lookahead, s_ref).constant(()));
        let issues = linter(Rc::new(s), &[&LeftRecursion]);
        issues.into_iter().map(|i| i.title).collect()
    }
    assert_that!(titles(char('x').and()), not(is_empty()));
    assert_that!(titles(char('x').not()), not(is_empty()));
    assert_that!(titles(char('x')), is_empty());
}

#[gtest]
fn left_recursion_no_issue_for_recursion_in_right_trimmer() {
    // The trimmed 'a' consumes input before the right trimmer recurses.
    let mut s: SettableParser<char> = SettableParser::undefined();
    let s_ref = s.borrow();
    s.set(char('a').trim_with(char(' '), s_ref));
    let root: Rc<dyn ParserNode> = Rc::new(s);
    assert_no_issues(root, &[&LeftRecursion]);
}

#[gtest]
fn left_recursion_no_issue_for_recursion_in_separator() {
    // The element 'a' consumes input before the separator recurses.
    let mut s: SettableParser<()> = SettableParser::undefined();
    let s_ref = s.borrow();
    s.set(char('a').plus_sep(s_ref, Trailing::Disallowed).constant(()));
    let root: Rc<dyn ParserNode> = Rc::new(s);
    assert_no_issues(root, &[&LeftRecursion]);
}

#[gtest]
fn left_recursion_no_issue_for_a_repeat_that_never_runs() {
    // Not in dart, which reports it: a `max` of 0 means the rule never runs itself.
    let mut s: SettableParser<()> = SettableParser::undefined();
    let s_ref = s.borrow();
    s.set(s_ref.rep(0, Some(0)).constant(()));
    let root: Rc<dyn ParserNode> = Rc::new(s);
    assert_no_issues(root, &[&LeftRecursion]);
}

#[gtest]
fn left_recursion_no_issue_for_recursion_in_greedy_limit() {
    // The element 'a' consumes input before the limit recurses.
    let mut s: SettableParser<()> = SettableParser::undefined();
    let s_ref = s.borrow();
    s.set(char('a').plus_greedy(s_ref).constant(()));
    let root: Rc<dyn ParserNode> = Rc::new(s);
    assert_no_issues(root, &[&LeftRecursion]);
}

#[gtest]
fn left_recursion_flags_recursion_in_separator_after_nullable_element() {
    // Same shape, but the element can match empty, so the separator can recurse without consuming.
    // As above, every parser on the cycle gets its own issue.
    let mut s: SettableParser<()> = SettableParser::undefined();
    let s_ref = s.borrow();
    s.set(
        char('a')
            .opt()
            .plus_sep(s_ref, Trailing::Disallowed)
            .constant(()),
    );
    let root: Rc<dyn ParserNode> = Rc::new(s);
    let issues = linter(root, &[&LeftRecursion]);
    let titles: Vec<&str> = issues.iter().map(|i| i.title.as_str()).collect();
    assert_that!(titles, not(is_empty()));
    assert!(titles.iter().all(|t| *t == "Left recursion"), "{titles:?}");
}

// ─────────────────────────────────────────────────────────────────────────────
// Linter: NestedChoice
// ─────────────────────────────────────────────────────────────────────────────

#[gtest]
fn nested_choice_flags_choice_nested_directly_inside_another() {
    // [char('1'), [char('2'), char('3')].toChoiceParser(), char('4')].toChoiceParser()
    let root: Rc<dyn ParserNode> =
        Rc::new(choice!(char('1'), choice!(char('2'), char('3')), char('4')));
    assert_one_issue(root, &[&NestedChoice], "Nested choice");
}

#[gtest]
fn nested_choice_flags_nested_choice_in_last_position() {
    // dart's 'with issue at end': [char('1'), [char('2'), char('3')].toChoiceParser()].toChoiceParser()
    let root: Rc<dyn ParserNode> = Rc::new(choice!(char('1'), choice!(char('2'), char('3'))));
    assert_one_issue(root, &[&NestedChoice], "Nested choice");
}

#[gtest]
fn nested_choice_no_issue_when_nested_choice_is_flattened() {
    // Same shape, but the nested choice is wrapped in .input() (dart's .flatten()) first, so
    // it's no longer directly is_choice() from its parent's perspective. .constant(()) unifies
    // the three choice arms to one type -- dart's dynamically-typed toChoiceParser() doesn't
    // need this, since it freely mixes char and String results.
    let root: Rc<dyn ParserNode> = Rc::new(choice!(
        char('1').constant(()),
        choice!(char('2'), char('3')).input().constant(()),
        char('4').constant(()),
    ));
    assert_no_issues(root, &[&NestedChoice]);
}

// ─────────────────────────────────────────────────────────────────────────────
// Linter: UnreachableChoice
// ─────────────────────────────────────────────────────────────────────────────

#[gtest]
fn unreachable_choice_flags_alternative_after_nullable() {
    // [char('1'), char('2'), epsilon(), char('3')].toChoiceParser() -- epsilon() at index 2
    // means char('3') can never be reached. .constant(()) unifies char/epsilon's value types.
    let root: Rc<dyn ParserNode> = Rc::new(choice!(
        char('1').constant(()),
        char('2').constant(()),
        epsilon(),
        char('3').constant(()),
    ));
    assert_one_issue(root, &[&UnreachableChoice], "Unreachable choice");
}

#[gtest]
fn unreachable_choice_no_issue_without_nullable_alternative() {
    let root: Rc<dyn ParserNode> = Rc::new(choice!(char('1'), char('2'), char('3')));
    assert_no_issues(root, &[&UnreachableChoice]);
}

#[gtest]
fn unreachable_choice_flags_alternative_after_empty_string() {
    let root: Rc<dyn ParserNode> =
        Rc::new(choice!(string("").constant(()), char('a').constant(())));
    assert_one_issue(root, &[&UnreachableChoice], "Unreachable choice");
}

#[gtest]
fn unreachable_choice_no_issue_after_nullable_alternative_that_can_fail() {
    // star_lazy can match empty, but fails without a ';'. Dart reports this one.
    let statement = any().star_lazy(char(';')).input();
    let root = choice!(statement, any().star().input());
    assert_that!(root.parse("abc").unwrap().value, eq("abc"));
    assert_no_issues(Rc::new(root), &[&UnreachableChoice]);
}

// ─────────────────────────────────────────────────────────────────────────────
// Linter: UnreachableOptional
// ─────────────────────────────────────────────────────────────────────────────

#[gtest]
fn unreachable_optional_flags_parser_that_always_succeeds() {
    let warning = |p| warning_for(p, &UnreachableOptional, "Unreachable optional");
    expect_that!(
        warning(char('a').star().opt()),
        contains_substring("always succeeds")
    );
    assert_success!(char('a').star().opt(), "b", &Some(vec![]), 0);

    warning_for(
        digit().star().opt_with(vec!['0']),
        &UnreachableOptional,
        "Unreachable optional",
    );
    assert_success!(digit().star().opt_with(vec!['0']), "b", &vec![], 0);
}

#[gtest]
fn unreachable_optional_no_issue_when_the_delegate_can_fail() {
    assert_no_issues(Rc::new(char('a').opt()), &[&UnreachableOptional]);
    assert_no_issues(Rc::new(char('a').opt_with('!')), &[&UnreachableOptional]);
    // Without a ';', the delegate fails and opt() gives None. Dart reports this one.
    let parser = || any().star_lazy(char(';')).opt();
    assert_success!(parser(), "abc", &None, 0);
    assert_no_issues(Rc::new(parser()), &[&UnreachableOptional]);
}

// ─────────────────────────────────────────────────────────────────────────────
// Linter: CharacterRepeater
// ─────────────────────────────────────────────────────────────────────────────

#[gtest]
fn character_repeater_flags_flattened_char_parser_star() {
    // char('a').star().flatten()
    let root: Rc<dyn ParserNode> = Rc::new(char('a').star().input());
    assert_one_issue(root, &[&CharacterRepeater], "Character repeater");
}

#[gtest]
fn character_repeater_flags_flattened_any_parser_plus() {
    // any().plus().flatten()
    let root: Rc<dyn ParserNode> = Rc::new(any().plus().input());
    assert_one_issue(root, &[&CharacterRepeater], "Character repeater");
}

#[gtest]
fn character_repeater_no_issue_for_tokenized_repeater() {
    // char('a').plus().token() -- token(), not flatten()/input(), so is_input() is false
    let root: Rc<dyn ParserNode> = Rc::new(char('a').plus().token());
    assert_no_issues(root, &[&CharacterRepeater]);
}

// ─────────────────────────────────────────────────────────────────────────────
// Linter: UnnecessaryInput (dart's UnnecessaryFlatten)
// ─────────────────────────────────────────────────────────────────────────────

#[gtest]
fn unnecessary_input_flags_char_delegate_with_no_message() {
    // any().flatten() -- any() is already char-shaped, no message to enable the fast path
    let root: Rc<dyn ParserNode> = Rc::new(any().input());
    assert_one_issue(root, &[&UnnecessaryInput], "Unnecessary input");
}

#[gtest]
fn unnecessary_input_no_issue_when_delegate_is_not_string_shaped() {
    // any().optional().flatten() -- opt() isn't one of the five string-shaped delegate kinds
    let root: Rc<dyn ParserNode> = Rc::new(any().opt().input());
    assert_no_issues(root, &[&UnnecessaryInput]);
}

// ─────────────────────────────────────────────────────────────────────────────
// Linter: UnoptimizedInput (dart's UnoptimizedFlatten)
// ─────────────────────────────────────────────────────────────────────────────

#[gtest]
fn unoptimized_input_flags_flatten_with_no_message() {
    let root: Rc<dyn ParserNode> = Rc::new(any().input());
    assert_one_issue(root, &[&UnoptimizedInput], "Unoptimized input");
}

#[gtest]
fn unoptimized_input_no_issue_when_message_provided() {
    let root: Rc<dyn ParserNode> = Rc::new(any().input_with_message("anything really".to_string()));
    assert_no_issues(root, &[&UnoptimizedInput]);
}

// ─────────────────────────────────────────────────────────────────────────────
// Linter: DuplicateParser
// ─────────────────────────────────────────────────────────────────────────────

#[gtest]
fn duplicate_parser_flags_two_structurally_equal_children() {
    // seq2(digit(), digit()): the two digit() leaves are structurally equal (same CharKind,
    // same message), so the first one is flagged. Only the first occurrence reports (dart's
    // `duplicates.first == parser` guard), so exactly one issue.
    let root: Rc<dyn ParserNode> = Rc::new(seq2(digit(), digit()));
    assert_one_issue(root, &[&DuplicateParser], "Duplicate parser");
}

// Two string("foo") parsers are equal (upstream c926f64 compares the literal
// and the message). Built on PredicateParser, each got its own closure, so
// they compared by closure pointer and were never equal.
#[gtest]
fn duplicate_parser_flags_two_equal_strings() {
    let root: Rc<dyn ParserNode> = Rc::new(seq2(string("foo"), string("foo")));
    assert_one_issue(root, &[&DuplicateParser], "Duplicate parser");
}

#[gtest]
fn duplicate_parser_no_issue_when_strings_differ() {
    let root: Rc<dyn ParserNode> = Rc::new(seq2(string("foo"), string("bar")));
    assert_no_issues(root, &[&DuplicateParser]);
}

// A case-sensitive and a case-insensitive parser for the same literal accept
// different input, so they must not compare equal.
#[gtest]
fn duplicate_parser_no_issue_for_string_and_string_ignore_case() {
    let root: Rc<dyn ParserNode> = Rc::new(seq2(string("foo"), string_ignore_case("foo")));
    assert_no_issues(root, &[&DuplicateParser]);
}

// Upstream c926f64 adds StringParser to UnnecessaryFlatten (our
// UnnecessaryInput): string() already returns the matched input.
#[gtest]
fn unnecessary_input_flags_string() {
    let root: Rc<dyn ParserNode> = Rc::new(string("foo").input());
    assert_one_issue(root, &[&UnnecessaryInput], "Unnecessary input");
}

#[gtest]
fn duplicate_parser_no_issue_when_children_differ() {
    // Distinct messages make the two digits structurally unequal (message is part of the
    // Char kind), so neither is a duplicate.
    let root: Rc<dyn ParserNode> = Rc::new(seq2(
        digit().with_message("first"),
        digit().with_message("second"),
    ));
    assert_no_issues(root, &[&DuplicateParser]);
}

// ─────────────────────────────────────────────────────────────────────────────
// Linter: RepeatedChoice
// ─────────────────────────────────────────────────────────────────────────────

#[gtest]
fn repeated_choice_flags_identical_alternatives() {
    // [1, 2, 3, 2, 4]: children[1] and children[3] are both char('2') → structurally equal,
    // so the second is unreachable. One issue on the choice.
    let root: Rc<dyn ParserNode> = Rc::new(choice!(
        char('1'),
        char('2'),
        char('3'),
        char('2'),
        char('4'),
    ));
    assert_one_issue(root, &[&RepeatedChoice], "Repeated choice");
}

#[gtest]
fn repeated_choice_no_issue_when_all_alternatives_distinct() {
    let root: Rc<dyn ParserNode> = Rc::new(choice!(char('1'), char('2'), char('3'), char('4')));
    assert_no_issues(root, &[&RepeatedChoice]);
}

// ─────────────────────────────────────────────────────────────────────────────
// Linter: ShadowedChoice
// ─────────────────────────────────────────────────────────────────────────────

// Ported from upstream 2f6a94c, with non-ASCII cases added. A choice needs alternatives of one type,
// so where dart mixes them these end in `.constant(())`, which the rule looks through.

fn shadowed_choices<T: std::fmt::Debug + 'static>(
    first: impl Parser<T>,
    second: impl Parser<T>,
) -> usize {
    let issues = linter(Rc::new(choice!(first, second)), &[&ShadowedChoice]);
    for issue in &issues {
        assert_eq!(issue.title, "Shadowed choice");
        assert_eq!(issue.severity, LinterType::Warning);
    }
    issues.len()
}

#[gtest]
fn shadowed_choice_flags_string_prefix() {
    expect_that!(shadowed_choices(string("if"), string("ifdef")), eq(1));
    expect_that!(
        shadowed_choices(char('<').constant(()), string("<=").constant(())),
        eq(1)
    );
}

#[gtest]
fn shadowed_choice_flags_case_insensitive_string_prefix() {
    expect_that!(
        shadowed_choices(string_ignore_case("if"), string("IFDEF")),
        eq(1)
    );
    expect_that!(
        shadowed_choices(string_ignore_case("a1"), string("A12")),
        eq(1)
    );
    expect_that!(
        shadowed_choices(string_ignore_case("if"), string_ignore_case("IFDEF")),
        eq(1)
    );
    expect_that!(
        shadowed_choices(string_ignore_case("é"), string("ÉTÉ")),
        eq(1)
    );
}

#[gtest]
fn shadowed_choice_flags_character_before_string_ignoring_case() {
    let first_then = |first: CharParser, second: &str| {
        shadowed_choices(first.constant(()), string_ignore_case(second).constant(()))
    };
    expect_that!(first_then(letter(), "if"), eq(1));
    expect_that!(first_then(digit(), "1a"), eq(1));
    // lowercase() doesn't match the "I" of "IF", so the second can still match.
    expect_that!(first_then(lowercase(), "if"), eq(0));
}

#[gtest]
fn shadowed_choice_flags_wider_character_class() {
    expect_that!(shadowed_choices(any(), digit()), eq(1));
    expect_that!(shadowed_choices(word(), digit()), eq(1));
    expect_that!(shadowed_choices(none_of("a"), char('b')), eq(1));
    expect_that!(shadowed_choices(char_ci('a'), char('A')), eq(1));
    // Dart's classes are ASCII only, so it would miss these two.
    expect_that!(shadowed_choices(letter(), char('é')), eq(1));
    expect_that!(shadowed_choices(word(), range('а', 'я')), eq(1));
}

#[gtest]
fn shadowed_choice_no_issue_when_character_classes_only_overlap() {
    expect_that!(shadowed_choices(digit(), word()), eq(0));
    expect_that!(shadowed_choices(letter(), word()), eq(0));
    expect_that!(shadowed_choices(lowercase(), digit()), eq(0));
    expect_that!(shadowed_choices(digit(), range('0', 'a')), eq(0));
    expect_that!(shadowed_choices(none_of("a"), any()), eq(0));
}

#[gtest]
fn shadowed_choice_reports_each_shadowed_alternative() {
    // any() shadows both of the others; letter() and digit() don't overlap.
    let root: Rc<dyn ParserNode> = Rc::new(choice!(any(), letter(), digit()));
    assert_that!(linter(root, &[&ShadowedChoice]).len(), eq(2));
}

#[gtest]
fn shadowed_choice_flags_first_part_of_a_sequence() {
    let seq = seq2(char('a'), char('b'));
    expect_that!(
        shadowed_choices(char('a').constant(()), seq.constant(())),
        eq(1)
    );
    let skip = char('b').skip_left(char('a'));
    expect_that!(shadowed_choices(char('a'), skip), eq(1));
}

#[gtest]
fn shadowed_choice_no_issue_for_trimmed_parser() {
    // trim() also matches " a", which char('a') doesn't. Dart reports this one.
    expect_that!(shadowed_choices(char('a'), char('a').trim()), eq(0));
}

// Dart doesn't look inside two trimmed parsers, so these are ours.

#[gtest]
fn shadowed_choice_flags_trimmed_parsers_with_equal_before_trimmers() {
    let lt = || string("<").trim();
    let le = || string("<=").trim();
    expect_that!(shadowed_choices(lt(), le()), eq(1));
    expect_that!(shadowed_choices(le(), lt()), eq(0));
}

#[gtest]
fn shadowed_choice_flags_trimmed_parsers_sharing_a_spacer_rule() {
    // The trimmers are separate references to one rule, as in a `#[grammar]`. They compare equal
    // even though the rule contains a map, because both lead to the same parser.
    let mut spacer = SettableParser::<()>::undefined();
    spacer.set(whitespace().map(|_| ()));
    let token = |literal: &str| string(literal).trim_with(spacer.borrow(), spacer.borrow());
    expect_that!(shadowed_choices(token("<"), token("<=")), eq(1));
}

#[gtest]
fn shadowed_choice_no_issue_for_different_before_trimmers() {
    // Only the second matches "_<=".
    let first = string("<").trim();
    let second = string("<=").trim_with(char('_'), whitespace());
    expect_that!(shadowed_choices(first, second), eq(0));
}

#[gtest]
fn shadowed_choice_flags_equal_parsers_with_different_after_trimmers() {
    let ab = |after: char| seq2(char('a'), char('b')).trim_with(whitespace(), char(after));
    expect_that!(shadowed_choices(ab(';'), ab(',')), eq(1));
}

#[gtest]
fn shadowed_choice_looks_through_parsers_that_only_change_the_value() {
    let lt = || string("<");
    let le = || string("<=");
    expect_that!(
        shadowed_choices(lt().constant(1), le().constant(2)),
        eq(1),
        "constant"
    );
    expect_that!(
        shadowed_choices(lt().map(|_| 1), le().map(|_| 2)),
        eq(1),
        "map"
    );
    expect_that!(shadowed_choices(lt().unit(), le().unit()), eq(1), "unit");
    expect_that!(shadowed_choices(lt().input(), le().input()), eq(1), "input");
    expect_that!(shadowed_choices(lt().token(), le().token()), eq(1), "token");
    expect_that!(
        shadowed_choices(lt().labeled("lt"), le().labeled("le")),
        eq(1),
        "labeled"
    );
    expect_that!(
        shadowed_choices(lt().map(|_| 1).token(), le().constant(2).token()),
        eq(1),
        "two layers"
    );
}

#[gtest]
fn shadowed_choice_flags_equal_parsers_mapped_differently() {
    // Maps never compare equal, so RepeatedChoice can't report this.
    expect_that!(
        shadowed_choices(char('a').map(|_| 1), char('a').map(|_| 2)),
        eq(1)
    );
}

#[gtest]
fn shadowed_choice_no_issue_when_the_second_can_match() {
    let ci = string_ignore_case;
    expect_that!(shadowed_choices(string("<="), string("<")), eq(0));
    expect_that!(shadowed_choices(string("ifdef"), string("if")), eq(0));
    expect_that!(shadowed_choices(string("if"), ci("ifdef")), eq(0));
    expect_that!(shadowed_choices(ci("if"), string("a")), eq(0));
    expect_that!(shadowed_choices(ci("ifdef"), string("if")), eq(0));
    expect_that!(shadowed_choices(ci("if"), string("ix")), eq(0));
}

#[gtest]
fn shadowed_choice_no_issue_for_custom_predicate() {
    // The rule can't see what a closure accepts.
    expect_that!(
        shadowed_choices(char_if(|_| true, "custom"), char('a')),
        eq(0)
    );
}

#[gtest]
fn shadowed_choice_flags_nullable_alternative_that_can_fail() {
    // UnreachableChoice doesn't report this, since the first can fail.
    let statement = || any().star_lazy(char(';'));
    let first = statement().input();
    let second = seq2(statement(), char(';')).input();
    expect_that!(shadowed_choices(first, second), eq(1));
}

#[gtest]
fn shadowed_choice_leaves_nullable_and_equal_alternatives_to_other_rules() {
    // UnreachableChoice and RepeatedChoice report these.
    expect_that!(shadowed_choices(epsilon(), char('a').constant(())), eq(0));
    expect_that!(shadowed_choices(string(""), string("a")), eq(0));
    expect_that!(shadowed_choices(char('a'), char('a')), eq(0));
    expect_that!(shadowed_choices(string("a"), string("a")), eq(0));
}

// ─────────────────────────────────────────────────────────────────────────────
// Linter: UnitConstant (Rust-specific: `.constant(())` vs `.unit()`)
// ─────────────────────────────────────────────────────────────────────────────

#[gtest]
fn unit_constant_flags_constant_unit() {
    let root: Rc<dyn ParserNode> = Rc::new(char('a').constant(()));
    let issues = linter(root.clone(), &[&UnitConstant]);
    assert_that!(issues.len(), eq(1));
    expect_that!(issues[0].title, eq("Unit constant"));
    expect_that!(issues[0].severity, eq(&LinterType::Info));
    expect_true!(Rc::ptr_eq(&issues[0].parser, &root));
    expect_that!(issues[0].description, contains_substring(".unit()"));
}

#[gtest]
fn unit_constant_no_issue_for_unit_or_other_constants() {
    assert_no_issues(Rc::new(char('a').unit()), &[&UnitConstant]);
    assert_no_issues(Rc::new(char('a').constant(1)), &[&UnitConstant]);
    assert_no_issues(Rc::new(char('a').constant(Some(()))), &[&UnitConstant]);
    // Other parsers of `()` have nothing to replace.
    assert_no_issues(Rc::new(epsilon()), &[&UnitConstant]);
    assert_no_issues(Rc::new(char('a').opt_with('!').unit()), &[&UnitConstant]);
}

// ─────────────────────────────────────────────────────────────────────────────
// Linter: UnmergedCharacterChoice
// ─────────────────────────────────────────────────────────────────────────────

#[gtest]
fn unmerged_character_choice_flags_neighboring_characters() {
    let root: Rc<dyn ParserNode> = Rc::new(choice!(letter(), char('_')));
    let issues = linter(root, &[&UnmergedCharacterChoice]);
    assert_that!(issues.len(), eq(1));
    assert_that!(issues[0].title, eq("Unmerged character choice"));
    assert_that!(issues[0].severity, eq(&LinterType::Info));
}

#[gtest]
fn unmerged_character_choice_reports_each_run() {
    let root: Rc<dyn ParserNode> = Rc::new(choice!(
        char('a'),
        char('b'),
        char('x').trim(),
        char('c'),
        char('d'),
        char('e'),
    ));
    let issues = linter(root, &[&UnmergedCharacterChoice]);
    assert_that!(issues.len(), eq(2));
    assert_that!(
        issues[0].description,
        contains_substring("from index 0 to 1")
    );
    assert_that!(
        issues[1].description,
        contains_substring("from index 3 to 5")
    );
}

#[gtest]
fn unmerged_character_choice_no_issue_without_neighbors() {
    let root: Rc<dyn ParserNode> = Rc::new(choice!(letter(), char('_').trim(), digit()));
    assert_no_issues(root, &[&UnmergedCharacterChoice]);
}

#[gtest]
fn unmerged_character_choice_no_issue_for_custom_predicate_or_map() {
    let custom: Rc<dyn ParserNode> =
        Rc::new(choice!(letter(), char_if(|c| c == '_', "underscore")));
    assert_no_issues(custom, &[&UnmergedCharacterChoice]);
    // Merging these would lose which one matched.
    let mapped: Rc<dyn ParserNode> = Rc::new(choice!(letter().map(|_| 1), digit().map(|_| 2)));
    assert_no_issues(mapped, &[&UnmergedCharacterChoice]);
}

// ─────────────────────────────────────────────────────────────────────────────
// Linter: OverlappingChoice
// ─────────────────────────────────────────────────────────────────────────────

#[gtest]
fn overlapping_choice_flags_alternatives_with_equal_first_sets() {
    // dart: [char('1'), char('2') & char('a'), char('2') & char('b'), char('3')].toChoiceParser()
    // children[1] and children[2] are distinct parsers, but both have first-set {char('2')} --
    // so they *overlap* even though they aren't identical (that's what sets this apart from
    // RepeatedChoice). One issue on the choice.
    //
    // .constant(()) unifies the mixed value types (char vs (char, char)) into one Parser<()>;
    // it's transparent to first-sets (first_set(x.constant(())) == first_set(x)), so the
    // overlap is detected exactly as in dart.
    let root: Rc<dyn ParserNode> = Rc::new(choice!(
        char('1').constant(()),
        seq2(char('2'), char('a')).constant(()),
        seq2(char('2'), char('b')).constant(()),
        char('3').constant(()),
    ));
    assert_one_issue(root, &[&OverlappingChoice], "Overlapping choice");
}

#[gtest]
fn overlapping_choice_no_issue_when_first_sets_disjoint() {
    // [char('1'), char('2'), char('3')] -- first-sets {1}, {2}, {3} are pairwise disjoint.
    let root: Rc<dyn ParserNode> = Rc::new(choice!(char('1'), char('2'), char('3')));
    assert_no_issues(root, &[&OverlappingChoice]);
}

#[gtest]
fn overlapping_choice_flags_equal_positive_lookaheads() {
    // Both have to start with an 'a', whatever comes after the lookahead.
    let root: Rc<dyn ParserNode> = Rc::new(choice!(
        seq2(char('a').and(), letter()),
        seq2(char('a').and(), any()),
    ));
    assert_one_issue(root, &[&OverlappingChoice], "Overlapping choice");
}

#[gtest]
fn overlapping_choice_no_issue_for_negative_lookaheads() {
    // Neither one has anything it can start with, so their first sets are equal but don't overlap.
    let root: Rc<dyn ParserNode> = Rc::new(choice!(char('1').not(), char('2').not()));
    assert_no_issues(root, &[&OverlappingChoice]);
}

#[gtest]
fn overlapping_choice_no_issue_when_one_first_set_is_a_subset() {
    // Ported from upstream 319fdd9. First sets {1} and {1, 2} share the '1' but aren't equal.
    let root: Rc<dyn ParserNode> = Rc::new(choice!(char('1'), choice!(char('1'), char('2'))));
    assert_no_issues(root, &[&OverlappingChoice]);
}

// ─────────────────────────────────────────────────────────────────────────────
// Linter: UnusedResult
// ─────────────────────────────────────────────────────────────────────────────

#[gtest]
fn unused_result_flags_flatten_over_a_result_producing_child() {
    // dart: digit().map(int.parse).star().flatten()
    // The .map(...) is a result-producing parser buried under star().input(); the flatten
    // discards its result and returns the consumed input instead → one issue on the flatten.
    let root: Rc<dyn ParserNode> = Rc::new(digit().map(|c| c.to_digit(10).unwrap()).star().input());
    assert_one_issue(root, &[&UnusedResult], "Unused result");
}

#[gtest]
fn unused_result_no_issue_without_a_result_producing_child() {
    // digit().star().flatten() -- digit (char) and star (repeating) are not result-producing,
    // so the flatten discards nothing meaningful.
    let root: Rc<dyn ParserNode> = Rc::new(digit().star().input());
    assert_no_issues(root, &[&UnusedResult]);
}

#[gtest]
fn unused_result_no_issue_for_opt() {
    let opt: Rc<dyn ParserNode> = Rc::new(char('a').opt().input());
    assert_no_issues(opt, &[&UnusedResult]);
    let opt_with: Rc<dyn ParserNode> = Rc::new(char('a').opt_with('!').input());
    assert_no_issues(opt_with, &[&UnusedResult]);
}

#[gtest]
fn unused_result_no_issue_for_unit() {
    let p = choice!(char('a').unit(), string("bc").unit()).input();
    assert_no_issues(Rc::new(p), &[&UnusedResult]);
    // A result underneath still counts.
    let p = digit().map(|c| c.to_digit(10).unwrap()).unit().input();
    assert_one_issue(Rc::new(p), &[&UnusedResult], "Unused result");
}

// The next two are ported from upstream dc35c4a ('trim, skip, not, and constant discarded subtrees').

#[gtest]
fn unused_result_flags_other_parsers_that_discard() {
    let one_issue = |p| assert_one_issue(p, &[&UnusedResult], "Unused result");
    let number = || digit().map(|c| c.to_digit(10).unwrap());
    let space = || char(' ').map(|_| 1);
    one_issue(Rc::new(char('a').trim_with(space(), char(' '))));
    one_issue(Rc::new(char('a').trim_with(char(' '), space())));
    one_issue(Rc::new(char('a').skip_left(char('[').token())));
    one_issue(Rc::new(char('a').skip_right(char(']').token())));
    one_issue(Rc::new(number().not()));
    one_issue(Rc::new(number().constant(42)));
}

#[gtest]
fn unused_result_no_issue_for_the_child_that_is_kept() {
    let number = || digit().map(|c| c.to_digit(10).unwrap());
    assert_no_issues(Rc::new(number().trim()), &[&UnusedResult]);
    assert_no_issues(
        Rc::new(number().skip(char('['), char(']'))),
        &[&UnusedResult],
    );
    assert_no_issues(Rc::new(number().and()), &[&UnusedResult]);
}

#[gtest]
fn unused_result_no_issue_for_discarding_on_purpose() {
    // Ours: dart has no unit().
    let number = digit().map(|c| c.to_digit(10).unwrap());
    assert_no_issues(Rc::new(number.unit()), &[&UnusedResult]);
}

#[gtest]
fn unused_result_shows_the_path_to_the_result() {
    let p = char('a').skip_right(char('b').token().opt());
    let root: Rc<dyn ParserNode> = Rc::new(p);
    let opt = root.children()[2].clone();
    let token = opt.children()[0].clone();
    // Each parser's kind, not its `Debug`, which would print its whole subtree.
    let path = format!(
        " 1: {:?}\n 2: {:?}\n 3: {:?}\n",
        root.kind(),
        opt.kind(),
        token.kind()
    );
    let issues = linter(root, &[&UnusedResult]);
    assert_that!(issues.len(), eq(1));
    expect_that!(issues[0].description, contains_substring(path));
}

// Both ported from upstream 114f3fb ('recursive flatten ignores itself').

#[gtest]
fn unused_result_recursive_flatten_ignores_itself() {
    let mut plain = SettableParser::<String>::undefined();
    plain.set(seq2(char('a'), plain.borrow().opt()).input());
    assert_no_issues(Rc::new(plain), &[&UnusedResult]);
}

#[gtest]
fn unused_result_recursive_flatten_still_flags_other_parsers() {
    let number = digit().map(|c| c.to_digit(10).unwrap());
    let mut inner = SettableParser::<String>::undefined();
    inner.set(seq2(number, inner.borrow().opt()).input());
    assert_one_issue(Rc::new(inner), &[&UnusedResult], "Unused result");
}

// ─────────────────────────────────────────────────────────────────────────────
// Linter: StrongSettableCycle (Rust-specific — s.set(s.clone()) vs s.set(s.borrow()))
// ─────────────────────────────────────────────────────────────────────────────

#[gtest]
fn strong_settable_cycle_flags_clone_instead_of_borrow() {
    // s.set(s.clone()): a strong Rc clone of the settable (NOT a weak .borrow()) -> the cycle
    // closes through only strong edges -> memory leak. Flagged (the strong self-loop node).
    let mut s: SettableParser<()> = SettableParser::undefined();
    let strong_clone = s.clone();
    s.set(strong_clone);
    let root: Rc<dyn ParserNode> = Rc::new(s);
    assert_one_issue(root, &[&StrongSettableCycle], "Strong settable cycle");
}

#[gtest]
fn strong_settable_cycle_no_issue_for_correct_borrow() {
    // s.set(s.borrow()): the cycle closes through a SettableParserRef (weak) -> no strong cycle.
    let mut s: SettableParser<()> = SettableParser::undefined();
    let weak_ref = s.borrow();
    s.set(weak_ref);
    let root: Rc<dyn ParserNode> = Rc::new(s);
    assert_no_issues(root, &[&StrongSettableCycle]);
}

#[gtest]
fn strong_settable_cycle_no_issue_for_grammar_generated_recursion() {
    // A real #[grammar]-generated recursive grammar closes every cycle through SettableParserRef
    // (the macro rewrites rule calls to `.borrow()`), so it must never trip this rule.
    let g = SharedRuleGrammar::new();
    let root: Rc<dyn ParserNode> = Rc::new(g);
    assert_no_issues(root, &[&StrongSettableCycle]);
}

#[gtest]
fn strong_settable_cycle_no_issue_for_acyclic_grammar() {
    let root: Rc<dyn ParserNode> = Rc::new(choice!(char('a'), char('b')).star());
    assert_no_issues(root, &[&StrongSettableCycle]);
}

// ─────────────────────────────────────────────────────────────────────────────
// ALL_LINTER_RULES smoke tests
// ─────────────────────────────────────────────────────────────────────────────

#[gtest]
fn all_rules_clean_grammar_produces_no_issues() {
    // A well-formed grammar: no undefined settables, no nullable repeaters.
    let root: Rc<dyn ParserNode> = Rc::new(choice!(string("a"), string("b")).star());
    let issues = linter(root, ALL_LINTER_RULES);
    assert_that!(issues.len(), eq(0));
}

#[gtest]
fn all_rules_include_the_choice_rules() {
    let root: Rc<dyn ParserNode> = Rc::new(choice!(any(), digit()));
    let issues = linter(root, ALL_LINTER_RULES);
    for title in ["Shadowed choice", "Unmerged character choice"] {
        expect_true!(issues.iter().any(|issue| issue.title == title));
    }
}

#[gtest]
fn all_rules_include_the_always_succeeds_rules() {
    let lazy = any().star_lazy(epsilon()).input();
    let root: Rc<dyn ParserNode> = Rc::new(seq3(lazy, epsilon().and(), epsilon().opt()));
    let issues = linter(root, ALL_LINTER_RULES);
    for title in [
        "Nullable limit",
        "Nullable lookahead",
        "Unreachable optional",
    ] {
        expect_true!(issues.iter().any(|issue| issue.title == title), "{title}");
    }
}

#[gtest]
fn all_rules_include_unit_constant() {
    let root: Rc<dyn ParserNode> = Rc::new(char('a').constant(()));
    let issues = linter(root, ALL_LINTER_RULES);
    expect_true!(issues.iter().any(|issue| issue.title == "Unit constant"));
}

#[gtest]
fn all_rules_undefined_settable_found() {
    let root: Rc<dyn ParserNode> = Rc::new(SettableParser::<()>::undefined());
    let issues = linter(root, ALL_LINTER_RULES);
    assert!(
        issues.iter().any(|i| i.title == "Unresolved settable"),
        "expected an 'Unresolved settable' issue"
    );
}
