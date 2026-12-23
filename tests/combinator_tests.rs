use googletest::prelude::*;
use rust_petitparser::prelude::*;
use rust_petitparser::{assert_failure, assert_success};
use std::cell::Cell;
use std::fmt::Debug;
use std::rc::Rc;

#[gtest]
fn seq2_test() {
    let p = seq2(char('a'), char('b'));
    assert_success!(p, "abc", ('a', 'b'), 2);
}

#[gtest]
fn seq2_first_fails() {
    let p = seq2(char('a'), char('b'));
    assert_failure!(p, "xb", "expected 'a', but found 'x'", 0);
}

#[gtest]
fn seq2_second_fails() {
    let p = seq2(char('a'), char('b'));
    assert_failure!(p, "ax", "expected 'b', but found 'x'", 1);
}

#[gtest]
fn seq4_test() {
    let p = seq4(char('a'), char('b'), char('c'), char('d'));
    assert_success!(p, "abcd", ('a', 'b', 'c', 'd'), 4);
    assert_success!(p, "abcd*", ('a', 'b', 'c', 'd'), 4);
    assert_failure!(p, "", "expected 'a', but reached end of input", 0);
    assert_failure!(p, "*", "expected 'a', but found '*'", 0);
    assert_failure!(p, "a", "expected 'b', but reached end of input", 1);
    assert_failure!(p, "a*", "expected 'b', but found '*'", 1);
    assert_failure!(p, "ab", "expected 'c', but reached end of input", 2);
    assert_failure!(p, "ab*", "expected 'c', but found '*'", 2);
    assert_failure!(p, "abc", "expected 'd', but reached end of input", 3);
    assert_failure!(p, "abc*", "expected 'd', but found '*'", 3);
}

#[gtest]
fn seq12_test() {
    // Checks the largest seqN, 12, not just the small ones used elsewhere.
    let p = seq12(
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
        char('k'),
        char('l'),
    );
    let record = ('a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j', 'k', 'l');
    assert_success!(p, "abcdefghijkl", record, 12);
    assert_success!(p, "abcdefghijkl*", record, 12);
    assert_failure!(p, "", "expected 'a', but reached end of input", 0);
    assert_failure!(
        p,
        "abcdefghijk",
        "expected 'l', but reached end of input",
        11
    );
    assert_failure!(p, "abcdefghijk*", "expected 'l', but found '*'", 11);
}

#[gtest]
fn then_on_a_parser_builds_a_pair() {
    let p = char('a').then(char('b'));
    assert_success!(p, "ab*", ('a', 'b'), 2);
    assert_failure!(p, "*", "expected 'a', but found '*'", 0);
    assert_failure!(p, "a*", "expected 'b', but found '*'", 1);
}

#[gtest]
fn then_on_a_sequence_flattens() {
    let p = char('a').then(char('b')).then(char('c')).then(char('d'));
    assert_success!(p, "abcd*", ('a', 'b', 'c', 'd'), 4);
    assert_failure!(p, "abc*", "expected 'd', but found '*'", 3);
}

#[gtest]
fn then_flattens_up_to_twelve_parsers() {
    let p = char('a')
        .then(char('b'))
        .then(char('c'))
        .then(char('d'))
        .then(char('e'))
        .then(char('f'))
        .then(char('g'))
        .then(char('h'))
        .then(char('i'))
        .then(char('j'))
        .then(char('k'))
        .then(char('l'));
    let record = ('a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j', 'k', 'l');
    assert_success!(p, "abcdefghijkl*", record, 12);
    assert_failure!(p, "abcdefghijk*", "expected 'l', but found '*'", 11);
}

#[gtest]
fn then_on_twelve_parsers_nests() {
    // There is no `Seq13`, so `Seq12` has no `then` of its own and gets `ParserExt::then`'s pair.
    let twelve = seq12(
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
        char('k'),
        char('l'),
    );
    let record = ('a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j', 'k', 'l');
    let p = twelve.then(char('m'));
    assert_success!(p, "abcdefghijklm", (record, 'm'), 13);
}

#[gtest]
fn then_nests_when_the_sequence_type_is_hidden() {
    // Only a receiver whose type is a `SeqN` flattens. Behind `impl Parser`, as a `#[grammar]`
    // rule's `SettableParserRef` would be too, `then` makes a pair.
    fn pair() -> impl Parser<(char, char)> {
        seq2(char('a'), char('b'))
    }
    let p = pair().then(char('c'));
    assert_success!(p, "abc", (('a', 'b'), 'c'), 3);
}

#[gtest]
fn choice_test() {
    let p = choice!(char('a'), char('b'));
    assert_success!(p, "ac", 'a', 1);
    assert_success!(p, "bc", 'b', 1);
    assert_failure!(p, "cc", "expected 'b', but found 'c'", 0);
}

#[gtest]
fn choice_with_joiner_test() {
    let p = choice!(char('a'), char('b')).with_joiner(SELECT_FARTHEST_JOINED);
    assert_success!(p, "ac", 'a', 1);
    assert_success!(p, "bc", 'b', 1);
    assert_failure!(
        p,
        "cc",
        "expected 'a', but found 'c' OR expected 'b', but found 'c'",
        0
    );
}

#[gtest]
fn choice_failure_test() {
    let p = choice!(seq2(char('a'), char('b')), seq2(char('c'), char('x')));
    assert_failure!(p, "ax", "expected 'b', but found 'x'", 1);
}

#[gtest]
fn choice_of_three_test() {
    let p = choice!(char('a'), char('b'), char('c'));
    assert_success!(p, "ax", 'a', 1);
    assert_success!(p, "bx", 'b', 1);
    assert_success!(p, "cx", 'c', 1);
    assert_failure!(p, "dx", "expected 'c', but found 'd'", 0);
}

#[gtest]
fn nested_parens_settable_test() {
    let mut expr = SettableParser::<i32>::undefined();
    let inner = seq!(char('('), expr.clone(), char(')') => |_, n, _| n + 1);
    let leaf = char('x').map(|_| 0);
    expr.set(choice!(inner, leaf));

    assert_eq!(expr.parse("x").unwrap().value, 0);
    assert_eq!(expr.parse("(((x)))").unwrap().value, 3);
    assert!(expr.parse("(x").is_err());
}

#[gtest]
fn and_succeeds_without_advancing() {
    let p = char('a').and();
    assert_success!(p, "abc", 'a', 0);
}

#[gtest]
fn and_fails_when_inner_fails() {
    let p = char('z').and();
    assert!(p.parse("abc").is_err());
}

#[gtest]
fn and_as_lookahead_in_sequence() {
    let p = seq!(char('a'), char('b').and() => |l, _| l);
    assert_success!(p, "ab", 'a', 1);
}

#[gtest]
fn not_succeeds_when_inner_fails() {
    let p = seq2(char('b').not(), letter());
    let result = p.parse("a").unwrap();
    assert_that!(result.position(), eq(1));
    assert_that!(result.value.1, eq('a'));

    let result = p.parse("b").unwrap_err();
    assert_that!(result.position(), eq(0));
}

#[gtest]
fn not_fails_when_inner_succeeds() {
    let p = char('a').not();
    assert_failure!(p, "abc", "success not expected", 0);
}

#[gtest]
fn not_succeeds_without_advancing() {
    let p = seq!(char('z').not(), letter().star() => |_, ls| ls);
    assert_success!(p, "abc", &vec!['a', 'b', 'c'], 3);
    assert_success!(p, "yz", &vec!['y', 'z'], 2);
    assert_failure!(p, "zyx", "success not expected", 0);
}

#[gtest]
fn not_with_message() {
    let p = seq2(
        char('z').not_with_message("expected any character but 'z'".to_string()),
        letter().star(),
    )
    .map2(|_, ls| ls);
    assert_success!(p, "abc", &vec!['a', 'b', 'c'], 3);
    assert_success!(p, "yz", &vec!['y', 'z'], 2);
    assert_failure!(p, "zyx", "expected any character but 'z'", 0);
}

#[gtest]
fn skip() {
    let p = string("abc").skip(char('['), char(']'));
    assert_success!(p, "[abc]", "abc", 5);
    assert_failure!(p, "abc", "expected '[', but found 'a'", 0);
    assert_failure!(p, "[xyz]", "Expected string: \"abc\"", 1);
    assert_failure!(p, "[abcd", "expected ']', but found 'd'", 4);
}

// skip: none / before-only / after-only (skip(open, close) with before&after is covered above)

#[gtest]
fn skip_none() {
    // no delimiters at all: skip(epsilon(), epsilon()) just passes the inner value through
    let p = digit().skip(epsilon(), epsilon());
    assert_success!(p, "1", '1', 1);
    assert_success!(p, "2", '2', 1);
    assert_failure!(p, "", "expected digit, but reached end of input", 0);
}

#[gtest]
fn skip_before_only() {
    let p = digit().skip_left(char('<'));
    assert_success!(p, "<1", '1', 2);
    assert_success!(p, "<2", '2', 2);
    assert_failure!(p, "", "expected '<', but reached end of input", 0);
    assert_failure!(p, "1", "expected '<', but found '1'", 0);
    assert_failure!(p, "<", "expected digit, but reached end of input", 1);
    assert_failure!(p, "<a", "expected digit, but found 'a'", 1);
}

#[gtest]
fn skip_after_only() {
    let p = digit().skip_right(char('>'));
    assert_success!(p, "1>", '1', 2);
    assert_success!(p, "2>", '2', 2);
    assert_failure!(p, "", "expected digit, but reached end of input", 0);
    assert_failure!(p, "1", "expected '>', but reached end of input", 1);
    assert_failure!(p, "1!", "expected '>', but found '!'", 1);
    assert_failure!(p, ">", "expected digit, but found '>'", 0);
    assert_failure!(p, "a>", "expected digit, but found 'a'", 0);
}

#[gtest]
fn skip_before_and_after() {
    let p = digit().skip(char('<'), char('>'));
    assert_success!(p, "<1>", '1', 3);
    assert_success!(p, "<2>", '2', 3);
    assert_failure!(p, "", "expected '<', but reached end of input", 0);
    assert_failure!(p, "1", "expected '<', but found '1'", 0);
    assert_failure!(p, "1>", "expected '<', but found '1'", 0);
    assert_failure!(p, "<", "expected digit, but reached end of input", 1);
    assert_failure!(p, "<1", "expected '>', but reached end of input", 2);
    assert_failure!(p, "<1!", "expected '>', but found '!'", 2);
}

// settable

#[gtest]
fn settable_passes_through_delegate() {
    let mut s = SettableParser::<char>::undefined();
    s.set(char('a'));
    assert_success!(s, "a", 'a', 1);
    assert_failure!(s, "b", "expected 'a', but found 'b'", 0);
    assert_failure!(s, "", "expected 'a', but reached end of input", 0);
}

#[gtest]
fn settable_undefined_fails_gracefully_until_set() {
    let mut p = SettableParser::<String>::undefined();
    assert_failure!(p, "", "undefined parser", 0);
    assert_failure!(p, "a", "undefined parser", 0);
    p.set(char('a').map(String::from));
    assert_success!(p, "a", "a", 1);
}

#[gtest]
fn settable_undefined_with_message() {
    let p = SettableParser::<char>::undefined_with_message("not wired up yet".to_string());
    assert_failure!(p, "", "not wired up yet", 0);
}

// neg

#[gtest]
fn neg_with_custom_message() {
    let p = digit().neg_with_message("no digit expected".to_string());
    assert_failure!(p, "1", "no digit expected", 0);
    assert_failure!(p, "9", "no digit expected", 0);
    assert_success!(p, "a", 'a', 1);
    assert_success!(p, " ", ' ', 1);
    assert_failure!(p, "", "expected any character, but reached end of input", 0);
}

// seq3 — success and per-position failures

#[gtest]
fn seq3_success() {
    let p = seq3(char('a'), char('b'), char('c'));
    assert_success!(p, "abc", ('a', 'b', 'c'), 3);
    assert_success!(p, "abc*", ('a', 'b', 'c'), 3);
}

#[gtest]
fn seq3_failure_at_0() {
    let p = seq3(char('a'), char('b'), char('c'));
    assert_failure!(p, "", "expected 'a', but reached end of input", 0);
    assert_failure!(p, "*", "expected 'a', but found '*'", 0);
}

#[gtest]
fn seq3_failure_at_1() {
    let p = seq3(char('a'), char('b'), char('c'));
    assert_failure!(p, "a", "expected 'b', but reached end of input", 1);
    assert_failure!(p, "a*", "expected 'b', but found '*'", 1);
}

#[gtest]
fn seq3_failure_at_2() {
    let p = seq3(char('a'), char('b'), char('c'));
    assert_failure!(p, "ab", "expected 'c', but reached end of input", 2);
    assert_failure!(p, "ab*", "expected 'c', but found '*'", 2);
}

// choice failure-joining matrix: three overlapping-prefix alternatives (ab/12, ac/13,
// ad/14), checked under each of the four FailureJoiner strategies. Positions match
// dart's matrix exactly; message text follows our own "expected X, but found/reached Y"
// convention rather than dart's "X expected" suffix style.

fn ab12() -> impl Parser<String> {
    seq2(one_of("ab").plus(), one_of("12").plus()).input()
}

fn ac13() -> impl Parser<String> {
    seq2(one_of("ac").plus(), one_of("13").plus()).input()
}

fn ad14() -> impl Parser<String> {
    seq2(one_of("ad").plus(), one_of("14").plus()).input()
}

#[gtest]
fn choice_failure_joining_select_first() {
    let p = choice!(ab12(), ac13(), ad14()).with_joiner(SELECT_FIRST);
    assert_success!(p, "ab12", &"ab12".to_string());
    assert_success!(p, "ac13", &"ac13".to_string());
    assert_success!(p, "ad14", &"ad14".to_string());
    assert_failure!(
        p,
        "",
        "expected any of ['a', 'b'], but reached end of input",
        0
    );
    assert_failure!(
        p,
        "a",
        "expected any of ['1', '2'], but reached end of input",
        1
    );
    assert_failure!(
        p,
        "ab",
        "expected any of ['1', '2'], but reached end of input",
        2
    );
    assert_failure!(p, "ac", "expected any of ['1', '2'], but found 'c'", 1);
    assert_failure!(p, "ad", "expected any of ['1', '2'], but found 'd'", 1);
}

#[gtest]
fn choice_failure_joining_select_last() {
    let p = choice!(ab12(), ac13(), ad14()).with_joiner(SELECT_LAST);
    assert_success!(p, "ab12", &"ab12".to_string());
    assert_success!(p, "ac13", &"ac13".to_string());
    assert_success!(p, "ad14", &"ad14".to_string());
    assert_failure!(
        p,
        "",
        "expected any of ['a', 'd'], but reached end of input",
        0
    );
    assert_failure!(
        p,
        "a",
        "expected any of ['1', '4'], but reached end of input",
        1
    );
    assert_failure!(p, "ab", "expected any of ['1', '4'], but found 'b'", 1);
    assert_failure!(p, "ac", "expected any of ['1', '4'], but found 'c'", 1);
    assert_failure!(
        p,
        "ad",
        "expected any of ['1', '4'], but reached end of input",
        2
    );
}

#[gtest]
fn choice_failure_joining_farthest_failure() {
    // SELECT_FARTHEST is the joiner that choice! uses.
    let p = choice!(ab12(), ac13(), ad14());
    assert_success!(p, "ab12", &"ab12".to_string());
    assert_success!(p, "ac13", &"ac13".to_string());
    assert_success!(p, "ad14", &"ad14".to_string());
    assert_failure!(
        p,
        "",
        "expected any of ['a', 'd'], but reached end of input",
        0
    );
    assert_failure!(
        p,
        "a",
        "expected any of ['1', '4'], but reached end of input",
        1
    );
    assert_failure!(
        p,
        "ab",
        "expected any of ['1', '2'], but reached end of input",
        2
    );
    assert_failure!(
        p,
        "ac",
        "expected any of ['1', '3'], but reached end of input",
        2
    );
    assert_failure!(
        p,
        "ad",
        "expected any of ['1', '4'], but reached end of input",
        2
    );
}

#[gtest]
fn choice_failure_joining_farthest_failure_and_joined() {
    let p = choice!(ab12(), ac13(), ad14()).with_joiner(SELECT_FARTHEST_JOINED);
    assert_success!(p, "ab12", &"ab12".to_string());
    assert_success!(p, "ac13", &"ac13".to_string());
    assert_success!(p, "ad14", &"ad14".to_string());
    assert_failure!(
        p,
        "",
        "expected any of ['a', 'b'], but reached end of input OR \
         expected any of ['a', 'c'], but reached end of input OR \
         expected any of ['a', 'd'], but reached end of input",
        0
    );
    assert_failure!(
        p,
        "a",
        "expected any of ['1', '2'], but reached end of input OR \
         expected any of ['1', '3'], but reached end of input OR \
         expected any of ['1', '4'], but reached end of input",
        1
    );
    assert_failure!(
        p,
        "ab",
        "expected any of ['1', '2'], but reached end of input",
        2
    );
    assert_failure!(
        p,
        "ac",
        "expected any of ['1', '3'], but reached end of input",
        2
    );
    assert_failure!(
        p,
        "ad",
        "expected any of ['1', '4'], but reached end of input",
        2
    );
}

#[gtest]
fn choice_parser_from_a_vec_built_at_runtime() {
    let keywords = ["if", "else", "while"];
    let choices = keywords
        .iter()
        .map(|keyword| Rc::new(string(keyword)) as Rc<dyn Parser<String>>)
        .collect();
    let p = ChoiceParser::new(choices);
    expect_that!(p.children().len(), eq(3));
    for keyword in keywords {
        assert_success!(p, keyword, &keyword.to_string());
    }
    expect_true!(p.parse("for").is_err());
}

#[gtest]
fn choice_parser_with_no_choices_always_fails() {
    let p = ChoiceParser::<char>::new(vec![]);
    assert_failure!(p, "", "no choices", 0);
    assert_failure!(p, "a", "no choices", 0);
}

#[gtest]
fn choice_parser_with_no_choices_fails_where_it_starts() {
    let p = ChoiceParser::<char>::new(vec![]);
    let context = Context::new("ab", 1);
    let failure = p.parse_on(&context).unwrap_err();
    expect_that!(failure.message, eq("no choices"));
    expect_that!(failure.position(), eq(1));
    expect_that!(p.fast_parse_on(&context), none());
}

#[gtest]
fn choice_parser_with_no_choices_is_a_terminal_that_never_matches() {
    let p: Rc<dyn HasChildren> = Rc::new(ChoiceParser::<char>::new(vec![]));
    let analyzer = Analyzer::new(p.clone());
    expect_that!(analyzer.parsers.len(), eq(1));
    expect_false!(analyzer.is_nullable(&p));
    expect_false!(analyzer.always_succeeds(&p));
    // Like any parser without children, it's a terminal, in its own first set, as an empty
    // SequenceParser is.
    let first_set: Vec<_> = analyzer
        .first_set(&p)
        .iter()
        .map(|q| q.identity())
        .collect();
    expect_that!(first_set, elements_are![eq(&p.identity())]);
    // The lints that look at a choice's alternatives have none to look at.
    expect_that!(linter(p, ALL_LINTER_RULES), is_empty());
}

#[gtest]
fn choice_parser_with_one_choice_behaves_like_it() {
    let p = ChoiceParser::new(vec![Rc::new(char('a')) as Rc<dyn Parser<char>>]);
    assert_success!(p, "a", 'a');
    assert_success!(p, "ab", 'a', 1);
    assert_failure!(p, "", "expected 'a', but reached end of input", 0);
    assert_failure!(p, "b", "expected 'a', but found 'b'", 0);
}

#[gtest]
fn choice_parser_can_be_cloned_when_its_values_cannot() {
    #[derive(Debug, PartialEq)]
    struct NotClone(char);
    let p = choice!(char('a').map(NotClone), char('b').map(NotClone)).with_joiner(SELECT_FIRST);
    let copy = p.clone();
    assert_success!(copy, "b", &NotClone('b'), 1);
    // The joiner is kept: choice! would report 'b'.
    assert_failure!(copy, "x", "expected 'a', but found 'x'", 0);
}

// ─────────────────────────────────────────────────────────────────────────────
// fast_parse_on for sequences, lookaheads and choices
// ─────────────────────────────────────────────────────────────────────────────

/// Checks that `fast_parse_on` ends at `expected` (`None` if it fails), and that `parse_on` agrees.
fn check_fast<T: Debug + 'static>(
    p: &impl Parser<T>,
    input: &str,
    start: usize,
    expected: Option<usize>,
) {
    let context = Context::new(input, start);
    let slow = p.parse_on(&context).ok().map(|s| s.position());
    expect_that!(slow, eq(expected), "parse_on {input:?} at {start}");
    let fast = p.fast_parse_on(&context);
    expect_that!(fast, eq(expected), "fast_parse_on {input:?} at {start}");
}

#[gtest]
fn seq_fast_parse_on_agrees_with_parse_on() {
    let p = seq3(char('a'), digit().plus(), char('b'));
    check_fast(&p, "a12b", 0, Some(4));
    check_fast(&p, "xxa1b", 2, Some(5));
    check_fast(&p, "x12b", 0, None);
    check_fast(&p, "axb", 0, None);
    check_fast(&p, "a12x", 0, None);
    check_fast(&p, "a12", 0, None);
}

#[gtest]
fn and_fast_parse_on_stays_at_the_start() {
    let p = string("ab").and();
    check_fast(&p, "ab", 0, Some(0));
    check_fast(&p, "xab", 1, Some(1));
    check_fast(&p, "xab", 0, None);
    // The next parser starts where the lookahead did.
    check_fast(&seq2(string("ab").and(), any()), "xab", 1, Some(2));
}

#[gtest]
fn not_fast_parse_on_stays_at_the_start() {
    let p = string("ab").not();
    check_fast(&p, "ab", 0, None);
    check_fast(&p, "xab", 0, Some(0));
    check_fast(&p, "xxab", 1, Some(1));
    // The delegate fails after matching part of the input, but nothing is consumed.
    check_fast(&seq2(char('a'), char('b')).not(), "xax", 1, Some(1));
    check_fast(&p, "", 0, Some(0));
}

#[gtest]
fn seq_and_lookaheads_skip_inner_side_effects_on_the_fast_path() {
    let calls = Rc::new(Cell::new(0));
    let counted = || {
        let calls = calls.clone();
        digit().map(move |c| {
            calls.set(calls.get() + 1);
            c
        })
    };
    let context = Context::new("12", 0);

    expect_that!(
        seq2(counted(), counted()).fast_parse_on(&context),
        eq(Some(2))
    );
    expect_that!(counted().and().fast_parse_on(&context), eq(Some(0)));
    expect_that!(counted().not().fast_parse_on(&context), eq(None));
    // A message lets `input` use the fast path, so it reaches the sequence that way.
    let input = seq2(counted(), counted()).input_with_message("expected digits".to_string());
    expect_that!(input.parse_on(&context).unwrap().value, eq("12"));
    expect_that!(calls.get(), eq(0));

    // parse_on still calls them.
    assert!(seq2(counted(), counted()).parse_on(&context).is_ok());
    expect_that!(calls.get(), eq(2));
}

#[gtest]
fn seq_and_lookaheads_still_run_only_if_on_the_fast_path() {
    // The predicate decides whether these match, so it can't be skipped.
    let even = || digit().only_if(|c| c.to_digit(10).unwrap().is_multiple_of(2));
    check_fast(&seq2(char('a'), even()), "a2", 0, Some(2));
    check_fast(&seq2(char('a'), even()), "a1", 0, None);
    check_fast(&even().and(), "2", 0, Some(0));
    check_fast(&even().and(), "1", 0, None);
    check_fast(&even().not(), "2", 0, None);
    check_fast(&even().not(), "1", 0, Some(0));
}

#[gtest]
fn choice_fast_parse_on_agrees_with_parse_on() {
    let p = choice!(
        string("ab"),
        string("a"),
        string("abc"),
        digit().plus_string()
    );
    check_fast(&p, "abc", 0, Some(2)); // the first match wins, not the longest
    check_fast(&p, "ac", 0, Some(1));
    check_fast(&p, "xx123", 2, Some(5));
    check_fast(&p, "x", 0, None);
    check_fast(&p, "", 0, None);
    // Every alternative starts where the choice does, even after one fails partway.
    let partway = choice!(
        seq2(char('a'), char('b')).input(),
        seq2(char('a'), char('c')).input()
    );
    check_fast(&partway, "xac", 1, Some(3));
}

#[gtest]
fn choice_skips_inner_side_effects_on_the_fast_path() {
    let calls = Rc::new(Cell::new(0));
    let counter = calls.clone();
    let counted = digit().map(move |c| {
        counter.set(counter.get() + 1);
        c
    });
    let p = choice!(char('a'), counted);
    let context = Context::new("1", 0);

    expect_that!(p.fast_parse_on(&context), eq(Some(1)));
    expect_that!(calls.get(), eq(0));
    assert!(p.parse_on(&context).is_ok());
    expect_that!(calls.get(), eq(1));
}

#[gtest]
fn choice_still_runs_only_if_on_the_fast_path() {
    let even = digit().only_if(|c| c.to_digit(10).unwrap().is_multiple_of(2));
    let p = choice!(even.input(), string("12"));
    check_fast(&p, "2", 0, Some(1));
    check_fast(&p, "12", 0, Some(2));
    check_fast(&p, "1", 0, None);
}

// ─────────────────────────────────────────────────────────────────────────────
// SequenceParser, ported from dart's `sequence_test.dart`: 'converter', and 'two' and 'three' with
// a `SequenceParser` in place of the untyped `.seq()`.
// ─────────────────────────────────────────────────────────────────────────────

fn chars(text: &str) -> SequenceParser<char> {
    SequenceParser::new(
        text.chars()
            .map(|c| Rc::new(char(c)) as Rc<dyn Parser<char>>)
            .collect(),
    )
}

#[gtest]
fn sequence_parser_two() {
    let p = chars("ab");
    assert_success!(p, "ab", &vec!['a', 'b'], 2);
    assert_failure!(p, "", "expected 'a', but reached end of input", 0);
    assert_failure!(p, "x", "expected 'a', but found 'x'", 0);
    assert_failure!(p, "a", "expected 'b', but reached end of input", 1);
    assert_failure!(p, "ax", "expected 'b', but found 'x'", 1);
}

#[gtest]
fn sequence_parser_three() {
    let p = chars("abc");
    assert_success!(p, "abc", &vec!['a', 'b', 'c'], 3);
    assert_failure!(p, "", "expected 'a', but reached end of input", 0);
    assert_failure!(p, "x", "expected 'a', but found 'x'", 0);
    assert_failure!(p, "a", "expected 'b', but reached end of input", 1);
    assert_failure!(p, "ax", "expected 'b', but found 'x'", 1);
    assert_failure!(p, "ab", "expected 'c', but reached end of input", 2);
    assert_failure!(p, "abx", "expected 'c', but found 'x'", 2);
}

#[gtest]
fn sequence_parser_empty_succeeds_without_consuming() {
    let p = chars("");
    assert_success!(p, "", &vec![], 0);
    assert_success!(p, "abc", &vec![], 0);
}

#[gtest]
fn sequence_parser_one_part() {
    let p = chars("a");
    assert_success!(p, "ab", &vec!['a'], 1);
    assert_failure!(p, "b", "expected 'a', but found 'b'", 0);
}

/// The use it exists for: parts chosen at runtime, here from a format string, with different
/// parsers producing one type.
#[gtest]
fn sequence_parser_built_from_data() {
    let field = |kind: char| -> Rc<dyn Parser<String>> {
        match kind {
            'd' => Rc::new(digit().plus_string()),
            'w' => Rc::new(letter().plus_string()),
            other => Rc::new(char(other).map(String::from)),
        }
    };
    let p = SequenceParser::new("w-d".chars().map(field).collect()).end();
    assert_success!(
        p,
        "abc-123",
        &vec!["abc".to_string(), "-".to_string(), "123".to_string()],
        7
    );
    assert_failure!(p, "abc-x", "expected digit, but found 'x'", 4);
}
