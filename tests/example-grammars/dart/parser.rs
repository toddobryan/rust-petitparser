//! Dart's `grammar.dart` and its six mixins (`lexical.dart`, `types.dart`, `patterns.dart`,
//! `expressions.dart`, `statements.dart` and `declarations.dart`) as one `#[grammar]`, with the
//! rules in Dart's order, file by file.
//!
//! Dart's rules that take arguments (`token`, `keyword`, ...) are functions outside the module,
//! given the rules they use. Rules whose names Rust reserves or that `ParserExt` already has are
//! renamed; each says so.

use std::fmt::Debug;
use std::rc::Rc;

use rust_petitparser::prelude::*;

use super::ast::*;

thread_local! {
    /// Dart's `_defaultParser`.
    static DEFAULT_PARSER: DartGrammarDefinition = DartGrammarDefinition::new();
}

/// Parses `input` into a compilation unit: Dart's `parseDart`, which throws where this returns
/// the failure.
pub fn parse_dart(input: &str) -> Result<CompilationUnitNode, Failure> {
    DEFAULT_PARSER.with(|parser| parser.parse(input).map(|success| success.value))
}

/// The words `raw_identifier` and `interpolation_identifier` reject: Dart's `_reservedWords`.
const RESERVED_WORDS: [&str; 33] = [
    "assert", "break", "case", "catch", "class", "const", "continue", "default", "do", "else",
    "enum", "extends", "false", "final", "finally", "for", "if", "in", "is", "new", "null",
    "rethrow", "return", "super", "switch", "this", "throw", "true", "try", "var", "void", "while",
    "with",
];

fn is_reserved(word: &str) -> bool {
    RESERVED_WORDS.contains(&word)
}

// ---------------------------------------------------------------------------
// Helpers for lexical.dart
// ---------------------------------------------------------------------------

/// Dart's `token(parser)`: `parser` as a token, with whitespace (`ws`) trimmed on both sides.
fn token<T, W>(parser: impl Parser<T>, ws: &W) -> impl Parser<Token<T>>
where
    T: Debug + 'static,
    W: Parser<()> + Clone,
{
    parser.token().trim_with(ws.clone(), ws.clone())
}

/// Dart's `token(string)`.
fn tok<W: Parser<()> + Clone>(text: &str, ws: &W) -> impl Parser<Token<String>> {
    token(string(text), ws)
}

/// Dart's `token(string).map((t) => t.value)`: an operator, as its text.
fn op<W: Parser<()> + Clone>(text: &str, ws: &W) -> impl Parser<String> {
    tok(text, ws).map(|t| t.value)
}

/// The first of `options` that matches: Dart's `options.map(string).toChoiceParser()`.
fn any_string(options: &[&str]) -> impl Parser<String> {
    let choices: Vec<Rc<dyn Parser<String>>> = options
        .iter()
        .map(|option| Rc::new(string(option)) as Rc<dyn Parser<String>>)
        .collect();
    ChoiceParser::new(choices)
}

/// Dart's `keyword(name)`: `name`, when an identifier doesn't go on after it.
fn keyword<I, W>(name: &str, identifier_part: I, ws: &W) -> impl Parser<Token<String>>
where
    I: Parser<String>,
    W: Parser<()> + Clone,
{
    let word = seq2(string(name), identifier_part.not());
    token(word.input_with_message(format!("{name} expected")), ws)
}

/// An integer literal's digits in `radix`, without underscores. Like Dart's `int.parse`, this
/// panics when the value doesn't fit 64 bits.
fn int_literal(digits: &str, radix: u32) -> ExpressionNode {
    let digits = digits.replace('_', "");
    let value = i64::from_str_radix(&digits, radix)
        .unwrap_or_else(|error| panic!("can't read {digits:?} in base {radix}: {error}"));
    IntegerLiteralNode { value }.into()
}

/// A double literal's text, without underscores: Dart's `double.parse`.
fn double_literal(text: &str) -> ExpressionNode {
    let value = text.replace('_', "").parse::<f64>().unwrap();
    DoubleLiteralNode { value }.into()
}

/// `text` without its first `start` and last `end` characters, which are ASCII quotes.
fn strip(text: &str, start: usize, end: usize) -> String {
    text[start..text.len() - end].to_string()
}

fn string_node(value: String) -> ExpressionNode {
    StringLiteralNode {
        value,
        is_raw: false,
    }
    .into()
}

/// Dart's `stringLiteral` map: adjacent strings joined into one node.
fn join_strings(list: Vec<ExpressionNode>) -> ExpressionNode {
    if list.len() == 1 {
        return list.into_iter().next().unwrap();
    }
    if list
        .iter()
        .all(|e| matches!(e, ExpressionNode::StringLiteral(_)))
    {
        let mut buffer = String::new();
        for node in &list {
            if let ExpressionNode::StringLiteral(node) = node {
                buffer.push_str(&node.value);
            }
        }
        return string_node(buffer);
    }
    let mut parts = Vec::new();
    for node in list {
        match node {
            ExpressionNode::InterpolatedString(node) => parts.extend(node.parts),
            node => parts.push(node),
        }
    }
    InterpolatedStringNode { parts }.into()
}

/// Dart's `interpolatedString` map: one expression stands alone.
fn interpolation(nodes: Vec<ExpressionNode>) -> ExpressionNode {
    if nodes.len() == 1 {
        return nodes.into_iter().next().unwrap();
    }
    InterpolatedStringNode { parts: nodes }.into()
}

/// One of Dart's `stringInterpolationContent*` rules: `${expression}`, `$name`, or a run of text
/// made of `escapes` and the parts `text` matches.
fn interpolation_content<E, I, X>(
    expression: E,
    identifier: I,
    escape: &str,
    text: X,
) -> impl Parser<ExpressionNode>
where
    E: Parser<ExpressionNode>,
    I: Parser<String> + Clone,
    X: Parser<()>,
{
    choice!(
        seq!(string("${"), expression, char('}') => |_, e, _| e),
        seq!(char('$'), identifier.clone() => |_, name| IdentifierNode { name }.into()),
        choice_unit!(
            string(escape),
            string("\\\\"),
            string("\\$"),
            seq!(char('$'), choice_unit!(char('{'), identifier).not()),
            text,
        )
        .plus()
        .input()
        .map(string_node),
    )
}

/// The text of a quoted string literal, with no `$`: `pattern('^q\$')` and its kin.
fn not_quote_or_dollar(quote: char, line_breaks: bool) -> impl Parser<()> {
    let mut excluded = format!("^{quote}$");
    if !line_breaks {
        excluded.push_str("\r\n");
    }
    pattern(&excluded).unit()
}

// ---------------------------------------------------------------------------
// Helpers for types.dart
// ---------------------------------------------------------------------------

/// A function type suffix (`Function<T>(int)?`): its type parameters, parameters and `?`.
type FunctionSuffix = (
    Token<String>,
    Vec<TypeParameterNode>,
    Vec<ParameterNode>,
    Option<Token<String>>,
);

/// Dart's `_updateParameter`: `param` with `prepend_metadata` before its own metadata and the
/// other fields replaced when given.
fn update_parameter(
    mut param: ParameterNode,
    prepend_metadata: Vec<AnnotationNode>,
    default_value: Option<ExpressionNode>,
    is_named: Option<bool>,
    is_required: Option<bool>,
) -> ParameterNode {
    macro_rules! update {
        ($node:ident) => {{
            if !prepend_metadata.is_empty() {
                let mut metadata = prepend_metadata;
                metadata.append(&mut $node.metadata);
                $node.metadata = metadata;
            }
            if let Some(default_value) = default_value {
                $node.default_value = Some(Box::new(default_value));
            }
            if let Some(is_named) = is_named {
                $node.is_named = is_named;
            }
            if let Some(is_required) = is_required {
                $node.is_required = is_required;
            }
        }};
    }
    match &mut param {
        ParameterNode::Simple(node) => update!(node),
        ParameterNode::FunctionTyped(node) => update!(node),
    }
    param
}

/// Whether `final_or_var` is the keyword `word`.
fn is_word(final_or_var: &Option<Token<String>>, word: &str) -> bool {
    final_or_var
        .as_ref()
        .is_some_and(|token| token.value == word)
}

/// `node` with `is_nullable` set, when it's a named or a record type.
fn nullable(node: TypeNode) -> TypeNode {
    match node {
        TypeNode::Named(mut node) => {
            node.is_nullable = true;
            node.into()
        }
        TypeNode::Record(mut node) => {
            node.is_nullable = true;
            node.into()
        }
        node => node,
    }
}

// ---------------------------------------------------------------------------
// Helpers for patterns.dart
// ---------------------------------------------------------------------------

/// A suffix of a unary pattern: Dart's `(op:, type:)` record.
#[derive(Debug)]
pub enum PatternSuffix {
    /// `as Type`.
    As(TypeNode),
    /// `?`.
    NullCheck,
    /// `!`.
    NullAssert,
}

fn logical_pattern(operator: &str, elements: Vec<PatternNode>) -> PatternNode {
    let mut elements = elements.into_iter();
    let first = elements
        .next()
        .expect("plus_sep gives at least one element");
    elements.fold(first, |left, right| {
        LogicalPatternNode {
            left: Box::new(left),
            operator: operator.to_string(),
            right: Box::new(right),
        }
        .into()
    })
}

// ---------------------------------------------------------------------------
// Helpers for expressions.dart
// ---------------------------------------------------------------------------

/// Dart's `classicForParts` record: `init; condition; updates`.
#[derive(Debug)]
pub struct ClassicForParts {
    pub init: Option<StatementNode>,
    pub condition: Option<ExpressionNode>,
    pub updates: Vec<ExpressionNode>,
}

/// Dart's `forInParts` record: a variable or a pattern, and the iterable.
#[derive(Debug)]
pub struct ForInParts {
    pub variable: Option<VariableDeclarationStatementNode>,
    pub pattern: Option<PatternNode>,
    pub iterable: ExpressionNode,
}

/// An `if` condition, with an optional `case` pattern and `when` guard.
type IfCondition = (ExpressionNode, Option<PatternNode>, Option<ExpressionNode>);

fn boxed(node: &ExpressionNode) -> Box<ExpressionNode> {
    Box::new(node.clone())
}

fn binary(left: &ExpressionNode, operator: &str, right: &ExpressionNode) -> ExpressionNode {
    BinaryExpressionNode {
        left: boxed(left),
        operator: operator.to_string(),
        right: boxed(right),
    }
    .into()
}

fn unary(operator: &str, operand: &ExpressionNode, is_prefix: bool) -> ExpressionNode {
    UnaryExpressionNode {
        operator: operator.to_string(),
        operand: boxed(operand),
        is_prefix,
    }
    .into()
}

/// `name`, or `name.constructor` when there's a constructor name.
fn constructor_target(name: String, constructor: Option<String>) -> ExpressionNode {
    let target: ExpressionNode = IdentifierNode { name }.into();
    match constructor {
        Some(property_name) => PropertyAccessNode {
            target: Box::new(target),
            property_name,
            is_null_aware: false,
        }
        .into(),
        None => target,
    }
}

// ---------------------------------------------------------------------------
// Helpers for declarations.dart
// ---------------------------------------------------------------------------

/// A constructor's initializers, body and redirection target: Dart's
/// `constructorBodyOrInitializers` record.
type ConstructorRest = (
    Vec<ConstructorInitializerNode>,
    FunctionBodyNode,
    Option<String>,
);

/// An enum's constants and members: Dart's `enumBody` record.
type EnumBody = (Vec<EnumConstantNode>, Vec<DeclarationNode>);

/// Dart's `_optionalTypeListClause`: `keyword` and a type list, or no types.
fn optional_type_list_clause(
    keyword: impl Parser<Token<String>>,
    type_list: impl Parser<Vec<TypeNode>>,
) -> impl Parser<Vec<TypeNode>> {
    seq!(keyword, type_list => |_, types| types).opt_with(Vec::new())
}

/// The first of `options` that matches, as a token: Dart's list of `token(...)` parsers mapped to
/// their values.
fn any_op<W: Parser<()> + Clone>(options: &[&str], ws: &W) -> impl Parser<String> {
    let choices: Vec<Rc<dyn Parser<String>>> = options
        .iter()
        .map(|option| Rc::new(op(option, ws)) as Rc<dyn Parser<String>>)
        .collect();
    ChoiceParser::new(choices)
}

/// `node` with the flags `modifiers` names (`static`, `abstract`, `external`) set.
fn with_method_modifiers(
    modifiers: Vec<String>,
    node: FunctionDeclarationNode,
) -> FunctionDeclarationNode {
    let has = |word: &str| modifiers.iter().any(|modifier| modifier == word);
    FunctionDeclarationNode {
        is_static: has("static"),
        is_abstract: has("abstract"),
        is_external: has("external"),
        ..node
    }
}

/// `node` with the flags `modifiers` names (`static`, `late`, `covariant`) set.
fn with_field_modifiers(
    modifiers: Vec<String>,
    node: FieldDeclarationNode,
) -> FieldDeclarationNode {
    let has = |word: &str| modifiers.iter().any(|modifier| modifier == word);
    FieldDeclarationNode {
        is_static: has("static"),
        is_late: has("late"),
        is_covariant: has("covariant"),
        ..node
    }
}

#[grammar]
pub mod dart_grammar_definition {
    // grammar.dart

    pub fn start() -> impl Parser<CompilationUnitNode> {
        compilation_unit().end()
    }

    // lexical.dart: tokens and whitespace

    pub fn hidden_whitespace() -> impl Parser<()> {
        hidden_stuff_whitespace().plus().unit()
    }

    pub fn hidden_stuff_whitespace() -> impl Parser<()> {
        choice_unit!(
            visible_whitespace(),
            single_line_comment(),
            multi_line_comment()
        )
    }

    pub fn visible_whitespace() -> impl Parser<char> {
        whitespace()
    }

    pub fn single_line_comment() -> impl Parser<String> {
        seq!(string("//"), pattern("^\r\n").star(), pattern("\r\n").opt()).input()
    }

    pub fn multi_line_comment() -> impl Parser<String> {
        seq!(
            string("/*"),
            choice_unit!(multi_line_comment(), string("*/").neg()).star(),
            string("*/"),
        )
        .input()
    }

    pub fn hashbang() -> impl Parser<String> {
        seq!(string("#!"), pattern("^\r\n").star(), pattern("\r\n").opt()).input()
    }

    // lexical.dart: keywords
    pub fn assert_token() -> impl Parser<Token<String>> {
        keyword("assert", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn break_token() -> impl Parser<Token<String>> {
        keyword("break", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn case_token() -> impl Parser<Token<String>> {
        keyword("case", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn catch_token() -> impl Parser<Token<String>> {
        keyword("catch", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn class_token() -> impl Parser<Token<String>> {
        keyword("class", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn const_token() -> impl Parser<Token<String>> {
        keyword("const", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn continue_token() -> impl Parser<Token<String>> {
        keyword("continue", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn default_token() -> impl Parser<Token<String>> {
        keyword("default", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn do_token() -> impl Parser<Token<String>> {
        keyword("do", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn else_token() -> impl Parser<Token<String>> {
        keyword("else", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn enum_token() -> impl Parser<Token<String>> {
        keyword("enum", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn extends_token() -> impl Parser<Token<String>> {
        keyword("extends", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn false_token() -> impl Parser<Token<String>> {
        keyword("false", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn final_token() -> impl Parser<Token<String>> {
        keyword("final", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn finally_token() -> impl Parser<Token<String>> {
        keyword("finally", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn for_token() -> impl Parser<Token<String>> {
        keyword("for", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn if_token() -> impl Parser<Token<String>> {
        keyword("if", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn in_token() -> impl Parser<Token<String>> {
        keyword("in", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn is_token() -> impl Parser<Token<String>> {
        keyword("is", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn new_token() -> impl Parser<Token<String>> {
        keyword("new", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn null_token() -> impl Parser<Token<String>> {
        keyword("null", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn rethrow_token() -> impl Parser<Token<String>> {
        keyword("rethrow", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn return_token() -> impl Parser<Token<String>> {
        keyword("return", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn super_token() -> impl Parser<Token<String>> {
        keyword("super", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn switch_token() -> impl Parser<Token<String>> {
        keyword("switch", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn this_token() -> impl Parser<Token<String>> {
        keyword("this", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn throw_token() -> impl Parser<Token<String>> {
        keyword("throw", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn true_token() -> impl Parser<Token<String>> {
        keyword("true", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn try_token() -> impl Parser<Token<String>> {
        keyword("try", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn var_token() -> impl Parser<Token<String>> {
        keyword("var", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn void_token() -> impl Parser<Token<String>> {
        keyword("void", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn while_token() -> impl Parser<Token<String>> {
        keyword("while", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn with_token() -> impl Parser<Token<String>> {
        keyword("with", identifier_part(), &hidden_stuff_whitespace())
    }

    // lexical.dart: contextual / built-in keywords
    pub fn abstract_token() -> impl Parser<Token<String>> {
        keyword("abstract", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn as_token() -> impl Parser<Token<String>> {
        keyword("as", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn async_token() -> impl Parser<Token<String>> {
        keyword("async", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn await_token() -> impl Parser<Token<String>> {
        keyword("await", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn base_token() -> impl Parser<Token<String>> {
        keyword("base", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn covariant_token() -> impl Parser<Token<String>> {
        keyword("covariant", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn deferred_token() -> impl Parser<Token<String>> {
        keyword("deferred", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn export_token() -> impl Parser<Token<String>> {
        keyword("export", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn extension_token() -> impl Parser<Token<String>> {
        keyword("extension", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn external_token() -> impl Parser<Token<String>> {
        keyword("external", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn factory_token() -> impl Parser<Token<String>> {
        keyword("factory", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn function_token() -> impl Parser<Token<String>> {
        keyword("Function", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn get_token() -> impl Parser<Token<String>> {
        keyword("get", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn hide_token() -> impl Parser<Token<String>> {
        keyword("hide", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn implements_token() -> impl Parser<Token<String>> {
        keyword("implements", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn import_token() -> impl Parser<Token<String>> {
        keyword("import", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn interface_token() -> impl Parser<Token<String>> {
        keyword("interface", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn late_token() -> impl Parser<Token<String>> {
        keyword("late", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn library_token() -> impl Parser<Token<String>> {
        keyword("library", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn mixin_token() -> impl Parser<Token<String>> {
        keyword("mixin", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn of_token() -> impl Parser<Token<String>> {
        keyword("of", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn on_token() -> impl Parser<Token<String>> {
        keyword("on", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn operator_token() -> impl Parser<Token<String>> {
        keyword("operator", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn part_token() -> impl Parser<Token<String>> {
        keyword("part", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn required_token() -> impl Parser<Token<String>> {
        keyword("required", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn sealed_token() -> impl Parser<Token<String>> {
        keyword("sealed", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn set_token() -> impl Parser<Token<String>> {
        keyword("set", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn show_token() -> impl Parser<Token<String>> {
        keyword("show", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn static_token() -> impl Parser<Token<String>> {
        keyword("static", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn sync_token() -> impl Parser<Token<String>> {
        keyword("sync", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn type_token() -> impl Parser<Token<String>> {
        keyword("type", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn typedef_token() -> impl Parser<Token<String>> {
        keyword("typedef", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn when_token() -> impl Parser<Token<String>> {
        keyword("when", identifier_part(), &hidden_stuff_whitespace())
    }
    pub fn yield_token() -> impl Parser<Token<String>> {
        keyword("yield", identifier_part(), &hidden_stuff_whitespace())
    }

    // lexical.dart: identifiers

    pub fn identifier_start() -> impl Parser<String> {
        choice_unit!(letter(), char('_'), char('$')).input()
    }

    pub fn identifier_part() -> impl Parser<String> {
        choice_unit!(letter(), digit(), char('_'), char('$')).input()
    }

    pub fn raw_identifier() -> impl Parser<String> {
        seq!(identifier_start(), identifier_part().star())
            .input_with_message("identifier expected".to_string())
            .only_if_with_message(
                |id: &String| !is_reserved(id),
                "identifier expected".to_string(),
            )
    }

    /// A standard Dart identifier.
    pub fn identifier() -> impl Parser<String> {
        token(raw_identifier(), &hidden_stuff_whitespace()).map(|token| token.value)
    }

    /// A qualified identifier (`a.b.c`).
    pub fn qualified_identifier() -> impl Parser<String> {
        identifier()
            .plus_sep(tok(".", &hidden_stuff_whitespace()), Trailing::Disallowed)
            .map(|elements| elements.join("."))
    }

    // lexical.dart: literals

    pub fn literal() -> impl Parser<ExpressionNode> {
        choice!(
            null_literal().map(ExpressionNode::from),
            boolean_literal().map(ExpressionNode::from),
            numeric_literal(),
            string_literal(),
            symbol_literal().map(ExpressionNode::from),
        )
    }

    pub fn null_literal() -> impl Parser<NullLiteralNode> {
        null_token().map(|_| NullLiteralNode)
    }

    pub fn boolean_literal() -> impl Parser<BooleanLiteralNode> {
        choice!(
            true_token().map(|_| BooleanLiteralNode { value: true }),
            false_token().map(|_| BooleanLiteralNode { value: false }),
        )
    }

    pub fn decimal_digits() -> impl Parser<String> {
        seq!(digit(), seq!(char('_').opt(), digit()).star()).input()
    }

    pub fn hex_digits() -> impl Parser<String> {
        seq!(
            pattern("0-9a-fA-F"),
            seq!(char('_').opt(), pattern("0-9a-fA-F")).star(),
        )
        .input()
    }

    pub fn exponent() -> impl Parser<String> {
        seq!(pattern("eE"), pattern("+-").opt(), decimal_digits()).input()
    }

    /// Dart's `int.parse` reads the `0x` itself; here it's dropped first.
    pub fn hex_number() -> impl Parser<ExpressionNode> {
        seq!(choice!(string("0x"), string("0X")), hex_digits())
            .input()
            .map(|text: String| int_literal(&text[2..], 16))
    }

    pub fn decimal_or_double_number() -> impl Parser<ExpressionNode> {
        choice!(
            // Number with fractional part and optional exponent: 1.2, 1.2e3
            seq!(
                decimal_digits(),
                char('.'),
                decimal_digits(),
                exponent().opt()
            )
            .input()
            .map(|text: String| double_literal(&text)),
            // Number starting with dot: .5, .5e3
            seq!(char('.'), decimal_digits(), exponent().opt())
                .input()
                .map(|text: String| double_literal(&text)),
            // Integer with exponent: 1e3
            seq!(decimal_digits(), exponent())
                .input()
                .map(|text: String| double_literal(&text)),
            // Pure integer: 42
            decimal_digits().map(|text| int_literal(&text, 10)),
        )
    }

    pub fn numeric_literal() -> impl Parser<ExpressionNode> {
        token(
            choice!(hex_number(), decimal_or_double_number()),
            &hidden_stuff_whitespace(),
        )
        .map(|token| token.value)
    }

    pub fn symbol_literal() -> impl Parser<SymbolLiteralNode> {
        token(
            seq!(
                char('#'),
                choice!(
                    raw_identifier(),
                    any_string(&[
                        "==", "[]=", "[]", "+", "-", "*", "/", "~/", "%", "<<", ">>>", ">>", "<=",
                        ">=", "<", ">", "&", "^", "|", "~",
                    ]),
                ),
            )
            .input(),
            &hidden_stuff_whitespace(),
        )
        .map(|token| SymbolLiteralNode {
            value: token.value[1..].to_string(),
        })
    }

    pub fn raw_string_literal() -> impl Parser<StringLiteralNode> {
        token(
            choice_unit!(
                // Triple-quoted raw strings
                seq!(
                    string("r\"\"\""),
                    any().star_lazy(string("\"\"\"")),
                    string("\"\"\"")
                ),
                seq!(
                    string("r'''"),
                    any().star_lazy(string("'''")),
                    string("'''")
                ),
                // Single-quoted raw strings
                seq!(string("r\""), pattern("^\"\r\n").star(), char('"')),
                seq!(string("r'"), pattern("^'\r\n").star(), char('\'')),
            )
            .input(),
            &hidden_stuff_whitespace(),
        )
        .map(|token| {
            let value = token.value;
            let value = if value.starts_with("r\"\"\"") || value.starts_with("r'''") {
                strip(&value, 4, 3)
            } else {
                strip(&value, 2, 1)
            };
            StringLiteralNode {
                value,
                is_raw: true,
            }
        })
    }

    pub fn single_string_literal() -> impl Parser<ExpressionNode> {
        choice!(
            raw_string_literal().map(ExpressionNode::from),
            interpolated_string(),
            simple_string_literal().map(ExpressionNode::from),
        )
    }

    pub fn string_literal() -> impl Parser<ExpressionNode> {
        single_string_literal().plus().map(join_strings)
    }

    pub fn simple_string_literal() -> impl Parser<StringLiteralNode> {
        token(
            choice_unit!(
                // Multi-line
                seq!(
                    string("\"\"\""),
                    choice_unit!(
                        string("\\\""),
                        string("\\\\"),
                        string("\\$"),
                        pattern("^\"$").plus(),
                        string("\"\"\"").neg(),
                    )
                    .star(),
                    string("\"\"\""),
                ),
                seq!(
                    string("'''"),
                    choice_unit!(
                        string("\\'"),
                        string("\\\\"),
                        string("\\$"),
                        pattern("^'$").plus(),
                        string("'''").neg(),
                    )
                    .star(),
                    string("'''"),
                ),
                // Single-line
                seq!(
                    char('"'),
                    choice_unit!(
                        string("\\\""),
                        string("\\\\"),
                        string("\\$"),
                        pattern("^\"$\r\n"),
                    )
                    .star(),
                    char('"'),
                ),
                seq!(
                    char('\''),
                    choice_unit!(
                        string("\\'"),
                        string("\\\\"),
                        string("\\$"),
                        pattern("^'$\r\n"),
                    )
                    .star(),
                    char('\''),
                ),
            )
            .input(),
            &hidden_stuff_whitespace(),
        )
        .map(|token| {
            let value = token.value;
            let value = if value.starts_with("\"\"\"") || value.starts_with("'''") {
                strip(&value, 3, 3)
            } else {
                strip(&value, 1, 1)
            };
            StringLiteralNode {
                value,
                is_raw: false,
            }
        })
    }

    /// String interpolation: simple `$foo` or `${expression}`.
    pub fn interpolated_string() -> impl Parser<ExpressionNode> {
        token(
            choice!(
                seq!(
                    string("\"\"\""),
                    string_interpolation_content_multi_double().plus(),
                    string("\"\"\"")
                    => |_, nodes, _| nodes
                ),
                seq!(
                    string("'''"),
                    string_interpolation_content_multi_single().plus(),
                    string("'''")
                    => |_, nodes, _| nodes
                ),
                seq!(
                    char('"'),
                    string_interpolation_content_double().plus(),
                    char('"')
                    => |_, nodes, _| nodes
                ),
                seq!(
                    char('\''),
                    string_interpolation_content_single().plus(),
                    char('\'')
                    => |_, nodes, _| nodes
                ),
            ),
            &hidden_stuff_whitespace(),
        )
        .map(|token| interpolation(token.value))
    }

    pub fn interpolation_identifier() -> impl Parser<String> {
        seq!(
            choice_unit!(letter(), char('_')),
            choice_unit!(letter(), digit(), char('_')).star(),
        )
        .input_with_message("identifier expected".to_string())
        .only_if_with_message(
            |id: &String| !is_reserved(id),
            "identifier expected".to_string(),
        )
    }

    pub fn string_interpolation_content_multi_double() -> impl Parser<ExpressionNode> {
        interpolation_content(
            expression(),
            interpolation_identifier(),
            "\\\"",
            seq!(string("\"\"\"").not(), pattern("^$")).unit(),
        )
    }

    pub fn string_interpolation_content_multi_single() -> impl Parser<ExpressionNode> {
        interpolation_content(
            expression(),
            interpolation_identifier(),
            "\\'",
            seq!(string("'''").not(), pattern("^$")).unit(),
        )
    }

    pub fn string_interpolation_content_double() -> impl Parser<ExpressionNode> {
        interpolation_content(
            expression(),
            interpolation_identifier(),
            "\\\"",
            not_quote_or_dollar('"', false),
        )
    }

    pub fn string_interpolation_content_single() -> impl Parser<ExpressionNode> {
        interpolation_content(
            expression(),
            interpolation_identifier(),
            "\\'",
            not_quote_or_dollar('\'', false),
        )
    }

    // types.dart: types

    /// The main type production: Dart's `type`, a Rust keyword.
    pub fn dart_type() -> impl Parser<TypeNode> {
        choice!(
            // Standalone Function type without return type: Function(...)
            seq!(
                function_token(),
                type_parameters().opt_with(Vec::new()),
                formal_parameters(),
                tok("?", &hidden_stuff_whitespace()).opt()
                => |_, type_parameters, parameters, q| TypeNode::Function(FunctionTypeNode {
                    return_type: None,
                    type_parameters,
                    parameters,
                    is_nullable: q.is_some(),
                })
            ),
            // Non-function base type with optional Function suffixes
            seq!(
                non_function_type(),
                seq!(
                    function_token(),
                    type_parameters().opt_with(Vec::new()),
                    formal_parameters(),
                    tok("?", &hidden_stuff_whitespace()).opt(),
                )
                .star()
                => |base, suffixes: Vec<FunctionSuffix>| {
                    suffixes.into_iter().fold(base, |current, (_, type_parameters, parameters, q)| {
                        TypeNode::Function(FunctionTypeNode {
                            return_type: Some(Box::new(current)),
                            type_parameters,
                            parameters,
                            is_nullable: q.is_some(),
                        })
                    })
                }
            ),
        )
    }

    /// A type used in type tests and type casts (`is`, `is!`, `as`), where the outermost type can
    /// have a trailing `?` if not followed by an expression (disambiguating against ternary
    /// conditional `? :`).
    pub fn type_test_type() -> impl Parser<TypeNode> {
        choice!(
            // Standalone Function type with optional guarded trailing nullability: Function(...)
            seq!(
                function_token(),
                type_parameters().opt_with(Vec::new()),
                formal_parameters(),
                type_test_nullable_suffix().opt()
                => |_, type_parameters, parameters, q| TypeNode::Function(FunctionTypeNode {
                    return_type: None,
                    type_parameters,
                    parameters,
                    is_nullable: q.is_some(),
                })
            ),
            // Non-function base type with function suffixes and optional guarded trailing
            // nullability
            seq!(
                non_function_type_without_nullable(),
                seq!(
                    function_token(),
                    type_parameters().opt_with(Vec::new()),
                    formal_parameters(),
                )
                .star(),
                type_test_nullable_suffix().opt()
                => |base, suffixes: Vec<(Token<String>, Vec<TypeParameterNode>, Vec<ParameterNode>)>, q| {
                    let count = suffixes.len();
                    let mut current = base;
                    for (i, (_, type_parameters, parameters)) in suffixes.into_iter().enumerate() {
                        current = TypeNode::Function(FunctionTypeNode {
                            return_type: Some(Box::new(current)),
                            type_parameters,
                            parameters,
                            is_nullable: i == count - 1 && q.is_some(),
                        });
                    }
                    if count == 0 && q.is_some() {
                        current = nullable(current);
                    }
                    current
                }
            ),
        )
    }

    /// Lookahead for trailing `?` in `type_test_type` that is NOT part of a ternary `? :`.
    pub fn type_test_nullable_suffix() -> impl Parser<Token<String>> {
        seq!(
            tok("?", &hidden_stuff_whitespace()),
            choice!(
                tok(";", &hidden_stuff_whitespace()),
                tok(")", &hidden_stuff_whitespace()),
                tok("]", &hidden_stuff_whitespace()),
                tok("}", &hidden_stuff_whitespace()),
                tok(",", &hidden_stuff_whitespace()),
                tok("==", &hidden_stuff_whitespace()),
                tok("!=", &hidden_stuff_whitespace()),
                tok("&&", &hidden_stuff_whitespace()),
                tok("||", &hidden_stuff_whitespace()),
                tok("??", &hidden_stuff_whitespace()),
                tok("=", &hidden_stuff_whitespace()),
            )
            .and()
            => |q, _| q
        )
    }

    /// A type that is not an unparenthesized function type.
    pub fn non_function_type() -> impl Parser<TypeNode> {
        choice!(
            record_type().map(TypeNode::from),
            named_type().map(TypeNode::from),
            void_type(),
        )
    }

    /// A non-function type without a trailing `?`.
    pub fn non_function_type_without_nullable() -> impl Parser<TypeNode> {
        choice!(
            record_type_without_nullable().map(TypeNode::from),
            named_type_without_nullable().map(TypeNode::from),
            void_type(),
        )
    }

    /// A `void` type.
    pub fn void_type() -> impl Parser<TypeNode> {
        void_token().map(|_| {
            TypeNode::Named(NamedTypeNode {
                name: "void".to_string(),
                ..NamedTypeNode::default()
            })
        })
    }

    /// A named type without trailing `?`.
    pub fn named_type_without_nullable() -> impl Parser<NamedTypeNode> {
        seq!(
            qualified_identifier(),
            type_arguments().opt_with(Vec::new())
            => |name, type_arguments| NamedTypeNode { name, type_arguments, is_nullable: false }
        )
    }

    /// A named type with optional generics and nullability (`int`, `List<String>?`).
    pub fn named_type() -> impl Parser<NamedTypeNode> {
        seq!(
            named_type_without_nullable(),
            tok("?", &hidden_stuff_whitespace()).opt()
            => |mut node, q| {
                node.is_nullable |= q.is_some();
                node
            }
        )
    }

    /// Type arguments list (`<int, String>`).
    pub fn type_arguments() -> impl Parser<Vec<TypeNode>> {
        seq!(
            tok("<", &hidden_stuff_whitespace()),
            dart_type().plus_sep(tok(",", &hidden_stuff_whitespace()), Trailing::Disallowed),
            tok(">", &hidden_stuff_whitespace())
            => |_, types, _| types
        )
    }

    /// Type parameters declaration (`<T extends Object, U>`).
    pub fn type_parameters() -> impl Parser<Vec<TypeParameterNode>> {
        seq!(
            tok("<", &hidden_stuff_whitespace()),
            type_parameter().plus_sep(tok(",", &hidden_stuff_whitespace()), Trailing::Disallowed),
            tok(">", &hidden_stuff_whitespace())
            => |_, params, _| params
        )
    }

    /// A single type parameter (`T extends S`).
    pub fn type_parameter() -> impl Parser<TypeParameterNode> {
        seq!(
            identifier(),
            seq!(extends_token(), dart_type() => |_, bound| bound).opt()
            => |name, bound| TypeParameterNode { name, bound }
        )
    }

    // types.dart: record types

    /// A record type without trailing `?`.
    pub fn record_type_without_nullable() -> impl Parser<RecordTypeNode> {
        seq!(
            tok("(", &hidden_stuff_whitespace()),
            record_type_fields().opt(),
            tok(")", &hidden_stuff_whitespace())
            => |_, fields, _| match fields {
                None => RecordTypeNode::default(),
                Some((positional_fields, named_fields)) => RecordTypeNode {
                    positional_fields,
                    named_fields,
                    is_nullable: false,
                },
            }
        )
    }

    /// A record type (`(int, String)`, `({int a, String b})`, `()`).
    pub fn record_type() -> impl Parser<RecordTypeNode> {
        seq!(
            record_type_without_nullable(),
            tok("?", &hidden_stuff_whitespace()).opt()
            => |mut node, q| {
                node.is_nullable |= q.is_some();
                node
            }
        )
    }

    pub fn record_type_fields() -> impl Parser<(Vec<RecordTypeFieldNode>, Vec<RecordTypeFieldNode>)>
    {
        choice!(
            // Positional then optional named: int, String, {bool flag}
            seq!(
                record_type_positional_field()
                    .plus_sep(tok(",", &hidden_stuff_whitespace()), Trailing::Disallowed),
                seq!(tok(",", &hidden_stuff_whitespace()), record_type_named_fields() => |_, named| named)
                    .opt_with(Vec::new()),
                tok(",", &hidden_stuff_whitespace()).opt()
                => |positional, named, _| (positional, named)
            ),
            // Only named fields: {int a, String b}
            seq!(
                record_type_named_fields(),
                tok(",", &hidden_stuff_whitespace()).opt()
                => |named, _| (Vec::new(), named)
            ),
        )
    }

    pub fn record_type_positional_field() -> impl Parser<RecordTypeFieldNode> {
        seq!(dart_type(), identifier().opt() => |r#type, name| RecordTypeFieldNode { r#type, name })
    }

    pub fn record_type_named_fields() -> impl Parser<Vec<RecordTypeFieldNode>> {
        seq!(
            tok("{", &hidden_stuff_whitespace()),
            record_type_named_field()
                .plus_sep(tok(",", &hidden_stuff_whitespace()), Trailing::Disallowed),
            tok(",", &hidden_stuff_whitespace()).opt(),
            tok("}", &hidden_stuff_whitespace())
            => |_, fields, _, _| fields
        )
    }

    pub fn record_type_named_field() -> impl Parser<RecordTypeFieldNode> {
        seq!(dart_type(), identifier() => |r#type, name| RecordTypeFieldNode { r#type, name: Some(name) })
    }

    // types.dart: formal parameters

    /// Parameter list `(...)`.
    pub fn formal_parameters() -> impl Parser<Vec<ParameterNode>> {
        seq!(
            tok("(", &hidden_stuff_whitespace()),
            formal_parameter_list_internal().opt_with(Vec::new()),
            tok(")", &hidden_stuff_whitespace())
            => |_, params, _| params
        )
    }

    pub fn formal_parameter_list_internal() -> impl Parser<Vec<ParameterNode>> {
        choice!(
            // 1. Positional + named: a, b, {c, d}
            seq!(
                normal_formal_parameter()
                    .plus_sep(tok(",", &hidden_stuff_whitespace()), Trailing::Disallowed),
                seq!(tok(",", &hidden_stuff_whitespace()), optional_named_formal_parameters()),
                tok(",", &hidden_stuff_whitespace()).opt()
                => |mut normal: Vec<ParameterNode>, (_, mut named), _| {
                    normal.append(&mut named);
                    normal
                }
            ),
            // 2. Positional + optional positional: a, b, [c, d]
            seq!(
                normal_formal_parameter()
                    .plus_sep(tok(",", &hidden_stuff_whitespace()), Trailing::Disallowed),
                seq!(tok(",", &hidden_stuff_whitespace()), optional_positional_formal_parameters()),
                tok(",", &hidden_stuff_whitespace()).opt()
                => |mut normal: Vec<ParameterNode>, (_, mut optional), _| {
                    normal.append(&mut optional);
                    normal
                }
            ),
            // 3. Only named: {a, b}
            seq!(
                optional_named_formal_parameters(),
                tok(",", &hidden_stuff_whitespace()).opt()
                => |named, _| named
            ),
            // 4. Only optional positional: [a, b]
            seq!(
                optional_positional_formal_parameters(),
                tok(",", &hidden_stuff_whitespace()).opt()
                => |optional, _| optional
            ),
            // 5. Only positional: a, b
            seq!(
                normal_formal_parameter()
                    .plus_sep(tok(",", &hidden_stuff_whitespace()), Trailing::Disallowed),
                tok(",", &hidden_stuff_whitespace()).opt()
                => |normal, _| normal
            ),
        )
    }

    pub fn optional_positional_formal_parameters() -> impl Parser<Vec<ParameterNode>> {
        seq!(
            tok("[", &hidden_stuff_whitespace()),
            default_formal_parameter()
                .plus_sep(tok(",", &hidden_stuff_whitespace()), Trailing::Disallowed),
            tok(",", &hidden_stuff_whitespace()).opt(),
            tok("]", &hidden_stuff_whitespace())
            => |_, params, _, _| params
        )
    }

    pub fn optional_named_formal_parameters() -> impl Parser<Vec<ParameterNode>> {
        seq!(
            tok("{", &hidden_stuff_whitespace()),
            default_named_formal_parameter()
                .plus_sep(tok(",", &hidden_stuff_whitespace()), Trailing::Disallowed),
            tok(",", &hidden_stuff_whitespace()).opt(),
            tok("}", &hidden_stuff_whitespace())
            => |_, params, _, _| params
        )
    }

    pub fn normal_formal_parameter() -> impl Parser<ParameterNode> {
        seq!(
            metadata_list(),
            choice!(
                function_typed_formal_parameter().map(ParameterNode::from),
                field_formal_parameter().map(ParameterNode::from),
                simple_formal_parameter().map(ParameterNode::from),
            )
            => |meta: Vec<AnnotationNode>, param| if meta.is_empty() {
                param
            } else {
                update_parameter(param, meta, None, None, None)
            }
        )
    }

    pub fn simple_formal_parameter() -> impl Parser<SimpleParameterNode> {
        choice!(
            // Typed with name: int x
            seq!(
                covariant_token().opt(),
                choice!(final_token(), var_token()).opt(),
                dart_type(),
                identifier(),
                seq!(tok("=", &hidden_stuff_whitespace()), expression() => |_, e| e).opt()
                => |_, final_or_var, r#type, name, default_value| SimpleParameterNode {
                    name,
                    r#type: Some(r#type),
                    default_value: default_value.map(Box::new),
                    is_final: is_word(&final_or_var, "final"),
                    is_var: is_word(&final_or_var, "var"),
                    ..SimpleParameterNode::default()
                }
            ),
            // Untyped name (e.g. `(x)`) or type-only parameter in function types (e.g. `(int)`)
            seq!(
                covariant_token().opt(),
                choice!(final_token(), var_token()).opt(),
                epsilon(),
                dart_type(),
                seq!(tok("=", &hidden_stuff_whitespace()), expression() => |_, e| e).opt()
                => |_, final_or_var, _, r#type, default_value| {
                    let is_final = is_word(&final_or_var, "final");
                    let is_var = is_word(&final_or_var, "var");
                    let default_value = default_value.map(Box::new);
                    match r#type {
                        TypeNode::Named(named)
                            if !named.is_nullable && named.type_arguments.is_empty() =>
                        {
                            SimpleParameterNode {
                                name: named.name,
                                default_value,
                                is_final,
                                is_var,
                                ..SimpleParameterNode::default()
                            }
                        }
                        r#type => SimpleParameterNode {
                            name: String::new(),
                            r#type: Some(r#type),
                            default_value,
                            is_final,
                            is_var,
                            ..SimpleParameterNode::default()
                        },
                    }
                }
            ),
        )
    }

    pub fn field_formal_parameter() -> impl Parser<SimpleParameterNode> {
        seq!(
            choice!(final_token(), var_token()).opt(),
            dart_type().opt(),
            choice!(
                seq!(this_token(), tok(".", &hidden_stuff_whitespace()) => |prefix, _| prefix),
                seq!(super_token(), tok(".", &hidden_stuff_whitespace()) => |prefix, _| prefix),
            ),
            identifier(),
            seq!(tok("=", &hidden_stuff_whitespace()), expression() => |_, e| e).opt()
            => |final_or_var, r#type, prefix, name, default_value| {
                let is_this = prefix.value == "this";
                SimpleParameterNode {
                    name,
                    r#type,
                    default_value: default_value.map(Box::new),
                    is_final: is_word(&final_or_var, "final"),
                    is_var: is_word(&final_or_var, "var"),
                    is_this,
                    is_super: !is_this,
                    ..SimpleParameterNode::default()
                }
            }
        )
    }

    pub fn function_typed_formal_parameter() -> impl Parser<FunctionTypedParameterNode> {
        seq!(
            dart_type().opt(),
            identifier(),
            formal_parameters(),
            tok("?", &hidden_stuff_whitespace()).opt()
            => |r#type, name, parameters, _| FunctionTypedParameterNode {
                name,
                r#type,
                parameters,
                ..FunctionTypedParameterNode::default()
            }
        )
    }

    pub fn default_formal_parameter() -> impl Parser<ParameterNode> {
        seq!(
            normal_formal_parameter(),
            seq!(tok("=", &hidden_stuff_whitespace()), expression() => |_, e| e).opt()
            => |param, default_value| match default_value {
                None => param,
                Some(default_value) => {
                    update_parameter(param, Vec::new(), Some(default_value), None, None)
                }
            }
        )
    }

    pub fn default_named_formal_parameter() -> impl Parser<ParameterNode> {
        seq!(
            metadata_list(),
            required_token().opt(),
            normal_formal_parameter(),
            seq!(
                choice!(tok("=", &hidden_stuff_whitespace()), tok(":", &hidden_stuff_whitespace())),
                expression()
                => |_, e| e
            )
            .opt()
            => |meta, required, param, default_value| update_parameter(
                param,
                meta,
                default_value,
                Some(true),
                Some(required.is_some()),
            )
        )
    }

    // patterns.dart

    /// The main pattern production.
    pub fn dart_pattern() -> impl Parser<PatternNode> {
        logical_or_pattern()
    }

    /// Logical-OR pattern (`p1 || p2`).
    pub fn logical_or_pattern() -> impl Parser<PatternNode> {
        logical_and_pattern()
            .plus_sep(tok("||", &hidden_stuff_whitespace()), Trailing::Disallowed)
            .map(|elements| logical_pattern("||", elements))
    }

    /// Logical-AND pattern (`p1 && p2`).
    pub fn logical_and_pattern() -> impl Parser<PatternNode> {
        relational_or_unary_pattern()
            .plus_sep(tok("&&", &hidden_stuff_whitespace()), Trailing::Disallowed)
            .map(|elements| logical_pattern("&&", elements))
    }

    pub fn relational_or_unary_pattern() -> impl Parser<PatternNode> {
        choice!(unary_pattern(), relational_pattern().map(PatternNode::from))
    }

    /// Relational pattern (`> 5`, `<= 10`, `== 0`, `!= null`).
    pub fn relational_pattern() -> impl Parser<RelationalPatternNode> {
        seq!(
            choice!(
                op("==", &hidden_stuff_whitespace()),
                op("!=", &hidden_stuff_whitespace()),
                op("<=", &hidden_stuff_whitespace()),
                op(">=", &hidden_stuff_whitespace()),
                op("<", &hidden_stuff_whitespace()),
                op(">", &hidden_stuff_whitespace()),
            ),
            expression()
            => |operator, operand| RelationalPatternNode { operator, operand: Box::new(operand) }
        )
    }

    /// Unary / postfix pattern (`p as T`, `p?`, `p!`).
    pub fn unary_pattern() -> impl Parser<PatternNode> {
        seq!(
            primary_pattern(),
            choice!(
                seq!(as_token(), dart_type() => |_, r#type| PatternSuffix::As(r#type)),
                tok("?", &hidden_stuff_whitespace()).map(|_| PatternSuffix::NullCheck),
                tok("!", &hidden_stuff_whitespace()).map(|_| PatternSuffix::NullAssert),
            )
            .star()
            => |primary, suffixes| suffixes.into_iter().fold(primary, |result, suffix| {
                let pattern = Box::new(result);
                match suffix {
                    PatternSuffix::As(r#type) => CastPatternNode { pattern, r#type }.into(),
                    PatternSuffix::NullCheck => NullCheckPatternNode { pattern }.into(),
                    PatternSuffix::NullAssert => NullAssertPatternNode { pattern }.into(),
                }
            })
        )
    }

    /// Outer pattern for pattern variable declarations: `(a, b)`, `[a, b]`, `{'k': v}`,
    /// `Foo(a: b)`.
    pub fn outer_pattern() -> impl Parser<PatternNode> {
        choice!(
            parenthesized_or_record_pattern(),
            list_pattern().map(PatternNode::from),
            map_pattern().map(PatternNode::from),
            object_pattern().map(PatternNode::from),
        )
    }

    /// Primary patterns.
    pub fn primary_pattern() -> impl Parser<PatternNode> {
        choice!(
            parenthesized_or_record_pattern(),
            list_pattern().map(PatternNode::from),
            map_pattern().map(PatternNode::from),
            object_pattern().map(PatternNode::from),
            wildcard_pattern().map(PatternNode::from),
            variable_pattern().map(PatternNode::from),
            constant_pattern().map(PatternNode::from),
        )
    }

    /// Parenthesized or record pattern `(...)`.
    pub fn parenthesized_or_record_pattern() -> impl Parser<PatternNode> {
        seq!(
            tok("(", &hidden_stuff_whitespace()),
            pattern_field()
                .plus_sep(tok(",", &hidden_stuff_whitespace()), Trailing::Disallowed)
                .opt_with(Vec::new()),
            seq!(
                tok(",", &hidden_stuff_whitespace()).opt(),
                tok(")", &hidden_stuff_whitespace()),
            )
            => |_, mut fields: Vec<PatternFieldNode>, (comma, _)| {
                if fields.len() == 1 && fields[0].name.is_none() && comma.is_none() {
                    let field = fields.remove(0);
                    ParenthesizedPatternNode { pattern: Box::new(field.pattern) }.into()
                } else {
                    RecordPatternNode { fields }.into()
                }
            }
        )
    }

    /// List pattern (`[a, b, ...rest]`).
    pub fn list_pattern() -> impl Parser<ListPatternNode> {
        seq!(
            type_arguments().opt_with(Vec::new()),
            tok("[", &hidden_stuff_whitespace()),
            list_pattern_element()
                .plus_sep(tok(",", &hidden_stuff_whitespace()), Trailing::Disallowed)
                .opt_with(Vec::new()),
            tok(",", &hidden_stuff_whitespace()).opt(),
            tok("]", &hidden_stuff_whitespace())
            => |type_arguments, _, elements, _, _| ListPatternNode { type_arguments, elements }
        )
    }

    pub fn list_pattern_element() -> impl Parser<PatternNode> {
        choice!(rest_pattern().map(PatternNode::from), dart_pattern())
    }

    pub fn rest_pattern() -> impl Parser<RestPatternNode> {
        seq!(
            tok("...", &hidden_stuff_whitespace()),
            dart_pattern().opt()
            => |_, p| RestPatternNode { sub_pattern: p.map(Box::new) }
        )
    }

    /// Map pattern (`{'a': 1, 'b': var x}`).
    pub fn map_pattern() -> impl Parser<MapPatternNode> {
        seq!(
            type_arguments().opt_with(Vec::new()),
            tok("{", &hidden_stuff_whitespace()),
            map_pattern_entry()
                .plus_sep(tok(",", &hidden_stuff_whitespace()), Trailing::Disallowed)
                .opt_with(Vec::new()),
            tok(",", &hidden_stuff_whitespace()).opt(),
            tok("}", &hidden_stuff_whitespace())
            => |type_arguments, _, entries, _, _| MapPatternNode { type_arguments, entries }
        )
    }

    pub fn map_pattern_entry() -> impl Parser<MapPatternEntryNode> {
        seq!(
            expression(),
            tok(":", &hidden_stuff_whitespace()),
            dart_pattern()
            => |key, _, value| MapPatternEntryNode { key, value }
        )
    }

    /// Object pattern (`Point(x: var x, y: 0)`).
    pub fn object_pattern() -> impl Parser<ObjectPatternNode> {
        seq!(
            named_type(),
            tok("(", &hidden_stuff_whitespace()),
            pattern_field()
                .plus_sep(tok(",", &hidden_stuff_whitespace()), Trailing::Disallowed)
                .opt_with(Vec::new()),
            seq!(
                tok(",", &hidden_stuff_whitespace()).opt(),
                tok(")", &hidden_stuff_whitespace()),
            )
            => |r#type, _, fields, _| ObjectPatternNode { r#type: r#type.into(), fields }
        )
    }

    /// A field inside an object or record pattern (`name: pattern` or `:pattern` or `pattern`).
    pub fn pattern_field() -> impl Parser<PatternFieldNode> {
        choice!(
            // Explicit name: foo: pattern
            seq!(
                identifier(),
                tok(":", &hidden_stuff_whitespace()),
                dart_pattern()
                => |name, _, pattern| PatternFieldNode { name: Some(name), pattern }
            ),
            // Shorthand name: :var x or :final x
            seq!(
                tok(":", &hidden_stuff_whitespace()),
                variable_pattern()
                => |_, variable| PatternFieldNode {
                    name: Some(variable.name.clone()),
                    pattern: variable.into(),
                }
            ),
            // Shorthand name with just identifier: :x (equivalent to :var x)
            seq!(
                tok(":", &hidden_stuff_whitespace()),
                identifier()
                => |_, name: String| PatternFieldNode {
                    name: Some(name.clone()),
                    pattern: VariablePatternNode { name, is_var: true, ..VariablePatternNode::default() }
                        .into(),
                }
            ),
            // Just pattern (in record)
            dart_pattern().map(|pattern| PatternFieldNode {
                name: None,
                pattern
            }),
        )
    }

    /// Wildcard token (`_` not followed by identifier characters).
    pub fn wildcard_token() -> impl Parser<Token<String>> {
        token(
            seq!(char('_'), identifier_part().not()).input_with_message("_ expected".to_string()),
            &hidden_stuff_whitespace(),
        )
    }

    /// Pattern variable identifier (forbidding `when` keyword).
    pub fn pattern_variable_identifier() -> impl Parser<String> {
        seq!(when_token().not(), identifier() => |_, name| name)
    }

    /// Wildcard pattern (`_` or `Type _`).
    pub fn wildcard_pattern() -> impl Parser<WildcardPatternNode> {
        choice!(
            seq!(dart_type(), wildcard_token() => |r#type, _| WildcardPatternNode { r#type: Some(r#type) }),
            wildcard_token().map(|_| WildcardPatternNode::default()),
        )
    }

    /// Variable pattern (`var x`, `final x`, `final int x`, `int x`).
    pub fn variable_pattern() -> impl Parser<VariablePatternNode> {
        choice!(
            seq!(
                final_token(),
                choice!(
                    seq!(dart_type(), pattern_variable_identifier() => |r#type, name| (Some(r#type), name)),
                    pattern_variable_identifier().map(|name| (None, name)),
                )
                => |_, (r#type, name)| VariablePatternNode {
                    name,
                    r#type,
                    is_final: true,
                    is_var: false,
                }
            ),
            seq!(
                var_token(),
                pattern_variable_identifier()
                => |_, name| VariablePatternNode { name, is_var: true, ..VariablePatternNode::default() }
            ),
            seq!(
                dart_type(),
                pattern_variable_identifier()
                => |r#type, name| VariablePatternNode {
                    name,
                    r#type: Some(r#type),
                    ..VariablePatternNode::default()
                }
            ),
        )
    }

    /// Constant pattern (literals, const expressions, identifier constants).
    pub fn constant_pattern() -> impl Parser<ConstantPatternNode> {
        choice!(
            seq!(
                tok("-", &hidden_stuff_whitespace()),
                numeric_literal()
                => |_, n| ConstantPatternNode {
                    expression: Box::new(
                        UnaryExpressionNode {
                            operator: "-".to_string(),
                            operand: Box::new(n),
                            is_prefix: true,
                        }
                        .into(),
                    ),
                }
            ),
            literal().map(|e| ConstantPatternNode {
                expression: Box::new(e)
            }),
            seq!(const_token(), expression() => |_, e| ConstantPatternNode { expression: Box::new(e) }),
            qualified_identifier().map(|name| ConstantPatternNode {
                expression: Box::new(IdentifierNode { name }.into()),
            }),
        )
    }

    /// Pattern guard `when expression`.
    pub fn pattern_guard() -> impl Parser<ExpressionNode> {
        seq!(when_token(), expression() => |_, e| e)
    }

    // expressions.dart

    /// The main expression production.
    pub fn expression() -> impl Parser<ExpressionNode> {
        expression_builder_parser()
    }

    /// Expression builder setup. The group callbacks get their operands by reference, so each
    /// node clones what it holds.
    pub fn expression_builder_parser() -> impl Parser<ExpressionNode> {
        let ws = &hidden_stuff_whitespace();
        let mut builder: ExpressionBuilder<ExpressionNode> = ExpressionBuilder::new();

        // Primitives
        builder.primitive(primary());

        // Group 1: Postfix selectors & operators
        let index = builder.loopback.borrow();
        let null_aware_index = builder.loopback.borrow();
        let group = builder.group();
        group.postfix(tok("++", ws), |val, _| unary("++", val, false));
        group.postfix(tok("--", ws), |val, _| unary("--", val, false));
        group.postfix(
            token(
                seq2(char('!'), char('=').not()).input_with_message("! expected".to_string()),
                ws,
            ),
            |val, _| unary("!", val, false),
        );
        // Property access: .prop or ?.prop (including constructor tear-off .new)
        group.postfix(
            seq2(
                choice!(tok("?.", ws), tok(".", ws)),
                choice!(identifier(), new_token().map(|t| t.value)),
            ),
            |target, (op, name)| {
                PropertyAccessNode {
                    target: boxed(target),
                    property_name: name.clone(),
                    is_null_aware: op.value == "?.",
                }
                .into()
            },
        );
        // Method / function invocation: (args) or <typeArgs>(args)
        group.postfix(
            seq2(
                type_arguments().opt().map(Option::unwrap_or_default),
                argument_list(),
            ),
            |target, (type_arguments, arguments)| {
                InvocationExpressionNode {
                    target: boxed(target),
                    type_arguments: type_arguments.clone(),
                    arguments: arguments.clone(),
                }
                .into()
            },
        );
        // Indexing: ?[index] or [index]
        group.postfix(
            null_aware_index.skip(tok("?[", ws), tok("]", ws)),
            |target, index| {
                IndexExpressionNode {
                    target: boxed(target),
                    index: boxed(index),
                    is_null_aware: true,
                }
                .into()
            },
        );
        group.postfix(index.skip(tok("[", ws), tok("]", ws)), |target, index| {
            IndexExpressionNode {
                target: boxed(target),
                index: boxed(index),
                is_null_aware: false,
            }
            .into()
        });

        // Group 2: Prefix operators
        let group = builder.group();
        group.prefix(tok("--", ws), |_, val| unary("--", val, true));
        group.prefix(tok("-", ws), |_, val| unary("-", val, true));
        group.prefix(tok("!", ws), |_, val| unary("!", val, true));
        group.prefix(tok("~", ws), |_, val| unary("~", val, true));
        group.prefix(tok("++", ws), |_, val| unary("++", val, true));
        group.prefix(await_token(), |_, val| {
            AwaitExpressionNode {
                expression: boxed(val),
            }
            .into()
        });
        group.prefix(throw_token(), |_, val| {
            ThrowExpressionNode {
                expression: boxed(val),
            }
            .into()
        });

        // Groups 3 to 5: multiplicative, additive and shift operators.
        for operators in [
            &["*", "/", "~/", "%"][..],
            &["+", "-"],
            &["<<", ">>>", ">>"],
        ] {
            let group = builder.group();
            for &operator in operators {
                group.left(op(operator, ws), |left, op, right| binary(left, op, right));
            }
        }

        // Group 6: Relational (<, <=, >, >=, is, is!, as)
        let group = builder.group();
        for operator in ["<=", ">=", "<", ">"] {
            group.left(op(operator, ws), |left, op, right| binary(left, op, right));
        }
        group.postfix(
            seq2(
                choice!(
                    seq2(is_token(), tok("!", ws)).map(|_| true),
                    is_token().map(|_| false),
                ),
                type_test_type(),
            ),
            |expression, (is_negated, r#type)| {
                TypeTestExpressionNode {
                    expression: boxed(expression),
                    r#type: r#type.clone(),
                    is_negated: *is_negated,
                }
                .into()
            },
        );
        group.postfix(
            seq2(as_token(), type_test_type()),
            |expression, (_, r#type)| {
                TypeCastExpressionNode {
                    expression: boxed(expression),
                    r#type: r#type.clone(),
                }
                .into()
            },
        );

        // Groups 7 to 12: equality, bitwise and logical operators.
        for operators in [&["==", "!="][..], &["&"], &["^"], &["|"], &["&&"], &["||"]] {
            let group = builder.group();
            for &operator in operators {
                group.left(op(operator, ws), |left, op, right| binary(left, op, right));
            }
        }

        // Group 13: If-null (??)
        builder.group().right(tok("??", ws), |left, _, right| {
            IfNullExpressionNode {
                left: boxed(left),
                right: boxed(right),
            }
            .into()
        });

        // Group 14: Ternary conditional (c ? t : e)
        let then_expression = builder.loopback.borrow();
        builder.group().right(
            then_expression.skip(tok("?", ws), tok(":", ws)),
            |condition, then_expression, else_expression| {
                ConditionalExpressionNode {
                    condition: boxed(condition),
                    then_expression: boxed(then_expression),
                    else_expression: boxed(else_expression),
                }
                .into()
            },
        );

        // Group 15: Cascade (.. or ?..)
        builder.group().postfix(
            seq2(
                choice!(tok("?..", ws), tok("..", ws)),
                cascade_section().plus(),
            ),
            |target, (op, sections)| {
                CascadeExpressionNode {
                    target: boxed(target),
                    cascade_sections: sections.clone(),
                    is_null_aware: op.value == "?..",
                }
                .into()
            },
        );

        // Group 16: Assignment & Compound Assignment
        let assignments: Vec<Rc<dyn Parser<String>>> = [
            "=", "+=", "-=", "*=", "/=", "~/=", "%=", "<<=", ">>>=", ">>=", "&=", "^=", "|=", "??=",
        ]
        .into_iter()
        .map(|operator| Rc::new(op(operator, ws)) as Rc<dyn Parser<String>>)
        .collect();
        builder
            .group()
            .right(ChoiceParser::new(assignments), |left, op, right| {
                binary(left, op, right)
            });

        builder.build()
    }

    // expressions.dart: cascade section

    pub fn cascade_section() -> impl Parser<ExpressionNode> {
        choice!(
            // Cascaded index: ..[i]
            seq!(
                tok("[", &hidden_stuff_whitespace()),
                expression(),
                tok("]", &hidden_stuff_whitespace())
                => |_, index, _| IndexExpressionNode {
                    target: Box::new(ThisExpressionNode.into()),
                    index: Box::new(index),
                    is_null_aware: false,
                }
                .into()
            ),
            // Cascaded method call or property access
            seq!(
                identifier(),
                type_arguments().opt_with(Vec::new()),
                argument_list().opt()
                => |name, type_arguments, arguments| {
                    let property: ExpressionNode = PropertyAccessNode {
                        target: Box::new(ThisExpressionNode.into()),
                        property_name: name,
                        is_null_aware: false,
                    }
                    .into();
                    match arguments {
                        Some(arguments) => InvocationExpressionNode {
                            target: Box::new(property),
                            type_arguments,
                            arguments,
                        }
                        .into(),
                        None => property,
                    }
                }
            ),
        )
    }

    // expressions.dart: primary expressions

    pub fn primary() -> impl Parser<ExpressionNode> {
        choice!(
            literal(),
            this_expression().map(ExpressionNode::from),
            super_expression().map(ExpressionNode::from),
            function_expression().map(ExpressionNode::from),
            parenthesized_or_record_literal(),
            switch_expression().map(ExpressionNode::from),
            collection_literal().map(ExpressionNode::from),
            constructor_invocation().map(ExpressionNode::from),
            constructor_invocation_with_type_arguments().map(ExpressionNode::from),
            identifier_expression().map(ExpressionNode::from),
        )
    }

    pub fn this_expression() -> impl Parser<ThisExpressionNode> {
        this_token().map(|_| ThisExpressionNode)
    }

    pub fn super_expression() -> impl Parser<SuperExpressionNode> {
        super_token().map(|_| SuperExpressionNode)
    }

    pub fn identifier_expression() -> impl Parser<IdentifierNode> {
        identifier().map(|name| IdentifierNode { name })
    }

    /// Constructor invocation (`new Foo(...)` or `const Foo(...)`).
    pub fn constructor_invocation() -> impl Parser<InvocationExpressionNode> {
        seq!(
            choice!(new_token(), const_token()),
            named_type(),
            seq!(tok(".", &hidden_stuff_whitespace()), identifier() => |_, name| name).opt(),
            argument_list()
            => |_, r#type, constructor, arguments| InvocationExpressionNode {
                target: Box::new(constructor_target(r#type.name, constructor)),
                type_arguments: r#type.type_arguments,
                arguments,
            }
        )
    }

    /// Constructor invocation without `new` or `const` that has type arguments (`Foo<int>(...)`
    /// or `Foo<int>.named(...)`).
    pub fn constructor_invocation_with_type_arguments() -> impl Parser<InvocationExpressionNode> {
        seq!(
            qualified_identifier(),
            type_arguments(),
            seq!(tok(".", &hidden_stuff_whitespace()), identifier() => |_, name| name).opt(),
            argument_list()
            => |name, type_arguments, constructor, arguments| InvocationExpressionNode {
                target: Box::new(constructor_target(name, constructor)),
                type_arguments,
                arguments,
            }
        )
    }

    /// Parenthesized expression or record literal `(...)`.
    pub fn parenthesized_or_record_literal() -> impl Parser<ExpressionNode> {
        seq!(
            const_token().opt(),
            tok("(", &hidden_stuff_whitespace()),
            record_literal_field()
                .plus_sep(tok(",", &hidden_stuff_whitespace()), Trailing::Disallowed)
                .opt_with(Vec::new()),
            seq!(
                tok(",", &hidden_stuff_whitespace()).opt(),
                tok(")", &hidden_stuff_whitespace()),
            )
            => |const_keyword, _, mut fields: Vec<RecordLiteralFieldNode>, (comma, _)| {
                // Plain (expr) parenthesized: 1 field, no name, no trailing comma, no const
                if fields.len() == 1
                    && fields[0].name.is_none()
                    && comma.is_none()
                    && const_keyword.is_none()
                {
                    let field = fields.remove(0);
                    ParenthesizedExpressionNode { expression: Box::new(field.value) }.into()
                } else {
                    RecordLiteralNode { fields, is_const: const_keyword.is_some() }.into()
                }
            }
        )
    }

    pub fn record_literal_field() -> impl Parser<RecordLiteralFieldNode> {
        choice!(
            seq!(
                identifier(),
                tok(":", &hidden_stuff_whitespace()),
                expression()
                => |name, _, value| RecordLiteralFieldNode { name: Some(name), value }
            ),
            expression().map(|value| RecordLiteralFieldNode { name: None, value }),
        )
    }

    // expressions.dart: collections (List, Set, Map)

    /// List, Set, or Map literal (`[1, 2]`, `{'a': 1}`, `<int>{1, 2}`).
    pub fn collection_literal() -> impl Parser<CollectionLiteralNode> {
        seq!(
            const_token().opt(),
            type_arguments().opt().map(Option::unwrap_or_default),
            choice!(
                // List literal [...]
                seq!(
                    tok("[", &hidden_stuff_whitespace()),
                    collection_element()
                        .plus_sep(tok(",", &hidden_stuff_whitespace()), Trailing::Disallowed)
                        .opt_with(Vec::new()),
                    seq!(
                        tok(",", &hidden_stuff_whitespace()).opt(),
                        tok("]", &hidden_stuff_whitespace()),
                    )
                    => |_, elements, _| elements
                ),
                // Set / Map literal {...}
                seq!(
                    tok("{", &hidden_stuff_whitespace()),
                    collection_element()
                        .plus_sep(tok(",", &hidden_stuff_whitespace()), Trailing::Disallowed)
                        .opt_with(Vec::new()),
                    seq!(
                        tok(",", &hidden_stuff_whitespace()).opt(),
                        tok("}", &hidden_stuff_whitespace()),
                    )
                    => |_, elements, _| elements
                ),
            )
            => |const_keyword, type_arguments, elements| CollectionLiteralNode {
                type_arguments,
                elements,
                is_const: const_keyword.is_some(),
            }
        )
    }

    pub fn collection_element() -> impl Parser<CollectionElementNode> {
        choice!(
            spread_element().map(CollectionElementNode::from),
            if_element().map(CollectionElementNode::from),
            for_element(),
            map_entry_element().map(CollectionElementNode::from),
            expression_element().map(CollectionElementNode::from),
        )
    }

    pub fn expression_element() -> impl Parser<ExpressionElementNode> {
        seq!(
            tok("?", &hidden_stuff_whitespace()).opt(),
            expression()
            => |q, expression| ExpressionElementNode { expression, is_null_aware: q.is_some() }
        )
    }

    pub fn map_entry_element() -> impl Parser<MapEntryElementNode> {
        seq!(
            tok("?", &hidden_stuff_whitespace()).opt(),
            expression(),
            tok(":", &hidden_stuff_whitespace()),
            seq!(tok("?", &hidden_stuff_whitespace()).opt(), expression())
            => |key_q, key, _, (value_q, value)| MapEntryElementNode {
                key,
                value,
                is_key_null_aware: key_q.is_some(),
                is_value_null_aware: value_q.is_some(),
            }
        )
    }

    pub fn spread_element() -> impl Parser<SpreadElementNode> {
        seq!(
            choice!(
                tok("...?", &hidden_stuff_whitespace()),
                tok("...", &hidden_stuff_whitespace()),
            ),
            expression()
            => |op: Token<String>, expression| SpreadElementNode {
                expression,
                is_null_aware: op.value == "...?",
            }
        )
    }

    pub fn if_element() -> impl Parser<IfElementNode> {
        seq!(
            if_token(),
            tok("(", &hidden_stuff_whitespace()),
            if_condition(),
            tok(")", &hidden_stuff_whitespace()),
            collection_element(),
            seq!(else_token(), collection_element() => |_, e| e).opt()
            => |_, _, (condition, case_pattern, when_guard), _, then_element, else_element| {
                IfElementNode {
                    condition,
                    case_pattern,
                    when_guard,
                    then_element: Box::new(then_element),
                    else_element: else_element.map(Box::new),
                }
            }
        )
    }

    pub fn if_condition() -> impl Parser<IfCondition> {
        choice!(
            // Pattern if: expr case pattern [when guard]
            seq!(
                expression(),
                case_token(),
                dart_pattern(),
                pattern_guard().opt()
                => |expression, _, pattern, guard| (expression, Some(pattern), guard)
            ),
            // Normal if: expr
            expression().map(|expression| (expression, None, None)),
        )
    }

    pub fn for_element() -> impl Parser<CollectionElementNode> {
        choice!(
            seq!(
                await_token().opt(),
                for_token(),
                tok("(", &hidden_stuff_whitespace()),
                for_in_parts(),
                seq!(tok(")", &hidden_stuff_whitespace()), collection_element())
                => |await_keyword, _, _, parts: ForInParts, (_, body)| ForInElementNode {
                    variable: parts.variable,
                    pattern: parts.pattern,
                    iterable: parts.iterable,
                    body: Box::new(body),
                    is_async: await_keyword.is_some(),
                }
                .into()
            ),
            seq!(
                for_token(),
                tok("(", &hidden_stuff_whitespace()),
                classic_for_parts(),
                tok(")", &hidden_stuff_whitespace()),
                collection_element()
                => |_, _, parts: ClassicForParts, _, body| ForElementNode {
                    initialization: parts.init.map(Box::new),
                    condition: parts.condition,
                    updates: parts.updates,
                    body: Box::new(body),
                }
                .into()
            ),
        )
    }

    // expressions.dart: switch expression (Dart 3)

    pub fn switch_expression() -> impl Parser<SwitchExpressionNode> {
        seq!(
            switch_token(),
            tok("(", &hidden_stuff_whitespace()),
            expression(),
            tok(")", &hidden_stuff_whitespace()),
            seq!(
                tok("{", &hidden_stuff_whitespace()),
                switch_expression_case()
                    .plus_sep(tok(",", &hidden_stuff_whitespace()), Trailing::Disallowed)
                    .opt_with(Vec::new()),
                seq!(
                    tok(",", &hidden_stuff_whitespace()).opt(),
                    tok("}", &hidden_stuff_whitespace()),
                )
                => |_, cases, _| cases
            )
            => |_, _, expression, _, cases| SwitchExpressionNode {
                expression: Box::new(expression),
                cases,
            }
        )
    }

    pub fn switch_expression_case() -> impl Parser<SwitchExpressionCaseNode> {
        seq!(
            dart_pattern(),
            pattern_guard().opt(),
            tok("=>", &hidden_stuff_whitespace()),
            expression()
            => |pattern, when_guard, _, body| SwitchExpressionCaseNode { pattern, when_guard, body }
        )
    }

    // expressions.dart: function expression / closures

    /// Like Dart's, this reads an `async` or `sync*` modifier but drops it: the body's `is_async`
    /// and `is_generator` stay false.
    pub fn function_expression() -> impl Parser<FunctionExpressionNode> {
        seq!(
            type_parameters().opt().map(Option::unwrap_or_default),
            formal_parameters(),
            async_or_sync_modifier().opt(),
            function_body()
            => |type_parameters, parameters, _, body| FunctionExpressionNode {
                type_parameters,
                parameters,
                body,
            }
        )
    }

    pub fn async_or_sync_modifier() -> impl Parser<String> {
        choice_unit!(
            seq!(async_token(), tok("*", &hidden_stuff_whitespace())),
            async_token(),
            seq!(sync_token(), tok("*", &hidden_stuff_whitespace())),
        )
        .input()
    }

    pub fn function_body() -> impl Parser<FunctionBodyNode> {
        choice!(
            // Arrow body: => expr
            seq!(
                tok("=>", &hidden_stuff_whitespace()),
                expression()
                => |_, expression| ExpressionFunctionBodyNode {
                    expression: Box::new(expression),
                    is_async: false,
                    is_generator: false,
                }
                .into()
            ),
            // Block body: { statements }
            block().map(|block| {
                BlockFunctionBodyNode {
                    block,
                    is_async: false,
                    is_generator: false,
                }
                .into()
            }),
        )
    }

    // expressions.dart: argument list

    pub fn argument_list() -> impl Parser<Vec<ArgumentNode>> {
        seq!(
            tok("(", &hidden_stuff_whitespace()),
            argument()
                .plus_sep(tok(",", &hidden_stuff_whitespace()), Trailing::Disallowed)
                .opt_with(Vec::new()),
            seq!(
                tok(",", &hidden_stuff_whitespace()).opt(),
                tok(")", &hidden_stuff_whitespace()),
            )
            => |_, arguments, _| arguments
        )
    }

    pub fn argument() -> impl Parser<ArgumentNode> {
        choice!(
            seq!(
                identifier(),
                tok(":", &hidden_stuff_whitespace()),
                expression()
                => |name, _, value| ArgumentNode { name: Some(name), value }
            ),
            expression().map(|value| ArgumentNode { name: None, value }),
        )
    }

    // statements.dart

    /// The main statement production.
    pub fn statement() -> impl Parser<StatementNode> {
        choice!(
            empty_statement().map(StatementNode::from),
            labeled_statement().map(StatementNode::from),
            block().map(StatementNode::from),
            function_declaration_statement().map(StatementNode::from),
            pattern_variable_declaration_statement().map(StatementNode::from),
            variable_declaration_statement().map(StatementNode::from),
            if_statement().map(StatementNode::from),
            for_statement(),
            while_statement().map(StatementNode::from),
            do_while_statement().map(StatementNode::from),
            switch_statement().map(StatementNode::from),
            try_statement().map(StatementNode::from),
            return_statement().map(StatementNode::from),
            break_statement().map(StatementNode::from),
            continue_statement().map(StatementNode::from),
            rethrow_statement().map(StatementNode::from),
            yield_statement().map(StatementNode::from),
            assert_statement().map(StatementNode::from),
            expression_statement().map(StatementNode::from),
        )
    }

    /// A function declaration used as a statement.
    pub fn function_declaration_statement() -> impl Parser<FunctionDeclarationStatementNode> {
        function_declaration().map(|declaration| FunctionDeclarationStatementNode { declaration })
    }

    // statements.dart: block & expression statement

    pub fn block() -> impl Parser<BlockStatementNode> {
        seq!(
            tok("{", &hidden_stuff_whitespace()),
            statement().star(),
            tok("}", &hidden_stuff_whitespace())
            => |_, statements, _| BlockStatementNode { statements }
        )
    }

    pub fn empty_statement() -> impl Parser<EmptyStatementNode> {
        tok(";", &hidden_stuff_whitespace()).map(|_| EmptyStatementNode)
    }

    pub fn expression_statement() -> impl Parser<ExpressionStatementNode> {
        seq!(
            expression(),
            tok(";", &hidden_stuff_whitespace())
            => |expression, _| ExpressionStatementNode { expression: Box::new(expression) }
        )
    }

    pub fn labeled_statement() -> impl Parser<LabeledStatementNode> {
        seq!(
            identifier(),
            tok(":", &hidden_stuff_whitespace()),
            statement()
            => |label, _, statement| LabeledStatementNode { label, statement: Box::new(statement) }
        )
    }

    // statements.dart: variable declarations

    pub fn pattern_variable_declaration_statement()
    -> impl Parser<PatternVariableDeclarationStatementNode> {
        seq!(
            choice!(var_token(), final_token()).map(|t| t.value),
            outer_pattern(),
            tok("=", &hidden_stuff_whitespace()),
            seq!(expression(), tok(";", &hidden_stuff_whitespace()))
            => |keyword, pattern, _, (expression, _)| PatternVariableDeclarationStatementNode {
                keyword,
                pattern: Box::new(pattern),
                expression: Box::new(expression),
            }
        )
    }

    pub fn variable_declaration_statement() -> impl Parser<VariableDeclarationStatementNode> {
        seq!(variable_declaration(), tok(";", &hidden_stuff_whitespace()) => |declaration, _| declaration)
    }

    pub fn variable_declaration() -> impl Parser<VariableDeclarationStatementNode> {
        choice!(
            // 1. var x = 1, y = 2; (var cannot be accompanied by a type)
            seq!(
                late_token().opt(),
                var_token(),
                variable_declarator()
                    .plus_sep(tok(",", &hidden_stuff_whitespace()), Trailing::Disallowed)
                => |late, _, variables| VariableDeclarationStatementNode {
                    variables,
                    is_late: late.is_some(),
                    is_var: true,
                    ..VariableDeclarationStatementNode::default()
                }
            ),
            // 2. final / const with explicit type: final int x = 1;
            seq!(
                late_token().opt(),
                choice!(final_token(), const_token()),
                dart_type(),
                variable_declarator()
                    .plus_sep(tok(",", &hidden_stuff_whitespace()), Trailing::Disallowed)
                => |late, modifier: Token<String>, r#type, variables| VariableDeclarationStatementNode {
                    variables,
                    r#type: Some(r#type),
                    is_late: late.is_some(),
                    is_final: modifier.value == "final",
                    is_const: modifier.value == "const",
                    ..VariableDeclarationStatementNode::default()
                }
            ),
            // 3. final / const without type: final x = 1;
            seq!(
                late_token().opt(),
                choice!(final_token(), const_token()),
                variable_declarator()
                    .plus_sep(tok(",", &hidden_stuff_whitespace()), Trailing::Disallowed)
                => |late, modifier: Token<String>, variables| VariableDeclarationStatementNode {
                    variables,
                    is_late: late.is_some(),
                    is_final: modifier.value == "final",
                    is_const: modifier.value == "const",
                    ..VariableDeclarationStatementNode::default()
                }
            ),
            // 4. With type only (no final/const/var): int x = 1;
            seq!(
                late_token().opt(),
                dart_type(),
                variable_declarator()
                    .plus_sep(tok(",", &hidden_stuff_whitespace()), Trailing::Disallowed)
                => |late, r#type, variables| VariableDeclarationStatementNode {
                    variables,
                    r#type: Some(r#type),
                    is_late: late.is_some(),
                    ..VariableDeclarationStatementNode::default()
                }
            ),
        )
    }

    pub fn variable_declarator() -> impl Parser<VariableDeclaratorNode> {
        seq!(
            identifier(),
            seq!(tok("=", &hidden_stuff_whitespace()), expression() => |_, e| e).opt()
            => |name, initializer| VariableDeclaratorNode {
                name,
                initializer: initializer.map(Box::new),
            }
        )
    }

    // statements.dart: if statement

    pub fn if_statement() -> impl Parser<IfStatementNode> {
        seq!(
            if_token(),
            tok("(", &hidden_stuff_whitespace()),
            if_condition(),
            tok(")", &hidden_stuff_whitespace()),
            statement(),
            seq!(else_token(), statement() => |_, s| s).opt()
            => |_, _, (condition, case_pattern, when_guard), _, then_branch, else_branch| {
                IfStatementNode {
                    condition: Box::new(condition),
                    case_pattern: case_pattern.map(Box::new),
                    when_guard: when_guard.map(Box::new),
                    then_branch: Box::new(then_branch),
                    else_branch: else_branch.map(Box::new),
                }
            }
        )
    }

    // statements.dart: switch statement

    pub fn switch_statement() -> impl Parser<SwitchStatementNode> {
        seq!(
            switch_token(),
            tok("(", &hidden_stuff_whitespace()),
            expression(),
            tok(")", &hidden_stuff_whitespace()),
            seq!(
                tok("{", &hidden_stuff_whitespace()),
                switch_case().star(),
                tok("}", &hidden_stuff_whitespace())
                => |_, cases, _| cases
            )
            => |_, _, expression, _, cases| SwitchStatementNode {
                expression: Box::new(expression),
                cases,
            }
        )
    }

    pub fn switch_case() -> impl Parser<SwitchPatternCaseNode> {
        choice!(
            // Standard case pattern [when guard]: statements
            seq!(
                seq!(identifier(), tok(":", &hidden_stuff_whitespace()) => |label, _| label).star(),
                seq!(
                    case_token(),
                    dart_pattern(),
                    seq!(pattern_guard().opt(), tok(":", &hidden_stuff_whitespace()))
                    => |_, pattern, (guard, _)| (pattern, guard)
                )
                .plus(),
                statement().star()
                => |labels, patterns_and_guards: Vec<(PatternNode, Option<ExpressionNode>)>, statements| {
                    let mut patterns = Vec::new();
                    let mut when_guard = None;
                    for (pattern, guard) in patterns_and_guards {
                        patterns.push(pattern);
                        when_guard = guard;
                    }
                    SwitchPatternCaseNode {
                        labels,
                        patterns,
                        when_guard: when_guard.map(Box::new),
                        is_default: false,
                        statements,
                    }
                }
            ),
            // Default: statements
            seq!(
                seq!(identifier(), tok(":", &hidden_stuff_whitespace()) => |label, _| label).star(),
                seq!(default_token(), tok(":", &hidden_stuff_whitespace())),
                statement().star()
                => |labels, _, statements| SwitchPatternCaseNode {
                    labels,
                    is_default: true,
                    statements,
                    ..SwitchPatternCaseNode::default()
                }
            ),
        )
    }

    // statements.dart: loops

    pub fn for_statement() -> impl Parser<StatementNode> {
        choice!(
            seq!(
                await_token().opt(),
                for_token(),
                tok("(", &hidden_stuff_whitespace()),
                for_in_parts(),
                seq!(tok(")", &hidden_stuff_whitespace()), statement())
                => |await_keyword, _, _, parts: ForInParts, (_, body)| ForInStatementNode {
                    variable: parts.variable,
                    pattern: parts.pattern.map(Box::new),
                    iterable: Box::new(parts.iterable),
                    body: Box::new(body),
                    is_async: await_keyword.is_some(),
                }
                .into()
            ),
            seq!(
                for_token(),
                tok("(", &hidden_stuff_whitespace()),
                classic_for_parts(),
                tok(")", &hidden_stuff_whitespace()),
                statement()
                => |_, _, parts: ClassicForParts, _, body| ForStatementNode {
                    initialization: parts.init.map(Box::new),
                    condition: parts.condition.map(Box::new),
                    updates: parts.updates,
                    body: Box::new(body),
                }
                .into()
            ),
        )
    }

    pub fn for_in_parts() -> impl Parser<ForInParts> {
        choice!(
            // Pattern for-in: for (var (a, b) in iterable)
            seq!(
                seq!(choice!(var_token(), final_token()), outer_pattern() => |_, p| p),
                in_token(),
                expression()
                => |pattern, _, iterable| ForInParts { variable: None, pattern: Some(pattern), iterable }
            ),
            // Variable for-in: for (var x in iterable)
            seq!(
                variable_declaration(),
                in_token(),
                expression()
                => |variable, _, iterable| ForInParts { variable: Some(variable), pattern: None, iterable }
            ),
            // Identifier for-in: for (x in iterable)
            seq!(
                identifier(),
                in_token(),
                expression()
                => |name, _, iterable| ForInParts {
                    variable: Some(VariableDeclarationStatementNode {
                        variables: vec![VariableDeclaratorNode { name, initializer: None }],
                        ..VariableDeclarationStatementNode::default()
                    }),
                    pattern: None,
                    iterable,
                }
            ),
        )
    }

    pub fn classic_for_parts() -> impl Parser<ClassicForParts> {
        seq!(
            choice!(
                variable_declaration_statement().map(|s| Some(StatementNode::from(s))),
                seq!(expression().opt(), tok(";", &hidden_stuff_whitespace()) => |e, _| {
                    e.map(|e| ExpressionStatementNode { expression: Box::new(e) }.into())
                }),
            ),
            expression().opt(),
            tok(";", &hidden_stuff_whitespace()),
            expression()
                .plus_sep(tok(",", &hidden_stuff_whitespace()), Trailing::Disallowed)
                .opt_with(Vec::new()),
            epsilon()
            => |init, condition, _, updates, _| ClassicForParts { init, condition, updates }
        )
    }

    pub fn while_statement() -> impl Parser<WhileStatementNode> {
        seq!(
            while_token(),
            tok("(", &hidden_stuff_whitespace()),
            expression(),
            tok(")", &hidden_stuff_whitespace()),
            statement()
            => |_, _, condition, _, body| WhileStatementNode {
                condition: Box::new(condition),
                body: Box::new(body),
            }
        )
    }

    pub fn do_while_statement() -> impl Parser<DoWhileStatementNode> {
        seq!(
            do_token(),
            statement(),
            while_token(),
            tok("(", &hidden_stuff_whitespace()),
            expression(),
            seq!(tok(")", &hidden_stuff_whitespace()), tok(";", &hidden_stuff_whitespace()))
            => |_, body, _, _, condition, _| DoWhileStatementNode {
                body: Box::new(body),
                condition: Box::new(condition),
            }
        )
    }

    // statements.dart: try-catch-finally

    pub fn try_statement() -> impl Parser<TryStatementNode> {
        seq!(
            try_token(),
            block(),
            choice!(
                seq!(catch_clause().plus(), finally_clause().opt()),
                finally_clause().map(|finally| (Vec::new(), Some(finally))),
            )
            => |_, body, (catch_clauses, finally_block)| TryStatementNode {
                body,
                catch_clauses,
                finally_block,
            }
        )
    }

    pub fn catch_clause() -> impl Parser<CatchClauseNode> {
        seq!(
            choice!(
                // on Type catch (e, s)
                seq!(
                    on_token(),
                    dart_type(),
                    catch_parameters().opt(),
                    block()
                    => |_, r#type, params: Option<(String, Option<String>)>, body| {
                        let (exception_parameter, stack_trace_parameter) = match params {
                            Some((e, s)) => (Some(e), s),
                            None => (None, None),
                        };
                        CatchClauseNode {
                            exception_type: Some(r#type),
                            exception_parameter,
                            stack_trace_parameter,
                            body,
                        }
                    }
                ),
                // catch (e, s)
                seq!(
                    catch_parameters(),
                    block()
                    => |(e, s), body| CatchClauseNode {
                        exception_type: None,
                        exception_parameter: Some(e),
                        stack_trace_parameter: s,
                        body,
                    }
                ),
            ),
            epsilon()
            => |clause, _| clause
        )
    }

    pub fn catch_parameters() -> impl Parser<(String, Option<String>)> {
        seq!(
            catch_token(),
            tok("(", &hidden_stuff_whitespace()),
            identifier(),
            seq!(tok(",", &hidden_stuff_whitespace()), identifier() => |_, s| s).opt(),
            tok(")", &hidden_stuff_whitespace())
            => |_, _, e, s, _| (e, s)
        )
    }

    pub fn finally_clause() -> impl Parser<BlockStatementNode> {
        seq!(finally_token(), block() => |_, block| block)
    }

    // statements.dart: control flow (return, break, continue, rethrow, yield, assert)

    pub fn return_statement() -> impl Parser<ReturnStatementNode> {
        seq!(
            return_token(),
            expression().opt(),
            tok(";", &hidden_stuff_whitespace())
            => |_, expression, _| ReturnStatementNode { expression: expression.map(Box::new) }
        )
    }

    pub fn break_statement() -> impl Parser<BreakStatementNode> {
        seq!(
            break_token(),
            identifier().opt(),
            tok(";", &hidden_stuff_whitespace())
            => |_, label, _| BreakStatementNode { label }
        )
    }

    pub fn continue_statement() -> impl Parser<ContinueStatementNode> {
        seq!(
            continue_token(),
            identifier().opt(),
            tok(";", &hidden_stuff_whitespace())
            => |_, label, _| ContinueStatementNode { label }
        )
    }

    pub fn rethrow_statement() -> impl Parser<RethrowStatementNode> {
        seq!(rethrow_token(), tok(";", &hidden_stuff_whitespace()) => |_, _| RethrowStatementNode)
    }

    pub fn yield_statement() -> impl Parser<YieldStatementNode> {
        seq!(
            yield_token(),
            tok("*", &hidden_stuff_whitespace()).opt(),
            expression(),
            tok(";", &hidden_stuff_whitespace())
            => |_, star, expression, _| YieldStatementNode {
                expression: Box::new(expression),
                is_star: star.is_some(),
            }
        )
    }

    pub fn assert_statement() -> impl Parser<AssertStatementNode> {
        seq!(
            assert_token(),
            tok("(", &hidden_stuff_whitespace()),
            expression(),
            seq!(tok(",", &hidden_stuff_whitespace()), expression() => |_, m| m).opt(),
            tok(",", &hidden_stuff_whitespace()).opt(),
            seq!(tok(")", &hidden_stuff_whitespace()), tok(";", &hidden_stuff_whitespace()))
            => |_, _, condition, message, _, _| AssertStatementNode {
                condition: Box::new(condition),
                message: message.map(Box::new),
            }
        )
    }

    // declarations.dart: compilation unit

    pub fn compilation_unit() -> impl Parser<CompilationUnitNode> {
        seq!(
            hashbang().opt(),
            library_directive().opt(),
            directive().star(),
            top_level_definition().star(),
            hidden_stuff_whitespace().star()
            => |hashbang, library, directives, declarations, _| CompilationUnitNode {
                hashbang,
                directives: library.map(DirectiveNode::from).into_iter().chain(directives).collect(),
                declarations,
            }
        )
    }

    // declarations.dart: directives

    pub fn directive() -> impl Parser<DirectiveNode> {
        seq!(
            metadata_list(),
            choice!(
                import_directive().map(DirectiveNode::from),
                export_directive().map(DirectiveNode::from),
                part_of_directive().map(DirectiveNode::from),
                part_directive().map(DirectiveNode::from),
            )
            => |_, directive| directive
        )
    }

    pub fn library_directive() -> impl Parser<LibraryDirectiveNode> {
        seq!(
            metadata_list(),
            library_token(),
            qualified_identifier().opt(),
            tok(";", &hidden_stuff_whitespace())
            => |_, _, name, _| LibraryDirectiveNode { name }
        )
    }

    pub fn part_of_directive() -> impl Parser<PartOfDirectiveNode> {
        seq!(
            part_token(),
            of_token(),
            choice!(simple_string_literal().map(|s| s.value), qualified_identifier()),
            tok(";", &hidden_stuff_whitespace())
            => |_, _, library, _| PartOfDirectiveNode { library }
        )
    }

    pub fn part_directive() -> impl Parser<PartDirectiveNode> {
        seq!(
            part_token(),
            simple_string_literal(),
            tok(";", &hidden_stuff_whitespace())
            => |_, uri, _| PartDirectiveNode { uri: uri.value }
        )
    }

    /// Dart's version ends in an `epsilon()` to make up a `seq4`; this one doesn't need it.
    pub fn configuration_uri() -> impl Parser<ConfigurationUriNode> {
        let ws = &hidden_stuff_whitespace();
        seq!(
            if_token(),
            tok("(", ws),
            qualified_identifier(),
            seq!(tok("==", ws), simple_string_literal() => |_, s| s.value).opt(),
            tok(")", ws),
            simple_string_literal()
            => |_, _, name, value, _, uri| ConfigurationUriNode { name, value, uri: uri.value }
        )
    }

    pub fn import_directive() -> impl Parser<ImportDirectiveNode> {
        seq!(
            import_token(),
            simple_string_literal(),
            configuration_uri().star(),
            deferred_token().opt(),
            seq!(as_token(), identifier() => |_, name| name).opt(),
            combinator().star(),
            tok(";", &hidden_stuff_whitespace())
            => |_, uri, configurations, deferred, as_name, combinators, _| ImportDirectiveNode {
                uri: uri.value,
                configurations,
                is_deferred: deferred.is_some(),
                as_name,
                combinators,
            }
        )
    }

    pub fn export_directive() -> impl Parser<ExportDirectiveNode> {
        seq!(
            export_token(),
            simple_string_literal(),
            configuration_uri().star(),
            combinator().star(),
            tok(";", &hidden_stuff_whitespace())
            => |_, uri, configurations, combinators, _| ExportDirectiveNode {
                uri: uri.value,
                configurations,
                combinators,
            }
        )
    }

    pub fn combinator() -> impl Parser<CombinatorNode> {
        let ws = &hidden_stuff_whitespace();
        choice!(
            seq!(
                show_token(),
                identifier().plus_sep(tok(",", ws), Trailing::Disallowed)
                => |_, identifiers| ShowCombinatorNode { identifiers }.into()
            ),
            seq!(
                hide_token(),
                identifier().plus_sep(tok(",", ws), Trailing::Disallowed)
                => |_, identifiers| HideCombinatorNode { identifiers }.into()
            ),
        )
    }

    // declarations.dart: top-level definitions

    pub fn top_level_definition() -> impl Parser<DeclarationNode> {
        seq!(
            metadata_list(),
            choice!(
                class_declaration().map(DeclarationNode::from),
                mixin_declaration().map(DeclarationNode::from),
                extension_declaration().map(DeclarationNode::from),
                extension_type_declaration().map(DeclarationNode::from),
                enum_declaration().map(DeclarationNode::from),
                type_alias_declaration().map(DeclarationNode::from),
                function_declaration().map(DeclarationNode::from),
                field_declaration().map(DeclarationNode::from),
            )
            => |_, declaration| declaration
        )
    }

    // declarations.dart: class declaration

    pub fn class_declaration() -> impl Parser<ClassDeclarationNode> {
        seq!(
            class_modifier().star(),
            class_token(),
            identifier(),
            type_parameters().opt_with(Vec::new()),
            seq!(extends_token(), dart_type() => |_, r#type| r#type).opt(),
            optional_type_list_clause(with_token(), type_list()),
            optional_type_list_clause(implements_token(), type_list()),
            class_body()
            => |modifiers, _, name, type_parameters, superclass, mixins, interfaces, members| {
                ClassDeclarationNode {
                    name,
                    modifiers,
                    type_parameters,
                    superclass,
                    mixins,
                    interfaces,
                    members,
                }
            }
        )
    }

    pub fn class_modifier() -> impl Parser<String> {
        choice!(
            abstract_token(),
            base_token(),
            interface_token(),
            final_token(),
            sealed_token(),
            mixin_token(),
        )
        .map(|t| t.value)
    }

    pub fn class_body() -> impl Parser<Vec<DeclarationNode>> {
        let ws = &hidden_stuff_whitespace();
        choice!(
            tok(";", ws).map(|_| Vec::new()),
            seq!(
                tok("{", ws),
                class_member_definition().star(),
                tok("}", ws)
                => |_, members, _| members
            ),
        )
    }

    pub fn type_list() -> impl Parser<Vec<TypeNode>> {
        dart_type().plus_sep(tok(",", &hidden_stuff_whitespace()), Trailing::Disallowed)
    }

    // declarations.dart: mixin declaration

    pub fn mixin_declaration() -> impl Parser<MixinDeclarationNode> {
        seq!(
            base_token().opt(),
            mixin_token(),
            identifier(),
            type_parameters().opt_with(Vec::new()),
            optional_type_list_clause(on_token(), type_list()),
            optional_type_list_clause(implements_token(), type_list()),
            class_body()
            => |base, _, name, type_parameters, on_types, interfaces, members| {
                MixinDeclarationNode {
                    name,
                    is_base: base.is_some(),
                    type_parameters,
                    on_types,
                    interfaces,
                    members,
                }
            }
        )
    }

    // declarations.dart: extension and extension type declarations

    pub fn extension_declaration() -> impl Parser<ExtensionDeclarationNode> {
        seq!(
            extension_token(),
            identifier().only_if(|name: &String| name != "on").opt(),
            type_parameters().opt_with(Vec::new()),
            on_token(),
            dart_type(),
            class_body()
            => |_, name, type_parameters, _, on_type, members| ExtensionDeclarationNode {
                name,
                type_parameters,
                on_type,
                members,
            }
        )
    }

    /// Dart nests the header in a `seq3` and ends in an `epsilon()` to make up a `seq8`; this one
    /// lists the parts flat.
    pub fn extension_type_declaration() -> impl Parser<ExtensionTypeDeclarationNode> {
        let ws = &hidden_stuff_whitespace();
        seq!(
            extension_token(),
            type_token(),
            const_token().opt(),
            identifier(),
            type_parameters().opt_with(Vec::new()),
            seq!(
                tok(".", ws),
                choice!(identifier(), new_token().map(|t| t.value))
                => |_, name| name
            )
            .opt(),
            seq!(
                tok("(", ws),
                metadata_list(),
                dart_type(),
                identifier(),
                tok(")", ws)
                => |_, _, r#type, name, _| (r#type, name)
            ),
            optional_type_list_clause(implements_token(), type_list()),
            class_body()
            => |_, _, is_const, name, type_parameters, constructor_name, representation, interfaces, members| {
                ExtensionTypeDeclarationNode {
                    name,
                    constructor_name,
                    is_const: is_const.is_some(),
                    type_parameters,
                    representation_type: representation.0,
                    representation_name: representation.1,
                    interfaces,
                    members,
                }
            }
        )
    }

    // declarations.dart: enum declaration

    pub fn enum_declaration() -> impl Parser<EnumDeclarationNode> {
        let ws = &hidden_stuff_whitespace();
        seq!(
            enum_token(),
            identifier(),
            type_parameters().opt_with(Vec::new()),
            optional_type_list_clause(with_token(), type_list()),
            optional_type_list_clause(implements_token(), type_list()),
            tok("{", ws),
            enum_body(),
            tok("}", ws)
            => |_, name, type_parameters, mixins, interfaces, _, (constants, members), _| {
                EnumDeclarationNode {
                    name,
                    type_parameters,
                    mixins,
                    interfaces,
                    constants,
                    members,
                }
            }
        )
    }

    pub fn enum_body() -> impl Parser<EnumBody> {
        let ws = &hidden_stuff_whitespace();
        seq!(
            enum_constant().plus_sep(tok(",", ws), Trailing::Disallowed).opt_with(Vec::new()),
            tok(",", ws).opt(),
            seq!(tok(";", ws), class_member_definition().star() => |_, members| members)
                .opt_with(Vec::new())
            => |constants, _, members| (constants, members)
        )
    }

    pub fn enum_constant() -> impl Parser<EnumConstantNode> {
        seq!(
            metadata_list(),
            identifier(),
            type_arguments().opt_with(Vec::new()),
            argument_list().opt_with(Vec::new())
            => |_, name, type_arguments, arguments| EnumConstantNode {
                name,
                arguments,
                type_arguments,
            }
        )
    }

    // declarations.dart: type alias (typedef)

    pub fn type_alias_declaration() -> impl Parser<TypeAliasDeclarationNode> {
        let ws = &hidden_stuff_whitespace();
        choice!(
            // 1. New-style: typedef Name<T> = Type;
            seq!(
                typedef_token(),
                identifier(),
                type_parameters().opt_with(Vec::new()),
                tok("=", ws),
                dart_type(),
                tok(";", ws)
                => |_, name, type_parameters, _, r#type, _| TypeAliasDeclarationNode {
                    name,
                    type_parameters,
                    r#type,
                }
            ),
            // 2. Old-style with return type: typedef Type Name<T>(params);
            seq!(
                typedef_token(),
                dart_type(),
                identifier(),
                type_parameters().opt_with(Vec::new()),
                formal_parameters(),
                tok(";", ws)
                => |_, return_type, name, type_parameters, parameters, _| TypeAliasDeclarationNode {
                    name,
                    type_parameters,
                    r#type: FunctionTypeNode {
                        return_type: Some(Box::new(return_type)),
                        parameters,
                        ..FunctionTypeNode::default()
                    }
                    .into(),
                }
            ),
            // 3. Old-style untyped: typedef Name<T>(params);
            seq!(
                typedef_token(),
                identifier(),
                type_parameters().opt_with(Vec::new()),
                formal_parameters(),
                tok(";", ws)
                => |_, name, type_parameters, parameters, _| TypeAliasDeclarationNode {
                    name,
                    type_parameters,
                    r#type: FunctionTypeNode { parameters, ..FunctionTypeNode::default() }.into(),
                }
            ),
        )
    }

    // declarations.dart: class member definitions

    pub fn class_member_definition() -> impl Parser<DeclarationNode> {
        seq!(
            metadata_list(),
            choice!(
                constructor_declaration().map(DeclarationNode::from),
                function_declaration().map(DeclarationNode::from),
                field_declaration().map(DeclarationNode::from),
            )
            => |_, member| member
        )
    }

    // declarations.dart: constructor declaration

    pub fn constructor_identifier() -> impl Parser<String> {
        choice!(identifier(), new_token().map(|t| t.value))
    }

    pub fn constructor_declaration() -> impl Parser<ConstructorDeclarationNode> {
        let ws = &hidden_stuff_whitespace();
        choice!(
            // Shorthand constructor syntax: const new(...); or new.named(...);
            seq!(
                external_token().opt(),
                const_token().opt(),
                new_token(),
                seq!(choice_unit!(tok(".", ws), epsilon()), constructor_identifier() => |_, name| name)
                    .opt(),
                formal_parameters(),
                constructor_body_or_initializers()
                => |external, is_const, _, constructor_name, parameters, (initializers, body, redirected)| {
                    ConstructorDeclarationNode {
                        name: "new".to_string(),
                        constructor_name,
                        parameters,
                        initializers,
                        body: Some(body),
                        is_const: is_const.is_some(),
                        is_external: external.is_some(),
                        redirected_constructor: redirected,
                        ..ConstructorDeclarationNode::default()
                    }
                }
            ),
            // Standard constructor syntax: ClassName(...), ClassName.identifier(...) or
            // ClassName.new(...); also concise factory constructors: factory(...) or
            // factory.identifier(...)
            seq!(
                external_token().opt(),
                const_token().opt(),
                factory_token().opt(),
                identifier().opt(),
                seq!(tok(".", ws), constructor_identifier() => |_, name| name).opt(),
                formal_parameters(),
                constructor_body_or_initializers(),
            )
            .only_if_with_message(
                |parts| parts.2.is_some() || parts.3.is_some(),
                "constructor name expected".to_string(),
            )
            .map(
                |(external, is_const, factory, name, constructor_name, parameters, rest)| {
                    let (initializers, body, redirected) = rest;
                    ConstructorDeclarationNode {
                        name: name.unwrap_or_else(|| "factory".to_string()),
                        constructor_name,
                        parameters,
                        initializers,
                        body: Some(body),
                        is_const: is_const.is_some(),
                        is_factory: factory.is_some(),
                        is_external: external.is_some(),
                        redirected_constructor: redirected,
                    }
                },
            ),
        )
    }

    pub fn constructor_body_or_initializers() -> impl Parser<ConstructorRest> {
        let ws = &hidden_stuff_whitespace();
        choice!(
            // Redirecting factory constructor: = OtherClass.name; or = OtherClass<T>.name;
            seq!(
                tok("=", ws),
                seq!(dart_type(), seq!(tok(".", ws), constructor_identifier()).opt()).input(),
                tok(";", ws)
                => |_, target, _| (Vec::new(), EmptyFunctionBodyNode.into(), Some(target))
            ),
            // Initializers + body: : super(), a = 1 { ... } or ; or => expr;
            seq!(
                constructor_initializers().opt_with(Vec::new()),
                method_body()
                => |initializers, body| (initializers, body, None)
            ),
        )
    }

    pub fn constructor_initializers() -> impl Parser<Vec<ConstructorInitializerNode>> {
        let ws = &hidden_stuff_whitespace();
        seq!(
            tok(":", ws),
            constructor_initializer().plus_sep(tok(",", ws), Trailing::Disallowed)
            => |_, initializers| initializers
        )
    }

    pub fn constructor_initializer() -> impl Parser<ConstructorInitializerNode> {
        choice!(
            super_constructor_initializer().map(ConstructorInitializerNode::from),
            redirecting_constructor_initializer().map(ConstructorInitializerNode::from),
            assert_initializer().map(ConstructorInitializerNode::from),
            field_initializer().map(ConstructorInitializerNode::from),
        )
    }

    pub fn super_constructor_initializer() -> impl Parser<SuperConstructorInitializerNode> {
        seq!(
            super_token(),
            seq!(tok(".", &hidden_stuff_whitespace()), identifier() => |_, name| name).opt(),
            argument_list()
            => |_, constructor_name, arguments| SuperConstructorInitializerNode {
                constructor_name,
                arguments,
            }
        )
    }

    pub fn redirecting_constructor_initializer()
    -> impl Parser<RedirectingConstructorInitializerNode> {
        seq!(
            this_token(),
            seq!(tok(".", &hidden_stuff_whitespace()), identifier() => |_, name| name).opt(),
            argument_list()
            => |_, constructor_name, arguments| RedirectingConstructorInitializerNode {
                constructor_name,
                arguments,
            }
        )
    }

    pub fn field_initializer() -> impl Parser<FieldInitializerNode> {
        let ws = &hidden_stuff_whitespace();
        seq!(
            seq!(this_token(), tok(".", ws)).opt(),
            identifier(),
            tok("=", ws),
            expression()
            => |this_dot, field_name, _, value| FieldInitializerNode {
                field_name,
                value: Box::new(value),
                has_this: this_dot.is_some(),
            }
        )
    }

    pub fn assert_initializer() -> impl Parser<AssertInitializerNode> {
        let ws = &hidden_stuff_whitespace();
        seq!(
            assert_token(),
            tok("(", ws),
            expression(),
            seq!(tok(",", ws), expression() => |_, message| message).opt(),
            seq!(tok(",", ws).opt(), tok(")", ws))
            => |_, _, condition, message, _| AssertInitializerNode {
                assert_statement: AssertStatementNode {
                    condition: Box::new(condition),
                    message: message.map(Box::new),
                },
            }
        )
    }

    // declarations.dart: function and method declarations

    pub fn function_declaration() -> impl Parser<FunctionDeclarationNode> {
        choice!(
            operator_declaration(),
            getter_declaration(),
            setter_declaration(),
            method_or_function_declaration(),
        )
    }

    /// Like Dart's, this drops the `async`, `async*` or `sync*` modifier; so do the getters,
    /// setters, methods and functions below.
    pub fn operator_declaration() -> impl Parser<FunctionDeclarationNode> {
        choice!(
            seq!(
                method_modifier().star(),
                operator_token(),
                user_definable_operator(),
                formal_parameters(),
                async_or_sync_modifier().opt(),
                method_body()
                => |modifiers, _, name, parameters, _, body| with_method_modifiers(
                    modifiers,
                    FunctionDeclarationNode {
                        name,
                        parameters,
                        body: Some(body),
                        is_operator: true,
                        ..FunctionDeclarationNode::default()
                    },
                )
            ),
            seq!(
                method_modifier().star(),
                dart_type(),
                operator_token(),
                user_definable_operator(),
                formal_parameters(),
                async_or_sync_modifier().opt(),
                method_body()
                => |modifiers, return_type, _, name, parameters, _, body| with_method_modifiers(
                    modifiers,
                    FunctionDeclarationNode {
                        name,
                        return_type: Some(return_type),
                        parameters,
                        body: Some(body),
                        is_operator: true,
                        ..FunctionDeclarationNode::default()
                    },
                )
            ),
        )
    }

    pub fn getter_declaration() -> impl Parser<FunctionDeclarationNode> {
        choice!(
            seq!(
                method_modifier().star(),
                get_token(),
                identifier(),
                async_or_sync_modifier().opt(),
                method_body()
                => |modifiers, _, name, _, body| with_method_modifiers(
                    modifiers,
                    FunctionDeclarationNode {
                        name,
                        body: Some(body),
                        is_getter: true,
                        ..FunctionDeclarationNode::default()
                    },
                )
            ),
            seq!(
                method_modifier().star(),
                dart_type(),
                get_token(),
                identifier(),
                async_or_sync_modifier().opt(),
                method_body()
                => |modifiers, return_type, _, name, _, body| with_method_modifiers(
                    modifiers,
                    FunctionDeclarationNode {
                        name,
                        return_type: Some(return_type),
                        body: Some(body),
                        is_getter: true,
                        ..FunctionDeclarationNode::default()
                    },
                )
            ),
        )
    }

    pub fn setter_declaration() -> impl Parser<FunctionDeclarationNode> {
        choice!(
            seq!(
                method_modifier().star(),
                set_token(),
                identifier(),
                formal_parameters(),
                async_or_sync_modifier().opt(),
                method_body()
                => |modifiers, _, name, parameters, _, body| with_method_modifiers(
                    modifiers,
                    FunctionDeclarationNode {
                        name,
                        parameters,
                        body: Some(body),
                        is_setter: true,
                        ..FunctionDeclarationNode::default()
                    },
                )
            ),
            seq!(
                method_modifier().star(),
                dart_type(),
                set_token(),
                identifier(),
                formal_parameters(),
                async_or_sync_modifier().opt(),
                method_body()
                => |modifiers, return_type, _, name, parameters, _, body| with_method_modifiers(
                    modifiers,
                    FunctionDeclarationNode {
                        name,
                        return_type: Some(return_type),
                        parameters,
                        body: Some(body),
                        is_setter: true,
                        ..FunctionDeclarationNode::default()
                    },
                )
            ),
        )
    }

    pub fn method_or_function_declaration() -> impl Parser<FunctionDeclarationNode> {
        choice!(
            // 1. Explicit return type: int foo() {}
            seq!(
                method_modifier().star(),
                dart_type(),
                identifier(),
                type_parameters().opt_with(Vec::new()),
                formal_parameters(),
                async_or_sync_modifier().opt(),
                method_body()
                => |modifiers, return_type, name, type_parameters, parameters, _, body| {
                    with_method_modifiers(
                        modifiers,
                        FunctionDeclarationNode {
                            name,
                            return_type: Some(return_type),
                            type_parameters,
                            parameters,
                            body: Some(body),
                            ..FunctionDeclarationNode::default()
                        },
                    )
                }
            ),
            // 2. Untyped: foo() {} or foo<T>() {}
            seq!(
                method_modifier().star(),
                identifier(),
                type_parameters().opt_with(Vec::new()),
                formal_parameters(),
                async_or_sync_modifier().opt(),
                method_body()
                => |modifiers, name, type_parameters, parameters, _, body| with_method_modifiers(
                    modifiers,
                    FunctionDeclarationNode {
                        name,
                        type_parameters,
                        parameters,
                        body: Some(body),
                        ..FunctionDeclarationNode::default()
                    },
                )
            ),
        )
    }

    pub fn method_body() -> impl Parser<FunctionBodyNode> {
        let ws = &hidden_stuff_whitespace();
        choice!(
            seq!(
                tok("=>", ws),
                expression(),
                tok(";", ws)
                => |_, expression, _| ExpressionFunctionBodyNode {
                    expression: Box::new(expression),
                    is_async: false,
                    is_generator: false,
                }
                .into()
            ),
            block().map(|block| BlockFunctionBodyNode {
                block,
                ..BlockFunctionBodyNode::default()
            }
            .into()),
            tok(";", ws).map(|_| EmptyFunctionBodyNode.into()),
        )
    }

    pub fn method_modifier() -> impl Parser<String> {
        choice!(static_token(), abstract_token(), external_token()).map(|t| t.value)
    }

    pub fn user_definable_operator() -> impl Parser<String> {
        any_op(
            &[
                "==", "[]=", "[]", "+", "-", "*", "/", "~/", "%", "<<", ">>>", ">>", "<=", ">=",
                "<", ">", "&", "^", "|", "~",
            ],
            &hidden_stuff_whitespace(),
        )
    }

    // declarations.dart: field declarations

    pub fn field_declaration() -> impl Parser<FieldDeclarationNode> {
        let ws = &hidden_stuff_whitespace();
        choice!(
            // 1. var x = 1;
            seq!(
                field_modifier().star(),
                var_token(),
                variable_declarator().plus_sep(tok(",", ws), Trailing::Disallowed),
                tok(";", ws)
                => |modifiers, _, variables, _| with_field_modifiers(
                    modifiers,
                    FieldDeclarationNode { variables, ..FieldDeclarationNode::default() },
                )
            ),
            // 2. final / const with explicit type: static const int x = 1;
            seq!(
                field_modifier().star(),
                choice!(final_token(), const_token()),
                dart_type(),
                variable_declarator().plus_sep(tok(",", ws), Trailing::Disallowed),
                tok(";", ws)
                => |modifiers, modifier: Token<String>, r#type, variables, _| with_field_modifiers(
                    modifiers,
                    FieldDeclarationNode {
                        variables,
                        r#type: Some(r#type),
                        is_final: modifier.value == "final",
                        is_const: modifier.value == "const",
                        ..FieldDeclarationNode::default()
                    },
                )
            ),
            // 3. final / const without explicit type: final x = 1;
            seq!(
                field_modifier().star(),
                choice!(final_token(), const_token()),
                variable_declarator().plus_sep(tok(",", ws), Trailing::Disallowed),
                tok(";", ws)
                => |modifiers, modifier: Token<String>, variables, _| with_field_modifiers(
                    modifiers,
                    FieldDeclarationNode {
                        variables,
                        is_final: modifier.value == "final",
                        is_const: modifier.value == "const",
                        ..FieldDeclarationNode::default()
                    },
                )
            ),
            // 4. Type only (no final/const/var): int x = 1;
            seq!(
                field_modifier().star(),
                dart_type(),
                variable_declarator().plus_sep(tok(",", ws), Trailing::Disallowed),
                tok(";", ws)
                => |modifiers, r#type, variables, _| with_field_modifiers(
                    modifiers,
                    FieldDeclarationNode {
                        variables,
                        r#type: Some(r#type),
                        ..FieldDeclarationNode::default()
                    },
                )
            ),
        )
    }

    pub fn field_modifier() -> impl Parser<String> {
        choice!(static_token(), late_token(), covariant_token()).map(|t| t.value)
    }

    // declarations.dart: metadata

    pub fn metadata() -> impl Parser<AnnotationNode> {
        seq!(
            char('@'),
            raw_identifier().plus_sep(char('.'), Trailing::Disallowed).input(),
            choice!(
                seq!(
                    seq2(pattern(" \t").star(), char('(')).and(),
                    argument_list()
                    => |_, arguments| arguments
                ),
                hidden_stuff_whitespace().star().map(|_| Vec::new()),
            )
            => |_, name, arguments| AnnotationNode { name, arguments }
        )
    }

    pub fn metadata_list() -> impl Parser<Vec<AnnotationNode>> {
        metadata().star()
    }
}
