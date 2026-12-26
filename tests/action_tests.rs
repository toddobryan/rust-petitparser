use googletest::prelude::*;
use rust_petitparser::prelude::*;
use rust_petitparser::{assert_failure, assert_success};
use std::cell::RefCell;
use std::fmt::Debug;
use std::rc::Rc;

#[gtest]
fn map_test() {
    let p = char('a').map(String::from);
    assert_success!(p, "abc", "a", 1);
    assert_failure!(p, "bc", "expected `a`, but found `b`", 0);
}

#[gtest]
fn map_digit_to_value() {
    let p = digit().map(|c| c as u32 - '0' as u32);
    assert_success!(p, "1", 1u32, 1);
    assert_success!(p, "4", 4u32, 1);
    assert_success!(p, "9", 9u32, 1);
    assert_failure!(p, "", "expected digit, but reached end of input", 0);
    assert_failure!(p, "a", "expected digit, but found `a`", 0);
}

#[gtest]
fn map_fast_parse_on_skips_the_mapping_function() {
    let calls = Rc::new(RefCell::new(0));
    let calls_in_closure = calls.clone();
    let p = digit().map(move |c| {
        *calls_in_closure.borrow_mut() += 1;
        c
    });

    let pos = p.fast_parse_on(&Context::new("1", 0));
    assert_that!(pos, eq(Some(1)));
    assert_that!(*calls.borrow(), eq(0));

    // parse_on still calls it normally.
    assert_success!(p, "1", '1', 1);
    assert_that!(*calls.borrow(), eq(1));
}

#[gtest]
fn elements_at_parser() {
    let p = seq!(digit(), letter(), => |one, two| vec![one, two]).elements_at(vec![-1, 0]);
    assert_success!(p, "1a", &vec!['a', '1'], 2);
    assert_success!(p, "2b", &vec!['b', '2'], 2);
    assert_failure!(p, "", "expected digit, but reached end of input", 0);
    assert_failure!(p, "1", "expected letter, but reached end of input", 1);
    assert_failure!(p, "12", "expected letter, but found `2`", 1);
}

#[gtest]
fn pick_from_start() {
    let p = seq!(digit(), letter(), => |one, two| vec![one, two]).pick(1);
    assert_success!(p, "1a", 'a', 2);
    assert_success!(p, "2b", 'b', 2);
    assert_failure!(p, "", "expected digit, but reached end of input", 0);
    assert_failure!(p, "1", "expected letter, but reached end of input", 1);
    assert_failure!(p, "12", "expected letter, but found `2`", 1);
}

#[gtest]
fn pick_from_end() {
    let p = seq!(digit(), letter(), => |one, two| vec![one, two]).pick(-1);
    assert_success!(p, "1a", 'a', 2);
    assert_success!(p, "2b", 'b', 2);
    assert_failure!(p, "", "expected digit, but reached end of input", 0);
    assert_failure!(p, "1", "expected letter, but reached end of input", 1);
    assert_failure!(p, "12", "expected letter, but found `2`", 1);
}

#[derive(Debug)]
struct CountedClone {
    clones: Rc<RefCell<usize>>,
}

impl Clone for CountedClone {
    fn clone(&self) -> Self {
        *self.clones.borrow_mut() += 1;
        CountedClone {
            clones: self.clones.clone(),
        }
    }
}

#[gtest]
fn constant_fast_parse_on_skips_cloning_the_replacement_value() {
    let clones = Rc::new(RefCell::new(0));
    let value = CountedClone {
        clones: clones.clone(),
    };
    let p = char('a').constant(value);

    let pos = p.fast_parse_on(&Context::new("a", 0));
    assert_that!(pos, eq(Some(1)));
    assert_that!(*clones.borrow(), eq(0));

    // parse_on still clones the value to produce it.
    let _ = p.parse("a").unwrap();
    assert_that!(*clones.borrow(), eq(1));
}

#[gtest]
fn unit_discards_the_value_and_keeps_the_position() {
    assert_success!(char('a').unit(), "ab", (), 1);
    assert_success!(digit().plus().unit(), "123a", (), 3);
}

#[gtest]
fn unit_fails_as_its_delegate_does() {
    let pair = || seq2(char('a'), digit());
    let expected = pair().parse("ab").unwrap_err();
    assert_failure!(
        pair().unit(),
        "ab",
        expected.message.as_str(),
        expected.position()
    );
}

#[gtest]
fn unit_gives_alternatives_one_type() {
    let p = choice!(char('a').unit(), digit().plus().unit());
    assert_success!(p, "a", ());
    assert_success!(p, "12", ());
}

#[gtest]
fn unit_fast_parse_on_skips_inner_side_effects() {
    let calls = Rc::new(RefCell::new(0));
    let calls_in_closure = calls.clone();
    let p = digit()
        .map(move |_| *calls_in_closure.borrow_mut() += 1)
        .unit();

    let pos = p.fast_parse_on(&Context::new("1", 0));
    assert_that!(pos, eq(Some(1)));
    assert_that!(*calls.borrow(), eq(0));
}

#[gtest]
fn token_fast_parse_on_skips_building_the_token_and_inner_side_effects() {
    // Token wraps a map()'d delegate, proving the skip composes: neither the inner mapping
    // function nor the Token construction runs on the fast path.
    let calls = Rc::new(RefCell::new(0));
    let calls_in_closure = calls.clone();
    let p = digit()
        .map(move |c| {
            *calls_in_closure.borrow_mut() += 1;
            c
        })
        .token();

    let pos = p.fast_parse_on(&Context::new("1", 0));
    assert_that!(pos, eq(Some(1)));
    assert_that!(*calls.borrow(), eq(0));
}

#[gtest]
fn token_test() {
    let p = char('a').plus().token();
    let tok = Token::new(vec!['a', 'a', 'a'], Context::new("aaab", 0), 3);
    assert_success!(p, "aaab", &tok, 3);
}

#[gtest]
fn token_start_and_end_locations() {
    let p = seq!(
        seq!(char('a'), char('b')),
        seq!(char('\n'), char('c').plus().token()),
        => |(_, _), (_, t)| t);
    let success = p.parse("ab\nccd").unwrap();
    let token = success.value;
    assert_that!(
        &token.start_location(),
        eq(&TextLocation { line: 2, column: 1 })
    );
    assert_that!(
        &token.end_location(),
        eq(&TextLocation { line: 2, column: 3 })
    );
}

#[gtest]
fn token_range_is_in_chars_and_leaves_out_the_end() {
    // `λ` is two bytes but one char.
    let p = letter().star().token().skip_left(string("λ "));
    let token = p.parse("λ abc!").unwrap().value;
    assert_that!(token.start(), eq(2));
    assert_that!(token.end(), eq(5));
    assert_that!(token.range(), eq(&(2..5)));

    let empty = p.parse("λ !").unwrap().value;
    assert_that!(empty.range(), eq(&(2..2)));
}

#[gtest]
fn token_accessors_across_mixed_line_endings() {
    // Same fixture as dart's token test: \n, \r, \r\n, and \n line endings in one buffer,
    // exercising every Token accessor (value/buffer/start/end/length/locations/input)
    // in lockstep with `any().token().star()`.
    let buffer = "1\r12\r\n123\n1234";
    let p = any().token().star();
    let tokens = p.parse(buffer).unwrap().value;

    let expected_values: Vec<char> = buffer.chars().collect();
    assert_that!(
        &tokens.iter().map(|t| t.value).collect::<Vec<_>>(),
        eq(&expected_values)
    );

    let expected_starts: Vec<usize> = (0..14).collect();
    assert_that!(
        &tokens.iter().map(|t| t.start()).collect::<Vec<_>>(),
        eq(&expected_starts)
    );

    let expected_ends: Vec<usize> = (1..15).collect();
    assert_that!(
        &tokens.iter().map(|t| t.end()).collect::<Vec<_>>(),
        eq(&expected_ends)
    );

    assert_that!(
        &tokens.iter().map(|t| t.length()).collect::<Vec<_>>(),
        eq(&vec![1usize; 14])
    );

    // Each token is one char long, so it ends where the next one starts.
    let locations: Vec<TextLocation> = [
        (1, 1),
        (1, 2),
        (2, 1),
        (2, 2),
        (2, 3),
        (2, 4),
        (3, 1),
        (3, 2),
        (3, 3),
        (3, 4),
        (4, 1),
        (4, 2),
        (4, 3),
        (4, 4),
        (4, 5),
    ]
    .into_iter()
    .map(|(line, column)| TextLocation { line, column })
    .collect();
    assert_that!(
        &tokens
            .iter()
            .map(|t| t.start_location())
            .collect::<Vec<_>>()[..],
        eq(&locations[..14])
    );
    assert_that!(
        &tokens.iter().map(|t| t.end_location()).collect::<Vec<_>>()[..],
        eq(&locations[1..])
    );

    let expected_inputs: Vec<Vec<char>> = expected_values.iter().map(|c| vec![*c]).collect();
    assert_that!(
        &tokens
            .iter()
            .map(|t| t.input().to_vec())
            .collect::<Vec<_>>(),
        eq(&expected_inputs)
    );

    for token in &tokens {
        assert_that!(
            token.context.buffer().iter().collect::<String>(),
            eq(buffer)
        );
    }
}

#[gtest]
fn token_join_normal() {
    let buffer = "1\r12\r\n123\n1234";
    let tokens = any().token().star().parse(buffer).unwrap().value;

    let joined = Token::join(tokens);
    let expected_values: Vec<char> = buffer.chars().collect();
    assert_that!(joined.value, eq(&expected_values));
    assert_that!(joined.start(), eq(0));
    assert_that!(joined.end(), eq(buffer.chars().count()));
}

#[gtest]
fn token_join_reverse_order() {
    let buffer = "1\r12\r\n123\n1234";
    let tokens = any().token().star().parse(buffer).unwrap().value;

    let joined = Token::join(tokens.into_iter().rev());
    let mut expected_values: Vec<char> = buffer.chars().collect();
    expected_values.reverse();
    assert_that!(joined.value, eq(&expected_values));
    assert_that!(joined.start(), eq(0));
    assert_that!(joined.end(), eq(buffer.chars().count()));
}

#[gtest]
#[should_panic(expected = "Token::join requires at least one token")]
fn token_join_empty() {
    let _ = Token::join(Vec::<Token<char>>::new());
}

#[gtest]
#[should_panic(expected = "Token::join requires all tokens use the same buffer")]
fn token_join_different_buffer() {
    let text_a: &str = "12";
    let text_b: &str = "32";
    let tokens = vec![
        Token::new('1', Context::new(text_a, 0), 2),
        Token::new('3', Context::new(text_b, 0), 2),
    ];
    let _ = Token::join(tokens);
}

// The next four are ported from upstream 200747c ('map' and 'assertions'). Dart also checks for a
// negative start, which a `usize` can't be.

#[gtest]
fn token_map_changes_only_the_value() {
    let token = Token::new("42".to_string(), Context::new(" 42 ", 1), 3);
    let mapped: Token<i32> = token.map(|s| s.parse().unwrap());
    assert_that!(mapped, eq(&Token::new(42, Context::new(" 42 ", 1), 3)));
}

#[gtest]
fn token_new_accepts_an_empty_token_at_the_end_of_the_input() {
    let token = Token::new((), Context::new("abc", 3), 3);
    assert_that!(token.length(), eq(0));
}

// `Token::new` uses `debug_assert!`, so these two only panic in debug builds.

#[cfg(debug_assertions)]
#[gtest]
#[should_panic(expected = "token start 2 is after its end 1")]
fn token_new_panics_when_start_is_after_end() {
    Token::new('a', Context::new("abc", 2), 1);
}

#[cfg(debug_assertions)]
#[gtest]
#[should_panic(expected = "position 4 is past the end of the input (length 3)")]
fn token_new_panics_when_end_is_past_the_input() {
    Token::new('a', Context::new("abc", 0), 4);
}

#[gtest]
fn trim_test() {
    let p = string("hello").trim();
    assert_success!(p, "  hello  ", "hello");
}

// Ported from dart's parser_action_test.dart 'trim' group. trim_with repeats
// each trimming parser until it fails, zero or more times (issue #1), so the
// trimmers are passed bare, without .star().
#[gtest]
fn trim_default() {
    let p = char('a').trim();
    assert_success!(p, "a", 'a');
    assert_success!(p, " a", 'a');
    assert_success!(p, "a ", 'a');
    assert_success!(p, " a ", 'a');
    assert_success!(p, "  a", 'a');
    assert_success!(p, "a  ", 'a');
    assert_success!(p, "  a  ", 'a');
    assert_failure!(p, "", "expected `a`, but reached end of input", 0);
    assert_failure!(p, "b", "expected `a`, but found `b`", 0);
    assert_failure!(p, " b", "expected `a`, but found `b`", 1);
    assert_failure!(p, "  b", "expected `a`, but found `b`", 2);
}

#[gtest]
fn trim_with_custom_both_sides() {
    let p = char('a').trim_with(char('*'), char('*'));
    assert_success!(p, "a", 'a');
    assert_success!(p, "*a", 'a');
    assert_success!(p, "a*", 'a');
    assert_success!(p, "*a*", 'a');
    assert_success!(p, "**a", 'a');
    assert_success!(p, "a**", 'a');
    assert_success!(p, "**a**", 'a');
    assert_failure!(p, "", "expected `a`, but reached end of input", 0);
    assert_failure!(p, "b", "expected `a`, but found `b`", 0);
    assert_failure!(p, "*b", "expected `a`, but found `b`", 1);
    assert_failure!(p, "**b", "expected `a`, but found `b`", 2);
}

#[gtest]
fn trim_with_distinct_left_and_right() {
    let p = char('a').trim_with(char('*'), char('#'));
    assert_success!(p, "a", 'a');
    assert_success!(p, "*a", 'a');
    assert_success!(p, "a#", 'a');
    assert_success!(p, "*a#", 'a');
    assert_success!(p, "**a", 'a');
    assert_success!(p, "a##", 'a');
    assert_success!(p, "**a##", 'a');
    assert_failure!(p, "", "expected `a`, but reached end of input", 0);
    assert_failure!(p, "b", "expected `a`, but found `b`", 0);
    assert_failure!(p, "*b", "expected `a`, but found `b`", 1);
    assert_failure!(p, "**b", "expected `a`, but found `b`", 2);
    assert_failure!(p, "#a", "expected `a`, but found `#`", 0);
    // The right trimmer is '#', so a trailing '*' is left unconsumed.
    assert_success!(p, "a*", 'a', 1);
}

// The table from issue #1.
#[gtest]
fn trim_with_issue_1_table() {
    let p = digit().trim_with(char('*'), char('*')).end();
    assert_success!(p, "1", '1');
    assert_success!(p, "*1*", '1');
    assert_success!(p, "**1**", '1');
}

// Like dart's TrimmingParser, a trimmer that succeeds without consuming input
// would loop forever, so it must panic instead.
#[gtest]
#[should_panic(expected = "must always consume")]
fn trim_with_non_consuming_trimmer_panics_in_parse_on() {
    let p = char('a').trim_with(epsilon(), epsilon());
    let _ = p.parse("a");
}

#[gtest]
#[should_panic(expected = "must always consume")]
fn trim_with_non_consuming_trimmer_panics_in_fast_parse_on() {
    let p = char('a').trim_with(epsilon(), epsilon());
    let _ = p.fast_parse_on(&Context::new("a", 0));
}

#[gtest]
fn input_test() {
    let p = letter().plus().input();
    assert_success!(p, "abc", "abc");
    assert_failure!(p, "123", "expected letter, but found `1`", 0);
}

#[gtest]
fn input_with_message_test() {
    let p = letter()
        .plus()
        .input_with_message("expected a string of letters".to_string());
    assert_success!(p, "abc", "abc", 3);
    assert_failure!(p, "123", "expected a string of letters", 0);
}

#[gtest]
fn input_nested() {
    // .input() composes: an inner flattened span can feed a separated-repeat whose
    // own match is flattened again.
    let p = digit()
        .star()
        .input()
        .plus_sep(char(','), Trailing::Disallowed)
        .input();
    assert_success!(p, "1", "1", 1);
    assert_success!(p, "1,12", "1,12", 4);
    assert_success!(p, "1,12,123", "1,12,123", 8);
}

#[gtest]
fn only_if() {
    let p = digit()
        .plus()
        .input()
        .map(|s| s.parse::<u32>().unwrap())
        .only_if(|n| *n < 100);
    assert_success!(p, "99", 99u32, 2);
    assert_failure!(p, "123", "unexpected `123`", 0);
}

/// Ours: the default message shows the value's `Debug` in backticks, so a string keeps its quotes
/// and isn't quoted twice, as it was inside Dart's double quotes.
#[gtest]
fn only_if_default_message_shows_debug_in_backticks() {
    let p = letter().plus().input().only_if(|s| s != "begin");
    assert_success!(p, "end", &"end".to_string(), 3);
    assert_failure!(p, "begin", "unexpected `\"begin\"`", 0);
    let p = any().only_if(|c| *c != '\n');
    assert_failure!(p, "\n", "unexpected `'\\n'`", 0);
}

#[gtest]
fn only_if_with_message() {
    let p = digit()
        .plus()
        .input()
        .map(|s| s.parse::<u32>().unwrap())
        .only_if_with_message(|n| *n < 100, "expected int less than 100".to_string());
    assert_success!(p, "99", 99u32, 2);
    assert_failure!(p, "123", "expected int less than 100", 0);
}

#[gtest]
fn only_if_with_factory() {
    fn factory<T: Debug>(context: &Context, value: Success<T>) -> ParseResult<T> {
        Err(Failure {
            context: context.clone(),
            message: format!("{:?} is not divisible by 7", value.value),
        })
    }
    let p = digit()
        .plus()
        .input()
        .map(|s| s.parse::<u32>().unwrap())
        .only_if_with_factory(|n| *n % 7 == 0, factory);
    assert_success!(p, "7", 7u32, 1);
    assert_success!(p, "14", 14u32, 2);
    assert_failure!(p, "", "expected digit, but reached end of input", 0);
    assert_failure!(p, "865", "865 is not divisible by 7", 0);
}

#[gtest]
fn only_if_takes_capturing_closures() {
    // The predicate and the factory can both capture, which a `fn` pointer couldn't.
    let limit = 100;
    let noun = String::from("number");
    let p = digit()
        .plus()
        .input()
        .map(|s| s.parse::<u32>().unwrap())
        .only_if_with_factory(
            move |n| *n < limit,
            move |context: &Context, value: Success<u32>| {
                context.failure(format!("{} {} is too big", noun, value.value))
            },
        );
    assert_success!(p, "99", 99u32, 2);
    assert_failure!(p, "123", "number 123 is too big", 0);
}

#[gtest]
fn flat_map() {
    let p = digit().flat_map::<_, Vec<char>>(|n| letter().times(n.to_digit(10).unwrap() as usize));
    assert_success!(p, "3abc", &vec!['a', 'b', 'c'], 4);
    assert_success!(p, "0", &vec![], 1);
    assert_failure!(p, "3ab*", "expected letter, but found `*`", 3);
    assert_failure!(p, "abc", "expected digit, but found `a`", 0);
}

#[gtest]
fn flat_map_takes_capturing_closures() {
    // A `fn` pointer couldn't capture `width`.
    let width = 2;
    let p = digit().flat_map::<_, Vec<char>>(move |n| {
        letter().times(n.to_digit(10).unwrap() as usize * width)
    });
    assert_success!(p, "2abcd", &vec!['a', 'b', 'c', 'd'], 5);
    assert_failure!(p, "2abc", "expected letter, but reached end of input", 4);
}

#[gtest]
fn flat_map_fast_parse_on_skips_the_second_value() {
    // The closure still runs, since it needs the first value, but the parser it returns only
    // finds a position.
    let choices = Rc::new(RefCell::new(0));
    let maps = Rc::new(RefCell::new(0));
    let (choices_in_closure, maps_in_closure) = (choices.clone(), maps.clone());
    let p = digit().flat_map::<_, char>(move |_| {
        *choices_in_closure.borrow_mut() += 1;
        let maps = maps_in_closure.clone();
        letter().map(move |c| {
            *maps.borrow_mut() += 1;
            c
        })
    });

    assert_that!(p.fast_parse_on(&Context::new("1a", 0)), eq(Some(2)));
    assert_that!(p.fast_parse_on(&Context::new("1*", 0)), eq(None));
    assert_that!(p.fast_parse_on(&Context::new("*", 0)), eq(None));
    assert_that!((*choices.borrow(), *maps.borrow()), eq((2, 0)));

    assert_success!(p, "1a", 'a', 2);
    assert_that!(*maps.borrow(), eq(1));
}

#[gtest]
fn flat_map_continues_correctly() {
    let p = seq!(
        digit().flat_map::<_, Vec<char>>(|n| letter().times(n.to_digit(10).unwrap() as usize)),
        char('*'),
    );
    assert_success!(p, "3abc*", &(vec!['a', 'b', 'c'], '*'), 5);
}

#[gtest]
fn flat_map_degenerate_cases() {
    let p = success(42).flat_map::<_, char>(|n| char((b'0' + *n as u8) as char));
    assert_success!(p, "Z", 'Z', 1);

    let p = failure_with_message::<()>("oops".to_string()).flat_map(|_| char('x'));
    assert_failure!(p, "x", "oops", 0);
}
