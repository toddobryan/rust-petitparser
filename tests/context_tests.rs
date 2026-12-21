use std::rc::Rc;

use googletest::prelude::*;
use rust_petitparser::prelude::*;

struct TestVals {
    buffer: Rc<[char]>,
    context: Context,
}

impl TestVals {
    fn new() -> Self {
        let text = "a\nc";
        Self {
            buffer: text.chars().collect::<Vec<_>>().into(),
            context: Context::new(text, 0),
        }
    }
}

#[gtest]
fn context() {
    let tv = TestVals::new();
    assert_that!(tv.context.buffer(), eq(&tv.buffer));
    assert_that!(tv.context.position(), eq(0));
    assert_that!(
        &tv.context.location(),
        eq(&TextLocation { line: 1, column: 1 })
    );
    assert_that!(tv.context, displays_as(eq("Context[0=1:1]")));
}

#[gtest]
fn new_accepts_the_end_of_the_input() {
    assert_that!(Context::new("", 0).position(), eq(0));
    assert_that!(Context::new("abc", 3).position(), eq(3));
}

#[gtest]
#[should_panic(expected = "position 4 is past the end of the input (length 3)")]
fn new_panics_past_the_end_of_the_input() {
    Context::new("abc", 4);
}

#[gtest]
#[should_panic(expected = "position 2 is past the end of the input (length 1)")]
fn new_measures_the_input_in_chars() {
    // 'é' is one char but two bytes, so checking against `input.len()` would let this through.
    Context::new("é", 2);
}

// group success
#[gtest]
fn success_default() {
    let tv = TestVals::new();
    let success = tv.context.success("result").unwrap();
    assert_that!(success.buffer(), eq(&tv.buffer));
    assert_that!(success.position(), eq(0));
    assert_that!(
        &success.location(),
        eq(&TextLocation { line: 1, column: 1 })
    );
    assert_that!(success.value, eq("result"));
    assert_that!(success, displays_as(eq("Success[0=1:1]: \"result\"")));
}

#[gtest]
fn success_with_position() {
    let tv = TestVals::new();
    let success = tv.context.success_with_position("result", 2).unwrap();
    assert_that!(success.buffer(), eq(&tv.buffer));
    assert_that!(success.position(), eq(2));
    assert_that!(
        &success.location(),
        eq(&TextLocation { line: 2, column: 1 })
    );
    assert_that!(success.value, eq("result"));
    assert_that!(success, displays_as(eq("Success[2=2:1]: \"result\"")));
}

// group failure
#[gtest]
fn failure_default() {
    let tv = TestVals::new();
    let failure = tv.context.failure::<String>("error").unwrap_err();
    assert_that!(failure.buffer(), eq(&tv.buffer));
    assert_that!(failure.position(), eq(0));
    assert_that!(
        &failure.location(),
        eq(&TextLocation { line: 1, column: 1 })
    );
    assert_that!(failure.message, eq("error"));
    assert_that!(failure, displays_as(eq("Failure[0=1:1]: error")));
}

#[gtest]
fn failure_with_position() {
    let tv = TestVals::new();
    let failure = tv
        .context
        .failure_with_position::<String>("error", 2)
        .unwrap_err();
    assert_that!(failure.buffer(), eq(&tv.buffer));
    assert_that!(failure.position(), eq(2));
    assert_that!(
        &failure.location(),
        eq(&TextLocation { line: 2, column: 1 })
    );
    assert_that!(failure.message, eq("error"));
    assert_that!(failure, displays_as(eq("Failure[2=2:1]: error")));
}

/// `Failure` is an `Error`, so `?` can return a failed parse as a `Box<dyn Error>`, as dart's
/// `ParserException` is a `FormatException`.
#[gtest]
fn failure_is_an_error() {
    fn parse_a(input: &str) -> std::result::Result<char, Box<dyn std::error::Error>> {
        Ok(char('a').parse(input)?.value)
    }

    assert_that!(parse_a("a").unwrap(), eq('a'));

    let error = parse_a("b").unwrap_err();
    let failure = error.downcast_ref::<Failure>().expect("a Failure");
    assert_that!(failure.position(), eq(0));
    assert_that!(error.to_string(), eq(&failure.to_string()));
    assert_that!(error.source().is_none(), eq(true));
}

// group location

/// Checks the location of every position in `text`, including the end. `expected` lists them in
/// order as `line:column`.
fn check_locations(text: &str, expected: &str) {
    let locations: Vec<String> = (0..=text.chars().count())
        .map(|position| {
            let TextLocation { line, column } = Context::new(text, position).location();
            format!("{line}:{column}")
        })
        .collect();
    expect_that!(locations.join(" "), eq(expected), "in {text:?}");
}

// The expected values for the texts dart tests are from upstream 95bdf84 and 0c8dfc5
// ('lineAndColumnOf' and 'locationAt'). Dart also allows positions before the start and past the
// end, which `Context::new` rejects, and can resume a scan partway, which we don't support.

#[gtest]
fn location_without_newlines() {
    check_locations("", "1:1");
    check_locations("abc", "1:1 1:2 1:3 1:4");
}

#[gtest]
fn location_after_each_kind_of_newline() {
    check_locations("a\nb", "1:1 1:2 2:1 2:2");
    check_locations("a\rb", "1:1 1:2 2:1 2:2");
    // Between the \r and the \n is still the first line.
    check_locations("a\r\nb", "1:1 1:2 1:3 2:1 2:2");
    check_locations(
        "1\r12\r\n123\n1234",
        "1:1 1:2 2:1 2:2 2:3 2:4 3:1 3:2 3:3 3:4 4:1 4:2 4:3 4:4 4:5",
    );
}

#[gtest]
fn location_after_a_newline_at_the_end() {
    check_locations("a\n", "1:1 1:2 2:1");
    check_locations("a\r", "1:1 1:2 2:1");
    check_locations("a\r\n", "1:1 1:2 1:3 2:1");
}

#[gtest]
fn location_with_newlines_in_a_row() {
    check_locations("a\n\nb", "1:1 1:2 2:1 3:1 3:2");
    check_locations("\r\n\r\n", "1:1 1:2 2:1 2:2 3:1");
    // A lone \r, then \r\n.
    check_locations("a\r\r\nb", "1:1 1:2 2:1 2:2 3:1 3:2");
    // Only \r\n is a pair; \n\r is two newlines.
    check_locations("\n\r", "1:1 2:1 3:1");
}

#[gtest]
fn location_counts_chars() {
    // 'é' is 2 bytes and '日' is 3, but each is one column.
    check_locations("é\n日x", "1:1 1:2 2:1 2:2 2:3");
}

#[gtest]
fn location_display() {
    let location = TextLocation {
        line: 2,
        column: 13,
    };
    assert_that!(location, displays_as(eq("2:13")));
}

// Ported from upstream 0b798c8 ('lineAndColumnOf boundaries'). Dart's cases with a negative
// position or one past the end are left out: `Context::new` panics on those (tested above).
#[gtest]
fn location_at_line_ending_boundaries() {
    let location = |input: &str, position| Context::new(input, position).location().to_string();
    // Between the `\r` and `\n` of a `\r\n` is still on the line it ends.
    assert_that!(location("a\r\nb", 2), eq("1:3"));
    assert_that!(location("a\r\nb", 3), eq("2:1"));
    // At the end of the input, just after a line ending.
    assert_that!(location("a\r", 2), eq("2:1"));
    assert_that!(location("a\n", 2), eq("2:1"));
}
