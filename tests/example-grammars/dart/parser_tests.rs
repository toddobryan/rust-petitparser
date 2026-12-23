//! Dart's `test/dart/grammar/{lexical,types,patterns,expressions,statements,declarations}_test.dart`,
//! `linter_test.dart` and `file_test.dart`. Where Dart only checks that an input parses, some tests
//! here also check the tree.

use std::fmt::Debug;
use std::rc::Rc;

use googletest::prelude::*;
use rust_petitparser::prelude::*;

use super::ast::*;
use super::parser::{DartGrammarDefinition, parse_dart};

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

/// Checks that `input` parses up to `position`, as Dart's `isSuccess(input, position:)` does on
/// a parser without `end()`.
fn accepts_up_to<T: Debug + 'static>(parser: &impl Parser<T>, input: &str, position: usize) {
    let success = parser
        .parse(input)
        .unwrap_or_else(|e| panic!("expected success for {input:?}, got {e}"));
    assert_eq!(success.position(), position, "slow path for {input:?}");
    let end = parser.fast_parse_on(&Context::new(input, 0));
    assert_eq!(end, Some(position), "fast path for {input:?}");
}

/// Checks that each of `inputs` fails, as Dart's `isFailure` does, on both paths.
fn rejects<T: Debug + 'static>(parser: &impl Parser<T>, inputs: &[&str]) {
    for input in inputs {
        assert!(
            parser.parse(input).is_err(),
            "expected failure for {input:?}"
        );
        assert_eq!(
            parser.fast_parse_on(&Context::new(input, 0)),
            None,
            "fast path for {input:?}"
        );
    }
}

// ---------------------------------------------------------------------------
// lexical_test.dart
// ---------------------------------------------------------------------------

mod lexical {
    use super::*;

    #[gtest]
    fn whitespace_and_comments() {
        let g = DartGrammarDefinition::new();
        let whitespace = g.hidden_whitespace().end();
        // simple whitespace
        accepts(&whitespace, &[" ", "\t", "\n", "\r\n", "   \t\r\n  "]);
        // single line comment
        accepts(&whitespace, &["// simple\n", "/// doc comment\n", "//\n"]);
        // multi line comment
        accepts(
            &whitespace,
            &[
                "/* simple */",
                "/** doc */",
                "/* multi\nline */",
                "/* outer /* inner */ */",
                "/* outer /* middle /* inner */ */ end */",
            ],
        );
        // mixed whitespace and comments
        accepts(&whitespace, &["  // comment\n  /* block */ \t\n"]);
        // invalid comment
        rejects(&whitespace, &["/* unclosed", "/* unclosed /* inner */"]);
    }

    #[gtest]
    fn identifiers() {
        let g = DartGrammarDefinition::new();
        let identifier = g.identifier().end();
        // valid identifiers
        accepts(
            &identifier,
            &[
                "a",
                "z",
                "A",
                "Z",
                "_",
                "__",
                "$",
                "$foo",
                "foo$bar",
                "camelCase",
                "PascalCase",
                "snake_case",
                "_private",
                "ident123",
            ],
        );
        // identifiers starting with keyword prefixes
        accepts(
            &identifier,
            &[
                "nullLiteral",
                "variable",
                "finallyDone",
                "classNames",
                "assertValid",
                "defaultSettings",
                "importPath",
                "isDone",
                "asString",
            ],
        );
        // reserved keywords rejected as identifiers
        rejects(
            &identifier,
            &[
                "class", "var", "final", "void", "null", "true", "false", "if", "else", "return",
            ],
        );
        // invalid identifier starts
        rejects(&identifier, &["123", "1abc", "@foo", "#foo"]);
    }

    #[gtest]
    fn numeric_literals() {
        let g = DartGrammarDefinition::new();
        let number = g.numeric_literal().end();
        // integer decimals
        accepts(
            &number,
            &["0", "1", "42", "1000000", "1_000_000", "12_34_56"],
        );
        // hexadecimal integers
        accepts(
            &number,
            &["0x0", "0x123", "0xCAFE", "0xcafe", "0XDEAD_BEEF"],
        );
        rejects(&number, &["0x", "0xGHI"]);
        // doubles
        accepts(
            &number,
            &[
                "0.0",
                "3.14159",
                "1_000.50_001",
                ".5",
                ".1234",
                "1e5",
                "1E5",
                "1.2e3",
                "1.2E-3",
                ".5e+2",
            ],
        );
    }

    #[gtest]
    fn numeric_literal_values() {
        let g = DartGrammarDefinition::new();
        let number = g.numeric_literal().end();
        expect_that!(
            value(&number, "1_000_000"),
            eq(&ExpressionNode::from(IntegerLiteralNode {
                value: 1_000_000
            }))
        );
        expect_that!(
            value(&number, "0XDEAD_BEEF"),
            eq(&ExpressionNode::from(IntegerLiteralNode {
                value: 0xDEAD_BEEF
            }))
        );
        expect_that!(
            value(&number, "1_000.50_001"),
            eq(&ExpressionNode::from(DoubleLiteralNode {
                value: 1000.50001
            }))
        );
        expect_that!(
            value(&number, ".5e+2"),
            eq(&ExpressionNode::from(DoubleLiteralNode { value: 50.0 }))
        );
        // An exponent makes a double, even without a `.`.
        expect_that!(
            value(&number, "1e5"),
            eq(&ExpressionNode::from(DoubleLiteralNode { value: 1e5 }))
        );
    }

    #[gtest]
    fn boolean_and_null_literals() {
        let g = DartGrammarDefinition::new();
        let literal = g.literal().end();
        accepts(&literal, &["true", "false", "null"]);
    }

    #[gtest]
    fn symbol_literals() {
        let g = DartGrammarDefinition::new();
        let symbol = g.symbol_literal().end();
        // identifier symbols
        accepts(&symbol, &["#foo", "#_bar", "#$baz", "#camelCase"]);
        // operator symbols
        accepts(
            &symbol,
            &[
                "#+", "#-", "#*", "#/", "#~/", "#%", "#==", "#[]", "#[]=", "#<", "#<=", "#>",
                "#>=", "#&", "#|", "#^", "#~", "#<<", "#>>", "#>>>",
            ],
        );
        // invalid symbols
        rejects(&symbol, &["#", "#123"]);
    }

    #[gtest]
    fn string_literals() {
        let g = DartGrammarDefinition::new();
        let string = g.string_literal().end();
        // single-line single-quoted
        accepts(
            &string,
            &[
                "''",
                "'hello'",
                "'hello world'",
                r"'escaped \' quote'",
                r"'newline \n test'",
                r"'\\'",
                r"'a\\b'",
            ],
        );
        // single-line double-quoted
        accepts(
            &string,
            &[
                r#""""#,
                r#""hello""#,
                r#""hello world""#,
                r#""escaped \" quote""#,
                r#""\\""#,
                r#""a\\b""#,
            ],
        );
        // multi-line strings
        accepts(
            &string,
            &[
                "''''''",
                r#""""""""#,
                "'''first line\nsecond line'''",
                "\"\"\"multi\r\nline\r\nstring\"\"\"",
            ],
        );
        // raw strings
        accepts(
            &string,
            &[
                "r'raw'",
                r#"r"raw""#,
                r"r'no \n escape'",
                r#"r"no \t escape""#,
                r"r'no $interp'",
                "r'''raw multi'''",
                r#"r"""raw multi""""#,
            ],
        );
        // string interpolation
        accepts(
            &string,
            &[
                r#""$name""#,
                r#""hello $name""#,
                r#""${1 + 2}""#,
                r#""prefix ${user.name} suffix""#,
                r"'$a and $b'",
                r"'nested ${1 + int.parse('2')}'",
                r#""price is $50""#,
                "'''\n${1 + 2}\n'''",
                "\"\"\"\n${foo.bar}\n\"\"\"",
                "'''cost is $50 and ${count} items'''",
                r#""""he said "hi" and $name answered""""#,
                "'''it's working and $name answered'''",
                "'''\n${list.map((e) => '''<tr>${e}</tr>''').join()}\n'''",
            ],
        );
        // adjacent strings
        accepts(
            &string,
            &["'hello ' 'world'", r#""a" "b" "c""#, r"'hello ' '$name'"],
        );
    }

    // Dart's "token helper rejects invalid token input" checks that `token(123)` throws: its
    // `token` takes a `String` or a `Parser` as an `Object`. Ours are typed, so there's nothing to
    // check.
}

// ---------------------------------------------------------------------------
// types_test.dart
// ---------------------------------------------------------------------------

mod types {
    use super::*;

    #[gtest]
    fn named_types() {
        let g = DartGrammarDefinition::new();
        let r#type = g.dart_type().end();
        // primitive and built-in types
        accepts(
            &r#type,
            &[
                "int", "double", "num", "bool", "String", "void", "dynamic", "Never", "Null",
                "Object",
            ],
        );
        // qualified types
        accepts(&r#type, &["prefix.MyClass", "dart.core.String"]);
    }

    #[gtest]
    fn nullable_types() {
        let g = DartGrammarDefinition::new();
        let r#type = g.dart_type().end();
        // simple nullables
        accepts(&r#type, &["int?", "String?", "dynamic?", "prefix.MyClass?"]);
        // nested generic nullables
        accepts(
            &r#type,
            &["List<int>?", "List<int?>", "Map<String?, List<int?>?>?"],
        );
    }

    #[gtest]
    fn type_test_type() {
        let g = DartGrammarDefinition::new();
        let test_type = g.type_test_type().end();
        let unended = g.type_test_type();
        // non-nullable types succeed fully
        accepts(
            &test_type,
            &[
                "int",
                "List<int?>",
                "Function(int)",
                "void Function(int?)",
                "(int?, String)",
            ],
        );
        accepts_up_to(&unended, "(int, String)?,", 14);
        // does not consume top-level ?
        rejects(&test_type, &["int?"]);
        accepts_up_to(&unended, "int?", 3);
        accepts_up_to(&unended, "(int, String)?", 13);
    }

    #[gtest]
    fn generics() {
        let g = DartGrammarDefinition::new();
        let r#type = g.dart_type().end();
        accepts(
            &r#type,
            &[
                "List<int>",
                "Map<String, int>",
                "Map<String, List<int>>",
                "Future<void>",
                "Stream<List<Map<String, dynamic>>>",
            ],
        );
    }

    #[gtest]
    fn record_types() {
        let g = DartGrammarDefinition::new();
        let r#type = g.dart_type().end();
        // empty record type
        accepts(&r#type, &["()", "()?"]);
        // positional only
        accepts(
            &r#type,
            &[
                "(int,)",
                "(int, String)",
                "(int, String, bool)",
                "(int a, String b)",
                "(int, String)?",
            ],
        );
        // named only
        accepts(
            &r#type,
            &[
                "({int a})",
                "({int a, String b})",
                "({int a, String b,})",
                "({int a, String b})?",
            ],
        );
        // mixed positional and named
        accepts(
            &r#type,
            &[
                "(int, {String b})",
                "(int a, {String b})",
                "(int, double, {String name, bool flag})",
                "(int, {String b,})",
            ],
        );
        // nested record types
        accepts(
            &r#type,
            &["((int, int), String)", "({(int, String) pair, bool flag})"],
        );
    }

    #[gtest]
    fn function_types() {
        let g = DartGrammarDefinition::new();
        let r#type = g.dart_type().end();
        // standalone function types
        accepts(
            &r#type,
            &[
                "Function()",
                "Function()?",
                "Function(int)",
                "Function(int, [String])",
                "Function(int, {String name})",
            ],
        );
        // function types with return type
        accepts(
            &r#type,
            &[
                "void Function()",
                "int Function(String)",
                "int Function(String, [int])",
                "int Function(String, [int])?",
                "void Function(String, {bool flag})",
                "void Function(String, {required bool flag})",
            ],
        );
        // generic function types
        accepts(
            &r#type,
            &[
                "T Function<T>(T)",
                "R Function<T, R>(T)",
                "T Function<T extends Object>(T)",
            ],
        );
        // higher order function types
        accepts(
            &r#type,
            &[
                "void Function(void Function())",
                "int Function(int) Function(String)",
            ],
        );
    }

    #[gtest]
    fn type_parameters_declaration() {
        let g = DartGrammarDefinition::new();
        let type_parameters = g.type_parameters().end();
        // single parameter
        accepts(
            &type_parameters,
            &["<T>", "<T extends Object>", "<T extends Comparable<T>>"],
        );
        // multiple parameters
        accepts(&type_parameters, &["<T, R>", "<K, V extends List<K>>"]);
    }

    #[gtest]
    fn parameters_with_metadata_annotations() {
        let g = DartGrammarDefinition::new();
        let parameters = g.formal_parameters().end();
        accepts(
            &parameters,
            &[
                "(@isTest int x)",
                "(@foo @bar String s)",
                "({@required @deprecated int? x})",
                r#"(@Deprecated("Debug only") @doNotSubmit bool solo = false)"#,
                r#"(Object? desc, FutureOr<dynamic> Function() body, {@Deprecated("msg") @doNotSubmit bool solo = false})"#,
                "([@deprecated int count = 0])",
            ],
        );
    }

    /// The only parameter of `input`.
    fn only_parameter(input: &str) -> ParameterNode {
        let g = DartGrammarDefinition::new();
        let mut parameters = value(&g.formal_parameters().end(), input);
        assert_eq!(parameters.len(), 1, "parameters of {input:?}");
        parameters.remove(0)
    }

    #[gtest]
    fn function_typed_parameter_with_metadata_annotations() {
        let parameter = only_parameter("(@meta void cb())");
        expect_true!(matches!(parameter, ParameterNode::FunctionTyped(_)));
        expect_that!(parameter.name(), eq("cb"));
        expect_that!(parameter.metadata(), len(eq(1)));
        let parameter = only_parameter("(@foo @bar int Function() cb)");
        expect_that!(parameter.metadata(), len(eq(2)));
    }

    #[gtest]
    fn optional_positional_parameter_defaults() {
        let parameter = only_parameter("([int x = 42])");
        expect_true!(matches!(parameter, ParameterNode::Simple(_)));
        expect_that!(parameter.name(), eq("x"));
        expect_true!(matches!(
            parameter.default_value().as_deref(),
            Some(ExpressionNode::IntegerLiteral(_))
        ));
        let parameter = only_parameter("([void cb() = defaultCallback])");
        expect_true!(matches!(parameter, ParameterNode::FunctionTyped(_)));
        expect_that!(parameter.name(), eq("cb"));
        expect_true!(matches!(
            parameter.default_value().as_deref(),
            Some(ExpressionNode::Identifier(_))
        ));
    }

    #[gtest]
    fn parameter_flags() {
        let g = DartGrammarDefinition::new();
        let parameters = value(
            &g.formal_parameters().end(),
            "(final int a, var b, this.c, super.d, int? Function()? e)",
        );
        let flags: Vec<(bool, bool, bool, bool)> = parameters
            .iter()
            .map(|p| (*p.is_final(), *p.is_var(), *p.is_this(), *p.is_super()))
            .collect();
        expect_that!(
            flags,
            elements_are![
                eq(&(true, false, false, false)),
                eq(&(false, true, false, false)),
                eq(&(false, false, true, false)),
                eq(&(false, false, false, true)),
                eq(&(false, false, false, false)),
            ]
        );
        let types: Vec<Option<String>> = parameters
            .iter()
            .map(|p| p.r#type().as_ref().map(|t| t.to_string()))
            .collect();
        expect_that!(types[0], some(eq("NamedTypeNode(int)")));
        expect_that!(types[1], none());
        let nullable = parameters[4].r#type().as_ref().map(TypeNode::is_nullable);
        expect_that!(nullable, some(eq(true)));
    }

    #[gtest]
    fn nullable_type_values() {
        let g = DartGrammarDefinition::new();
        let r#type = g.dart_type().end();
        for (input, nullable) in [
            ("int", false),
            ("int?", true),
            ("(int, String)?", true),
            ("Function()", false),
            ("Function()?", true),
            ("List<int?>", false),
        ] {
            expect_that!(value(&r#type, input).is_nullable(), eq(nullable), "{input}");
        }
    }

    #[gtest]
    fn named_function_typed_parameter_defaults() {
        let parameter = only_parameter("({void cb() = defaultCallback})");
        expect_true!(matches!(parameter, ParameterNode::FunctionTyped(_)));
        expect_that!(parameter.name(), eq("cb"));
        expect_true!(*parameter.is_named());
        expect_true!(matches!(
            parameter.default_value().as_deref(),
            Some(ExpressionNode::Identifier(_))
        ));
        let parameter = only_parameter("({void cb(): defaultCallback})");
        expect_true!(matches!(parameter, ParameterNode::FunctionTyped(_)));
        expect_that!(parameter.name(), eq("cb"));
        expect_true!(matches!(
            parameter.default_value().as_deref(),
            Some(ExpressionNode::Identifier(_))
        ));
        let parameter = only_parameter("({@meta required void cb() = defaultCallback})");
        expect_true!(matches!(parameter, ParameterNode::FunctionTyped(_)));
        expect_that!(parameter.metadata(), len(eq(1)));
        expect_true!(*parameter.is_required());
    }
}

// ---------------------------------------------------------------------------
// patterns_test.dart
// ---------------------------------------------------------------------------

mod patterns {
    use super::*;

    #[gtest]
    fn constant_patterns() {
        let g = DartGrammarDefinition::new();
        let pattern = g.dart_pattern().end();
        // literals as patterns
        accepts(
            &pattern,
            &[
                "1", "-1", "3.14", r#""str""#, "true", "false", "null", "#sym",
            ],
        );
        // const parenthesized expressions
        accepts(&pattern, &["const (1 + 2)", "const [1, 2]"]);
        // identifier and qualified constants
        accepts(&pattern, &["Color.red", "MyClass.constantField"]);
    }

    #[gtest]
    fn variable_and_wildcard_patterns() {
        let g = DartGrammarDefinition::new();
        let pattern = g.dart_pattern().end();
        // variable declarations
        accepts(
            &pattern,
            &[
                "var x",
                "final x",
                "int x",
                "final int x",
                "final List<String> list",
                "_Reference reference",
                "_privateVar",
            ],
        );
        // wildcards
        accepts(&pattern, &["_", "var _", "final _", "int _"]);
    }

    #[gtest]
    fn relational_patterns() {
        let g = DartGrammarDefinition::new();
        let pattern = g.dart_pattern().end();
        accepts(
            &pattern,
            &[
                "> 5",
                ">= 0",
                "< 100",
                "<= -1",
                "== 0",
                "!= null",
                r#"== "target""#,
            ],
        );
    }

    #[gtest]
    fn logical_patterns() {
        let g = DartGrammarDefinition::new();
        let pattern = g.dart_pattern().end();
        // logical OR (||)
        accepts(&pattern, &["1 || 2", "1 || 2 || 3", "var a || var b"]);
        // logical AND (&&)
        accepts(&pattern, &["> 0 && < 10", "int _ && != 0", "int a && > 5"]);
    }

    #[gtest]
    fn logical_patterns_are_left_associative() {
        let g = DartGrammarDefinition::new();
        let pattern = value(&g.dart_pattern().end(), "1 || 2 || 3");
        let PatternNode::Logical(node) = pattern else {
            panic!("expected a logical pattern, got {pattern:?}");
        };
        expect_true!(matches!(*node.left, PatternNode::Logical(_)));
        expect_true!(matches!(*node.right, PatternNode::Constant(_)));
    }

    #[gtest]
    fn unary_patterns() {
        let g = DartGrammarDefinition::new();
        let pattern = g.dart_pattern().end();
        // cast pattern (as)
        accepts(&pattern, &["var x as int", "_ as String"]);
        // null-check pattern (?)
        accepts(&pattern, &["var x?", "final int x?", "_?"]);
        // null-assert pattern (!)
        accepts(&pattern, &["var x!", "final int x!", "_!"]);
    }

    #[gtest]
    fn list_patterns() {
        let g = DartGrammarDefinition::new();
        let pattern = g.dart_pattern().end();
        // empty and simple lists
        accepts(
            &pattern,
            &["[]", "[a]", "[a, b]", "[var a, final b]", "<int>[1, 2]"],
        );
        // rest element (...)
        accepts(
            &pattern,
            &[
                "[...]",
                "[...rest]",
                "[...var rest]",
                "[1, 2, ...]",
                "[1, ...rest, 4]",
            ],
        );
    }

    #[gtest]
    fn map_patterns() {
        let g = DartGrammarDefinition::new();
        let pattern = g.dart_pattern().end();
        accepts(
            &pattern,
            &[
                "{}",
                r#"{"a": 1}"#,
                r#"{"a": var x, "b": 2}"#,
                r#"<String, int>{"a": 1}"#,
            ],
        );
    }

    #[gtest]
    fn record_patterns() {
        let g = DartGrammarDefinition::new();
        let pattern = g.dart_pattern().end();
        // positional fields
        accepts(&pattern, &["(a, b)", "(var a, final b)", "(1, 2)"]);
        // named fields
        accepts(&pattern, &["(a: 1, b: 2)", "(x: var a, y: var b)"]);
        // inferred field names (:var x)
        accepts(&pattern, &["(:var x, :final y)"]);
        // mixed positional and named
        accepts(&pattern, &["(1, b: 2)", "(var x, y: 2)"]);
    }

    #[gtest]
    fn object_patterns() {
        let g = DartGrammarDefinition::new();
        let pattern = g.dart_pattern().end();
        accepts(
            &pattern,
            &[
                "Point(x: 1, y: 2)",
                "Point(x: var x, y: var y)",
                "Point(:var x, :var y)",
                "Rect(topLeft: Point(x: 0, y: 0))",
            ],
        );
    }

    #[gtest]
    fn parenthesized_patterns() {
        let g = DartGrammarDefinition::new();
        let pattern = value(&g.dart_pattern().end(), "(var x)");
        let PatternNode::Parenthesized(node) = pattern else {
            panic!("expected a parenthesized pattern, got {pattern:?}");
        };
        expect_true!(matches!(*node.pattern, PatternNode::Variable(_)));
    }
}

// ---------------------------------------------------------------------------
// statements_test.dart
// ---------------------------------------------------------------------------

mod statements {
    use super::*;

    #[gtest]
    fn blocks_and_empty_statements() {
        let g = DartGrammarDefinition::new();
        let statement = g.statement().end();
        // empty block and empty statement
        accepts(&statement, &[";", "{}", "{ ; ; }"]);
        // block with statements
        accepts(&statement, &["{ int a = 1; int b = 2; print(a + b); }"]);
    }

    #[gtest]
    fn variable_declaration_statements() {
        let g = DartGrammarDefinition::new();
        let statement = g.statement().end();
        // simple variables
        accepts(
            &statement,
            &[
                "var a = 1;",
                "final a = 1;",
                "const a = 1;",
                "int a = 1;",
                "int a;",
                "int a = 1, b = 2, c;",
                "late int a;",
                "late final int a;",
                "var f = () => 42;",
                "final int Function(int) addOne = (x) => x + 1;",
                "String Function(String) fn = (s) => s.toUpperCase();",
            ],
        );
        // pattern variable declarations
        accepts(
            &statement,
            &[
                "var (a, b) = pair;",
                "final [x, y] = list;",
                r#"final {"a": val} = map;"#,
                "var Point(:x, :y) = point;",
            ],
        );
    }

    #[gtest]
    fn if_statements() {
        let g = DartGrammarDefinition::new();
        let statement = g.statement().end();
        // simple if and if-else
        accepts(
            &statement,
            &[
                "if (flag) doSomething();",
                "if (flag) { doSomething(); }",
                "if (flag) a(); else b();",
                "if (a) 1; else if (b) 2; else 3;",
            ],
        );
        // if-case pattern matching
        accepts(
            &statement,
            &[
                "if (x case int y) print(y);",
                "if (x case int y when y > 0) print(y);",
                r#"if (pair case (var a, var b)) print(a + b); else print("no");"#,
            ],
        );
    }

    #[gtest]
    fn switch_statements() {
        let g = DartGrammarDefinition::new();
        let statement = g.statement().end();
        accepts(
            &statement,
            &[
                "switch (x) {}",
                "switch (x) { case 1: break; }",
                "switch (x) { case 1: print(1); break; default: break; }",
                "switch (x) { case int y when y > 0: print(y); break; }",
                "switch (x) { case Color.red when active: break; }",
                "switch (x) { label: case 1: break; }",
            ],
        );
    }

    #[gtest]
    fn loops() {
        let g = DartGrammarDefinition::new();
        let statement = g.statement().end();
        // while and do-while
        accepts(
            &statement,
            &[
                "while (true) ;",
                "while (cond) { step(); }",
                "do ; while (cond);",
                "do { step(); } while (cond);",
            ],
        );
        // classic for loops
        accepts(
            &statement,
            &[
                "for (;;) ;",
                "for (int i = 0; i < 10; i++) print(i);",
                "for (var i = 0, j = 10; i < j; i++, j--) {}",
                "for (var node = event.target as Node?; node != null; node = null) {}",
            ],
        );
        // for-in loops
        accepts(
            &statement,
            &[
                "for (var x in items) print(x);",
                "for (final String s in strings) print(s);",
                "for (x in items) print(x);",
                "await for (var event in stream) print(event);",
            ],
        );
        // pattern for-in loops
        accepts(
            &statement,
            &[
                "for (final (a, b) in pairs) print(a);",
                "for (var [first, ...rest] in lists) print(first);",
            ],
        );
    }

    #[gtest]
    fn try_catch_finally() {
        let g = DartGrammarDefinition::new();
        let statement = g.statement().end();
        accepts(
            &statement,
            &[
                "try {} catch (e) {}",
                "try {} catch (e, stack) {}",
                "try {} on Exception {}",
                "try {} on FormatException catch (e) {}",
                "try {} finally {}",
                "try {} catch (e) {} finally {}",
                "try {} on Exception catch (e) {} finally {}",
            ],
        );
    }

    #[gtest]
    fn control_flow_jumps() {
        let g = DartGrammarDefinition::new();
        let statement = g.statement().end();
        // return, break, continue, rethrow
        accepts(
            &statement,
            &[
                "return;",
                "return 42;",
                "break;",
                "break myLoop;",
                "continue;",
                "continue myLoop;",
                "rethrow;",
            ],
        );
        // yield and yield*
        accepts(&statement, &["yield 1;", "yield* stream;"]);
        // assert statement
        accepts(
            &statement,
            &[
                "assert(cond);",
                r#"assert(cond, "message");"#,
                r#"assert(cond, () => "computed message");"#,
            ],
        );
    }

    #[gtest]
    fn local_functions() {
        let g = DartGrammarDefinition::new();
        let statement = g.statement().end();
        // local function declarations
        accepts(
            &statement,
            &[
                "void foo() {}",
                "int add(int a, int b) => a + b;",
                "Iterable<int> count() sync* { yield 1; }",
                "Future<void> run() async { await null; }",
                "Stream<int> events() async* { yield 1; }",
                "T identity<T>(T val) => val;",
                "bar() { return 42; }",
                "int get answer => 42;",
                "set value(int v) {}",
                "void greet(String name, [int times = 1]) { print(name); }",
                "void log({required String msg, bool verbose = false}) {}",
            ],
        );
        // nested local functions in blocks
        accepts(
            &statement,
            &["{\n  int outer() {\n    int inner() => 1;\n    return inner();\n  }\n}"],
        );
        // labeled statements
        accepts(&statement, &["outer: while (true) { break outer; }"]);
    }
}

// ---------------------------------------------------------------------------
// expressions_test.dart
// ---------------------------------------------------------------------------

mod expressions {
    use super::*;

    #[gtest]
    fn primary_and_literals() {
        let g = DartGrammarDefinition::new();
        let expression = g.expression().end();
        // literals
        accepts(
            &expression,
            &["1", "1.5", r#""hello""#, "true", "false", "null", "#sym"],
        );
        // keywords
        accepts(&expression, &["this", "super"]);
        // identifiers
        accepts(&expression, &["x", "fooBar", "_private"]);
    }

    #[gtest]
    fn prefix_operators() {
        let g = DartGrammarDefinition::new();
        let expression = g.expression().end();
        // arithmetic & logical prefix
        accepts(&expression, &["-a", "!a", "~a", "++a"]);
        let node = value(&expression, "--a");
        let ExpressionNode::Unary(node) = node else {
            panic!("expected a unary expression, got {node:?}");
        };
        expect_that!(node.operator, eq("--"));
        expect_true!(matches!(*node.operand, ExpressionNode::Identifier(_)));
        // await and throw
        accepts(
            &expression,
            &["await a", "throw a", r#"throw Exception("err")"#],
        );
    }

    #[gtest]
    fn postfix_and_selectors() {
        let g = DartGrammarDefinition::new();
        let expression = g.expression().end();
        // increment & null-assert
        accepts(&expression, &["a++", "a--", "a!"]);
        // property access
        accepts(&expression, &["a.b", "a?.b", "a.b.c", "a?.b?.c", "Foo.new"]);
        // indexing
        accepts(&expression, &["a[0]", "a[i + 1]", "a?[0]", "a[0][1]"]);
        // invocations
        accepts(
            &expression,
            &[
                "a()",
                "a(1)",
                "a(1, 2)",
                "a(x: 1, y: 2)",
                r#"a(1, name: "val")"#,
                "a<int>()",
                "a<int, String>(1, b: 2)",
                "a.b().c()",
            ],
        );
    }

    #[gtest]
    fn binary_operators() {
        let g = DartGrammarDefinition::new();
        let expression = g.expression().end();
        // multiplicative & additive
        accepts(
            &expression,
            &[
                "a * b",
                "a / b",
                "a ~/ b",
                "a % b",
                "a + b",
                "a - b",
                "a + b * c",
                "(a + b) * c",
            ],
        );
        // shift operators
        accepts(&expression, &["a << 2", "a >> 2", "a >>> 2"]);
        // relational and type test
        accepts(
            &expression,
            &[
                "a < b",
                "a <= b",
                "a > b",
                "a >= b",
                "a is int",
                "a is List<int?>",
                "a is! String",
                "a is! List<String?>",
                "a as double",
                "a as List<double?>",
            ],
        );
        rejects(&expression, &["a is int?", "a is! String?", "a as double?"]);
        // equality and bitwise
        accepts(&expression, &["a == b", "a & b", "a ^ b", "a | b"]);
        let node = value(&expression, "a != b");
        let ExpressionNode::Binary(node) = node else {
            panic!("expected a binary expression, got {node:?}");
        };
        expect_that!(node.operator, eq("!="));
        expect_true!(matches!(*node.left, ExpressionNode::Identifier(_)));
        expect_true!(matches!(*node.right, ExpressionNode::Identifier(_)));
        // logical operators
        accepts(&expression, &["a && b", "a || b", "a && b || c && d"]);
        // if-null and conditional
        accepts(
            &expression,
            &[
                "a ?? b",
                "a ?? b ?? c",
                "a ? b : c",
                "a ? b ? c : d : e",
                "a is int ? b : c",
                "a is! int ? b : c",
                "a as int ? b : c",
            ],
        );
        // assignments
        accepts(
            &expression,
            &[
                "a = 1", "a += 1", "a -= 1", "a *= 2", "a /= 2", "a ~/= 2", "a %= 2", "a <<= 1",
                "a >>= 1", "a >>>= 1", "a &= 1", "a ^= 1", "a |= 1", "a ??= 1",
            ],
        );
    }

    #[gtest]
    fn precedence_and_associativity() {
        let g = DartGrammarDefinition::new();
        let expression = g.expression().end();
        let shown = |input| value(&expression, input).to_string();
        expect_that!(
            shown("a + b * c"),
            eq(
                "BinaryExpressionNode(IdentifierNode(a) + BinaryExpressionNode(IdentifierNode(b) * IdentifierNode(c)))"
            )
        );
        expect_that!(
            shown("a - b - c"),
            eq(
                "BinaryExpressionNode(BinaryExpressionNode(IdentifierNode(a) - IdentifierNode(b)) - IdentifierNode(c))"
            )
        );
        expect_that!(
            shown("a ?? b ?? c"),
            eq(
                "IfNullExpressionNode(IdentifierNode(a) ?? IfNullExpressionNode(IdentifierNode(b) ?? IdentifierNode(c)))"
            )
        );
    }

    #[gtest]
    fn cascade_expressions() {
        let g = DartGrammarDefinition::new();
        let expression = g.expression().end();
        accepts(
            &expression,
            &["a..b()", "a..b = 1..c = 2", "a..[0] = 1", "a?..b()..c = 1"],
        );
    }

    #[gtest]
    fn collection_literals() {
        let g = DartGrammarDefinition::new();
        let expression = g.expression().end();
        // lists
        accepts(
            &expression,
            &[
                "[]",
                "[1]",
                "[1, 2, 3]",
                "[1, 2, 3,]",
                "<int>[1, 2]",
                "const [1, 2]",
            ],
        );
        // sets and maps
        accepts(
            &expression,
            &[
                "{}",
                "{1, 2, 3}",
                r#"{"a": 1, "b": 2}"#,
                "<int>{1, 2}",
                r#"<String, int>{"a": 1}"#,
                r#"const {"a": 1}"#,
            ],
        );
        // control flow in collections
        accepts(
            &expression,
            &[
                "[...a]",
                "[...?a]",
                "[if (x) 1]",
                "[if (x) 1 else 2]",
                "[if (x case int y) y]",
                "[if (x case int y when y > 0) y else 0]",
                "[for (var x in list) x]",
                "[for (final (a, b) in pairs) a + b]",
                "[for (var i = 0; i < n.values.length; i++) {'key': n.keys[i], 'value': n.values[i]}]",
                "[for (var i = 0; i < 10; i++) i]",
                "[for (int i = 0, j = 10; i < j; i++, j--) i + j]",
                "[for (;;) 1]",
                "[for (; i < 10; i++) i]",
                "<String, dynamic>{for (var i = 0; i < n.values.length; i++) n.keys[i]: n.values[i]}",
                "[?a, ?b]",
                "{?k: ?v}",
            ],
        );
    }

    #[gtest]
    fn record_literals() {
        let g = DartGrammarDefinition::new();
        let expression = g.expression().end();
        // empty and positional
        accepts(
            &expression,
            &["()", "(1,)", "(1, 2)", "(1, 2, 3)", "const (1, 2)"],
        );
        // named and mixed
        accepts(
            &expression,
            &["(a: 1)", "(a: 1, b: 2)", "(1, b: 2)", "(1, a: 2, 3, b: 4)"],
        );
    }

    #[gtest]
    fn parenthesized_expression_or_record() {
        let g = DartGrammarDefinition::new();
        let expression = g.expression().end();
        expect_true!(matches!(
            value(&expression, "(1)"),
            ExpressionNode::Parenthesized(_)
        ));
        expect_true!(matches!(
            value(&expression, "(1,)"),
            ExpressionNode::RecordLiteral(_)
        ));
        expect_true!(matches!(
            value(&expression, "(a: 1)"),
            ExpressionNode::RecordLiteral(_)
        ));
        expect_true!(matches!(
            value(&expression, "const (1)"),
            ExpressionNode::RecordLiteral(_)
        ));
    }

    #[gtest]
    fn switch_expressions() {
        let g = DartGrammarDefinition::new();
        let expression = g.expression().end();
        // simple switch expression
        accepts(
            &expression,
            &[
                r#"switch (x) { 1 => "one", _ => "other" }"#,
                r#"switch (x) { 1 => "one", 2 => "two", _ => "many", }"#,
            ],
        );
        // switch expression with pattern and when guard
        accepts(
            &expression,
            &[
                r#"switch (x) { int y when y > 0 => "pos", _ => "zero or neg" }"#,
                r#"switch (point) { Point(x: 0, y: 0) => "origin", _ => "point" }"#,
            ],
        );
    }

    #[gtest]
    fn function_expressions() {
        let g = DartGrammarDefinition::new();
        let expression = g.expression().end();
        // arrow closures
        accepts(
            &expression,
            &[
                "() => 42",
                "(x) => x + 1",
                "(x, y) => x + y",
                r#"(int x, {String y = ""}) => x"#,
                "() async => await fetch()",
            ],
        );
        // block closures
        accepts(
            &expression,
            &[
                "() { return 42; }",
                "(x) { if (x > 0) return x; return -x; }",
            ],
        );
    }

    #[gtest]
    fn constructor_invocations() {
        let g = DartGrammarDefinition::new();
        let expression = g.expression().end();
        // new and const
        accepts(
            &expression,
            &[
                "new Point(1, 2)",
                "const Point(1, 2)",
                "const Point.origin()",
                "new List<int>.filled(5, 0)",
            ],
        );
        // constructor invocations without new or const
        accepts(
            &expression,
            &[
                "Point(1, 2)",
                "Point.origin()",
                "Map<Variable, Node>.identity()",
                "List<int>.filled(5, 0)",
            ],
        );
    }
}

// ---------------------------------------------------------------------------
// declarations_test.dart
// ---------------------------------------------------------------------------

mod declarations {
    use super::*;

    #[gtest]
    fn library_directives() {
        let g = DartGrammarDefinition::new();
        let library = g.library_directive().end();
        accepts(
            &library,
            &["library;", "library my_lib;", "library my.sub.lib;"],
        );
    }

    #[gtest]
    fn import_directives() {
        let g = DartGrammarDefinition::new();
        let directive = g.directive().end();
        accepts(
            &directive,
            &[
                "import 'dart:core';",
                "import 'package:foo/foo.dart' as foo;",
                "import 'foo.dart' deferred as foo;",
                "import 'foo.dart' show A, B;",
                "import 'foo.dart' hide C, D;",
                "import 'foo.dart' as f show A hide B;",
                "import 'foo.dart' if (dart.library.io) 'bar.dart';",
                "import 'foo.dart' if (dart.library.io == 'true') 'bar.dart';",
                "import 'foo.dart' if (dart.library.io) 'bar.dart' if (dart.library.html) 'baz.dart' as f show A;",
            ],
        );
    }

    #[gtest]
    fn import_directive_values() {
        let g = DartGrammarDefinition::new();
        let directive = g.directive().end();
        let input = "import 'foo.dart' if (dart.library.io == 'true') 'bar.dart' deferred as f show A hide B, C;";
        let DirectiveNode::Import(node) = value(&directive, input) else {
            panic!("expected an import");
        };
        expect_that!(node.uri, eq("foo.dart"));
        expect_that!(node.configurations, len(eq(1)));
        expect_that!(
            node.configurations[0].to_string(),
            eq("ConfigurationUriNode(if (dart.library.io == \"true\") bar.dart)")
        );
        expect_true!(node.is_deferred);
        expect_that!(node.as_name, some(eq("f")));
        let identifiers: Vec<&[String]> = node
            .combinators
            .iter()
            .map(CombinatorNode::identifiers)
            .collect();
        expect_that!(identifiers, elements_are![eq(&["A"]), eq(&["B", "C"])]);
    }

    #[gtest]
    fn export_directives() {
        let g = DartGrammarDefinition::new();
        let directive = g.directive().end();
        accepts(
            &directive,
            &[
                "export 'src/foo.dart';",
                "export 'src/foo.dart' show A, B;",
                "export 'src/foo.dart' hide C;",
                "export 'src/foo.dart' if (dart.library.io) 'src/bar.dart';",
                "export 'src/foo.dart' if (dart.library.io == 'true') 'src/bar.dart' show A;",
            ],
        );
    }

    #[gtest]
    fn part_and_part_of_directives() {
        let g = DartGrammarDefinition::new();
        let directive = g.directive().end();
        accepts(
            &directive,
            &[
                "part 'foo.dart';",
                "part of 'parent.dart';",
                "part of my_lib;",
            ],
        );
    }

    #[gtest]
    fn type_aliases() {
        let g = DartGrammarDefinition::new();
        let type_alias = g.type_alias_declaration().end();
        accepts(
            &type_alias,
            &[
                "typedef IntList = List<int>;",
                "typedef Predicate<T> = bool Function(T);",
                "typedef JSON = Map<String, dynamic>;",
                "typedef void Callback(int x);",
                "typedef T Transformation<S, T>(S input);",
                "typedef Action();",
                "typedef String Formatter(Object value, [String pattern]);",
                "typedef Handler({required String event});",
            ],
        );
    }

    #[gtest]
    fn class_declarations() {
        let g = DartGrammarDefinition::new();
        let class = g.class_declaration().end();
        // simple class
        accepts(
            &class,
            &[
                "class Point {}",
                "abstract class Shape {}",
                "base class BaseClass {}",
                "interface class InterfaceClass {}",
                "final class FinalClass {}",
                "sealed class SealedClass {}",
                "mixin class MixinClass {}",
                "abstract base class AbstractBase {}",
            ],
        );
        // class with type parameters and hierarchy
        accepts(
            &class,
            &[
                "class Box<T> {}",
                "class Sub extends Super {}",
                "class Sub extends Super with M1, M2 {}",
                "class Sub with M1 implements I1, I2 {}",
                "class Sub extends Super with M implements I {}",
            ],
        );
        // class with members
        accepts(
            &class,
            &["class Point {
          final int x;
          final int y;
          Point(this.x, this.y);
          Point.origin() : x = 0, y = 0;
          int get dist => x * x + y * y;
          void move(int dx, int dy) {}
          Point operator +(Point other) => Point(x + other.x, y + other.y);
        }"],
        );
    }

    #[gtest]
    fn class_declaration_values() {
        let g = DartGrammarDefinition::new();
        let class = g.class_declaration().end();
        let node = value(
            &class,
            "abstract base class Sub<T> extends Super with M1, M2 implements I { int x; }",
        );
        expect_that!(node.name, eq("Sub"));
        expect_that!(node.modifiers, elements_are![eq("abstract"), eq("base")]);
        expect_that!(node.type_parameters, len(eq(1)));
        expect_that!(
            node.superclass.map(|t| t.to_string()),
            some(eq("NamedTypeNode(Super)"))
        );
        expect_that!(node.mixins, len(eq(2)));
        expect_that!(node.interfaces, len(eq(1)));
        expect_that!(node.members, len(eq(1)));
    }

    #[gtest]
    fn mixin_declarations() {
        let g = DartGrammarDefinition::new();
        let mixin = g.mixin_declaration().end();
        accepts(
            &mixin,
            &[
                "mixin Musical {}",
                "base mixin Musical {}",
                "mixin Musical<T> on Performer implements Playable {}",
                "mixin Musical { void play() {} }",
            ],
        );
    }

    #[gtest]
    fn extension_declarations() {
        let g = DartGrammarDefinition::new();
        let extension = g.extension_declaration().end();
        accepts(
            &extension,
            &[
                "extension on String {}",
                "extension StringExt on String {}",
                "extension Ext<T> on List<T> { int get count => length; }",
            ],
        );
        // The name can't be `on`, which starts the type instead.
        expect_that!(value(&extension, "extension on String {}").name, none());
    }

    #[gtest]
    fn extension_type_declarations() {
        let g = DartGrammarDefinition::new();
        let extension_type = g.extension_type_declaration().end();
        accepts(
            &extension_type,
            &[
                "extension type Id(int i) {}",
                "extension type const Id(int i) {}",
                "extension type Id<T>(T value) implements Object {}",
                "extension type PrivateToken._(JSObject _) implements JSObject {}",
                "extension type PrivateToken.named(JSObject _) {}",
                "extension type PrivateToken.new(JSObject _) {}",
                "extension type PrivateToken<T>._(T val) {}",
                "extension type Id(int i);",
                "extension type Id._(int i);",
                "extension type const Id._(int i);",
            ],
        );
        let node = value(&extension_type, "extension type const Id._(int i);");
        expect_that!(
            node.to_string(),
            eq("ExtensionTypeDeclarationNode(Id._, rep: NamedTypeNode(int) i)")
        );
        expect_true!(node.is_const);
    }

    #[gtest]
    fn enum_declarations() {
        let g = DartGrammarDefinition::new();
        let r#enum = g.enum_declaration().end();
        // simple enum
        accepts(
            &r#enum,
            &[
                "enum Color { red, green, blue }",
                "enum Color { red, green, blue, }",
            ],
        );
        // enhanced enum with members
        let node = value(
            &r#enum,
            "enum Vehicle implements Comparable<Vehicle> {
          car(tires: 4),
          bicycle(tires: 2);
          const Vehicle({required this.tires});
          final int tires;
          @override
          int compareTo(Vehicle other) => tires - other.tires;
        }",
        );
        expect_that!(
            node.to_string(),
            eq(
                "EnumDeclarationNode(Vehicle, constants: [EnumConstantNode(car), EnumConstantNode(bicycle)])"
            )
        );
        expect_that!(node.members, len(eq(3)));
    }

    #[gtest]
    fn constructors() {
        let g = DartGrammarDefinition::new();
        let constructor = g.constructor_declaration().end();
        accepts(
            &constructor,
            &[
                "Point(this.x, this.y);",
                "const Point(this.x, this.y);",
                "Point.named(this.x);",
                "Point.origin() : x = 0, y = 0;",
                "Point.fromSuper() : super(0);",
                "Point.fromSuper(super.x, super.y);",
                "Point.redirect() : this(0, 0);",
                r#"Point._() : assert(false, "msg");"#,
                "Point() : assert(1 == 1), x = 2;",
                "factory Point.create() => Point(0, 0);",
                "factory Point.redirecting() = OtherPoint;",
                "factory Point() = LinkBuilderImplementation<T>;",
                "Point.new(this.x, this.y);",
                "const new();",
                "new([super.owner]);",
                "new(this._name);",
                "new _internal(this._name);",
            ],
        );
        // Without a name or `factory` there's no constructor.
        let failure = constructor.parse("(this.x);").unwrap_err();
        expect_that!(failure.message, eq("constructor name expected"));
    }

    #[gtest]
    fn constructor_values() {
        let g = DartGrammarDefinition::new();
        let constructor = g.constructor_declaration().end();
        let node = value(
            &constructor,
            "factory Point() = LinkBuilderImplementation<T>;",
        );
        expect_true!(node.is_factory);
        expect_that!(node.name, eq("Point"));
        expect_that!(
            node.redirected_constructor,
            some(eq("LinkBuilderImplementation<T>"))
        );
        expect_that!(
            node.body,
            some(eq(&FunctionBodyNode::from(EmptyFunctionBodyNode)))
        );

        let node = value(&constructor, "new _internal(this._name);");
        expect_that!(
            node.to_string(),
            eq("ConstructorDeclarationNode(new._internal)")
        );

        let node = value(&constructor, "factory(String name) => 1;");
        expect_that!(node.name, eq("factory"));
        expect_true!(node.is_factory);

        let node = value(&constructor, "Point() : assert(1 == 1), x = 2;");
        let initializers: Vec<String> = node.initializers.iter().map(|i| i.to_string()).collect();
        expect_that!(
            initializers,
            elements_are![
                eq(
                    "AssertInitializerNode(AssertStatementNode(BinaryExpressionNode(IntegerLiteralNode(1) == IntegerLiteralNode(1))))"
                ),
                eq("FieldInitializerNode(x = IntegerLiteralNode(2))"),
            ]
        );
    }

    #[gtest]
    fn functions_and_methods() {
        let g = DartGrammarDefinition::new();
        let member = g.class_member_definition().end();
        accepts(
            &member,
            &[
                "void main() {}",
                "int add(int a, int b) => a + b;",
                "Future<void> run() async {}",
                "Stream<int> count() async* {}",
                "Iterable<int> syncCount() sync* {}",
                "static void helper() {}",
                "external int get length;",
                "get length => 0;",
                "set length(v) {}",
                "operator ==(other) => false;",
                "int get width => 0;",
                "set width(int w) {}",
                "static void set width(int w) {}",
                "bool operator ==(Object other) => true;",
                "@override\n()? getTagInfo() => null;",
                "@override\n(int, String) foo() => (1, 'a');",
            ],
        );
    }

    #[gtest]
    fn function_and_method_values() {
        let g = DartGrammarDefinition::new();
        let member = g.class_member_definition().end();
        let DeclarationNode::Function(node) = value(&member, "static void set width(int w) {}")
        else {
            panic!("expected a function");
        };
        expect_true!(node.is_static);
        expect_true!(node.is_setter);
        expect_that!(node.parameters, len(eq(1)));
        let DeclarationNode::Function(node) =
            value(&member, "bool operator ==(Object other) => true;")
        else {
            panic!("expected a function");
        };
        expect_that!(node.name, eq("=="));
        expect_true!(node.is_operator);
        // Like Dart's, the declaration drops the `async` modifier.
        let DeclarationNode::Function(node) = value(&member, "Future<void> run() async {}") else {
            panic!("expected a function");
        };
        expect_that!(node.body.map(|body| body.is_async()), some(eq(false)));
    }

    #[gtest]
    fn fields() {
        let g = DartGrammarDefinition::new();
        let field = g.field_declaration().end();
        accepts(
            &field,
            &[
                "var x = 1;",
                "final int x = 1;",
                "static const double pi = 3.14;",
                "late final String name;",
                "covariant num x;",
                "bool Function(Source) inferenceLoggingPredicate = (_) => false;",
                "var fn = () => 42;",
            ],
        );
        let node = value(&field, "static const double pi = 3.14, tau = 6.28;");
        expect_true!(node.is_static);
        expect_true!(node.is_const);
        expect_false!(node.is_final);
        expect_that!(node.variables, len(eq(2)));
    }

    #[gtest]
    fn metadata() {
        let g = DartGrammarDefinition::new();
        let metadata = g.metadata_list().end();
        let annotations: Vec<String> = value(&metadata, "@override @Route('/path') @a.b.C (1)")
            .iter()
            .map(|a| a.to_string())
            .collect();
        // Arguments must follow the name on the same line, after spaces or tabs only; `(1)` here
        // follows a space, so it belongs to `@a.b.C`.
        expect_that!(
            annotations,
            elements_are![
                eq("AnnotationNode(@override)"),
                eq(
                    "AnnotationNode(@Route([ArgumentNode(StringLiteralNode(/path, isRaw: false))]))"
                ),
                eq("AnnotationNode(@a.b.C([ArgumentNode(IntegerLiteralNode(1))]))"),
            ]
        );
    }

    #[gtest]
    fn compilation_units() {
        let g = DartGrammarDefinition::new();
        let unit = g.compilation_unit().end();
        // empty compilation unit
        accepts(&unit, &["", "// just a comment\n"]);
        // script with hashbang
        accepts(&unit, &["#!/usr/bin/env dart\nvoid main() {}"]);
        // library with imports and declarations
        accepts(
            &unit,
            &["
library my_lib;
export 'src/api.dart';
part 'src/part.dart';
const double pi = 3.14159;
void main() {
  print(pi);
}
"],
        );
        // library with main method
        accepts(
            &unit,
            &["void main() {}", "void main(List<String> args) {}"],
        );
        // library with main method missing return type
        accepts(&unit, &["main() {}", "main(List<String> args) {}"]);
        // library with mixin
        accepts(
            &unit,
            &[
                "mixin Mixin {}",
                "mixin Mixin implements Interface {}",
                "mixin Mixin on Base {}",
                "mixin Mixin on Base implements Interface {}",
            ],
        );
        // library with top-level functions
        accepts(
            &unit,
            &[
                "Map<String, int> create() => {};",
                "Set<int> collect() { return {}; }",
            ],
        );
        // library with empty mixin
        accepts(
            &unit,
            &[
                "mixin Mixin;",
                "mixin Mixin implements Interface;",
                "mixin Mixin on Base;",
            ],
        );
        // library with class
        accepts(
            &unit,
            &[
                "class Clazz {}",
                "class Clazz extends Clazz {}",
                "class Clazz implements Clazz {}",
                "class Clazz with Clazz {}",
            ],
        );
        // library with special class
        accepts(
            &unit,
            &[
                "final class Clazz {}",
                "abstract class Clazz {}",
                "sealed class Clazz {}",
                "mixin class Clazz {}",
                "interface class Clazz {}",
            ],
        );
        // library with empty class
        accepts(
            &unit,
            &[
                "class Clazz;",
                "class Clazz extends Clazz;",
                "class Clazz implements Clazz;",
                "class Clazz with Clazz;",
            ],
        );
        // library with extension type
        accepts(
            &unit,
            &["extension on Clazz {}", "extension Ext on Clazz {}"],
        );
        // library with empty extension type
        accepts(&unit, &["extension on Clazz;", "extension Ext on Clazz;"]);
        // class with factory and new constructor
        accepts(
            &unit,
            &["
class Name {
  factory(String name) =>
      _interned.putIfAbsent(name, () => Name._internal(name));
  new _internal(this._name);
  static final Map<String, Name> _interned = {};
  final String _name;
  @override
  String toString() => _name;
}
"],
        );
    }

    #[gtest]
    fn compilation_unit_values() {
        let unit =
            parse_dart("#!/usr/bin/env dart\nlibrary a;\nimport 'b.dart';\nvoid main() {}\n")
                .unwrap();
        expect_that!(unit.hashbang, some(eq("#!/usr/bin/env dart\n")));
        expect_that!(
            unit.to_string(),
            eq("CompilationUnitNode(directives: 2, declarations: 1)")
        );
    }
}

#[gtest]
fn linter_reports_nothing() {
    // Dart's linter leaves out its info rules, such as "Duplicate parser", unless asked, and so
    // does this test.
    let rules: Vec<&dyn LinterRule> = ALL_LINTER_RULES
        .iter()
        .copied()
        .filter(|rule| rule.severity() != LinterType::Info)
        .collect();
    let issues: Vec<String> = linter(Rc::new(DartGrammarDefinition::new()), &rules)
        .into_iter()
        .map(|issue| format!("{}: {}", issue.title, issue.description))
        .collect();
    expect_that!(issues, is_empty());
}

// ---------------------------------------------------------------------------
// file_test.dart
// ---------------------------------------------------------------------------

/// Dart's `file_test.dart` parses every `.dart` file in its own repository. Ours has none, so this
/// fetches the Dart grammar's own source at the tag it was ported from, making a real network call
/// on every run, as the BibTeX test does (CLAUDE.md, "Testing").
#[gtest]
fn parses_the_dart_grammar_source() {
    const BASE: &str = "https://raw.githubusercontent.com/petitparser/dart-petitparser-examples/v7.3.0/lib/src/dart";
    const FILES: [&str; 8] = [
        "ast.dart",
        "grammar.dart",
        "grammar/declarations.dart",
        "grammar/expressions.dart",
        "grammar/lexical.dart",
        "grammar/patterns.dart",
        "grammar/statements.dart",
        "grammar/types.dart",
    ];
    for file in FILES {
        let source = ureq::get(format!("{BASE}/{file}"))
            .call()
            .unwrap_or_else(|e| panic!("failed to fetch {file}: {e}"))
            .body_mut()
            .read_to_string()
            .unwrap_or_else(|e| panic!("failed to read {file}: {e}"));
        if let Err(failure) = parse_dart(&source) {
            let location = failure.location();
            panic!(
                "{file}:{}:{}: {}",
                location.line, location.column, failure.message
            );
        }
    }
}
