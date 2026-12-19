use googletest::prelude::*;
use rust_petitparser::prelude::*;

#[gtest]
fn all_matches_basic() {
    let text: &str = "abacada";
    let matches: Vec<char> = char('a')
        .all_matches(Context::new(text, 0), false)
        .into_iter()
        .collect();
    assert_that!(matches, eq(&vec!['a', 'a', 'a', 'a']));
}

#[gtest]
fn all_matches_none() {
    let text = "bcdef";
    let matches: Vec<char> = char('a')
        .all_matches(Context::new(text, 0), false)
        .into_iter()
        .collect();
    assert_that!(matches, eq(&vec![]));
}

#[gtest]
fn all_matches_start_position() {
    let text = "aaba";
    let matches: Vec<char> = char('a')
        .all_matches(Context::new(text, 2), false)
        .into_iter()
        .collect();
    assert_that!(matches, eq(&vec!['a']));
}

#[gtest]
fn all_matches_non_overlapping() {
    let text = "aaaa";
    let matches: Vec<(char, char)> = seq2(char('a'), char('a'))
        .all_matches(Context::new(text, 0), false)
        .into_iter()
        .collect();
    assert_that!(matches, eq(&vec![('a', 'a'), ('a', 'a')]));
}

#[gtest]
fn all_matches_overlapping() {
    let text = "aaaa";
    let matches: Vec<(char, char)> = seq2(char('a'), char('a'))
        .all_matches(Context::new(text, 0), true)
        .into_iter()
        .collect();
    assert_that!(matches, eq(&vec![('a', 'a'), ('a', 'a'), ('a', 'a')]));
}

// Issue #2: all_matches must also try the position just past the last
// character, so an empty match at the end of the input is found.
#[gtest]
fn all_matches_tries_end_of_input() {
    let matches: Vec<()> = eof()
        .all_matches(Context::new("ab", 0), false)
        .into_iter()
        .collect();
    assert_that!(matches, eq(&vec![()]));
}

#[gtest]
fn all_matches_empty_input() {
    let matches: Vec<()> = eof()
        .all_matches(Context::new("", 0), false)
        .into_iter()
        .collect();
    assert_that!(matches, eq(&vec![()]));
}

#[gtest]
fn all_matches_empty_match_at_end() {
    let matches: Vec<String> = digit()
        .star_string()
        .all_matches(Context::new("1a", 0), false)
        .into_iter()
        .collect();
    assert_that!(
        matches,
        eq(&vec!["1".to_string(), "".to_string(), "".to_string()])
    );
}

#[gtest]
fn all_matches_empty_match_at_end_overlapping() {
    let matches: Vec<String> = digit()
        .star_string()
        .all_matches(Context::new("1a", 0), true)
        .into_iter()
        .collect();
    assert_that!(
        matches,
        eq(&vec!["1".to_string(), "".to_string(), "".to_string()])
    );
}

#[gtest]
fn accept() {
    let p = &char('a');
    assert_that!(p.accept("a"), is_true());
    assert_that!(p.accept("b"), is_false());
}

#[gtest]
fn accept_with_start() {
    let p = char('b');
    assert_that!(p.accept_at("abc", 0), is_false());
    assert_that!(p.accept_at("abc", 1), is_true());
    assert_that!(p.accept_at("abc", 2), is_false());
    assert_that!(p.accept_at("abc", 3), is_false());
}

#[gtest]
#[should_panic(expected = "position 4 is past the end of the input (length 3)")]
fn accept_at_panics_past_the_end_of_the_input() {
    char('a').accept_at("abc", 4);
}
