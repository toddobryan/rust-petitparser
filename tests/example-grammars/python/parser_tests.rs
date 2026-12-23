//! Dart's `test/python/grammar/{lexical,expressions,declarations,patterns,statements}_test.dart`
//! and `linter_test.dart`. Where Dart only checks that an input parses, some tests here also check
//! the tree, written with `Display` (Dart's `toString`).

use std::fmt::{Debug, Display};
use std::rc::Rc;

use googletest::prelude::*;
use rust_petitparser::prelude::*;

use super::ast::*;
use super::parser::{PythonGrammar, ignore, parse_python};

/// The value of parsing all of `input`, as Dart's `isSuccess` checks. The fast path must
/// accept all of it too.
fn value<T: Debug + 'static>(parser: &impl Parser<T>, input: &str) -> T {
    let value = parser
        .parse(input)
        .unwrap_or_else(|e| panic!("expected success for {input:?}, got {e}"))
        .value;
    let end = parser.fast_parse_on(&Context::new(input, 0));
    assert_eq!(end, Some(input.chars().count()), "fast path for {input:?}");
    value
}

/// Checks that each of `inputs` parses.
fn accepts<T: Debug + 'static>(parser: &impl Parser<T>, inputs: &[&str]) {
    for input in inputs {
        value(parser, input);
    }
}

/// Whether `input` fails, as Dart's `isFailure` checks, on both paths.
fn fails<T: Debug + 'static>(parser: &impl Parser<T>, input: &str) -> bool {
    let failed = parser.parse(input).is_err();
    let fast_failed = parser.fast_parse_on(&Context::new(input, 0)).is_none();
    assert_eq!(failed, fast_failed, "both paths for {input:?}");
    failed
}

/// The tree for `input`, written with `Display`.
fn shown<T: Debug + Display + 'static>(parser: &impl Parser<T>, input: &str) -> String {
    value(parser, input).to_string()
}

#[gtest]
fn linter_reports_nothing() {
    // Dart's linter leaves out its info rules, such as "Duplicate parser", unless asked, and so
    // does this test. That one compares every pair of this grammar's 2400 parsers, which takes
    // about a second (docs/linter.md).
    let rules: Vec<&dyn LinterRule> = ALL_LINTER_RULES
        .iter()
        .copied()
        .filter(|rule| rule.severity() != LinterType::Info)
        .collect();
    let issues: Vec<String> = linter(Rc::new(PythonGrammar::new()), &rules)
        .into_iter()
        .map(|issue| format!("{}: {}", issue.title, issue.description))
        .collect();
    expect_that!(issues, is_empty());
}

// lexical_test.dart: whitespace and comments

#[gtest]
fn inline_whitespace() {
    let g = PythonGrammar::new();
    accepts(&g.hidden_whitespace().end(), &[" ", "\t", "   \t  "]);
}

#[gtest]
fn comment() {
    let g = PythonGrammar::new();
    accepts(
        &g.hidden_whitespace().end(),
        &["# simple comment", "#", "   # spaced comment"],
    );
}

#[gtest]
fn explicit_line_continuation() {
    let g = PythonGrammar::new();
    accepts(&g.hidden_whitespace().end(), &["\\\n", "\\\r\n"]);
}

#[gtest]
fn blank_lines() {
    let g = PythonGrammar::new();
    accepts(&g.blank_lines().end(), &["", "\n", "  \n\n  # comment\n"]);
}

#[gtest]
fn ignore_tracks_bracket_nesting() {
    let g = PythonGrammar::new();
    // Newlines are whitespace inside `ignore`, and only there.
    let ignored = ignore(g.hidden_whitespace()).end();
    accepts(&ignored, &["\n", "  \n\t  "]);
    expect_true!(fails(&g.hidden_whitespace().end(), "\n"));
}

#[gtest]
fn ignore_rolls_back_bracket_nesting_on_failure() {
    let g = PythonGrammar::new();
    let failing = ignore(seq2(g.hidden_whitespace(), char('!')));
    expect_true!(fails(&failing, "\n?"));
    expect_true!(fails(&g.hidden_whitespace().end(), "\n"));
}

#[gtest]
fn parse_python_resets_state_after_failed_parses() {
    expect_true!(parse_python("x = (1 +\n").is_err());
    expect_true!(parse_python("def f():\n    x = (\n").is_err());
    expect_true!(parse_python("x = 1\n * 2\n").is_err());
    let module = parse_python("x = 1\ny = 2\n").unwrap();
    expect_that!(module.body.len(), eq(2));
}

// lexical_test.dart: identifiers

#[gtest]
fn valid_identifiers() {
    let g = PythonGrammar::new();
    let id = g.identifier().end();
    for input in [
        "a", "z", "A", "Z", "_", "__", "__init__", "foo_bar", "var123",
    ] {
        expect_that!(value(&id, input), eq(input));
    }
}

#[gtest]
fn identifiers_with_keyword_prefixes() {
    let g = PythonGrammar::new();
    accepts(
        &g.identifier().end(),
        &[
            "is_active",
            "if_condition",
            "for_loop",
            "class_name",
            "def_val",
        ],
    );
}

#[gtest]
fn reserved_keywords_rejected_as_identifiers() {
    let g = PythonGrammar::new();
    let id = g.identifier().end();
    for input in [
        "def", "class", "return", "if", "elif", "else", "True", "False", "None",
    ] {
        expect_true!(fails(&id, input), "{input}");
    }
}

#[gtest]
fn soft_keywords_allowed_as_identifiers() {
    let g = PythonGrammar::new();
    accepts(&g.identifier().end(), &["match", "case", "type"]);
}

// lexical_test.dart: numbers

fn number(input: &str) -> ConstantValue {
    let g = PythonGrammar::new();
    value(&g.number_literal().end(), input).value
}

#[gtest]
fn integers() {
    expect_that!(number("0"), eq(&ConstantValue::Int(0)));
    expect_that!(number("42"), eq(&ConstantValue::Int(42)));
    expect_that!(number("1_000_000"), eq(&ConstantValue::Int(1_000_000)));
}

#[gtest]
fn hex_octal_binary() {
    expect_that!(number("0x1f"), eq(&ConstantValue::Int(0x1f)));
    expect_that!(number("0XFF_AA"), eq(&ConstantValue::Int(0xff_aa)));
    expect_that!(number("0o777"), eq(&ConstantValue::Int(0o777)));
    expect_that!(number("0O755"), eq(&ConstantValue::Int(0o755)));
    expect_that!(number("0b1010"), eq(&ConstantValue::Int(0b1010)));
    expect_that!(number("0B11_00"), eq(&ConstantValue::Int(0b1100)));
}

#[gtest]
fn floats() {
    expect_that!(number("3.14").to_string(), eq("3.14"));
    expect_that!(number(".5"), eq(&ConstantValue::Float(0.5)));
    expect_that!(number("1e-5"), eq(&ConstantValue::Float(1e-5)));
    expect_that!(number("2.5e+3"), eq(&ConstantValue::Float(2500.0)));
    expect_that!(number("1_000.500_1"), eq(&ConstantValue::Float(1000.5001)));
}

#[gtest]
fn complex_numbers_keep_their_text() {
    expect_that!(number("3j"), eq(&ConstantValue::Str("3j".to_string())));
    expect_that!(number("4.5J"), eq(&ConstantValue::Str("4.5J".to_string())));
}

#[gtest]
#[should_panic(expected = "can't read")]
fn integer_too_large_panics_as_dart_throws() {
    number("9223372036854775808");
}

// lexical_test.dart: strings

#[gtest]
fn single_and_double_quotes() {
    let g = PythonGrammar::new();
    let string = g.string_literal().end();
    expect_that!(shown(&string, "'hello'"), eq("ConstantNode(hello)"));
    expect_that!(shown(&string, "\"world\""), eq("ConstantNode(world)"));
    expect_that!(
        shown(&string, "'hello\\nworld'"),
        eq("ConstantNode(hello\nworld)")
    );
}

#[gtest]
fn triple_quotes() {
    let g = PythonGrammar::new();
    let string = g.string_literal().end();
    expect_that!(
        shown(&string, "'''hello\nworld'''"),
        eq("ConstantNode(hello\nworld)")
    );
    expect_that!(
        shown(&string, "\"\"\"multi\nline\"\"\""),
        eq("ConstantNode(multi\nline)")
    );
    // Dart doesn't replace escapes in a triple-quoted string.
    expect_that!(shown(&string, "'''a\\tb'''"), eq("ConstantNode(a\\tb)"));
}

#[gtest]
fn raw_and_byte_string_prefixes() {
    let g = PythonGrammar::new();
    accepts(
        &g.string_literal().end(),
        &[
            "r'hello\\n'",
            "b'bytes'",
            "u\"unicode\"",
            "R\"raw\"",
            "B\"BYTES\"",
            "U\"unicode\"",
        ],
    );
}

#[gtest]
fn raw_byte_string_two_char_prefixes() {
    let g = PythonGrammar::new();
    accepts(
        &g.string_literal().end(),
        &[
            "rb'raw bytes'",
            "rb\"raw bytes\"",
            "br'raw bytes'",
            "br\"raw bytes\"",
            "RB\"RAW BYTES\"",
            "BR\"RAW BYTES\"",
            "Rb\"mixed case\"",
            "bR\"mixed case\"",
            "rB\"mixed case\"",
            "Br\"mixed case\"",
        ],
    );
}

#[gtest]
fn string_concatenation() {
    let g = PythonGrammar::new();
    let string = g.string_literal().end();
    expect_that!(
        shown(&string, "'hello ' 'world'"),
        eq("ConstantNode(hello world)")
    );
}

#[gtest]
fn f_string_concatenation_with_strings() {
    let g = PythonGrammar::new();
    let string = g.string_literal().end();
    let ExpressionNode::JoinedStr(joined) = value(&string, "\"hello \" f\"{name}\"") else {
        panic!("expected a JoinedStrNode");
    };
    expect_that!(joined.values.len(), eq(2));
    let ExpressionNode::JoinedStr(joined) = value(&string, "f\"{a} \" \"middle \" f\"{b}\"") else {
        panic!("expected a JoinedStrNode");
    };
    expect_that!(joined.values.len(), eq(4));
}

// lexical_test.dart: f-strings

#[gtest]
fn simple_f_string() {
    let g = PythonGrammar::new();
    let string = g.string_literal().end();
    expect_that!(
        shown(&string, "f\"hello {name}\""),
        eq(
            "JoinedStrNode([ConstantNode(hello ), FormattedValueNode(NameNode(name), conv: null, spec: null)])"
        )
    );
    accepts(&string, &["f'count: {1 + 2}'"]);
}

#[gtest]
fn constant_only_f_string_produces_constant_node() {
    let g = PythonGrammar::new();
    let string = g.string_literal().end();
    expect_that!(
        value(&string, "f\"simple text\""),
        eq(&ExpressionNode::from(ConstantNode {
            value: ConstantValue::Str("simple text".to_string())
        }))
    );
}

#[gtest]
fn f_string_with_format_specifier() {
    let g = PythonGrammar::new();
    expect_that!(
        shown(&g.string_literal().end(), "f\"{pi:.2f}\""),
        eq("JoinedStrNode([FormattedValueNode(NameNode(pi), conv: null, spec: .2f)])")
    );
}

#[gtest]
fn f_string_with_conversion() {
    let g = PythonGrammar::new();
    let string = g.string_literal().end();
    expect_that!(
        shown(&string, "f\"{val!r}\""),
        eq("JoinedStrNode([FormattedValueNode(NameNode(val), conv: r, spec: null)])")
    );
    accepts(&string, &["f\"{val!s}\"", "f\"{val!a}\""]);
}

#[gtest]
fn f_string_escaped_braces() {
    let g = PythonGrammar::new();
    expect_that!(
        shown(&g.string_literal().end(), "f\"{{literal}}\""),
        eq("JoinedStrNode([ConstantNode({), ConstantNode(literal), ConstantNode(})])")
    );
}

// Dart's "token helper rejects invalid token input" test isn't ported: `token` takes a parser,
// so the compiler rejects anything else.

// expressions_test.dart: literals and atoms

#[gtest]
fn constants() {
    let g = PythonGrammar::new();
    let expr = g.expression().end();
    expect_that!(shown(&expr, "None"), eq("ConstantNode(null)"));
    expect_that!(shown(&expr, "True"), eq("ConstantNode(true)"));
    expect_that!(shown(&expr, "False"), eq("ConstantNode(false)"));
    expect_that!(shown(&expr, "42"), eq("ConstantNode(42)"));
    expect_that!(shown(&expr, "\"hello\""), eq("ConstantNode(hello)"));
}

#[gtest]
fn identifier_expressions() {
    let g = PythonGrammar::new();
    let expr = g.expression().end();
    expect_that!(shown(&expr, "x"), eq("NameNode(x)"));
    expect_that!(shown(&expr, "foo_bar"), eq("NameNode(foo_bar)"));
}

#[gtest]
fn tuples() {
    let g = PythonGrammar::new();
    let expr = g.expression().end();
    expect_that!(shown(&expr, "()"), eq("TupleNode([])"));
    expect_that!(shown(&expr, "(1,)"), eq("TupleNode([ConstantNode(1)])"));
    expect_that!(shown(&expr, "(1)"), eq("ConstantNode(1)"));
    accepts(&expr, &["(1, 2)", "(1, 2, 3)"]);
    expect_that!(
        shown(&expr, "1, 2"),
        eq("TupleNode([ConstantNode(1), ConstantNode(2)])")
    );
}

#[gtest]
fn lists() {
    let g = PythonGrammar::new();
    let expr = g.expression().end();
    expect_that!(shown(&expr, "[]"), eq("ListNode([])"));
    accepts(&expr, &["[1]"]);
    expect_that!(
        shown(&expr, "[1, 2, 3]"),
        eq("ListNode([ConstantNode(1), ConstantNode(2), ConstantNode(3)])")
    );
}

#[gtest]
fn dicts_and_sets() {
    let g = PythonGrammar::new();
    let expr = g.expression().end();
    expect_that!(shown(&expr, "{}"), eq("DictNode(pairs: 0)"));
    expect_that!(shown(&expr, "{1}"), eq("SetNode([ConstantNode(1)])"));
    accepts(&expr, &["{1, 2, 3}", "{\"key\": \"value\"}"]);
    let ExpressionNode::Dict(dict) = value(&expr, "{\"a\": 1, \"b\": 2, **extra}") else {
        panic!("expected a DictNode");
    };
    expect_that!(dict.keys.len(), eq(3));
    expect_that!(dict.keys[2], none());
    expect_that!(dict.values[2].to_string(), eq("NameNode(extra)"));
}

// expressions_test.dart: comprehensions

#[gtest]
fn list_comprehension() {
    let g = PythonGrammar::new();
    let expr = g.expression().end();
    expect_that!(
        shown(&expr, "[x for x in data if x > 0]"),
        eq("ListCompNode(NameNode(x), [ComprehensionNode(for NameNode(x) in NameNode(data))])")
    );
    let ExpressionNode::ListComp(comp) = value(&expr, "[x for row in matrix for x in row]") else {
        panic!("expected a ListCompNode");
    };
    expect_that!(comp.generators.len(), eq(2));
    accepts(&expr, &["[x for x in data]"]);
}

#[gtest]
fn set_comprehension() {
    let g = PythonGrammar::new();
    let expr = g.expression().end();
    let ExpressionNode::SetComp(comp) = value(&expr, "{x for x in data if x != 0}") else {
        panic!("expected a SetCompNode");
    };
    expect_that!(comp.generators[0].ifs.len(), eq(1));
    accepts(&expr, &["{x for x in data}"]);
}

#[gtest]
fn dict_comprehension() {
    let g = PythonGrammar::new();
    let expr = g.expression().end();
    expect_that!(
        shown(&expr, "{k: v for k, v in items}"),
        eq(
            "DictCompNode(NameNode(k): NameNode(v), [ComprehensionNode(for \
             TupleNode([NameNode(k), NameNode(v)]) in NameNode(items))])"
        )
    );
    accepts(&expr, &["{k: v for k, v in items if k}"]);
}

#[gtest]
fn generator_expression() {
    let g = PythonGrammar::new();
    let expr = g.expression().end();
    expect_that!(
        shown(&expr, "(x for x in data)"),
        eq("GeneratorExpNode(NameNode(x), [ComprehensionNode(for NameNode(x) in NameNode(data))])")
    );
    accepts(&expr, &["(x for x in data if x)"]);
}

#[gtest]
fn async_comprehension() {
    let g = PythonGrammar::new();
    let ExpressionNode::ListComp(comp) = value(&g.expression().end(), "[x async for x in xs]")
    else {
        panic!("expected a ListCompNode");
    };
    expect_true!(comp.generators[0].is_async);
}

// expressions_test.dart: operators and precedence

#[gtest]
fn arithmetic() {
    let g = PythonGrammar::new();
    let expr = g.expression().end();
    for operator in ["+", "-", "*", "/", "//", "%", "**", "@"] {
        expect_that!(
            shown(&expr, &format!("a {operator} b")),
            eq(&format!("BinOpNode(NameNode(a) {operator} NameNode(b))"))
        );
    }
}

#[gtest]
fn arithmetic_precedence_and_associativity() {
    let g = PythonGrammar::new();
    let expr = g.expression().end();
    expect_that!(
        shown(&expr, "1 + 2 * 3"),
        eq("BinOpNode(ConstantNode(1) + BinOpNode(ConstantNode(2) * ConstantNode(3)))")
    );
    expect_that!(
        shown(&expr, "1 - 2 - 3"),
        eq("BinOpNode(BinOpNode(ConstantNode(1) - ConstantNode(2)) - ConstantNode(3))")
    );
    expect_that!(
        shown(&expr, "2 ** 3 ** 2"),
        eq("BinOpNode(ConstantNode(2) ** BinOpNode(ConstantNode(3) ** ConstantNode(2)))")
    );
    expect_that!(
        shown(&expr, "-2 ** 2"),
        eq("UnaryOpNode(- BinOpNode(ConstantNode(2) ** ConstantNode(2)))")
    );
}

#[gtest]
fn bitwise_and_shifts() {
    let g = PythonGrammar::new();
    let expr = g.expression().end();
    accepts(&expr, &["a & b", "a ^ b", "a | b", "a << 2", "b >> 1"]);
    expect_that!(shown(&expr, "~x"), eq("UnaryOpNode(~ NameNode(x))"));
    expect_that!(
        shown(&expr, "a | b & c"),
        eq("BinOpNode(NameNode(a) | BinOpNode(NameNode(b) & NameNode(c)))")
    );
}

#[gtest]
fn unary_operators() {
    let g = PythonGrammar::new();
    let expr = g.expression().end();
    expect_that!(shown(&expr, "+x"), eq("UnaryOpNode(+ NameNode(x))"));
    expect_that!(shown(&expr, "-x"), eq("UnaryOpNode(- NameNode(x))"));
    expect_that!(shown(&expr, "not x"), eq("UnaryOpNode(not NameNode(x))"));
}

#[gtest]
fn comparisons_and_chained_comparisons() {
    let g = PythonGrammar::new();
    let expr = g.expression().end();
    for operator in [
        "==", "!=", "<", "<=", ">", ">=", "is", "is not", "in", "not in",
    ] {
        expect_that!(
            shown(&expr, &format!("a {operator} b")),
            eq(&format!(
                "CompareNode(NameNode(a), ops: [{operator}], comps: [NameNode(b)])"
            ))
        );
    }
    expect_that!(
        shown(&expr, "0 < x <= 10 == y"),
        eq("CompareNode(ConstantNode(0), ops: [<, <=, ==], \
            comps: [NameNode(x), ConstantNode(10), NameNode(y)])")
    );
}

#[gtest]
fn boolean_logic() {
    let g = PythonGrammar::new();
    let expr = g.expression().end();
    expect_that!(
        shown(&expr, "a and b"),
        eq("BoolOpNode(and, [NameNode(a), NameNode(b)])")
    );
    expect_that!(
        shown(&expr, "a or b"),
        eq("BoolOpNode(or, [NameNode(a), NameNode(b)])")
    );
    expect_that!(
        shown(&expr, "a and not b or c"),
        eq(
            "BoolOpNode(or, [BoolOpNode(and, [NameNode(a), UnaryOpNode(not NameNode(b))]), \
            NameNode(c)])"
        )
    );
}

#[gtest]
fn ternary_if_else() {
    let g = PythonGrammar::new();
    let expr = g.expression().end();
    expect_that!(
        shown(&expr, "x if cond else y"),
        eq("IfExpNode(NameNode(x) if NameNode(cond) else NameNode(y))")
    );
    accepts(&expr, &["a + 1 if cond else b - 1"]);
}

#[gtest]
fn walrus_named_expression() {
    let g = PythonGrammar::new();
    let expr = g.expression().end();
    expect_that!(
        shown(&expr, "x := 10"),
        eq("NamedExprNode(NameNode(x) := ConstantNode(10))")
    );
    accepts(&expr, &["(n := len(a)) > 10"]);
}

#[gtest]
fn lambdas() {
    let g = PythonGrammar::new();
    let expr = g.expression().end();
    expect_that!(
        shown(&expr, "lambda: 42"),
        eq("LambdaNode(ArgumentsNode(pos: [], defaults: []): ConstantNode(42))")
    );
    expect_that!(
        shown(&expr, "lambda x, y: x * y"),
        eq(
            "LambdaNode(ArgumentsNode(pos: [ArgNode(x), ArgNode(y)], defaults: []): \
            BinOpNode(NameNode(x) * NameNode(y)))"
        )
    );
    accepts(&expr, &["lambda x: x + 1"]);
}

// expressions_test.dart: calls, subscripts, attributes

#[gtest]
fn function_calls() {
    let g = PythonGrammar::new();
    let expr = g.expression().end();
    expect_that!(
        shown(&expr, "fn()"),
        eq("CallNode(NameNode(fn), args: [], kw: [])")
    );
    accepts(&expr, &["fn(1, 2)"]);
    expect_that!(
        shown(&expr, "fn(x, y=1, *args, **kwargs)"),
        eq(
            "CallNode(NameNode(fn), args: [NameNode(x), StarredNode(*NameNode(args))], \
            kw: [KeywordNode(y=ConstantNode(1)), KeywordNode(**NameNode(kwargs))])"
        )
    );
    expect_that!(
        shown(&expr, "fn(x for x in data)"),
        eq(
            "CallNode(NameNode(fn), args: [GeneratorExpNode(NameNode(x), \
            [ComprehensionNode(for NameNode(x) in NameNode(data))])], kw: [])"
        )
    );
}

#[gtest]
fn attribute_access() {
    let g = PythonGrammar::new();
    let expr = g.expression().end();
    expect_that!(
        shown(&expr, "a.b.c"),
        eq("AttributeNode(AttributeNode(NameNode(a).b).c)")
    );
    expect_that!(
        shown(&expr, "fn().attribute"),
        eq("AttributeNode(CallNode(NameNode(fn), args: [], kw: []).attribute)")
    );
    accepts(&expr, &["a.b"]);
}

#[gtest]
fn subscripts_and_slices() {
    let g = PythonGrammar::new();
    let expr = g.expression().end();
    expect_that!(
        shown(&expr, "a[0]"),
        eq("SubscriptNode(NameNode(a)[ConstantNode(0)])")
    );
    expect_that!(
        shown(&expr, "a[1:10:2]"),
        eq(
            "SubscriptNode(NameNode(a)[SliceNode(ConstantNode(1):ConstantNode(10):ConstantNode(2))])"
        )
    );
    expect_that!(
        shown(&expr, "a[:5]"),
        eq("SubscriptNode(NameNode(a)[SliceNode(null:ConstantNode(5):null)])")
    );
    expect_that!(
        shown(&expr, "a[:: -1]"),
        eq("SubscriptNode(NameNode(a)[SliceNode(null:null:UnaryOpNode(- ConstantNode(1)))])")
    );
    expect_that!(
        shown(&expr, "matrix[1, 2]"),
        eq("SubscriptNode(NameNode(matrix)[TupleNode([ConstantNode(1), ConstantNode(2)])])")
    );
    accepts(&expr, &["a[1:2]", "a[2:]"]);
}

#[gtest]
fn brackets_allow_newlines() {
    let g = PythonGrammar::new();
    let expr = g.expression().end();
    expect_that!(
        shown(&expr, "f(1,\n  2)"),
        eq("CallNode(NameNode(f), args: [ConstantNode(1), ConstantNode(2)], kw: [])")
    );
    accepts(
        &expr,
        &["[1,\n 2]", "{\n'a': 1\n}", "(1 +\n 2)", "a[\n0\n]"],
    );
    expect_true!(fails(&expr, "1 +\n 2"));
}

// expressions_test.dart: async and generator expressions

#[gtest]
fn await_expression() {
    let g = PythonGrammar::new();
    expect_that!(
        shown(&g.expression().end(), "await fetch()"),
        eq("AwaitNode(CallNode(NameNode(fetch), args: [], kw: []))")
    );
}

#[gtest]
fn yield_and_yield_from() {
    let g = PythonGrammar::new();
    let expr = g.expression().end();
    expect_that!(shown(&expr, "yield"), eq("YieldNode(null)"));
    expect_that!(shown(&expr, "yield 42"), eq("YieldNode(ConstantNode(42))"));
    expect_that!(
        shown(&expr, "yield 1, 2"),
        eq("YieldNode(TupleNode([ConstantNode(1), ConstantNode(2)]))")
    );
    expect_that!(
        shown(&expr, "yield from generator"),
        eq("YieldFromNode(NameNode(generator))")
    );
}

// expressions_test.dart: ellipsis

#[gtest]
fn ellipsis_atom() {
    let g = PythonGrammar::new();
    let expr = g.expression().end();
    expect_that!(shown(&expr, "..."), eq("ConstantNode(null)"));
    accepts(
        &expr,
        &["Callable[..., Any]", "Callable[..., T]", "tuple[int, ...]"],
    );
}

// expressions_test.dart: star expressions in displays

#[gtest]
fn star_in_tuple_literals() {
    let g = PythonGrammar::new();
    let expr = g.expression().end();
    expect_that!(
        shown(&expr, "(*args,)"),
        eq("TupleNode([StarredNode(*NameNode(args))])")
    );
    accepts(&expr, &["(1, *rest)", "(*a, None)", "(a, b, *c)"]);
}

#[gtest]
fn star_in_list_literals() {
    let g = PythonGrammar::new();
    let expr = g.expression().end();
    expect_that!(
        shown(&expr, "[*items]"),
        eq("ListNode([StarredNode(*NameNode(items))])")
    );
    accepts(&expr, &["[1, *rest, 2]"]);
}

// expressions_test.dart: generator ternary elements

#[gtest]
fn ternary_expression_as_generator_element() {
    let g = PythonGrammar::new();
    accepts(
        &g.expression().end(),
        &[
            "(x if c else y for x in data)",
            "any(r.host if m else r.sub for r in rules)",
            "[a if cond else b for a in items]",
        ],
    );
}

// expressions_test.dart: lambdas with full parameters

fn lambda_args(input: &str) -> ArgumentsNode {
    let g = PythonGrammar::new();
    let ExpressionNode::Lambda(lambda) = value(&g.expression().end(), input) else {
        panic!("expected a LambdaNode for {input:?}");
    };
    *lambda.args
}

#[gtest]
fn lambda_with_args_and_kwargs() {
    let args = lambda_args("lambda *args, **kwargs: (args, kwargs)");
    expect_that!(args.vararg.unwrap().arg, eq("args"));
    expect_that!(args.kwarg.unwrap().arg, eq("kwargs"));
    lambda_args("lambda *args: args");
    lambda_args("lambda **kwargs: kwargs");
}

#[gtest]
fn lambda_with_defaults() {
    let args = lambda_args("lambda x=1, y=2: x + y");
    expect_that!(args.args.len(), eq(2));
    expect_that!(args.defaults.len(), eq(2));
    lambda_args("lambda x=1: x");
}

#[gtest]
fn lambda_with_positional_only_separator() {
    let args = lambda_args("lambda x, /, y: x + y");
    expect_that!(
        args.posonlyargs,
        elements_are![field!(ArgNode.arg, eq("x"))]
    );
    expect_that!(args.args, elements_are![field!(ArgNode.arg, eq("y"))]);
}

#[gtest]
fn lambda_with_keyword_only_args() {
    let args = lambda_args("lambda x, *, key=None: (x, key)");
    expect_that!(args.args, elements_are![field!(ArgNode.arg, eq("x"))]);
    expect_that!(
        args.kwonlyargs,
        elements_are![field!(ArgNode.arg, eq("key"))]
    );
    expect_that!(
        args.kw_defaults[0].as_ref().unwrap().to_string(),
        eq("ConstantNode(null)")
    );
    expect_that!(args.vararg, none());
    lambda_args("lambda *, key: key");
}

// declarations_test.dart: function definitions

fn function(input: &str) -> FunctionDefNode {
    let g = PythonGrammar::new();
    let StatementNode::FunctionDef(function) = value(&g.declaration().end(), input) else {
        panic!("expected a FunctionDefNode for {input:?}");
    };
    function
}

#[gtest]
fn simple_function() {
    let foo = function("def foo(x, y=1):\n  return x + y\n");
    expect_that!(foo.name, eq("foo"));
    expect_that!(foo.args.args.len(), eq(2));
    expect_that!(foo.args.defaults.len(), eq(1));
    expect_that!(
        foo.body[0].to_string(),
        eq("ReturnNode(BinOpNode(NameNode(x) + NameNode(y)))")
    );
    function("def foo():\n  pass\n");
    function("def foo(x):\n  return x\n");
}

#[gtest]
fn return_type_annotation() {
    let foo = function("def foo(x: str) -> str:\n  return x\n");
    expect_that!(foo.returns.unwrap().to_string(), eq("NameNode(str)"));
    expect_that!(
        foo.args.args[0].to_string(),
        eq("ArgNode(x: NameNode(str))")
    );
    function("def foo() -> int:\n  return 42\n");
}

#[gtest]
fn complex_parameter_combinations() {
    let f = function("def f(pos1, pos2, /, pos_or_kwd, *, kwd1, kwd2):\n  pass\n");
    expect_that!(f.args.posonlyargs.len(), eq(2));
    expect_that!(f.args.args.len(), eq(1));
    expect_that!(f.args.kwonlyargs.len(), eq(2));
    let f = function("def f(a, b=1, *args, c=2, **kwargs):\n  pass\n");
    expect_that!(f.args.args.len(), eq(2));
    expect_that!(f.args.defaults.len(), eq(1));
    expect_that!(f.args.vararg.unwrap().arg, eq("args"));
    expect_that!(f.args.kwonlyargs.len(), eq(1));
    expect_that!(f.args.kwarg.unwrap().arg, eq("kwargs"));
    function("def f(*args, **kwargs):\n  pass\n");
    function("def f(a: int = 0, /) -> None:\n  pass\n");
}

#[gtest]
fn async_functions() {
    let g = PythonGrammar::new();
    let decl = g.declaration().end();
    accepts(
        &decl,
        &[
            "async def fetch():\n  pass\n",
            "async def fetch(url: str) -> bytes:\n  return b\"\"\n",
        ],
    );
}

#[gtest]
fn generic_functions() {
    let identity = function("def identity[T](x: T) -> T:\n  return x\n");
    expect_that!(identity.type_params.len(), eq(1));
    let process = function("def process[T: str, *Ts, **P](x: T):\n  pass\n");
    expect_that!(
        process
            .type_params
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>(),
        elements_are![
            eq("TypeVarParamNode(T)"),
            eq("TypeVarTupleNode(Ts)"),
            eq("ParamSpecNode(P)")
        ]
    );
}

#[gtest]
fn decorated_functions() {
    let foo = function("@dec1\n@dec2(opt=True)\ndef foo():\n  pass\n");
    expect_that!(foo.decorator_list.len(), eq(2));
    function("@staticmethod\ndef foo():\n  pass\n");
}

#[gtest]
fn decorated_async_functions() {
    let g = PythonGrammar::new();
    let decl = g.declaration().end();
    let StatementNode::AsyncFunctionDef(foo) =
        value(&decl, "@staticmethod\nasync def foo():\n  pass\n")
    else {
        panic!("expected an AsyncFunctionDefNode");
    };
    expect_that!(foo.name, eq("foo"));
    expect_that!(foo.decorator_list.len(), eq(1));
    let StatementNode::AsyncFunctionDef(foo) = value(
        &decl,
        "@dec1\n@dec2(opt=True)\nasync def foo(x: int) -> str:\n  return \"x\"\n",
    ) else {
        panic!("expected an AsyncFunctionDefNode");
    };
    expect_that!(foo.decorator_list.len(), eq(2));
    expect_that!(foo.returns.unwrap().to_string(), eq("NameNode(str)"));
}

// declarations_test.dart: class definitions

fn class(input: &str) -> ClassDefNode {
    let g = PythonGrammar::new();
    let StatementNode::ClassDef(class) = value(&g.declaration().end(), input) else {
        panic!("expected a ClassDefNode for {input:?}");
    };
    class
}

#[gtest]
fn simple_class() {
    expect_that!(class("class Point:\n  pass\n").name, eq("Point"));
    expect_that!(class("class Point():\n  pass\n").bases, is_empty());
}

#[gtest]
fn inheritance_and_metaclass() {
    let child = class("class Child(Base1, Base2, metaclass=Meta):\n  pass\n");
    expect_that!(child.bases.len(), eq(2));
    expect_that!(
        child
            .keywords
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>(),
        elements_are![eq("KeywordNode(metaclass=NameNode(Meta))")]
    );
    class("class Child(Base):\n  pass\n");
}

#[gtest]
fn generic_classes() {
    expect_that!(
        class("class Mapping[Key, Value]:\n  pass\n")
            .type_params
            .len(),
        eq(2)
    );
    class("class Stack[T]:\n  pass\n");
}

#[gtest]
fn decorated_classes() {
    let point = class("@dataclass\nclass Point:\n  x: int\n");
    expect_that!(point.decorator_list.len(), eq(1));
    expect_that!(
        point.body[0].to_string(),
        eq("AnnAssignNode(NameNode(x): NameNode(int) = null)")
    );
    class("@decorator(param=\"value\")\nclass Foo:\n  pass\n");
}

// declarations_test.dart: type parameters

#[gtest]
fn type_parameters_list() {
    let g = PythonGrammar::new();
    let type_params = g.type_params().end();
    accepts(
        &type_params,
        &["[T]", "[T: int]", "[*Ts]", "[**P]", "[T, *Args, **Kwargs]"],
    );
    let params = value(&type_params, "[T = int]");
    let TypeParamNode::TypeVar(t) = &params[0] else {
        panic!("expected a TypeVarParamNode");
    };
    expect_that!(
        t.default_value.as_ref().unwrap().to_string(),
        eq("NameNode(int)")
    );
    expect_that!(t.bound, none());
}

// patterns_test.dart

fn pattern(input: &str) -> String {
    let g = PythonGrammar::new();
    shown(&g.python_pattern().end(), input)
}

#[gtest]
fn singleton_patterns() {
    expect_that!(pattern("None"), eq("MatchSingletonNode(null)"));
    expect_that!(pattern("True"), eq("MatchSingletonNode(true)"));
    expect_that!(pattern("False"), eq("MatchSingletonNode(false)"));
}

#[gtest]
fn number_and_string_patterns() {
    expect_that!(pattern("42"), eq("MatchValueNode(ConstantNode(42))"));
    expect_that!(pattern("3.14"), eq("MatchValueNode(ConstantNode(3.14))"));
    expect_that!(
        pattern("\"hello\""),
        eq("MatchValueNode(ConstantNode(hello))")
    );
}

#[gtest]
fn wildcard_pattern() {
    expect_that!(pattern("_"), eq("MatchStarNode(null)"));
}

#[gtest]
fn capture_pattern() {
    expect_that!(pattern("x"), eq("MatchAsNode(pattern: null, as: x)"));
    expect_that!(
        pattern("point_name"),
        eq("MatchAsNode(pattern: null, as: point_name)")
    );
}

#[gtest]
fn as_pattern() {
    expect_that!(
        pattern("42 as x"),
        eq("MatchAsNode(pattern: MatchValueNode(ConstantNode(42)), as: x)")
    );
    expect_that!(
        pattern("Point(x, y) as p"),
        eq(
            "MatchAsNode(pattern: MatchClassNode(cls: NameNode(Point), patterns: \
            [MatchAsNode(pattern: null, as: x), MatchAsNode(pattern: null, as: y)]), as: p)"
        )
    );
}

#[gtest]
fn or_pattern() {
    expect_that!(
        pattern("1 | 2"),
        eq("MatchOrNode([MatchValueNode(ConstantNode(1)), MatchValueNode(ConstantNode(2))])")
    );
    let g = PythonGrammar::new();
    accepts(
        &g.python_pattern().end(),
        &["401 | 403 | 404", "Point(0, 0) | Point(1, 1)"],
    );
}

#[gtest]
fn list_sequence_patterns() {
    expect_that!(pattern("[]"), eq("MatchSequenceNode([])"));
    expect_that!(
        pattern("[first, *rest]"),
        eq("MatchSequenceNode([MatchAsNode(pattern: null, as: first), MatchStarNode(rest)])")
    );
    expect_that!(
        pattern("[*_, last]"),
        eq("MatchSequenceNode([MatchStarNode(_), MatchAsNode(pattern: null, as: last)])")
    );
    pattern("[1, 2]");
}

#[gtest]
fn tuple_sequence_patterns() {
    expect_that!(pattern("()"), eq("MatchSequenceNode([])"));
    expect_that!(
        pattern("(1,)"),
        eq("MatchSequenceNode([MatchValueNode(ConstantNode(1))])")
    );
    pattern("(1, 2)");
    pattern("(head, *middle, tail)");
}

#[gtest]
fn mapping_patterns() {
    expect_that!(
        pattern("{}"),
        eq("MatchMappingNode(keys: [], patterns: [], rest: null)")
    );
    expect_that!(
        pattern("{\"type\": \"admin\", **details}"),
        eq("MatchMappingNode(keys: [ConstantNode(type)], \
            patterns: [MatchValueNode(ConstantNode(admin))], rest: details)")
    );
    pattern("{\"key\": \"value\"}");
    pattern("{\"x\": 1, \"y\": 2}");
    pattern("{**rest}");
}

#[gtest]
fn class_patterns() {
    let g = PythonGrammar::new();
    let PatternNode::Class(color) = value(&g.python_pattern().end(), "Color(r, g, b, alpha=1.0)")
    else {
        panic!("expected a MatchClassNode");
    };
    expect_that!(color.patterns.len(), eq(3));
    expect_that!(color.kwd_attrs, elements_are![eq("alpha")]);
    pattern("Point(x, y)");
    pattern("Point(x=1, y=2)");
}

#[gtest]
fn dotted_class_patterns() {
    expect_that!(
        pattern("geom.Point(x, y)"),
        eq("MatchClassNode(cls: NameNode(geom.Point), patterns: \
            [MatchAsNode(pattern: null, as: x), MatchAsNode(pattern: null, as: y)])")
    );
    pattern("pkg.subpkg.Class()");
}

#[gtest]
fn class_pattern_without_arguments_reads_as_a_name_as_in_dart() {
    // `Point()` can't be told from `Point`, so Dart reads it as a capture, or as a value when
    // the name is dotted.
    expect_that!(
        pattern("Point()"),
        eq("MatchAsNode(pattern: null, as: Point)")
    );
    expect_that!(
        pattern("pkg.subpkg.Class()"),
        eq("MatchValueNode(NameNode(pkg.subpkg.Class))")
    );
}

// statements_test.dart: simple statements

fn simple(input: &str) -> Vec<String> {
    let g = PythonGrammar::new();
    value(&g.simple_statements().end(), input)
        .iter()
        .map(ToString::to_string)
        .collect()
}

#[gtest]
fn pass_break_continue() {
    expect_that!(
        simple("pass; break; continue\n"),
        elements_are![eq("PassNode()"), eq("BreakNode()"), eq("ContinueNode()")]
    );
    simple("pass\n");
    simple("break\n");
    simple("continue\n");
}

#[gtest]
fn assert_statement() {
    expect_that!(
        simple("assert x > 0\n"),
        elements_are![eq("AssertNode(test: CompareNode(NameNode(x), ops: [>], \
                          comps: [ConstantNode(0)]), msg: null)")]
    );
    simple("assert x > 0, \"must be positive\"\n");
}

#[gtest]
fn assert_message_reads_as_a_tuple_as_in_dart() {
    // The test is a whole expression list, so it takes the comma and the message.
    expect_that!(
        simple("assert x, \"m\"\n"),
        elements_are![eq(
            "AssertNode(test: TupleNode([NameNode(x), ConstantNode(m)]), msg: null)"
        )]
    );
}

#[gtest]
fn assignment_statements() {
    expect_that!(
        simple("x = y = z = 0\n"),
        elements_are![eq(
            "AssignNode(targets: [NameNode(x), NameNode(y), NameNode(z)], \
                          value: ConstantNode(0))"
        )]
    );
    expect_that!(
        simple("a, b = 1, 2\n"),
        elements_are![eq(
            "AssignNode(targets: [TupleNode([NameNode(a), NameNode(b)])], \
                          value: TupleNode([ConstantNode(1), ConstantNode(2)]))"
        )]
    );
    expect_that!(
        simple("x += 1\n"),
        elements_are![eq("AugAssignNode(NameNode(x) += ConstantNode(1))")]
    );
    expect_that!(
        simple("x: int = 1\n"),
        elements_are![eq(
            "AnnAssignNode(NameNode(x): NameNode(int) = ConstantNode(1))"
        )]
    );
    simple("x = 1\n");
    simple("x: int\n");
}

#[gtest]
fn augmented_assignment_operators() {
    for operator in [
        "+=", "-=", "*=", "/=", "//=", "%=", "@=", "&=", "|=", "^=", "<<=", ">>=", "**=",
    ] {
        expect_that!(
            simple(&format!("x {operator} 1\n")),
            elements_are![eq(&format!(
                "AugAssignNode(NameNode(x) {operator} ConstantNode(1))"
            ))]
        );
    }
}

#[gtest]
fn type_alias_statement() {
    expect_that!(
        simple("type Point = tuple[float, float]\n"),
        elements_are![eq(
            "TypeAliasNode(name: NameNode(Point), value: SubscriptNode(\
                          NameNode(tuple)[TupleNode([NameNode(float), NameNode(float)])]))"
        )]
    );
    simple("type ListOrSet[T] = list[T] | set[T]\n");
}

#[gtest]
fn del_return_yield_raise() {
    expect_that!(
        simple("del a, b, c\n"),
        elements_are![eq("DeleteNode([NameNode(a), NameNode(b), NameNode(c)])")]
    );
    expect_that!(simple("return\n"), elements_are![eq("ReturnNode(null)")]);
    expect_that!(
        simple("yield 42\n"),
        elements_are![eq("ExprStatementNode(YieldNode(ConstantNode(42)))")]
    );
    expect_that!(
        simple("raise ValueError(\"bad\") from cause\n"),
        elements_are![eq(
            "RaiseNode(exc: CallNode(NameNode(ValueError), args: [ConstantNode(bad)], \
                          kw: []), cause: NameNode(cause))"
        )]
    );
    for input in [
        "del x\n",
        "return 42\n",
        "yield\n",
        "raise\n",
        "raise ValueError(\"bad\")\n",
    ] {
        simple(input);
    }
}

#[gtest]
fn imports() {
    expect_that!(
        simple("import numpy as np, pandas as pd\n"),
        elements_are![eq(
            "ImportNode([AliasNode(numpy as np), AliasNode(pandas as pd)])"
        )]
    );
    expect_that!(
        simple("from math import sin, cos as cosine\n"),
        elements_are![eq("ImportFromNode(module: math, names: [AliasNode(sin), \
                          AliasNode(cos as cosine)], level: 0)")]
    );
    expect_that!(
        simple("from ..parent import item\n"),
        elements_are![eq(
            "ImportFromNode(module: parent, names: [AliasNode(item)], level: 2)"
        )]
    );
    expect_that!(
        simple("from package import *\n"),
        elements_are![eq(
            "ImportFromNode(module: package, names: [AliasNode(*)], level: 0)"
        )]
    );
    simple("import math\n");
    simple("import sys, os\n");
    simple("from . import local_mod\n");
}

#[gtest]
fn import_level_counts_whitespace_after_the_dots_as_in_dart() {
    expect_that!(
        simple("from . import local_mod\n"),
        elements_are![eq(
            "ImportFromNode(module: null, names: [AliasNode(local_mod)], level: 2)"
        )]
    );
}

#[gtest]
fn global_and_nonlocal() {
    expect_that!(
        simple("global x, y, z\n"),
        elements_are![eq("GlobalNode([x, y, z])")]
    );
    expect_that!(
        simple("nonlocal a, b\n"),
        elements_are![eq("NonlocalNode([a, b])")]
    );
    simple("global x\n");
}

#[gtest]
fn expression_statements() {
    expect_that!(
        simple("print(\"hello\")\n"),
        elements_are![eq(
            "ExprStatementNode(CallNode(NameNode(print), args: [ConstantNode(hello)], \
                          kw: []))"
        )]
    );
    simple("1 + 2\n");
}

// statements_test.dart: compound statements

fn line(input: &str) -> StatementNode {
    let g = PythonGrammar::new();
    let mut statements = value(&g.statement_line().end(), input);
    assert_eq!(statements.len(), 1, "one statement in {input:?}");
    statements.pop().unwrap()
}

#[gtest]
fn if_elif_else() {
    let StatementNode::If(node) = line("if x:\n  pass\nelif y:\n  pass\nelse:\n  break\n") else {
        panic!("expected an IfNode");
    };
    expect_that!(node.test.to_string(), eq("NameNode(x)"));
    let [StatementNode::If(elif)] = node.orelse.as_slice() else {
        panic!("expected the elif in orelse");
    };
    expect_that!(elif.test.to_string(), eq("NameNode(y)"));
    expect_that!(
        elif.orelse,
        elements_are![eq(&StatementNode::from(BreakNode))]
    );
    line("if x:\n  pass\n");
    line("if x:\n  pass\nelse:\n  pass\n");
}

#[gtest]
fn while_loop() {
    let StatementNode::While(node) =
        line("while count < 10:\n  count += 1\nelse:\n  print(\"done\")\n")
    else {
        panic!("expected a WhileNode");
    };
    expect_that!(node.orelse.len(), eq(1));
    line("while True:\n  pass\n");
}

#[gtest]
fn for_loop_and_async_for() {
    expect_that!(
        line("for k, v in items:\n  pass\nelse:\n  pass\n").to_string(),
        eq("ForNode(target: TupleNode([NameNode(k), NameNode(v)]), in: NameNode(items), body: 1)")
    );
    expect_that!(
        line("async for item in stream:\n  pass\n").to_string(),
        eq("AsyncForNode(target: NameNode(item), in: NameNode(stream), body: 1)")
    );
    line("for i in range(10):\n  pass\n");
}

#[gtest]
fn try_except_finally() {
    let StatementNode::Try(node) =
        line("try:\n  pass\nexcept (TypeError, ValueError) as err:\n  pass\n")
    else {
        panic!("expected a TryNode");
    };
    expect_that!(
        node.handlers[0].to_string(),
        eq(
            "ExceptHandlerNode(type: TupleNode([NameNode(TypeError), NameNode(ValueError)]), as: err)"
        )
    );
    let StatementNode::Try(node) = line("try:\n  pass\nfinally:\n  clean_up()\n") else {
        panic!("expected a TryNode");
    };
    expect_that!(node.finalbody.len(), eq(1));
    line("try:\n  pass\nexcept ValueError:\n  pass\n");
}

#[gtest]
fn try_except_star() {
    let StatementNode::TryStar(node) = line("try:\n  pass\nexcept* ExceptionGroup:\n  pass\n")
    else {
        panic!("expected a TryStarNode");
    };
    // Dart marks an `except*` handler by starting its name with `*`.
    expect_that!(
        node.handlers[0].to_string(),
        eq("ExceptHandlerNode(type: NameNode(ExceptionGroup), as: *)")
    );
}

#[gtest]
fn with_and_async_with() {
    expect_that!(
        line("with open(\"f\") as f:\n  data = f.read()\n").to_string(),
        eq(
            "WithNode(items: [WithItemNode(CallNode(NameNode(open), args: [ConstantNode(f)], kw: []) \
            as NameNode(f))], body: 1)"
        )
    );
    expect_that!(
        line("async with lock:\n  pass\n").to_string(),
        eq("AsyncWithNode(items: [WithItemNode(NameNode(lock) as null)], body: 1)")
    );
    line("with lock1, lock2:\n  pass\n");
}

#[gtest]
fn with_items_read_as_a_tuple_as_in_dart() {
    // An item's expression is a whole expression list, so it takes the comma and the next item.
    expect_that!(
        line("with lock1, lock2:\n  pass\n").to_string(),
        eq(
            "WithNode(items: [WithItemNode(TupleNode([NameNode(lock1), NameNode(lock2)]) as null)], \
            body: 1)"
        )
    );
}

#[gtest]
fn match_and_case() {
    let StatementNode::Match(node) =
        line("match shape:\n  case Point(x, y) if x > 0:\n    print(x)\n  case _:\n    pass\n")
    else {
        panic!("expected a MatchNode");
    };
    expect_that!(node.cases.len(), eq(2));
    expect_that!(
        node.cases[0].to_string(),
        eq(
            "MatchCaseNode(pattern: MatchClassNode(cls: NameNode(Point), patterns: \
            [MatchAsNode(pattern: null, as: x), MatchAsNode(pattern: null, as: y)]), \
            guard: CompareNode(NameNode(x), ops: [>], comps: [ConstantNode(0)]))"
        )
    );
    line("match x:\n  case 1:\n    pass\n  case 2:\n    pass\n");
}

#[gtest]
fn match_is_a_soft_keyword() {
    expect_that!(
        parse_python("match = 1\nmatch(x)\n")
            .unwrap()
            .body
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>(),
        elements_are![
            eq("AssignNode(targets: [NameNode(match)], value: ConstantNode(1))"),
            eq("ExprStatementNode(CallNode(NameNode(match), args: [NameNode(x)], kw: []))"),
        ]
    );
}

// statements_test.dart: starred assignment targets

#[gtest]
fn starred_target_on_left_side() {
    let g = PythonGrammar::new();
    expect_that!(
        value(&g, "head, *rest = items\n").body[0].to_string(),
        eq(
            "AssignNode(targets: [TupleNode([NameNode(head), StarredNode(*NameNode(rest))])], \
            value: NameNode(items))"
        )
    );
    accepts(
        &g,
        &[
            "*parts, tail = x.split(\".\")\n",
            "first, *middle, last = values\n",
        ],
    );
}

// statements_test.dart: assignment with comparison RHS

#[gtest]
fn equality_in_rhs_does_not_break_assignment() {
    let g = PythonGrammar::new();
    expect_that!(
        value(&g, "x = a == b\n").body[0].to_string(),
        eq(
            "AssignNode(targets: [NameNode(x)], value: CompareNode(NameNode(a), ops: [==], \
            comps: [NameNode(b)]))"
        )
    );
    accepts(
        &g,
        &["is_ok = result == \"ok\"\n", "flag = x is not None\n"],
    );
}

#[gtest]
fn equality_in_rhs_inside_function() {
    let g = PythonGrammar::new();
    accepts(&g, &["def foo():\n  c = b == \"adhoc\"\n  return c\n"]);
}

// statements_test.dart: try-except with else and subsequent statements

#[gtest]
fn try_except_else_at_module_level() {
    let g = PythonGrammar::new();
    let module = value(
        &g,
        "try:\n  x = 1\nexcept ValueError:\n  x = 2\nelse:\n  x = 3\n",
    );
    let [StatementNode::Try(node)] = module.body.as_slice() else {
        panic!("expected one TryNode");
    };
    expect_that!(node.orelse.len(), eq(1));
}

#[gtest]
fn try_except_followed_by_assignment_in_nested_function() {
    let g = PythonGrammar::new();
    let module = value(
        &g,
        "def foo():\n  try:\n    b = 1\n  except Exception:\n    b = 2\n  c = b == \"adhoc\"\n",
    );
    let [StatementNode::FunctionDef(foo)] = module.body.as_slice() else {
        panic!("expected one FunctionDefNode");
    };
    expect_that!(foo.body.len(), eq(2));
}

#[gtest]
fn try_except_else_followed_by_statements_in_function() {
    let g = PythonGrammar::new();
    let module = value(
        &g,
        "def foo():\n  try:\n    a = compute()\n  except ValueError:\n    a = default\n  \
         else:\n    process(a)\n  return a\n",
    );
    let [StatementNode::FunctionDef(foo)] = module.body.as_slice() else {
        panic!("expected one FunctionDefNode");
    };
    expect_that!(foo.body.len(), eq(2));
}

// statements_test.dart: indentation in suites

#[gtest]
fn simple_indentation() {
    let g = PythonGrammar::new();
    let module = value(&g, "def foo():\n  x = 1\n  y = 2\n");
    expect_that!(
        module.body[0].to_string(),
        eq("FunctionDefNode(name: foo, args: \
        ArgumentsNode(pos: [], defaults: []), body: 2)")
    );
}

#[gtest]
fn blank_lines_and_comments_within_indented_block() {
    let g = PythonGrammar::new();
    let module = value(&g, "def foo():\n  x = 1\n\n  # comment\n  y = 2\n");
    let [StatementNode::FunctionDef(foo)] = module.body.as_slice() else {
        panic!("expected one FunctionDefNode");
    };
    expect_that!(foo.body.len(), eq(2));
}

#[gtest]
fn nested_indentation_blocks() {
    let g = PythonGrammar::new();
    let module = value(&g, "if True:\n  if False:\n    pass\n  x = 1\n");
    let [StatementNode::If(outer)] = module.body.as_slice() else {
        panic!("expected one IfNode");
    };
    expect_that!(outer.body.len(), eq(2));
}

#[gtest]
fn inconsistent_indentation_fails() {
    let g = PythonGrammar::new();
    expect_true!(fails(
        &g.statement_line().end(),
        "if True:\n  x = 1\n    y = 2\n"
    ));
}

#[gtest]
fn dedent_returns_to_the_outer_block() {
    let g = PythonGrammar::new();
    let module = value(&g, "if a:\n    x = 1\ny = 2\n");
    expect_that!(module.body.len(), eq(2));
}
