//! Dart's `test/regexp_test.dart`.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;

use googletest::prelude::*;
use rust_petitparser::prelude::*;

use super::nfa::Nfa;
use super::node::{Node, RegexpError};
use super::parser::RegexpGrammar;
use super::pattern::{RegexpMatch, RegexpPattern};

fn hash(node: &Node) -> u64 {
    let mut hasher = DefaultHasher::new();
    node.hash(&mut hasher);
    hasher.finish()
}

/// Dart's `isEqualToNode`: equal, with equal hashes and equal `toString`s.
fn expected_equal(actual: Node, expected: Node) {
    expect_that!(actual, eq(&expected));
    expect_that!(hash(&actual), eq(hash(&expected)));
    expect_that!(actual.to_string(), eq(&expected.to_string()));
}

fn parse(regexp: &str) -> Node {
    Node::from_string(regexp).unwrap_or_else(|e| panic!("expected {regexp:?} to parse, got {e}"))
}

fn nfa(regexp: &str) -> Nfa {
    Nfa::from_string(regexp).unwrap_or_else(|e| panic!("expected {regexp:?} to compile, got {e}"))
}

fn lit(c: char) -> Node {
    Node::Literal(c)
}

fn range(start: char, end: char) -> Node {
    Node::range(start, end).unwrap()
}

fn quant(child: Node, min: usize, max: Option<usize>) -> Node {
    Node::quantification(child, min, max).unwrap()
}

#[gtest]
fn parser_empty() {
    expected_equal(parse(""), Node::Empty);
    expected_equal(parse("()"), Node::Empty);
    expected_equal(parse("(())"), Node::Empty);
}

#[gtest]
fn parser_dot() {
    expected_equal(parse("."), Node::Dot);
    expected_equal(parse("(.)"), Node::Dot);
    expected_equal(parse("((.))"), Node::Dot);
}

#[gtest]
fn parser_literal() {
    expected_equal(parse("a"), lit('a'));
    expected_equal(parse("(b)"), lit('b'));
    expected_equal(parse("((c))"), lit('c'));
    expected_equal(parse("(((d)))"), lit('d'));
}

#[gtest]
fn parser_escape_literals() {
    expected_equal(parse(r"\t"), lit('\t'));
    expected_equal(parse(r"\n"), lit('\n'));
    expected_equal(parse(r"\r"), lit('\r'));
    expected_equal(parse(r"\f"), lit('\u{c}'));
    expected_equal(parse(r"\e"), lit('\u{1b}'));
}

#[gtest]
fn parser_escape_classes() {
    expect_true!(matches!(parse(r"\s"), Node::Alternation(..)));
    expect_true!(matches!(parse(r"\S"), Node::Complement(..)));
    expect_true!(matches!(parse(r"\d"), Node::Range(..)));
    expect_true!(matches!(parse(r"\D"), Node::Complement(..)));
    expect_true!(matches!(parse(r"\w"), Node::Alternation(..)));
    expect_true!(matches!(parse(r"\W"), Node::Complement(..)));
}

#[gtest]
fn parser_escape_other() {
    for c in ".\\[]()!?+*|&^0$az".chars() {
        expected_equal(parse(&format!("\\{c}")), lit(c));
    }
}

#[gtest]
fn parser_start_anchors() {
    expected_equal(parse("^"), Node::StartAnchor);
    expected_equal(parse("(^)"), Node::StartAnchor);
}

#[gtest]
fn parser_end_anchors() {
    expected_equal(parse("$"), Node::EndAnchor);
    expected_equal(parse("($)"), Node::EndAnchor);
}

#[gtest]
fn parser_character_classes() {
    let (a, b, c) = (lit('a'), lit('b'), lit('c'));
    let ab = Node::alternation(a.clone(), b.clone());
    let abc = Node::alternation(ab.clone(), c.clone());
    expected_equal(parse("[a]"), a.clone());
    expected_equal(parse("[ab]"), ab.clone());
    expected_equal(parse("[abc]"), abc.clone());
    expected_equal(parse("[a-c]"), range('a', 'c'));
    expected_equal(parse(r"[\t-z]"), range('\t', 'z'));
    expected_equal(parse("[^a]"), Node::complement(a));
    expected_equal(parse("[^ab]"), Node::complement(ab));
    expected_equal(parse("[^abc]"), Node::complement(abc));
    expected_equal(parse("[^a-c]"), Node::complement(range('a', 'c')));
    expected_equal(parse(r"[\s]"), parse(r"\s"));
    expected_equal(parse(r"[\d]"), parse(r"\d"));
    expected_equal(parse(r"[\w]"), parse(r"\w"));
    expected_equal(
        parse(r"[^/\s]"),
        Node::complement(Node::alternation(lit('/'), parse(r"\s"))),
    );
}

#[gtest]
fn parser_url_pattern_stops_at_whitespace() {
    let nfa = nfa(r"https?://[^/\s]+");
    let matches: Vec<_> = nfa
        .all_matches("Visit https://dart.dev and http://example.org", 0)
        .map(|m| m.group(0).unwrap())
        .collect();
    expect_that!(
        matches,
        elements_are![eq("https://dart.dev"), eq("http://example.org")]
    );
}

#[gtest]
fn parser_invalid_range() {
    expect_that!(
        Node::range('z', 'a'),
        err(matches_pattern!(RegexpError::InvalidRange { .. }))
    );
    expect_that!(
        Node::from_string("[z-a]"),
        err(matches_pattern!(RegexpError::InvalidRange { .. }))
    );
}

#[gtest]
fn parser_concatenation() {
    expected_equal(parse("ab"), Node::concatenation(lit('a'), lit('b')));
    expected_equal(
        parse("abc"),
        Node::concatenation(Node::concatenation(lit('a'), lit('b')), lit('c')),
    );
}

#[gtest]
fn parser_alternation() {
    expected_equal(parse("a|b"), Node::alternation(lit('a'), lit('b')));
    expected_equal(
        parse("a|b|c"),
        Node::alternation(Node::alternation(lit('a'), lit('b')), lit('c')),
    );
}

#[gtest]
fn parser_intersection() {
    expected_equal(parse("a&b"), Node::intersection(lit('a'), lit('b')));
    expected_equal(
        parse("a&b&c"),
        Node::intersection(Node::intersection(lit('a'), lit('b')), lit('c')),
    );
}

#[gtest]
fn parser_complement() {
    expected_equal(parse("!a"), Node::complement(lit('a')));
}

#[gtest]
fn parser_quantifiers() {
    expected_equal(parse("a?"), quant(lit('a'), 0, Some(1)));
    expected_equal(parse("a*"), quant(lit('a'), 0, None));
    expected_equal(parse("a+"), quant(lit('a'), 1, None));
}

#[gtest]
fn parser_repeat() {
    for (regexp, min, max) in [
        ("a{0}", 0, Some(0)),
        ("a{1}", 1, Some(1)),
        ("a{23}", 23, Some(23)),
        ("a{4,}", 4, None),
        ("a{56,}", 56, None),
        ("a{,7}", 0, Some(7)),
        ("a{,89}", 0, Some(89)),
        ("a{1,2}", 1, Some(2)),
        ("a{34,567}", 34, Some(567)),
    ] {
        expected_equal(parse(regexp), quant(lit('a'), min, max));
    }
}

/// Dart also rejects a negative minimum, which a `usize` can't be.
#[gtest]
fn parser_repeat_invalid() {
    let invalid = matches_pattern!(RegexpError::InvalidQuantification { .. });
    expect_that!(Node::from_string("a{3,2}"), err(invalid));
    let invalid = matches_pattern!(RegexpError::InvalidQuantification { .. });
    expect_that!(Node::quantification(lit('a'), 5, Some(2)), err(invalid));
}

#[gtest]
fn parser_concat_and_or() {
    let (a, b, c, d) = (lit('a'), lit('b'), lit('c'), lit('d'));
    expected_equal(
        parse("ab|cd"),
        Node::alternation(
            Node::concatenation(a.clone(), b.clone()),
            Node::concatenation(c.clone(), d.clone()),
        ),
    );
    expected_equal(
        parse("a(b|c)d"),
        Node::concatenation(Node::concatenation(a, Node::alternation(b, c)), d),
    );
}

#[gtest]
fn parser_concat_and_repeat() {
    let ab = Node::concatenation(lit('a'), lit('b'));
    expected_equal(
        parse("ab+"),
        Node::concatenation(lit('a'), quant(lit('b'), 1, None)),
    );
    expected_equal(parse("(ab)+"), quant(ab, 1, None));
}

/// Not in dart: how `toString` shows each kind of node.
#[gtest]
fn parser_display_matches_dart() {
    expect_that!(
        parse("[^a-c]x*|^.{2,}$").to_string(),
        eq(
            "AlternationNode(ConcatenationNode(ComplementNode(RangeNode(a-c)), \
            QuantifierNode(LiteralNode(x), 0, null)), ConcatenationNode(ConcatenationNode(\
            StartAnchorNode(), QuantifierNode(DotNode(), 2, null)), EndAnchorNode()))"
        )
    );
}

/// `(pattern, [(input, whether the whole input matches)])`, dart's `tests` table.
#[rustfmt::skip]
const NFA_TESTS: &[(&str, &[(&str, bool)])] = &[
    (r"^$", &[("", true), ("a", false)]),
    (r"", &[("", true), ("a", false), ("ab", false)]),
    (r".", &[("", false), ("a", true), ("b", true), ("aaa", false)]),
    (r"\d+", &[("123", true), ("0", true), ("", false), ("abc", false)]),
    (r"\s+", &[(" ", true), ("\t\n ", true), ("", false), ("a", false)]),
    (r"\w+", &[("abc_123", true), ("ABC", true), ("", false), ("!", false)]),
    (r"[a-z]+", &[("abc", true), ("xyz", true), ("A", false), ("1", false)]),
    (r"[^0-9]+", &[("abc", true), (" ", true), ("1", false), ("a1", false)]),
    (r"\t", &[("\t", true)]),
    (r"\n", &[("\n", true)]),
    (r"\r", &[("\r", true)]),
    (r"\f", &[("\u{c}", true)]),
    (r"\e", &[("\x1b", true)]),
    (r"a", &[("", false), ("aaa", false)]),
    (r"ab", &[("ab", true), ("", false), ("a", false), ("ax", false), ("xa", false), ("xb", false), ("abx", false), ("ba", false)]),
    (r"a|b", &[("a", true), ("b", true), ("d", false)]),
    (r"a?", &[("", true), ("a", true), ("aa", false), ("aaa", false), ("aba", false), ("b", false)]),
    (r"a*", &[("", true), ("aaaa", true), ("aa", true), ("aba", false)]),
    (r"a+", &[("", false), ("a", true), ("aa", true), ("aaa", true), ("aba", false), ("b", false)]),
    (r"a{3}", &[("", false), ("a", false), ("aa", false), ("aaa", true), ("aaaa", false)]),
    (r"a{2,}", &[("", false), ("a", false), ("aa", true), ("aaa", true), ("aaaa", true)]),
    (r"a{1,3}", &[("", false), ("a", true), ("aa", true), ("aaa", true), ("aaaa", false)]),
    (r"a{,2}", &[("", true), ("a", true), ("aa", true), ("aaa", false)]),
    (r"^a", &[("a", true), ("ab", false), ("ba", false)]),
    (r"a$", &[("a", true), ("ba", false), ("ab", false)]),
    (r"^a$", &[("a", true), ("ab", false), ("ba", false), ("bab", false), ("aa", false)]),
    (r"(b(ab*a)*b|a)*", &[("a", true), ("aa", true), ("bb", true), ("aaa", true), ("abb", true), ("bbaa", true), ("bbbb", true), ("abbaa", true), ("bbabb", true), ("baabaa", true), ("baabbb", true), ("abbbaab", true), ("baababb", true), ("bababaa", true), ("bababbb", true), ("bbabbaa", true), ("aaaabbaa", true), ("abaabaaa", true), ("abbbbabb", true), ("b", false), ("ab", false), ("ba", false), ("aab", false), ("aba", false), ("bbab", false), ("baaaa", false), ("babba", false), ("aaabbb", false), ("aababa", false), ("aabbba", false), ("abbaba", false), ("baabab", false), ("babaab", false), ("bababb", false), ("babbaa", false), ("babbba", false), ("aaaabaa", false), ("aabaaab", false), ("aabbbaa", false)]),
    (r"(ab*)*", &[("a", true), ("aa", true), ("ab", true), ("aaa", true), ("aab", true), ("aba", true), ("aaaa", true), ("abaa", true), ("abba", true), ("aaaab", true), ("aabaa", true), ("aabba", true), ("abaab", true), ("abbab", true), ("abbba", true), ("abbbb", true), ("aaaaaa", true), ("aaabaa", true), ("aabbaa", true), ("b", false), ("ba", false), ("bb", false), ("baa", false), ("bab", false), ("baab", false), ("babab", false), ("babbb", false), ("bbbbb", false), ("baabba", false), ("baabbb", false), ("babbba", false), ("bbbaba", false), ("bbbabb", false), ("bbbbbb", false), ("baaabab", false), ("baababa", false), ("bababaa", false), ("babbaab", false), ("babbbbb", false)]),
    (r"(b*ab*ab*a)*b*", &[("b", true), ("bb", true), ("aaa", true), ("bbb", true), ("bbbb", true), ("bbaaa", true), ("abbaba", true), ("abbbaa", true), ("babaab", true), ("bbaaba", true), ("aaabbbb", true), ("aababbb", true), ("aabbbba", true), ("ababbba", true), ("baababb", true), ("babbbaa", true), ("bbbaaab", true), ("bbbabaa", true), ("aabbbbba", true), ("a", false), ("aa", false), ("ab", false), ("ba", false), ("aab", false), ("aba", false), ("baab", false), ("aabbb", false), ("ababb", false), ("bbaab", false), ("bbbba", false), ("aabaab", false), ("aabbaa", false), ("abaaab", false), ("abbabb", false), ("baaaab", false), ("bbaaaa", false), ("aaaabba", false), ("aababab", false), ("aabbbbb", false)]),
    (r"(ab|a)(bc|c)", &[("abc", true), ("acb", false)]),
    (r"(ab)c|abc", &[("abc", true), ("ab", false)]),
    (r"(a*)(b?)(b+)", &[("aaabbbb", true), ("aaaa", false)]),
    (r"((a|a)|a)", &[("a", true), ("aa", false)]),
    (r"(a*)(a|aa)", &[("aaaa", true), ("b", false)]),
    (r"a(b)|c(d)|a(e)f", &[("aef", true), ("adf", false)]),
    (r"(a|b)c|a(b|c)", &[("ac", true), ("acc", false)]),
    (r"(a|b)c|a(b|c)", &[("ab", true), ("acc", false)]),
    (r"(a|b)*c|(a|ab)*c", &[("abc", true), ("bbbcabbbc", false)]),
    (r"a?(ab|ba)ab", &[("abab", true), ("aaabab", false)]),
    (r"(aa|aaa)*|(a|aaaaa)", &[("aa", true)]),
    (r"(a)(b)(c)", &[("abc", true)]),
    (r"((((((((((x))))))))))", &[("x", true)]),
    (r"((((((((((x))))))))))*", &[("xx", true)]),
    (r"a?(ab|ba)*", &[("ababababababababababababababababa", true)]),
    (r"a*a*a*a*a*b", &[("aaaaaaaab", true)]),
    (r"abc", &[("abc", true)]),
    (r"ab*c", &[("abc", true)]),
    (r"ab*bc", &[("abbc", true)]),
    (r"ab*bc", &[("abbbbc", true)]),
    (r"ab+bc", &[("abbc", true)]),
    (r"ab+bc", &[("abbbbc", true)]),
    (r"ab?bc", &[("abbc", true)]),
    (r"ab?bc", &[("abc", true)]),
    (r"ab|cd", &[("ab", true)]),
    (r"(a)b(c)", &[("abc", true)]),
    (r"a*", &[("aaa", true)]),
    (r"(a+|b)*", &[("ab", true)]),
    (r"(a+|b)+", &[("ab", true)]),
    (r"a|b|c|d|e", &[("e", true)]),
    (r"(a|b|c|d|e)f", &[("ef", true)]),
    (r"abcd*efg", &[("abcdefg", true)]),
    (r"(ab|ab*)bc", &[("abc", true)]),
    (r"(ab|a)b*c", &[("abc", true)]),
    (r"((a)(b)c)(d)", &[("abcd", true)]),
    (r"(a|ab)(c|bcd)", &[("abcd", true)]),
    (r"(a|ab)(bcd|c)", &[("abcd", true)]),
    (r"(ab|a)(c|bcd)", &[("abcd", true)]),
    (r"(ab|a)(bcd|c)", &[("abcd", true)]),
    (r"((a|ab)(c|bcd))(d*)", &[("abcd", true)]),
    (r"((a|ab)(bcd|c))(d*)", &[("abcd", true)]),
    (r"((ab|a)(c|bcd))(d*)", &[("abcd", true)]),
    (r"((ab|a)(bcd|c))(d*)", &[("abcd", true)]),
    (r"(a|ab)((c|bcd)(d*))", &[("abcd", true)]),
    (r"(a|ab)((bcd|c)(d*))", &[("abcd", true)]),
    (r"(ab|a)((c|bcd)(d*))", &[("abcd", true)]),
    (r"(ab|a)((bcd|c)(d*))", &[("abcd", true)]),
    (r"(a*)(b|abc)", &[("abc", true)]),
    (r"(a*)(abc|b)", &[("abc", true)]),
    (r"((a*)(b|abc))(c*)", &[("abc", true)]),
    (r"((a*)(abc|b))(c*)", &[("abc", true)]),
    (r"(a*)((b|abc))(c*)", &[("abc", true)]),
    (r"(a*)((abc|b)(c*))", &[("abc", true)]),
    (r"(a*)(b|abc)", &[("abc", true)]),
    (r"(a*)(abc|b)", &[("abc", true)]),
    (r"((a*)(b|abc))(c*)", &[("abc", true)]),
    (r"((a*)(abc|b))(c*)", &[("abc", true)]),
    (r"(a*)((b|abc)(c*))", &[("abc", true)]),
    (r"(a*)((abc|b)(c*))", &[("abc", true)]),
    (r"(a|ab)", &[("ab", true)]),
    (r"(ab|a)", &[("ab", true)]),
    (r"(a|ab)(b*)", &[("ab", true)]),
    (r"(ab|a)(b*)", &[("ab", true)]),
];

#[gtest]
fn nfa_table() {
    for (regexp, expects) in NFA_TESTS {
        let nfa = nfa(regexp);
        for (input, matches) in *expects {
            let chars: Vec<char> = input.chars().collect();
            expect_that!(
                nfa.try_match(&chars, 0, chars.len()) == Some(chars.len()),
                eq(*matches),
                "{regexp:?} on {input:?}"
            );
        }
    }
}

#[gtest]
fn nfa_unsupported() {
    expect_true!(matches!(
        parse("a&b").to_nfa(),
        Err(RegexpError::Unsupported(_))
    ));
}

#[gtest]
fn nfa_zero_quantification_matches_only_the_empty_string() {
    let anchored = nfa("^a{0}$");
    expect_that!(anchored.try_match(&[], 0, 0), some(eq(0)));
    expect_that!(anchored.try_match(&['a'], 0, 1), none());

    let unanchored = nfa("a{0}");
    expect_that!(unanchored.try_match(&[], 0, 0), some(eq(0)));
    expect_that!(unanchored.try_match(&['a'], 0, 1), not(some(eq(1))));
}

/// Not in dart, which counts UTF-16 code units: positions count chars, so `.` matches an emoji,
/// and a complement covers every char.
#[gtest]
fn nfa_matches_chars() {
    let chars: Vec<char> = "😀".chars().collect();
    expect_that!(nfa(".").try_match(&chars, 0, 1), some(eq(1)));
    expect_that!(nfa("[^a]").try_match(&chars, 0, 1), some(eq(1)));
    expect_that!(nfa("!!😀").try_match(&chars, 0, 1), some(eq(1)));
}

fn groups<'a>(matches: impl Iterator<Item = RegexpMatch<'a>>) -> Vec<String> {
    matches.map(|m| m.group(0).unwrap()).collect()
}

#[gtest]
fn pattern_match_as_prefix() {
    let pattern = nfa("a+");
    let found = pattern.match_as_prefix("aaa", 0).unwrap();
    expect_true!(std::ptr::addr_eq(found.pattern, &pattern));
    expect_that!(found.input, eq("aaa"));
    expect_that!(found.start, eq(0));
    expect_that!(found.end, eq(3));
    expect_that!(found.group_count(), eq(0));
    expect_that!(found.group(0), some(eq("aaa")));
    expect_that!(
        found.groups(&[0, 1]),
        elements_are![some(eq("aaa")), none()]
    );
}

#[gtest]
fn pattern_match_as_prefix_with_non_matching_input() {
    expect_true!(nfa("a+").match_as_prefix("baaa", 0).is_none());
}

#[gtest]
fn pattern_match_as_prefix_with_start_index() {
    let pattern = nfa("a+");
    let found = pattern.match_as_prefix("baaa", 1).unwrap();
    expect_true!(std::ptr::addr_eq(found.pattern, &pattern));
    expect_that!(found.input, eq("baaa"));
    expect_that!(found.start, eq(1));
    expect_that!(found.end, eq(4));
    expect_that!(found.group(0), some(eq("aaa")));
}

#[gtest]
fn pattern_all_matches() {
    let pattern = nfa("a+");
    expect_that!(groups(pattern.all_matches("", 0)), is_empty());
    expect_that!(groups(pattern.all_matches("a", 0)), elements_are![eq("a")]);
    expect_that!(
        groups(pattern.all_matches("aa", 0)),
        elements_are![eq("aa")]
    );
    expect_that!(
        groups(pattern.all_matches("aaa", 0)),
        elements_are![eq("aaa")]
    );
    expect_that!(
        groups(pattern.all_matches("baab", 0)),
        elements_are![eq("aa")]
    );
    expect_that!(
        groups(pattern.all_matches("babaab", 0)),
        elements_are![eq("a"), eq("aa")]
    );
}

#[gtest]
fn pattern_all_matches_with_start_index() {
    let pattern = nfa("a+");
    expect_that!(
        groups(pattern.all_matches("babaab", 2)),
        elements_are![eq("aa")]
    );
    expect_that!(
        groups(pattern.all_matches("babaab", 3)),
        elements_are![eq("aa")]
    );
    expect_that!(
        groups(pattern.all_matches("babaab", 4)),
        elements_are![eq("a")]
    );
}

#[gtest]
fn pattern_all_matches_with_zero_length_matches() {
    let star = nfa("a*");
    expect_that!(groups(star.all_matches("", 0)), elements_are![eq("")]);
    expect_that!(
        groups(star.all_matches("b", 0)),
        elements_are![eq(""), eq("")]
    );
    expect_that!(
        groups(star.all_matches("baab", 0)),
        elements_are![eq(""), eq("aa"), eq(""), eq("")]
    );
}

#[gtest]
fn pattern_start_anchor() {
    let pattern = nfa("^a");
    expect_that!(groups(pattern.all_matches("a", 0)), elements_are![eq("a")]);
    expect_that!(groups(pattern.all_matches("ba", 0)), is_empty());
    expect_that!(groups(pattern.all_matches("ab", 0)), elements_are![eq("a")]);
}

#[gtest]
fn pattern_end_anchor() {
    let pattern = nfa("a$");
    expect_that!(groups(pattern.all_matches("a", 0)), elements_are![eq("a")]);
    expect_that!(groups(pattern.all_matches("ba", 0)), elements_are![eq("a")]);
    expect_that!(groups(pattern.all_matches("ab", 0)), is_empty());
    expect_that!(
        groups(pattern.all_matches("babaa", 0)),
        elements_are![eq("a")]
    );
}

#[gtest]
fn pattern_regexp_match_direct() {
    let nfa = nfa("test");
    let found = RegexpMatch::new(&nfa, "test string", 0, 4);
    expect_true!(std::ptr::addr_eq(found.pattern, &nfa));
    expect_that!(found.input, eq("test string"));
    expect_that!(found.start, eq(0));
    expect_that!(found.end, eq(4));
    expect_that!(found.group_count(), eq(0));
    expect_that!(found.group(0), some(eq("test")));
    expect_that!(found.group(1), none());
    expect_that!(
        found.groups(&[0, 1]),
        elements_are![some(eq("test")), none()]
    );
}

#[gtest]
fn pattern_boundaries() {
    expect_true!(nfa("abc").match_as_prefix("abc", 3).is_none());
    let empty = nfa("");
    let found = empty.match_as_prefix("abc", 3).unwrap();
    expect_that!((found.start, found.end), eq((3, 3)));
}

/// Dart throws a `RangeError`; a negative start can't be a `usize`.
#[test]
#[should_panic(expected = "start 5 is past the end of the input (3 chars)")]
fn pattern_start_past_the_end_panics() {
    nfa("abc").match_as_prefix("abc", 5);
}

fn fails(parser: impl Parser<Node>, inputs: &[&str]) {
    let parser = parser.end();
    for input in inputs {
        expect_true!(parser.parse(input).is_err(), "expected {input:?} to fail");
    }
}

#[gtest]
fn failures_unclosed_parenthesis() {
    fails(RegexpGrammar::new(), &["(", "(a", "a(b", "a(b(c)", "((a)"]);
    for regexp in ["(", "(abc"] {
        expect_that!(
            Node::from_string(regexp),
            err(matches_pattern!(RegexpError::Parse(_)))
        );
    }
}

#[gtest]
fn failures_unexpected_closing_parenthesis() {
    fails(RegexpGrammar::new(), &[")", "a)", "a)b", "((a)))"]);
    for regexp in [")", "a)b"] {
        expect_that!(
            Node::from_string(regexp),
            err(matches_pattern!(RegexpError::Parse(_)))
        );
    }
}

#[gtest]
fn failures_character_class() {
    fails(
        RegexpGrammar::new().char_class(),
        &["[", "[a", "[a-z", "[^abc", "[]", "[^]"],
    );
}

#[gtest]
fn failures_escape_trailing_backslash() {
    fails(RegexpGrammar::new().escape(), &["\\"]);
}

#[gtest]
fn failures_range() {
    // The grammar owns its rules, so it has to outlive `range`.
    let grammar = RegexpGrammar::new();
    let range = grammar.range().end();
    for input in ["{", "{1", "{1,", "{1,2", "{,5", "{abc}"] {
        expect_true!(range.parse(input).is_err(), "expected {input:?} to fail");
    }
}

#[gtest]
fn failures_semantic_range_validation() {
    for regexp in ["a{3,2}", "a{10,5}"] {
        expect_that!(
            Node::from_string(regexp),
            err(matches_pattern!(RegexpError::InvalidQuantification { .. }))
        );
    }
    for regexp in ["[z-a]", "[9-0]"] {
        expect_that!(
            Node::from_string(regexp),
            err(matches_pattern!(RegexpError::InvalidRange { .. }))
        );
    }
}

#[gtest]
fn failures_complement_over_epsilon_nfas() {
    let alt = Node::complement(Node::alternation(lit('a'), lit('b')))
        .to_nfa()
        .unwrap();
    expect_that!(
        alt.match_as_prefix("c", 0).and_then(|m| m.group(0)),
        some(eq("c"))
    );
    expect_true!(alt.match_as_prefix("a", 0).is_none());

    let opt = Node::complement(quant(lit('a'), 0, Some(1)))
        .to_nfa()
        .unwrap();
    expect_that!(
        opt.match_as_prefix("b", 0).and_then(|m| m.group(0)),
        some(eq("b"))
    );
    expect_true!(opt.match_as_prefix("a", 0).is_none());

    let concat = Node::complement(Node::concatenation(lit('a'), lit('b')))
        .to_nfa()
        .unwrap();
    expect_that!(
        concat.match_as_prefix("a", 0).and_then(|m| m.group(0)),
        some(eq("a"))
    );
}

/// Dart's `linter` leaves out info rules by default.
#[gtest]
fn linter_reports_nothing() {
    let issues: Vec<String> = linter(Rc::new(RegexpGrammar::new()), ALL_LINTER_RULES)
        .into_iter()
        .filter(|issue| issue.severity != LinterType::Info)
        .map(|issue| format!("{}: {}", issue.title, issue.description))
        .collect();
    expect_that!(issues, is_empty());
}
