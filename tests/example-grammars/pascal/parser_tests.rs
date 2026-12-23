//! Dart's `test/pascal_test.dart`.

use std::fmt::Debug;

use googletest::prelude::*;
use rust_petitparser::prelude::*;

use super::ast::*;
use super::parser::*;

/// Checks that `parser`, followed by the end of input, accepts each of `inputs` on both parse
/// paths: Dart's `check(definition.buildFrom(rule).end()).isSuccess(input)`.
fn accepts<T: Debug + 'static>(parser: impl Parser<T>, inputs: &[&str]) {
    let parser = parser.end();
    for input in inputs {
        expect_true!(parser.parse(input).is_ok(), "parse of {input:?}");
        expect_true!(
            parser.fast_parse_on(&Context::new(input, 0)).is_some(),
            "fast parse of {input:?}"
        );
    }
}

/// The value `parser`, followed by the end of input, gives for `input`.
fn value_of<T: Debug + 'static>(parser: impl Parser<T>, input: &str) -> T {
    parser
        .end()
        .parse(input)
        .unwrap_or_else(|failure| panic!("{input:?} failed: {failure:?}"))
        .value
}

fn int(n: i64) -> LiteralValue {
    LiteralValue::Int(n)
}

fn float(n: f64) -> LiteralValue {
    LiteralValue::Float(n)
}

// productions

#[gtest]
fn program() {
    let d = PascalParserDefinition::new();
    accepts(
        d.program(),
        &[
            "program foo; begin end.",
            "program foo(a); begin end.",
            "program foo(a, b); begin end.",
        ],
    );
}

#[gtest]
fn statement() {
    let d = PascalParserDefinition::new();
    accepts(
        d.statement(),
        &["foo", "foo(1)", "123: a := 1", "123: a(1, 2)"],
    );
}

#[gtest]
fn labelled_statements() {
    let d = PascalParserDefinition::new();
    let parse = |input| value_of(d.statement(), input);

    let StatementNode::Compound(compound) = parse("10: begin a := 1 end") else {
        panic!("expected a compound statement");
    };
    expect_that!(compound.label, some(eq("10")));
    expect_that!(compound.statements, len(eq(1)));

    let StatementNode::If(if_statement) = parse("20: if a > 0 then b := 1") else {
        panic!("expected an if statement");
    };
    expect_that!(if_statement.label, some(eq("20")));
    expect_that!(if_statement.else_statement, none());

    let StatementNode::Case(case_statement) = parse("30: case a of 1: b := 1 end") else {
        panic!("expected a case statement");
    };
    expect_that!(case_statement.label, some(eq("30")));
    expect_that!(case_statement.cases, len(eq(1)));

    let while_statement = parse("40: while a > 0 do a := a - 1");
    expect_true!(matches!(while_statement, StatementNode::While(_)));
    expect_that!(while_statement.label(), some(eq("40")));

    let repeat_statement = parse("50: repeat a := a + 1 until a > 10");
    expect_true!(matches!(repeat_statement, StatementNode::Repeat(_)));
    expect_that!(repeat_statement.label(), some(eq("50")));

    let for_statement = parse("60: for i := 1 to 10 do a := a + 1");
    expect_true!(matches!(for_statement, StatementNode::For(_)));
    expect_that!(for_statement.label(), some(eq("60")));

    let with_statement = parse("70: with rec do a := 1");
    expect_true!(matches!(with_statement, StatementNode::With(_)));
    expect_that!(with_statement.label(), some(eq("70")));

    let StatementNode::Goto(goto_statement) = parse("80: goto 99") else {
        panic!("expected a goto statement");
    };
    expect_that!(goto_statement.label, some(eq("80")));
    expect_that!(goto_statement.target_label, eq("99"));

    let empty_statement = parse("90:");
    expect_true!(matches!(empty_statement, StatementNode::Empty(_)));
    expect_that!(empty_statement.label(), some(eq("90")));
}

#[gtest]
fn statement_assign() {
    let d = PascalParserDefinition::new();
    accepts(d.statement_assign(), &["a := 1", "a := b", "a := b + 1"]);
}

#[gtest]
fn statement_call() {
    let d = PascalParserDefinition::new();
    accepts(d.statement_call(), &["a", "a(1)", "a(1, 2)"]);
}

#[gtest]
fn statement_block() {
    let d = PascalParserDefinition::new();
    accepts(
        d.statement_block(),
        &["begin foo end", "begin foo; bar end"],
    );
}

#[gtest]
fn statement_if() {
    let d = PascalParserDefinition::new();
    accepts(
        d.statement_if(),
        &["if a then foo", "if a then foo else bar"],
    );
}

#[gtest]
fn statement_repeat() {
    let d = PascalParserDefinition::new();
    accepts(
        d.statement_repeat(),
        &["repeat foo until a", "repeat foo; bar until a"],
    );
}

#[gtest]
fn statement_while() {
    let d = PascalParserDefinition::new();
    accepts(d.statement_while(), &["while a do foo"]);
}

#[gtest]
fn statement_for() {
    let d = PascalParserDefinition::new();
    accepts(
        d.statement_for(),
        &["for i := a to b do foo", "for i := a downto b do foo"],
    );
}

#[gtest]
fn statement_case() {
    let d = PascalParserDefinition::new();
    accepts(
        d.statement_case(),
        &[
            "case a of 1: foo end",
            "case a of 1, 2: foo end",
            "case a of 1: foo; 2: bar end",
        ],
    );
}

#[gtest]
fn statement_with() {
    let d = PascalParserDefinition::new();
    accepts(
        d.statement_with(),
        &["with a do a := 1", "with a, b do a := 1"],
    );
}

#[gtest]
fn statement_goto() {
    let d = PascalParserDefinition::new();
    accepts(d.statement_goto(), &["goto 1"]);
}

#[gtest]
fn statement_exit() {
    let d = PascalParserDefinition::new();
    accepts(d.statement_exit(), &["exit(program)", "exit(foo)"]);
}

#[gtest]
fn block() {
    let d = PascalParserDefinition::new();
    accepts(
        d.block(),
        &[
            "begin end",
            "label 1; begin end",
            "const a = 1; begin end",
            "type a = b; begin end",
            "var a: b; begin end",
            "procedure foo; begin end; begin end",
            "function foo: a; begin end; begin end",
        ],
    );
}

#[gtest]
fn block_label() {
    let d = PascalParserDefinition::new();
    accepts(d.block_label(), &["label 1;", "label 1, 2;"]);
}

#[gtest]
fn block_const() {
    let d = PascalParserDefinition::new();
    accepts(d.block_const(), &["const a = 1;", "const a = 1; b = 2;"]);
}

#[gtest]
fn block_type() {
    let d = PascalParserDefinition::new();
    accepts(d.block_type(), &["type a = b;", "type a = b; c = d;"]);
}

#[gtest]
fn block_var() {
    let d = PascalParserDefinition::new();
    accepts(
        d.block_var(),
        &["var a: b;", "var a, b: c;", "var a: b; c: d;"],
    );
}

#[gtest]
fn block_procedure() {
    let d = PascalParserDefinition::new();
    accepts(
        d.block_procedure(),
        &[
            "procedure foo; begin end;",
            "procedure foo(a: b); begin end;",
            "procedure foo(a: b); var a: b; begin end;",
        ],
    );
}

#[gtest]
fn block_function() {
    let d = PascalParserDefinition::new();
    accepts(
        d.block_function(),
        &[
            "function foo: a; begin end;",
            "function foo(a: b): c; begin end;",
            "function foo(a: b): c; var a: b; begin end;",
        ],
    );
}

#[gtest]
fn block_statement() {
    let d = PascalParserDefinition::new();
    accepts(
        d.block_statement(),
        &["begin end", "begin foo end", "begin foo; bar end"],
    );
}

#[gtest]
fn r#type() {
    let d = PascalParserDefinition::new();
    accepts(
        d.pascal_type(),
        &[
            "a",
            "^a",
            "packed set of a",
            "packed array [a] of b",
            "packed record a: b end",
            "packed file",
        ],
    );
}

#[gtest]
fn type_pointer() {
    let d = PascalParserDefinition::new();
    accepts(d.type_pointer(), &["^a"]);
}

#[gtest]
fn type_set() {
    let d = PascalParserDefinition::new();
    accepts(d.type_set(), &["set of a"]);
}

#[gtest]
fn type_array() {
    let d = PascalParserDefinition::new();
    accepts(d.type_array(), &["array [a] of b", "array [a, b] of c"]);
}

#[gtest]
fn type_record() {
    let d = PascalParserDefinition::new();
    accepts(
        d.type_record(),
        &[
            "record a: b end",
            "record a, b: c end",
            "record case a of 1: (b: c) end",
            "record case a: b of 1: (a: b) end",
            "record case a of 1, 2: (a: b) end",
            "record case a of 1: (b: c); 2: (d: e) end",
        ],
    );
}

#[gtest]
fn type_file() {
    let d = PascalParserDefinition::new();
    accepts(d.type_file(), &["file", "file of a"]);
}

#[gtest]
fn identifier() {
    let d = PascalParserDefinition::new();
    accepts(d.identifier(), &["a", "abc", "a123"]);
}

#[gtest]
fn variable() {
    let d = PascalParserDefinition::new();
    accepts(
        d.variable(),
        &[
            "a", "a[1]", "a[1,2]", "a[1][2]", "a.b", "a.b.c", "a^", "a^^",
        ],
    );
}

#[gtest]
fn unsigned_number() {
    let d = PascalParserDefinition::new();
    expect_that!(value_of(d.unsigned_number(), "0"), eq(&int(0)));
    expect_that!(value_of(d.unsigned_number(), "123"), eq(&int(123)));
    expect_that!(
        value_of(d.unsigned_number(), "123.456"),
        eq(&float(123.456))
    );
    expect_that!(
        value_of(d.unsigned_number(), "123.456e7"),
        eq(&float(123.456e7))
    );
    expect_that!(
        value_of(d.unsigned_number(), "123.456e+7"),
        eq(&float(123.456e+7))
    );
    expect_that!(value_of(d.unsigned_number(), "123e-4"), eq(&float(123e-4)));
}

#[gtest]
fn string_literal() {
    let d = PascalParserDefinition::new();
    expect_that!(value_of(d.string_literal(), "''"), eq("''"));
    expect_that!(value_of(d.string_literal(), "'whatever'"), eq("'whatever'"));
    expect_that!(value_of(d.string_literal(), "'don''t'"), eq("'don''t'"));
}

#[gtest]
fn expression() {
    let d = PascalParserDefinition::new();
    accepts(
        d.expression(),
        &[
            "a", "a = b", "a <> b", "a < b", "a <= b", "a > b", "a >= b", "1 in b",
        ],
    );
}

#[gtest]
fn simple_expression() {
    let d = PascalParserDefinition::new();
    accepts(
        d.simple_expression(),
        &[
            "a",
            "+ a",
            "- a",
            "a + b",
            "a - b - c",
            "a or b",
            "a or b or c",
        ],
    );
}

#[gtest]
fn term() {
    let d = PascalParserDefinition::new();
    accepts(
        d.term(),
        &["a", "a * b", "a mod b", "a * b / c", "a and b and c"],
    );
}

#[gtest]
fn factor() {
    let d = PascalParserDefinition::new();
    accepts(
        d.factor(),
        &[
            "1",
            "a",
            "a.b",
            "a.b.c",
            "a[1]",
            "a[1, 2]",
            "a^",
            "sin(a)",
            "arctan(a, b)",
            "not a",
            "[]",
            "[1]",
            "[1, 2]",
            "[1..2]",
            "[1..2, 3..4]",
        ],
    );
}

#[gtest]
fn unsigned_constant() {
    let d = PascalParserDefinition::new();
    accepts(d.unsigned_constant(), &["1", "a", "''", "nil"]);

    let string = value_of(d.unsigned_constant(), "'Mean exceeds threshold: '");
    expect_that!(string.raw, eq("'Mean exceeds threshold: '"));
    expect_that!(
        string.value,
        eq(&LiteralValue::Str("Mean exceeds threshold: ".to_string()))
    );

    let escaped = value_of(d.unsigned_constant(), "'don''t'");
    expect_that!(escaped.raw, eq("'don''t'"));
    expect_that!(escaped.value, eq(&LiteralValue::Str("don't".to_string())));
}

#[gtest]
fn parameter_list() {
    let d = PascalParserDefinition::new();
    accepts(
        d.parameter_list(),
        &[
            "",
            "(a: b)",
            "(a: b; c: d)",
            "(a, b: c)",
            "(var a: b)",
            "(var a: b; var c: d)",
            "(var a, b: c)",
        ],
    );
}

#[gtest]
fn unsigned_integer() {
    let d = PascalParserDefinition::new();
    expect_that!(value_of(d.unsigned_integer(), "0"), eq(0));
    expect_that!(value_of(d.unsigned_integer(), "123"), eq(123));
    expect_that!(value_of(d.unsigned_integer(), "12345"), eq(12345));
}

#[gtest]
fn constant() {
    let d = PascalParserDefinition::new();
    accepts(
        d.pascal_constant(),
        &["a", "+b", "-c", "1", "+2", "-3", "a", "'hello'", "nil"],
    );
}

/// Not in Dart's tests: the values of signed constants.
#[gtest]
fn signed_constant_values() {
    let d = PascalParserDefinition::new();
    let minus_three = value_of(d.pascal_constant(), "-3");
    expect_that!(minus_three.raw, eq("-3"));
    expect_that!(minus_three.value, eq(&int(-3)));
    let minus_half = value_of(d.pascal_constant(), "-0.5");
    expect_that!(minus_half.raw, eq("-0.5"));
    expect_that!(minus_half.value, eq(&float(-0.5)));
    let plus_b = value_of(d.pascal_constant(), "+b");
    expect_that!(plus_b.raw, eq("+b"));
    expect_that!(plus_b.value, eq(&LiteralValue::Str("+b".to_string())));
}

#[gtest]
fn simple_type() {
    let d = PascalParserDefinition::new();
    accepts(d.simple_type(), &["a", "(a)", "(a, b)", "a..b"]);
}

#[gtest]
fn field_list() {
    let d = PascalParserDefinition::new();
    accepts(
        d.field_list(),
        &[
            "a: b",
            "a: b;",
            "a, b: c",
            "a, b: c;",
            "a: b; c: d",
            "a: b; c: d;",
            "case a of b : (c: d)",
            "case a : b of c : (d: e)",
            "case a of b, c : (d: e)",
            "case a of b : (c: d); e : (f: g)",
            "a: b case c of d : (e: f)",
        ],
    );
}

// grammar

const HELLO_WORLD: &str = "program simple;\nbegin\n  writeln('Hello World!');\nend.";

/// Dart builds this from a list joined with newlines, where two pairs of adjacent string literals
/// join without one: `"    t: string;" "begin"` and `"...is equal to ', t)" "  else"`.
const COMPARESTRINGS: &str = "program comparestrings;\n\
var s: string;\n    t: string;begin\n  s := 'something';\n  t := 'something bigger';\n  \
if s = t then\n    writeln(s, ' is equal to ', t)  else\n    if s > t then\n      \
writeln(s, ' is greater than ', t)\n    else\n      if s < t then\n        \
writeln(s, ' is less than ', t);\nend.";

const CALCULATE_STATS: &str = "\
program CalculateStats(input, output);
const
  MaxElements = 100;
  Threshold = 0.05;
type
  DataArray = array [1..MaxElements] of Real;
var
  data: DataArray;
  n, i: Integer;
  sum, mean: Real;

procedure LoadData(var count: Integer);
begin
  count := 10;
  for i := 1 to count do
    data[i] := i * 1.5;
end;

begin
  LoadData(n);
  sum := 0.0;
  for i := 1 to n do
    sum := sum + data[i];
  mean := sum / n;
  if mean > Threshold then
    WriteLn('Mean exceeds threshold: ', mean)
  else
    WriteLn('Mean is within limits');
end.";

const GEOMETRY_DEMO: &str = "\
program GeometryDemo;
type
  Point = record
    x, y: Real;
  end;
  Circle = record
    center: Point;
    radius: Real;
  end;
var
  c: Circle;
begin
  c.center.x := 10.0;
  c.center.y := 20.0;
  c.radius := 5.0;
  WriteLn('Circle at (', c.center.x, ', ', c.center.y, ')');
end.";

#[gtest]
fn hello_world() {
    accepts(PascalParserDefinition::new(), &[HELLO_WORLD]);
}

#[gtest]
fn comparestrings() {
    accepts(PascalParserDefinition::new(), &[COMPARESTRINGS]);
}

#[gtest]
fn calculate_stats() {
    accepts(PascalParserDefinition::new(), &[CALCULATE_STATS]);
}

#[gtest]
fn geometry_demo() {
    accepts(PascalParserDefinition::new(), &[GEOMETRY_DEMO]);
}

/// Dart's two `linter` tests, in "grammar" and "ast parser", lint the same parser. Dart runs its
/// linter with its info rules left out, as `linter` does by default there.
#[gtest]
fn linter_reports_nothing() {
    let rules: Vec<&dyn LinterRule> = ALL_LINTER_RULES
        .iter()
        .copied()
        .filter(|rule| rule.severity() != LinterType::Info)
        .collect();
    let issues: Vec<String> = linter(std::rc::Rc::new(PascalParserDefinition::new()), &rules)
        .into_iter()
        .map(|issue| format!("{}: {}", issue.title, issue.description))
        .collect();
    expect_that!(issues, is_empty());
}

// ast parser

fn parse_program(input: &str) -> ProgramNode {
    value_of(PascalParserDefinition::new(), input)
}

#[gtest]
fn ast_simple_program() {
    let program = parse_program("program test; begin writeln(42); end.");
    expect_that!(program.name, eq("test"));
    expect_that!(program.parameters, is_empty());
    let statements = &program.block.statement.statements;
    expect_that!(statements, len(eq(1)));
    let StatementNode::Procedure(statement) = &statements[0] else {
        panic!("expected a procedure statement");
    };
    expect_that!(statement.name, eq("writeln"));
    expect_that!(statement.arguments, len(eq(1)));
    let ExpressionNode::Literal(argument) = &statement.arguments[0] else {
        panic!("expected a literal");
    };
    expect_that!(argument.value, eq(&int(42)));
}

#[gtest]
fn ast_program_with_vars_and_if() {
    let program = parse_program(
        "\
program calc;
var x, y: Integer;
begin
  x := 10;
  if x > 5 then
    y := x + 1
  else
    y := 0;
end.",
    );
    expect_that!(program.name, eq("calc"));
    expect_that!(program.block.variables, len(eq(1)));
    let variable = &program.block.variables[0];
    expect_that!(variable.names, elements_are![eq("x"), eq("y")]);
    let TypeNode::Simple(r#type) = &variable.r#type else {
        panic!("expected a simple type");
    };
    expect_that!(r#type.name, eq("Integer"));
    expect_that!(program.block.statement.statements, len(eq(2)));
}

#[gtest]
fn ast_calculate_stats() {
    let program = parse_program(CALCULATE_STATS);
    expect_that!(program.name, eq("CalculateStats"));
    expect_that!(program.parameters, elements_are![eq("input"), eq("output")]);
    expect_that!(program.block.constants, len(eq(2)));
    expect_that!(program.block.types, len(eq(1)));
    expect_that!(program.block.variables, len(eq(3)));
    expect_that!(program.block.subroutines, len(eq(1)));
    let SubroutineNode::Procedure(procedure) = &program.block.subroutines[0] else {
        panic!("expected a procedure");
    };
    expect_that!(procedure.name, eq("LoadData"));
    expect_that!(procedure.parameters, len(eq(1)));
    expect_true!(procedure.parameters[0].is_var);
    expect_that!(program.block.statement.statements, len(eq(5)));
}

#[gtest]
fn ast_geometry_demo() {
    let program = parse_program(GEOMETRY_DEMO);
    expect_that!(program.name, eq("GeometryDemo"));
    expect_that!(program.block.types, len(eq(2)));
    let TypeNode::Record(point) = &program.block.types[0].r#type else {
        panic!("expected a record type");
    };
    expect_that!(point.fields, len(eq(1)));
    expect_that!(point.fields[0].names, elements_are![eq("x"), eq("y")]);
    expect_that!(program.block.variables, len(eq(1)));
    let statements = &program.block.statement.statements;
    expect_that!(statements, len(eq(4)));
    let Some(StatementNode::Procedure(last)) = statements.last() else {
        panic!("expected a procedure statement");
    };
    expect_that!(last.name, eq("WriteLn"));
    expect_that!(last.arguments, len(eq(5)));
    expect_true!(matches!(last.arguments[1], ExpressionNode::FieldAccess(_)));
}

#[gtest]
fn ast_labeled_empty_statement() {
    let program = parse_program("program p; begin 10: ; end.");
    let statements = &program.block.statement.statements;
    expect_that!(statements, len(eq(2)));
    expect_true!(matches!(statements[0], StatementNode::Empty(_)));
    expect_that!(statements[0].label(), some(eq("10")));
}

#[gtest]
fn failures() {
    let d = PascalParserDefinition::new();
    for input in [
        "",
        "program;",
        "program foo; begin end",
        "program foo; begin writeln(42); end",
    ] {
        expect_true!(d.parse(input).is_err(), "parse of {input:?}");
        expect_true!(
            d.fast_parse_on(&Context::new(input, 0)).is_none(),
            "fast parse of {input:?}"
        );
    }
}

/// Not in Dart's tests: what `simple_expression` builds, quirks included.
#[gtest]
fn simple_expression_trees() {
    let d = PascalParserDefinition::new();
    let var = |name: &str| ExpressionNode::Variable(VariableExpressionNode { name: name.into() });
    let binary = |operator: &str, left, right| {
        ExpressionNode::Binary(BinaryExpressionNode {
            operator: operator.into(),
            left: Box::new(left),
            right: Box::new(right),
        })
    };
    let unary = |operator: &str, operand| {
        ExpressionNode::Unary(UnaryExpressionNode {
            operator: operator.into(),
            operand: Box::new(operand),
        })
    };
    // `a - b` is `a + (-b)`.
    expect_that!(
        value_of(d.simple_expression(), "a - b"),
        eq(&binary("+", var("a"), unary("-", var("b"))))
    );
    // `or` binds tighter than `+`, which stays as a sign.
    expect_that!(
        value_of(d.simple_expression(), "a + b or c"),
        eq(&binary(
            "+",
            var("a"),
            unary("+", binary("or", var("b"), var("c")))
        ))
    );
    // Terms side by side are added: `a b` is `a + b`.
    expect_that!(
        value_of(d.simple_expression(), "a b"),
        eq(&binary("+", var("a"), var("b")))
    );
    // `term` folds to the left.
    expect_that!(
        value_of(d.term(), "a * b / c"),
        eq(&binary("/", binary("*", var("a"), var("b")), var("c")))
    );
}

/// Not in Dart's tests: keywords match in any case, but `identifier` rejects only lowercase ones,
/// so `BEGIN` is a name. An uppercase `END` is read as a call where a statement may start, and as
/// a term after an expression (see `simple_expression_trees`).
#[gtest]
fn keyword_case() {
    let d = PascalParserDefinition::new();
    accepts(d.start(), &["PROGRAM foo; BEGIN x := 1 end."]);
    expect_true!(d.parse("program foo; begin END.").is_err());
    expect_true!(d.parse("program foo; begin x := 1 END.").is_err());
    accepts(d.identifier(), &["BEGIN"]);
    expect_true!(d.identifier().end().parse("begin").is_err());
    expect_true!(d.identifier().end().parse("beginning").is_ok());
}
