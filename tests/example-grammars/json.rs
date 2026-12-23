//! The JSON example from dart-petitparser-examples `v7.3.0`: `lib/src/json/` and
//! `test/json_test.dart`, with Dart's rule names and its tests.
//!
//! Dart's `Json` is `Object?`; here it's an enum. Objects keep their keys in order, in an
//! `IndexMap`, as Dart's `Map` does, and a repeated key keeps its first place and its last value,
//! as `Map.fromEntries` does. Numbers are all `f64` where Dart's `num.parse` gives an `int` when
//! there's no fraction or exponent; Dart's tests can't tell, since `1 == 1.0` there.

use googletest::prelude::*;
use indexmap::IndexMap;
use rust_petitparser::prelude::*;

#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Array(Vec<Json>),
    Object(IndexMap<String, Json>),
}

/// The characters that can follow a backslash, and what they stand for: Dart's `jsonEscapeChars`.
const JSON_ESCAPE_CHARS: [(char, char); 8] = [
    ('\\', '\\'),
    ('/', '/'),
    ('"', '"'),
    ('b', '\x08'),
    ('f', '\x0C'),
    ('n', '\n'),
    ('r', '\r'),
    ('t', '\t'),
];

/// Each piece of a string, as UTF-16 code units. Dart's strings are UTF-16, so the two halves of
/// `"\uD83D\uDE00"` join into one emoji there; a Rust `char` can't hold either half, so the
/// pieces are decoded together once the string is complete. A half without its partner becomes
/// U+FFFD, where Dart keeps it as is.
fn utf16(c: char) -> Vec<u16> {
    c.encode_utf16(&mut [0; 2]).to_vec()
}

#[grammar]
mod json_definition {
    pub fn start() -> impl Parser<Json> {
        value().end()
    }

    // Ends with a failure, so a value that's missing is reported at the choice: Dart's choices
    // report the last failure, which ours do only when asked.
    pub fn value() -> impl Parser<Json> {
        choice!(
            object().map(Json::Object),
            array().map(Json::Array),
            string_token().map(Json::Str),
            number_token().map(Json::Num),
            true_token().map(Json::Bool),
            false_token().map(Json::Bool),
            null_token().constant(Json::Null),
            // Ours produces only `()`, where Dart's `failure<R>()` takes the value type.
            failure_with_message("value expected".to_string()).map(|_| Json::Null),
        )
        .with_joiner(SELECT_LAST)
    }

    pub fn object() -> impl Parser<IndexMap<String, Json>> {
        object_elements().skip(char('{').trim(), char('}').trim())
    }

    fn object_elements() -> impl Parser<IndexMap<String, Json>> {
        object_element()
            .star_sep(char(',').trim(), Trailing::Disallowed)
            .map(|elements| elements.into_iter().collect())
    }

    fn object_element() -> impl Parser<(String, Json)> {
        seq!(string_token(), char(':').trim(), value() => |key, _, value| (key, value))
    }

    pub fn array() -> impl Parser<Vec<Json>> {
        array_elements().skip(char('[').trim(), char(']').trim())
    }

    fn array_elements() -> impl Parser<Vec<Json>> {
        value().star_sep(char(',').trim(), Trailing::Disallowed)
    }

    fn true_token() -> impl Parser<bool> {
        string("true").trim().constant(true)
    }

    fn false_token() -> impl Parser<bool> {
        string("false").trim().constant(false)
    }

    fn null_token() -> impl Parser<()> {
        string("null").trim().unit()
    }

    pub fn string_token() -> impl Parser<String> {
        character_primitive()
            .star()
            .skip(char('"'), char('"'))
            .trim()
            .map(|pieces| String::from_utf16_lossy(&pieces.concat()))
    }

    fn character_primitive() -> impl Parser<Vec<u16>> {
        choice!(character_normal(), character_escape(), character_unicode())
    }

    fn character_normal() -> impl Parser<Vec<u16>> {
        pattern("^\"\\").map(utf16)
    }

    fn character_escape() -> impl Parser<Vec<u16>> {
        let escapes: String = JSON_ESCAPE_CHARS.iter().map(|(c, _)| c).collect();
        seq2(char('\\'), any_of(&escapes)).map2(|_, c| {
            let (_, escaped) = JSON_ESCAPE_CHARS.iter().find(|(e, _)| *e == c).unwrap();
            utf16(*escaped)
        })
    }

    fn character_unicode() -> impl Parser<Vec<u16>> {
        seq2(
            string("\\u"),
            pattern("0-9A-Fa-f")
                .with_message("4-digit hex number expected")
                .times_string(4),
        )
        .map2(|_, hex| vec![u16::from_str_radix(&hex, 16).unwrap()])
    }

    pub fn number_token() -> impl Parser<f64> {
        number_primitive()
            .input_with_message("number expected".to_string())
            .trim()
            .map(|text| text.parse().unwrap())
    }

    fn number_primitive() -> impl Parser<()> {
        seq!(
            char('-').opt(),
            choice_unit!(char('0'), digit().plus()),
            seq2(char('.'), digit().plus()).opt(),
            seq!(any_of("eE"), any_of("-+").opt(), digit().plus()).opt(),
        )
        .unit()
    }
}

thread_local! {
    static JSON_PARSER: JsonDefinition = JsonDefinition::new();
}

/// Converts `input` to its value: Dart's `parseJson`, which throws where this returns the failure.
pub fn parse_json(input: &str) -> std::result::Result<Json, Failure> {
    JSON_PARSER.with(|parser| parser.parse(input).map(|success| success.value))
}

/// The value of `input`, checking that the fast path also reaches the end.
fn value_of(input: &str) -> Json {
    let parser = JsonDefinition::new();
    let value = parser
        .parse(input)
        .unwrap_or_else(|e| panic!("expected success for {input:?}, got {e}"))
        .value;
    let end = parser.fast_parse_on(&Context::new(input, 0));
    assert_eq!(end, Some(input.chars().count()), "fast path for {input:?}");
    value
}

/// The failure for `input`, checking that the fast path fails too.
fn failure_of(input: &str) -> Failure {
    let parser = JsonDefinition::new();
    let failure = match parser.parse(input) {
        Ok(success) => panic!("expected failure for {input:?}, got {:?}", success.value),
        Err(failure) => failure,
    };
    assert_eq!(
        parser.fast_parse_on(&Context::new(input, 0)),
        None,
        "fast path for {input:?}"
    );
    failure
}

fn fails(inputs: &[&str]) {
    for input in inputs {
        failure_of(input);
    }
}

fn str_value(text: &str) -> Json {
    Json::Str(text.to_string())
}

fn array_value(values: Vec<Json>) -> Json {
    Json::Array(values)
}

fn object_value(entries: Vec<(&str, Json)>) -> Json {
    Json::Object(
        entries
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect(),
    )
}

#[gtest]
fn linter_reports_nothing() {
    // Dart runs its linter with its info rules left out, as `linter` does by default there.
    let rules: Vec<&dyn LinterRule> = ALL_LINTER_RULES
        .iter()
        .copied()
        .filter(|rule| rule.severity() != LinterType::Info)
        .collect();
    let issues: Vec<String> = linter(std::rc::Rc::new(JsonDefinition::new()), &rules)
        .into_iter()
        .map(|issue| format!("{}: {}", issue.title, issue.description))
        .collect();
    expect_that!(issues, is_empty());
}

// arrays

#[gtest]
fn array_empty() {
    expect_that!(value_of("[]"), eq(&array_value(vec![])));
}

#[gtest]
fn array_small() {
    expect_that!(value_of(r#"["a"]"#), eq(&array_value(vec![str_value("a")])));
}

#[gtest]
fn array_large() {
    expect_that!(
        value_of(r#"["a", "b", "c"]"#),
        eq(&array_value(vec![
            str_value("a"),
            str_value("b"),
            str_value("c")
        ]))
    );
}

#[gtest]
fn array_nested() {
    expect_that!(
        value_of(r#"[["a"]]"#),
        eq(&array_value(vec![array_value(vec![str_value("a")])]))
    );
}

#[gtest]
fn array_invalid() {
    fails(&["[", "[1", "[1,", "[1,]", "[1 2]", "[]]"]);
}

// objects

#[gtest]
fn object_empty() {
    expect_that!(value_of("{}"), eq(&object_value(vec![])));
}

#[gtest]
fn object_small() {
    expect_that!(
        value_of(r#"{"a": 1}"#),
        eq(&object_value(vec![("a", Json::Num(1.0))]))
    );
}

#[gtest]
fn object_large() {
    expect_that!(
        value_of(r#"{"a": 1, "b": 2, "c": 3}"#),
        eq(&object_value(vec![
            ("a", Json::Num(1.0)),
            ("b", Json::Num(2.0)),
            ("c", Json::Num(3.0)),
        ]))
    );
}

#[gtest]
fn object_nested() {
    expect_that!(
        value_of(r#"{"obj": {"a": 1}}"#),
        eq(&object_value(vec![(
            "obj",
            object_value(vec![("a", Json::Num(1.0))])
        )]))
    );
}

#[gtest]
fn object_invalid() {
    fails(&[
        "{",
        "{'a'",
        "{'a':",
        "{'a':'b'",
        "{'a':'b',",
        "{'a'}",
        "{'a':}",
        "{'a':'b',}",
        "{}}",
    ]);
}

// Ours: Dart has no test for this.
#[gtest]
fn object_keeps_the_first_place_and_the_last_value_of_a_repeated_key() {
    let Json::Object(entries) = value_of(r#"{"a": 1, "b": 2, "a": 3}"#) else {
        panic!("expected an object");
    };
    let entries: Vec<(&str, &Json)> = entries.iter().map(|(k, v)| (k.as_str(), v)).collect();
    expect_that!(
        entries,
        eq(&vec![("a", &Json::Num(3.0)), ("b", &Json::Num(2.0))])
    );
}

// literals

#[gtest]
fn literal_valid_true() {
    expect_that!(value_of("true"), eq(&Json::Bool(true)));
}

#[gtest]
fn literal_invalid_true() {
    fails(&["tr", "trace", "truest"]);
}

#[gtest]
fn literal_valid_false() {
    expect_that!(value_of("false"), eq(&Json::Bool(false)));
}

#[gtest]
fn literal_invalid_false() {
    fails(&["fa", "falsely", "fabulous"]);
}

#[gtest]
fn literal_valid_null() {
    expect_that!(value_of("null"), eq(&Json::Null));
}

#[gtest]
fn literal_invalid_null() {
    fails(&["nu", "nuclear", "nullified"]);
}

#[gtest]
fn literal_valid_integer() {
    for (input, number) in [
        ("0", 0.0),
        ("1", 1.0),
        ("-1", -1.0),
        ("12", 12.0),
        ("-12", -12.0),
        ("1e2", 100.0),
        ("1e+2", 100.0),
    ] {
        expect_that!(value_of(input), eq(&Json::Num(number)), "{input}");
    }
}

#[gtest]
fn literal_invalid_integer() {
    fails(&["00", "01"]);
}

#[gtest]
fn literal_valid_float() {
    for (input, number) in [
        ("0.0", 0.0),
        ("0.12", 0.12),
        ("-0.12", -0.12),
        ("12.34", 12.34),
        ("-12.34", -12.34),
        ("1.2e-1", 1.2e-1),
        ("1.2E-1", 1.2e-1),
    ] {
        expect_that!(value_of(input), eq(&Json::Num(number)), "{input}");
    }
}

#[gtest]
fn literal_invalid_float() {
    fails(&[".1", "0.1.1"]);
}

#[gtest]
fn literal_plain_string() {
    expect_that!(value_of(r#""""#), eq(&str_value("")));
    expect_that!(value_of(r#""foo""#), eq(&str_value("foo")));
    expect_that!(value_of(r#""foo bar""#), eq(&str_value("foo bar")));
}

#[gtest]
fn literal_escaped_string() {
    for (input, text) in [
        (r#""\"""#, "\""),
        (r#""\\""#, "\\"),
        (r#""\/""#, "/"),
        (r#""\b""#, "\x08"),
        (r#""\f""#, "\x0C"),
        (r#""\n""#, "\n"),
        (r#""\r""#, "\r"),
        (r#""\t""#, "\t"),
    ] {
        expect_that!(value_of(input), eq(&str_value(text)), "{input}");
    }
}

#[gtest]
fn literal_unicode_string() {
    expect_that!(value_of(r#""\u0030""#), eq(&str_value("0")));
    expect_that!(value_of(r#""\u007B""#), eq(&str_value("{")));
    expect_that!(value_of(r#""\u007d""#), eq(&str_value("}")));
}

// Ours: Dart's strings are UTF-16, so it gets these right without trying.
#[gtest]
fn literal_unicode_string_joins_surrogate_pairs() {
    expect_that!(value_of(r#""\uD83D\uDE00""#), eq(&str_value("😀")));
    expect_that!(value_of(r#""a😀b""#), eq(&str_value("a😀b")));
    expect_that!(value_of(r#""\uD83D!""#), eq(&str_value("\u{FFFD}!")));
}

#[gtest]
fn literal_invalid_string() {
    fails(&[
        r#"""#,
        r#""a"#,
        r#""a\""#,
        r#""\a""#,
        r#""\x41""#,
        r#""\u00""#,
        r#""\u000X""#,
    ]);
}

// browser

#[gtest]
fn browser_internet_explorer() {
    let input = concat!(
        r#"{"recordset": null, "type": "change", "#,
        r#""fromElement": null, "toElement": null, "altLeft": false, "#,
        r#""keyCode": 0, "repeat": false, "reason": 0, "behaviorCookie": 0, "#,
        r#""contentOverflow": false, "behaviorPart": 0, "dataTransfer": null, "#,
        r#""ctrlKey": false, "shiftLeft": false, "dataFld": "", "#,
        r#""qualifier": "", "wheelDelta": 0, "bookmarks": null, "button": 0, "#,
        r#""srcFilter": null, "nextPage": "", "cancelBubble": false, "x": 89, "#,
        r#""y": 502, "screenX": 231, "screenY": 1694, "srcUrn": "", "#,
        r#""boundElements": {"length": 0}, "clientX": 89, "clientY": 502, "#,
        r#""propertyName": "", "shiftKey": false, "ctrlLeft": false, "#,
        r#""offsetX": 25, "offsetY": 2, "altKey": false}"#,
    );
    let Ok(Json::Object(entries)) = parse_json(input) else {
        panic!("expected an object");
    };
    expect_that!(entries.len(), eq(36));
    expect_that!(
        entries["boundElements"],
        eq(&object_value(vec![("length", Json::Num(0.0))]))
    );
}

#[gtest]
fn browser_firefox() {
    let input = concat!(
        r#"{"type": "change", "eventPhase": 2, "bubbles": true, "#,
        r#""cancelable": true, "timeStamp": 0, "CAPTURING_PHASE": 1, "#,
        r#""AT_TARGET": 2, "BUBBLING_PHASE": 3, "isTrusted": true, "#,
        r#""MOUSEDOWN": 1, "MOUSEUP": 2, "MOUSEOVER": 4, "MOUSEOUT": 8, "#,
        r#""MOUSEMOVE": 16, "MOUSEDRAG": 32, "CLICK": 64, "DBLCLICK": 128, "#,
        r#""KEYDOWN": 256, "KEYUP": 512, "KEYPRESS": 1024, "DRAGDROP": 2048, "#,
        r#""FOCUS": 4096, "BLUR": 8192, "SELECT": 16384, "CHANGE": 32768, "#,
        r#""RESET": 65536, "SUBMIT": 131072, "SCROLL": 262144, "LOAD": 524288, "#,
        r#""UNLOAD": 1048576, "XFER_DONE": 2097152, "ABORT": 4194304, "#,
        r#""ERROR": 8388608, "LOCATE": 16777216, "MOVE": 33554432, "#,
        r#""RESIZE": 67108864, "FORWARD": 134217728, "HELP": 268435456, "#,
        r#""BACK": 536870912, "TEXT": 1073741824, "ALT_MASK": 1, "#,
        r#""CONTROL_MASK": 2, "SHIFT_MASK": 4, "META_MASK": 8}"#,
    );
    let Ok(Json::Object(entries)) = parse_json(input) else {
        panic!("expected an object");
    };
    expect_that!(entries.len(), eq(44));
    expect_that!(entries["TEXT"], eq(&Json::Num(1073741824.0)));
}

#[gtest]
fn browser_webkit() {
    let input = concat!(
        r#"{"returnValue": true, "timeStamp": 1226697417289, "#,
        r#""eventPhase": 2, "type": "change", "cancelable": false, "#,
        r#""bubbles": true, "cancelBubble": false, "MOUSEOUT": 8, "#,
        r#""FOCUS": 4096, "CHANGE": 32768, "MOUSEMOVE": 16, "AT_TARGET": 2, "#,
        r#""SELECT": 16384, "BLUR": 8192, "KEYUP": 512, "MOUSEDOWN": 1, "#,
        r#""MOUSEDRAG": 32, "BUBBLING_PHASE": 3, "MOUSEUP": 2, "#,
        r#""CAPTURING_PHASE": 1, "MOUSEOVER": 4, "CLICK": 64, "DBLCLICK": 128, "#,
        r#""KEYDOWN": 256, "KEYPRESS": 1024, "DRAGDROP": 2048}"#,
    );
    let Ok(Json::Object(entries)) = parse_json(input) else {
        panic!("expected an object");
    };
    expect_that!(entries.len(), eq(26));
    expect_that!(entries["timeStamp"], eq(&Json::Num(1226697417289.0)));
}

// errors

#[gtest]
fn errors() {
    // Every error but the last two is reported where the value starts, by the failure that
    // ends `value`'s choice. Dart's `end()` says "end of input expected".
    for (input, position, message) in [
        ("", 0, "value expected"),
        ("[", 0, "value expected"),
        ("[1,", 0, "value expected"),
        ("{", 0, "value expected"),
        (r#"{"a""#, 0, "value expected"),
        (r#"{"a":"#, 0, "value expected"),
        (r#"{"a":1,"#, 0, "value expected"),
        (r#"""#, 0, "value expected"),
        ("1.", 1, "Expected end of input"),
        ("1e", 1, "Expected end of input"),
    ] {
        let failure = failure_of(input);
        expect_that!(failure.position(), eq(position), "{input:?}");
        expect_that!(failure.message, eq(message), "{input:?}");
    }
}

// malformed inputs & parseJson exceptions

#[gtest]
fn malformed_empty_and_whitespace_only_input() {
    fails(&["", "   ", "\t\n"]);
    expect_true!(parse_json("").is_err());
    expect_true!(parse_json("   ").is_err());
}

#[gtest]
fn malformed_unclosed_brackets_and_braces() {
    fails(&["[", "[1", "[1, 2", "{", r#"{"a""#, r#"{"a": 1"#]);
    expect_true!(parse_json("[1, 2").is_err());
    expect_true!(parse_json(r#"{"a": 1"#).is_err());
}

#[gtest]
fn malformed_unquoted_keys() {
    fails(&["{a: 1}", r#"{foo: "bar"}"#, r#"{1: "numeric"}"#]);
    expect_true!(parse_json("{a: 1}").is_err());
    expect_true!(parse_json(r#"{foo: "bar"}"#).is_err());
}

#[gtest]
fn malformed_single_quoted_strings_and_keys() {
    fails(&["'hello'", "{'a': 1}", "{'a': 'b'}", "['item1', 'item2']"]);
    expect_true!(parse_json("'hello'").is_err());
    expect_true!(parse_json("{'a': 1}").is_err());
}

#[gtest]
fn malformed_trailing_commas_in_collections() {
    fails(&[
        "[1, 2,]",
        r#"["a",]"#,
        r#"{"a": 1,}"#,
        r#"{"a": 1, "b": 2,}"#,
    ]);
    expect_true!(parse_json("[1, 2,]").is_err());
    expect_true!(parse_json(r#"{"a": 1,}"#).is_err());
}

#[gtest]
fn malformed_trailing_garbage_after_valid_json() {
    fails(&[
        r#"{"a": 1} trailing"#,
        "[] trailing",
        "true false",
        "123 456",
        r#""hello" "world""#,
        "null 0",
    ]);
    expect_true!(parse_json(r#"{"a": 1} trailing"#).is_err());
    expect_true!(parse_json("true false").is_err());
    expect_true!(parse_json("123 456").is_err());
}

#[gtest]
fn parse_json_error_handling() {
    for input in ["invalid", "undefined", "{", "NaN", "Infinity"] {
        expect_true!(parse_json(input).is_err(), "{input}");
    }
}

// Dart's "Json type alias compatibility" test isn't ported: it checks that Dart values of
// several types fit the `Object?` alias, which the enum makes a compile-time fact here.

#[gtest]
fn parse_json_example() {
    // The example in the doc comment of Dart's `parseJson`.
    expect_that!(
        parse_json(r#"{"a": 1, "b": [2, 3.4], "c": false}"#),
        ok(eq(&object_value(vec![
            ("a", Json::Num(1.0)),
            ("b", array_value(vec![Json::Num(2.0), Json::Num(3.4)])),
            ("c", Json::Bool(false)),
        ])))
    );
}
