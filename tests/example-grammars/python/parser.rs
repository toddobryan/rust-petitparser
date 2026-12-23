//! Dart's `grammar.dart` and its five mixins (`lexical.dart`, `expressions.dart`,
//! `declarations.dart`, `patterns.dart` and `statements.dart`) as one `#[grammar]`, with the
//! rules in Dart's order, file by file.
//!
//! Dart's grammar keeps two pieces of state, the `Indent` and the bracket nesting depth, in
//! fields. A `#[grammar]` module holds only rules, so here they're thread-locals, shared by every
//! `PythonGrammar` on a thread. A parse leaves both as it found them, even when it fails, so
//! grammars used one after another don't disturb each other.
//!
//! Dart's rules that take arguments (`token`, `keyword`, `delimitedString`, `_parameterList`, ...)
//! are functions outside the module, given the rules they use.

use std::cell::Cell;
use std::fmt::Debug;
use std::rc::Rc;

use rust_petitparser::prelude::*;

use super::ast::*;

thread_local! {
    /// Dart's `PythonGrammarDefinition.indent`.
    static INDENT: Indent = Indent::new();

    /// Dart's `_bracketNesting`. When it's above 0, a newline is whitespace, so an expression in
    /// `()`, `[]` or `{}` can span lines.
    static BRACKET_NESTING: Cell<usize> = const { Cell::new(0) };

    /// Dart's `_defaultParser`.
    static DEFAULT_PARSER: PythonGrammar = PythonGrammar::new();
}

/// Parses `input` into a module: Dart's `parsePython`, which throws where this returns the
/// failure.
pub fn parse_python(input: &str) -> Result<ModuleNode, Failure> {
    DEFAULT_PARSER.with(|parser| parser.parse(input).map(|success| success.value))
}

/// The words `identifier` rejects: Dart's `keywords`. The soft keywords `match`, `case` and
/// `type` aren't among them.
const KEYWORDS: [&str; 35] = [
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue",
    "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if", "import",
    "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while",
    "with", "yield",
];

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
    I: Parser<char>,
    W: Parser<()> + Clone,
{
    let word = seq2(string(name), identifier_part.not());
    token(word.input_with_message(format!("{name} expected")), ws)
}

/// Dart's `ignore(parser)`: runs `parser` with newlines counting as whitespace.
pub fn ignore<T: Debug + 'static>(parser: impl Parser<T>) -> impl Parser<T> {
    /// Leaves the brackets when it's dropped, so a failure or a panic leaves them too, as Dart's
    /// `finally` does.
    struct Nested;

    impl Drop for Nested {
        fn drop(&mut self) {
            BRACKET_NESTING.with(|nesting| nesting.set(nesting.get() - 1));
        }
    }

    parser.call_cc(|continuation: Continuation<T>, context: &Context| {
        BRACKET_NESTING.with(|nesting| nesting.set(nesting.get() + 1));
        let _nested = Nested;
        continuation.resume(context)
    })
}

/// Dart's `indent.same`.
fn same_indent() -> Rc<dyn Parser<String>> {
    INDENT.with(Indent::same)
}

/// Dart's `indent.during(parser)`.
fn during<R: Debug + 'static>(parser: impl Parser<R>) -> impl Parser<R> {
    INDENT.with(|indent| indent.during(parser))
}

/// An integer literal's digits, without its underscores. Like Dart's `int.parse`, this panics
/// when the value doesn't fit 64 bits, or when there are no digits, as in `0x_`.
fn int_constant(digits: &str, radix: u32) -> ConstantNode {
    let digits = digits.replace('_', "");
    let value = i64::from_str_radix(&digits, radix)
        .unwrap_or_else(|error| panic!("can't read {digits:?} in base {radix}: {error}"));
    ConstantNode {
        value: ConstantValue::Int(value),
    }
}

/// A string constant, as an expression.
fn str_constant(value: &str) -> ExpressionNode {
    constant_node(ConstantValue::Str(value.to_string()))
}

fn constant_node(value: ConstantValue) -> ExpressionNode {
    ConstantNode { value }.into()
}

fn name_node(id: String) -> ExpressionNode {
    NameNode { id }.into()
}

/// Dart's `_unescape`: the four escapes it knows, replaced one after another, as Dart does.
fn unescape(input: &str) -> String {
    input
        .replace("\\n", "\n")
        .replace("\\r", "\r")
        .replace("\\t", "\t")
        .replace("\\\\", "\\")
}

/// Dart's `delimitedString(quote)`: a one-line string, its escapes replaced.
fn delimited_string(quote: char) -> impl Parser<String> {
    let content = choice_unit!(
        string(&format!("\\{quote}")),
        seq2(char('\\'), any()),
        none_of(&format!("{quote}\r\n\\")),
    );
    seq!(char(quote), content.star().input(), char(quote) => |_, content, _| unescape(&content))
}

/// Dart's `tripleDelimitedString(delimiter)`: a string that can span lines. Its escapes are kept
/// as written, as Dart keeps them.
fn triple_delimited_string(delimiter: &str) -> impl Parser<String> {
    let content = choice_unit!(
        string(&format!("\\{delimiter}")),
        seq2(char('\\'), any()),
        string(delimiter).neg(),
    );
    seq!(
        string(delimiter),
        content.star().input(),
        string(delimiter)
        => |_, content, _| content
    )
}

/// Dart's `fStringDelimited(quote)`: an f-string's parts, literal text and replacement fields.
fn f_string_delimited(
    quote: char,
    field: impl Parser<FormattedValueNode>,
) -> impl Parser<Vec<ExpressionNode>> {
    let text = choice_unit!(
        string(&format!("\\{quote}")),
        seq2(char('\\'), any()),
        none_of(&format!("{quote}\r\n\\{{}}")),
    );
    let part = choice!(
        string("{{").map(|_| str_constant("{")),
        string("}}").map(|_| str_constant("}")),
        field.map(ExpressionNode::from),
        text.plus()
            .input()
            .map(|text| str_constant(&unescape(&text))),
    );
    seq!(char(quote), part.star(), char(quote) => |_, parts, _| parts)
}

/// Dart's `stringLiteral` map: adjacent strings joined into one constant, or into one f-string
/// if any of them has a replacement field.
fn concatenate_strings(mut strings: Vec<ExpressionNode>) -> ExpressionNode {
    if strings.len() == 1 {
        return strings.pop().expect("one string");
    }
    let has_interpolations = strings.iter().any(|string| {
        matches!(
            string,
            ExpressionNode::JoinedStr(_) | ExpressionNode::FormattedValue(_)
        )
    });
    if has_interpolations {
        let mut parts = Vec::new();
        for string in strings {
            match string {
                ExpressionNode::JoinedStr(joined) => parts.extend(joined.values),
                other => parts.push(other),
            }
        }
        JoinedStrNode { values: parts }.into()
    } else {
        let mut buffer = String::new();
        for string in strings {
            if let ExpressionNode::Constant(constant) = string {
                buffer.push_str(&constant.value.to_string());
            }
        }
        str_constant(&buffer)
    }
}

/// Dart's `fStringLiteral` map: the parts without empty text, and a lone text part as a constant.
fn join_f_string(parts: Vec<ExpressionNode>) -> ExpressionNode {
    let mut flat: Vec<ExpressionNode> = parts
        .into_iter()
        .filter(|part| {
            !matches!(part, ExpressionNode::Constant(ConstantNode {
                value: ConstantValue::Str(text),
            }) if text.is_empty())
        })
        .collect();
    if flat.len() == 1 && matches!(flat[0], ExpressionNode::Constant(_)) {
        flat.pop().expect("one part")
    } else {
        JoinedStrNode { values: flat }.into()
    }
}

// ---------------------------------------------------------------------------
// Helpers for expressions.dart
// ---------------------------------------------------------------------------

/// What follows a primary expression: Dart's `ExpressionNode Function(ExpressionNode)`, as data,
/// since a value must be `Debug`.
#[derive(Debug)]
pub enum Selector {
    Call(CallArguments),
    Subscript(ExpressionNode),
    Attribute(String),
}

impl Selector {
    /// The node for `target` followed by this selector.
    fn apply(self, target: ExpressionNode) -> ExpressionNode {
        let target = Box::new(target);
        match self {
            Selector::Call(arguments) => CallNode {
                function: target,
                args: arguments.args,
                keywords: arguments.keywords,
            }
            .into(),
            Selector::Subscript(slice) => SubscriptNode {
                value: target,
                slice: Box::new(slice),
            }
            .into(),
            Selector::Attribute(attribute) => AttributeNode {
                value: target,
                attribute,
            }
            .into(),
        }
    }
}

/// The arguments of a call or a class definition: Dart's `(args:, kw:)` and `(bases:, kw:)`.
#[derive(Debug, Default)]
pub struct CallArguments {
    pub args: Vec<ExpressionNode>,
    pub keywords: Vec<KeywordNode>,
}

/// One argument: Dart's `callArg` and `classArg` give a `KeywordNode` or an `ExpressionNode`.
#[derive(Debug)]
pub enum CallArg {
    Keyword(KeywordNode),
    Positional(ExpressionNode),
}

/// Dart's `callArgumentList` and `classArguments` maps: the arguments, split by kind.
fn build_arguments(items: Vec<CallArg>) -> CallArguments {
    let mut arguments = CallArguments::default();
    for item in items {
        match item {
            CallArg::Keyword(keyword) => arguments.keywords.push(keyword),
            CallArg::Positional(arg) => arguments.args.push(arg),
        }
    }
    arguments
}

/// Dart's `expressionList` map and its copies: a lone item without a trailing comma is itself;
/// otherwise the items are a tuple.
fn tuple_or_single(mut elements: Vec<ExpressionNode>, trailing: bool) -> ExpressionNode {
    if elements.len() == 1 && !trailing {
        elements.pop().expect("one element")
    } else {
        TupleNode { elements }.into()
    }
}

/// Dart's `disjunction` and `conjunction` maps.
fn bool_op(operator: &str, mut values: Vec<ExpressionNode>) -> ExpressionNode {
    if values.len() == 1 {
        values.pop().expect("one value")
    } else {
        BoolOpNode {
            operator: operator.to_string(),
            values,
        }
        .into()
    }
}

/// Dart's `_foldBinOps`: the operands joined from the left.
fn fold_bin_ops(list: SeparatedList<ExpressionNode, String>) -> ExpressionNode {
    let mut elements = list.elements.into_iter();
    let first = elements.next().expect("at least one operand");
    list.separators
        .into_iter()
        .zip(elements)
        .fold(first, |left, (operator, right)| {
            BinOpNode {
                left: Box::new(left),
                operator,
                right: Box::new(right),
            }
            .into()
        })
}

fn unary(operator: &str, operand: ExpressionNode) -> ExpressionNode {
    UnaryOpNode {
        operator: operator.to_string(),
        operand: Box::new(operand),
    }
    .into()
}

fn starred(value: ExpressionNode) -> ExpressionNode {
    StarredNode {
        value: Box::new(value),
    }
    .into()
}

// ---------------------------------------------------------------------------
// Helpers for declarations.dart
// ---------------------------------------------------------------------------

/// One item of a parameter list: Dart's `_ParamItem` record, whose flags say which it is.
#[derive(Debug)]
pub enum ParamItem {
    /// `/`, which ends the positional-only parameters.
    Slash,
    /// `*` alone, which starts the keyword-only parameters.
    BareStar,
    /// `*args`.
    Vararg(ArgNode),
    /// `**kwargs`.
    Kwarg(ArgNode),
    /// A parameter, with its default.
    Arg(ArgNode, Option<ExpressionNode>),
}

/// Dart's `_buildParamItem(argParser)`.
fn build_param_item<A, S, E, W>(arg: A, assign: S, default: E, ws: &W) -> impl Parser<ParamItem>
where
    A: Parser<ArgNode> + Clone,
    S: Parser<Token<String>>,
    E: Parser<ExpressionNode>,
    W: Parser<()> + Clone,
{
    choice!(
        tok("/", ws).map(|_| ParamItem::Slash),
        seq!(tok("**", ws), arg.clone() => |_, arg| ParamItem::Kwarg(arg)),
        seq!(tok("*", ws), arg.clone() => |_, arg| ParamItem::Vararg(arg)),
        tok("*", ws).map(|_| ParamItem::BareStar),
        seq!(
            arg,
            seq!(assign, default => |_, default| default).opt()
            => ParamItem::Arg
        ),
    )
}

/// Dart's `_parameterList(itemParser)`.
fn parameter_list_of<W: Parser<()> + Clone>(
    item: impl Parser<ParamItem>,
    ws: &W,
) -> impl Parser<ArgumentsNode> {
    seq!(
        item.plus_sep(tok(",", ws), Trailing::Disallowed),
        tok(",", ws).opt()
        => |items, _| build_parameters(items)
    )
}

/// Dart's `_parameterList` map: the items sorted into an `ArgumentsNode`.
fn build_parameters(items: Vec<ParamItem>) -> ArgumentsNode {
    let mut node = ArgumentsNode::default();
    let mut seen_star = false;
    for item in items {
        match item {
            ParamItem::Slash => node.posonlyargs.append(&mut node.args),
            ParamItem::BareStar => seen_star = true,
            ParamItem::Vararg(arg) => {
                node.vararg = Some(arg);
                seen_star = true;
            }
            ParamItem::Kwarg(arg) => node.kwarg = Some(arg),
            ParamItem::Arg(arg, default) => {
                if seen_star {
                    node.kwonlyargs.push(arg);
                    node.kw_defaults.push(default);
                } else {
                    node.args.push(arg);
                    node.defaults.extend(default);
                }
            }
        }
    }
    node
}

/// `statement` with `decorators`: Dart's `functionDefinition` and `classDefinition` maps.
fn decorate(statement: StatementNode, decorators: Vec<ExpressionNode>) -> StatementNode {
    match statement {
        StatementNode::FunctionDef(mut function) => {
            function.decorator_list = decorators;
            function.into()
        }
        StatementNode::AsyncFunctionDef(mut function) => {
            function.decorator_list = decorators;
            function.into()
        }
        StatementNode::ClassDef(mut class) => {
            class.decorator_list = decorators;
            class.into()
        }
        other => other,
    }
}

// ---------------------------------------------------------------------------
// Helpers for patterns.dart
// ---------------------------------------------------------------------------

/// A class pattern's arguments: Dart's `(pos:, kwdNames:, kwdPatterns:)`.
#[derive(Debug, Default)]
pub struct PatternArguments {
    pub pos: Vec<PatternNode>,
    pub kwd_names: Vec<String>,
    pub kwd_patterns: Vec<PatternNode>,
}

/// Dart's `patternArguments` map. An item is `(keyword, pattern)`, with no keyword when it's
/// positional.
fn build_pattern_arguments(items: Vec<(Option<String>, PatternNode)>) -> PatternArguments {
    let mut arguments = PatternArguments::default();
    for (keyword, pattern) in items {
        match keyword {
            Some(keyword) => {
                arguments.kwd_names.push(keyword);
                arguments.kwd_patterns.push(pattern);
            }
            None => arguments.pos.push(pattern),
        }
    }
    arguments
}

/// One item of a mapping pattern: Dart's `(key:, pat:, rest:)` record, with one side null.
#[derive(Debug)]
pub enum MappingItem {
    /// `**rest`.
    Rest(String),
    /// `key: pattern`.
    KeyValue(ExpressionNode, PatternNode),
}

/// Dart's `mappingItems` map. A later `**rest` replaces an earlier one, as in Dart.
fn build_mapping(items: Vec<MappingItem>) -> MatchMappingNode {
    let mut node = MatchMappingNode::default();
    for item in items {
        match item {
            MappingItem::Rest(rest) => node.rest = Some(rest),
            MappingItem::KeyValue(key, pattern) => {
                node.keys.push(key);
                node.patterns.push(pattern);
            }
        }
    }
    node
}

/// An `if`'s `elif`: its test and body.
type ElifClause = (ExpressionNode, Vec<StatementNode>);

#[grammar]
pub mod python_grammar {
    // grammar.dart

    pub fn start() -> impl Parser<ModuleNode> {
        seq!(
            blank_lines(),
            statements().opt(),
            blank_lines(),
            eof()
            => |_, body, _, _| ModuleNode { body: body.unwrap_or_default() }
        )
    }

    // lexical.dart: tokens and whitespace

    pub fn hidden_whitespace() -> impl Parser<()> {
        hidden_stuff_whitespace().plus().unit()
    }

    fn hidden_stuff_whitespace() -> impl Parser<()> {
        choice_unit!(
            inline_whitespace(),
            comment(),
            explicit_line_continuation(),
            newline().only_if(|_| BRACKET_NESTING.with(Cell::get) > 0),
        )
    }

    fn inline_whitespace() -> impl Parser<String> {
        pattern(" \t").plus_string()
    }

    fn comment() -> impl Parser<String> {
        seq2(char('#'), none_of("\r\n").star()).input()
    }

    fn explicit_line_continuation() -> impl Parser<String> {
        seq2(char('\\'), newline()).input()
    }

    /// A physical newline, after any whitespace.
    fn newline_token() -> impl Parser<String> {
        seq2(hidden_stuff_whitespace().star(), newline()).input()
    }

    /// A blank or comment-only line.
    fn blank_line() -> impl Parser<String> {
        seq3(pattern(" \t").star(), comment().opt(), newline()).input()
    }

    pub fn blank_lines() -> impl Parser<()> {
        blank_line().star().unit()
    }

    // lexical.dart: keywords

    /// `=`, but not `==`.
    fn assign_token() -> impl Parser<Token<String>> {
        let ws = hidden_stuff_whitespace();
        let assign = seq2(char('='), char('=').not());
        token(assign.input_with_message("= expected".to_string()), &ws)
    }

    fn and_token() -> impl Parser<Token<String>> {
        keyword("and", identifier_part(), &hidden_stuff_whitespace())
    }

    fn as_token() -> impl Parser<Token<String>> {
        keyword("as", identifier_part(), &hidden_stuff_whitespace())
    }

    fn assert_token() -> impl Parser<Token<String>> {
        keyword("assert", identifier_part(), &hidden_stuff_whitespace())
    }

    fn async_token() -> impl Parser<Token<String>> {
        keyword("async", identifier_part(), &hidden_stuff_whitespace())
    }

    fn await_token() -> impl Parser<Token<String>> {
        keyword("await", identifier_part(), &hidden_stuff_whitespace())
    }

    fn break_token() -> impl Parser<Token<String>> {
        keyword("break", identifier_part(), &hidden_stuff_whitespace())
    }

    fn case_token() -> impl Parser<Token<String>> {
        keyword("case", identifier_part(), &hidden_stuff_whitespace())
    }

    fn class_token() -> impl Parser<Token<String>> {
        keyword("class", identifier_part(), &hidden_stuff_whitespace())
    }

    fn continue_token() -> impl Parser<Token<String>> {
        keyword("continue", identifier_part(), &hidden_stuff_whitespace())
    }

    fn def_token() -> impl Parser<Token<String>> {
        keyword("def", identifier_part(), &hidden_stuff_whitespace())
    }

    fn del_token() -> impl Parser<Token<String>> {
        keyword("del", identifier_part(), &hidden_stuff_whitespace())
    }

    fn elif_token() -> impl Parser<Token<String>> {
        keyword("elif", identifier_part(), &hidden_stuff_whitespace())
    }

    fn else_token() -> impl Parser<Token<String>> {
        keyword("else", identifier_part(), &hidden_stuff_whitespace())
    }

    fn except_token() -> impl Parser<Token<String>> {
        keyword("except", identifier_part(), &hidden_stuff_whitespace())
    }

    fn finally_token() -> impl Parser<Token<String>> {
        keyword("finally", identifier_part(), &hidden_stuff_whitespace())
    }

    fn for_token() -> impl Parser<Token<String>> {
        keyword("for", identifier_part(), &hidden_stuff_whitespace())
    }

    fn from_token() -> impl Parser<Token<String>> {
        keyword("from", identifier_part(), &hidden_stuff_whitespace())
    }

    fn global_token() -> impl Parser<Token<String>> {
        keyword("global", identifier_part(), &hidden_stuff_whitespace())
    }

    fn if_token() -> impl Parser<Token<String>> {
        keyword("if", identifier_part(), &hidden_stuff_whitespace())
    }

    fn import_token() -> impl Parser<Token<String>> {
        keyword("import", identifier_part(), &hidden_stuff_whitespace())
    }

    fn in_token() -> impl Parser<Token<String>> {
        keyword("in", identifier_part(), &hidden_stuff_whitespace())
    }

    fn is_token() -> impl Parser<Token<String>> {
        keyword("is", identifier_part(), &hidden_stuff_whitespace())
    }

    fn lambda_token() -> impl Parser<Token<String>> {
        keyword("lambda", identifier_part(), &hidden_stuff_whitespace())
    }

    fn match_token() -> impl Parser<Token<String>> {
        keyword("match", identifier_part(), &hidden_stuff_whitespace())
    }

    fn nonlocal_token() -> impl Parser<Token<String>> {
        keyword("nonlocal", identifier_part(), &hidden_stuff_whitespace())
    }

    fn not_token() -> impl Parser<Token<String>> {
        keyword("not", identifier_part(), &hidden_stuff_whitespace())
    }

    fn or_token() -> impl Parser<Token<String>> {
        keyword("or", identifier_part(), &hidden_stuff_whitespace())
    }

    fn pass_token() -> impl Parser<Token<String>> {
        keyword("pass", identifier_part(), &hidden_stuff_whitespace())
    }

    fn raise_token() -> impl Parser<Token<String>> {
        keyword("raise", identifier_part(), &hidden_stuff_whitespace())
    }

    fn return_token() -> impl Parser<Token<String>> {
        keyword("return", identifier_part(), &hidden_stuff_whitespace())
    }

    fn try_token() -> impl Parser<Token<String>> {
        keyword("try", identifier_part(), &hidden_stuff_whitespace())
    }

    fn type_token() -> impl Parser<Token<String>> {
        keyword("type", identifier_part(), &hidden_stuff_whitespace())
    }

    fn while_token() -> impl Parser<Token<String>> {
        keyword("while", identifier_part(), &hidden_stuff_whitespace())
    }

    fn with_token() -> impl Parser<Token<String>> {
        keyword("with", identifier_part(), &hidden_stuff_whitespace())
    }

    fn yield_token() -> impl Parser<Token<String>> {
        keyword("yield", identifier_part(), &hidden_stuff_whitespace())
    }

    fn true_token() -> impl Parser<Token<String>> {
        keyword("True", identifier_part(), &hidden_stuff_whitespace())
    }

    fn false_token() -> impl Parser<Token<String>> {
        keyword("False", identifier_part(), &hidden_stuff_whitespace())
    }

    fn none_token() -> impl Parser<Token<String>> {
        keyword("None", identifier_part(), &hidden_stuff_whitespace())
    }

    // lexical.dart: identifiers

    pub fn identifier() -> impl Parser<String> {
        let ws = hidden_stuff_whitespace();
        let word = seq2(identifier_start(), identifier_part().star())
            .input_with_message("identifier expected".to_string())
            .only_if_with_message(
                |id: &String| !KEYWORDS.contains(&id.as_str()),
                "identifier expected".to_string(),
            );
        token(word, &ws).map(|t| t.value)
    }

    fn identifier_start() -> impl Parser<char> {
        pattern("a-zA-Z_")
    }

    fn identifier_part() -> impl Parser<char> {
        pattern("a-zA-Z0-9_")
    }

    // lexical.dart: numbers

    pub fn number_literal() -> impl Parser<ConstantNode> {
        let ws = hidden_stuff_whitespace();
        let number = choice!(
            complex_literal(),
            float_literal(),
            hex_literal(),
            octal_literal(),
            binary_literal(),
            decimal_literal(),
        );
        token(number, &ws).map(|t| t.value)
    }

    fn decimal_literal() -> impl Parser<ConstantNode> {
        seq2(digit(), choice!(digit(), char('_')).star())
            .input()
            .map(|digits| int_constant(&digits, 10))
    }

    fn hex_literal() -> impl Parser<ConstantNode> {
        seq2(
            choice!(string("0x"), string("0X")),
            choice!(pattern("0-9a-fA-F"), char('_')).plus().input(),
        )
        .input()
        .map(|text| int_constant(&text[2..], 16))
    }

    fn octal_literal() -> impl Parser<ConstantNode> {
        seq2(
            choice!(string("0o"), string("0O")),
            choice!(pattern("0-7"), char('_')).plus().input(),
        )
        .input()
        .map(|text| int_constant(&text[2..], 8))
    }

    fn binary_literal() -> impl Parser<ConstantNode> {
        seq2(
            choice!(string("0b"), string("0B")),
            choice!(pattern("01"), char('_')).plus().input(),
        )
        .input()
        .map(|text| int_constant(&text[2..], 2))
    }

    fn float_literal() -> impl Parser<ConstantNode> {
        // A point followed by digits, or digits with a fraction or an exponent.
        let fraction_first = seq3(
            char('.'),
            choice!(digit(), char('_')).plus(),
            exponent_part().opt(),
        );
        let digits_first = seq2(
            choice!(digit(), char('_')).plus(),
            choice_unit!(
                seq3(
                    char('.'),
                    choice!(digit(), char('_')).star(),
                    exponent_part().opt(),
                ),
                exponent_part(),
            ),
        );
        choice_unit!(fraction_first, digits_first)
            .input()
            .map(|text| {
                let text = text.replace('_', "");
                let value = text
                    .parse()
                    .unwrap_or_else(|error| panic!("can't read {text:?}: {error}"));
                ConstantNode {
                    value: ConstantValue::Float(value),
                }
            })
    }

    fn exponent_part() -> impl Parser<String> {
        seq3(
            pattern("eE"),
            pattern("+-").opt(),
            choice!(digit(), char('_')).plus(),
        )
        .input()
    }

    /// A complex number. Its value is its text, as in Dart.
    fn complex_literal() -> impl Parser<ConstantNode> {
        seq2(choice!(float_literal(), decimal_literal()), pattern("jJ"))
            .input()
            .map(|text| ConstantNode {
                value: ConstantValue::Str(text),
            })
    }

    // lexical.dart: strings and f-strings

    pub fn string_literal() -> impl Parser<ExpressionNode> {
        single_string_literal().plus().map(concatenate_strings)
    }

    fn single_string_literal() -> impl Parser<ExpressionNode> {
        let ws = hidden_stuff_whitespace();
        let literal = choice!(
            triple_quoted_string().map(ExpressionNode::from),
            f_string_literal(),
            standard_string_literal().map(ExpressionNode::from),
        );
        token(literal, &ws).map(|t| t.value)
    }

    fn standard_string_literal() -> impl Parser<ConstantNode> {
        seq!(
            string_prefix().opt(),
            choice!(delimited_string('\''), delimited_string('"'))
            => |_, content| ConstantNode { value: ConstantValue::Str(content) }
        )
    }

    fn triple_quoted_string() -> impl Parser<ConstantNode> {
        seq!(
            string_prefix().opt(),
            choice!(triple_delimited_string("'''"), triple_delimited_string("\"\"\""))
            => |_, content| ConstantNode { value: ConstantValue::Str(content) }
        )
    }

    fn string_prefix() -> impl Parser<String> {
        any_string(&[
            "br", "BR", "Br", "bR", "rb", "RB", "Rb", "rB", "r", "R", "u", "U", "b", "B",
        ])
    }

    fn f_string_literal() -> impl Parser<ExpressionNode> {
        let field = f_string_replacement_field();
        seq!(
            any_string(&["fr", "FR", "fR", "Fr", "rf", "RF", "rF", "Rf", "f", "F"]),
            choice!(
                f_string_delimited('\'', field.clone()),
                f_string_delimited('"', field),
            )
            => |_, parts| join_f_string(parts)
        )
    }

    fn f_string_replacement_field() -> impl Parser<FormattedValueNode> {
        seq!(
            char('{'),
            expression(),
            seq!(char('!'), pattern("sra") => |_, conversion| conversion.to_string()).opt(),
            seq!(char(':'), none_of("}\r\n").star_string() => |_, spec| spec).opt(),
            char('}')
            => |_, value, conversion, format_spec, _| FormattedValueNode {
                value: Box::new(value),
                conversion,
                format_spec,
            }
        )
    }

    // expressions.dart

    pub fn expression() -> impl Parser<ExpressionNode> {
        expression_list()
    }

    fn single_expression() -> impl Parser<ExpressionNode> {
        choice!(
            named_expression(),
            conditional_expression(),
            lambda_expression(),
        )
    }

    fn named_expression() -> impl Parser<ExpressionNode> {
        let ws = hidden_stuff_whitespace();
        seq!(
            identifier().map(name_node),
            tok(":=", &ws),
            single_expression()
            => |target, _, value| -> ExpressionNode {
                NamedExprNode { target: Box::new(target), value: Box::new(value) }.into()
            }
        )
    }

    fn lambda_expression() -> impl Parser<ExpressionNode> {
        let ws = hidden_stuff_whitespace();
        seq!(
            lambda_token(),
            lambda_parameters().opt(),
            seq!(tok(":", &ws), single_expression() => |_, body| body)
            => |_, args, body| -> ExpressionNode {
                LambdaNode { args: Box::new(args.unwrap_or_default()), body: Box::new(body) }.into()
            }
        )
    }

    fn conditional_expression() -> impl Parser<ExpressionNode> {
        seq!(
            disjunction(),
            seq!(
                if_token(),
                disjunction(),
                else_token(),
                single_expression()
                => |_, test, _, orelse| (test, orelse)
            )
            .opt()
            => |body, orelse_part| match orelse_part {
                None => body,
                Some((test, orelse)) => IfExpNode {
                    test: Box::new(test),
                    body: Box::new(body),
                    orelse: Box::new(orelse),
                }
                .into(),
            }
        )
    }

    fn disjunction() -> impl Parser<ExpressionNode> {
        conjunction()
            .plus_sep(or_token(), Trailing::Disallowed)
            .map(|values| bool_op("or", values))
    }

    fn conjunction() -> impl Parser<ExpressionNode> {
        inversion()
            .plus_sep(and_token(), Trailing::Disallowed)
            .map(|values| bool_op("and", values))
    }

    fn inversion() -> impl Parser<ExpressionNode> {
        choice!(
            seq!(not_token(), inversion() => |_, operand| unary("not", operand)),
            comparison(),
        )
    }

    fn comparison() -> impl Parser<ExpressionNode> {
        seq!(
            bitwise_or(),
            seq2(comp_op(), bitwise_or()).star()
            => |left, rest| {
                if rest.is_empty() {
                    return left;
                }
                let (operators, comparators) = rest.into_iter().unzip();
                CompareNode { left: Box::new(left), operators, comparators }.into()
            }
        )
    }

    fn comp_op() -> impl Parser<String> {
        let ws = hidden_stuff_whitespace();
        choice!(
            op("==", &ws),
            op("!=", &ws),
            op("<=", &ws),
            op(">=", &ws),
            op("<", &ws),
            op(">", &ws),
            seq2(is_token(), not_token()).map(|_| "is not".to_string()),
            is_token().map(|_| "is".to_string()),
            seq2(not_token(), in_token()).map(|_| "not in".to_string()),
            in_token().map(|_| "in".to_string()),
        )
    }

    fn bitwise_or() -> impl Parser<ExpressionNode> {
        let ws = hidden_stuff_whitespace();
        bitwise_xor()
            .plus_with_sep(op("|", &ws), Trailing::Disallowed)
            .map(fold_bin_ops)
    }

    fn bitwise_xor() -> impl Parser<ExpressionNode> {
        let ws = hidden_stuff_whitespace();
        bitwise_and()
            .plus_with_sep(op("^", &ws), Trailing::Disallowed)
            .map(fold_bin_ops)
    }

    fn bitwise_and() -> impl Parser<ExpressionNode> {
        let ws = hidden_stuff_whitespace();
        shift_expr()
            .plus_with_sep(op("&", &ws), Trailing::Disallowed)
            .map(fold_bin_ops)
    }

    fn shift_expr() -> impl Parser<ExpressionNode> {
        let ws = hidden_stuff_whitespace();
        sum_expr()
            .plus_with_sep(choice!(op("<<", &ws), op(">>", &ws)), Trailing::Disallowed)
            .map(fold_bin_ops)
    }

    fn sum_expr() -> impl Parser<ExpressionNode> {
        let ws = hidden_stuff_whitespace();
        term_expr()
            .plus_with_sep(choice!(op("+", &ws), op("-", &ws)), Trailing::Disallowed)
            .map(fold_bin_ops)
    }

    fn term_expr() -> impl Parser<ExpressionNode> {
        let ws = hidden_stuff_whitespace();
        let operator = choice!(
            op("//", &ws),
            op("*", &ws),
            op("/", &ws),
            op("%", &ws),
            op("@", &ws),
        );
        factor_expr()
            .plus_with_sep(operator, Trailing::Disallowed)
            .map(fold_bin_ops)
    }

    fn factor_expr() -> impl Parser<ExpressionNode> {
        let ws = hidden_stuff_whitespace();
        choice!(
            seq!(
                choice!(op("+", &ws), op("-", &ws), op("~", &ws)),
                factor_expr()
                => |operator, operand| unary(&operator, operand)
            ),
            power_expr(),
        )
    }

    fn power_expr() -> impl Parser<ExpressionNode> {
        let ws = hidden_stuff_whitespace();
        seq!(
            await_expr(),
            seq2(tok("**", &ws), factor_expr()).opt()
            => |left, exponent| match exponent {
                None => left,
                Some((_, right)) => BinOpNode {
                    left: Box::new(left),
                    operator: "**".to_string(),
                    right: Box::new(right),
                }
                .into(),
            }
        )
    }

    fn await_expr() -> impl Parser<ExpressionNode> {
        choice!(
            seq!(await_token(), primary_expr() => |_, value| -> ExpressionNode {
                AwaitNode { value: Box::new(value) }.into()
            }),
            primary_expr(),
        )
    }

    fn primary_expr() -> impl Parser<ExpressionNode> {
        seq!(
            atom(),
            selector().star()
            => |target, selectors| selectors.into_iter().fold(target, |target, selector| {
                selector.apply(target)
            })
        )
    }

    fn selector() -> impl Parser<Selector> {
        choice!(call_selector(), subscript_selector(), attribute_selector())
    }

    fn attribute_selector() -> impl Parser<Selector> {
        let ws = hidden_stuff_whitespace();
        seq!(tok(".", &ws), identifier() => |_, name| Selector::Attribute(name))
    }

    fn subscript_selector() -> impl Parser<Selector> {
        let ws = hidden_stuff_whitespace();
        seq!(
            tok("[", &ws),
            ignore(slice_or_expr_list()),
            tok("]", &ws)
            => |_, slice, _| Selector::Subscript(slice)
        )
    }

    fn slice_or_expr_list() -> impl Parser<ExpressionNode> {
        let ws = hidden_stuff_whitespace();
        seq!(
            slice_item().plus_sep(tok(",", &ws), Trailing::Disallowed),
            tok(",", &ws).opt()
            => |items, trailing| tuple_or_single(items, trailing.is_some())
        )
    }

    fn slice_item() -> impl Parser<ExpressionNode> {
        choice!(slice_expr().map(ExpressionNode::from), single_expression())
    }

    fn slice_expr() -> impl Parser<SliceNode> {
        let ws = hidden_stuff_whitespace();
        seq!(
            single_expression().opt(),
            tok(":", &ws),
            single_expression().opt(),
            seq!(tok(":", &ws), single_expression().opt() => |_, step| step).opt()
            => |lower, _, upper, step| SliceNode {
                lower: lower.map(Box::new),
                upper: upper.map(Box::new),
                step: step.flatten().map(Box::new),
            }
        )
    }

    fn call_selector() -> impl Parser<Selector> {
        let ws = hidden_stuff_whitespace();
        seq!(
            tok("(", &ws),
            ignore(choice!(generator_expression(), call_argument_list()).opt()),
            tok(")", &ws)
            => |_, arguments, _| Selector::Call(arguments.unwrap_or_default())
        )
    }

    /// A generator as a call's only argument, as in `sum(x for x in xs)`.
    fn generator_expression() -> impl Parser<CallArguments> {
        comprehension_clause().map(|(element, generators)| CallArguments {
            args: vec![
                GeneratorExpNode {
                    element: Box::new(element),
                    generators,
                }
                .into(),
            ],
            keywords: vec![],
        })
    }

    fn call_argument_list() -> impl Parser<CallArguments> {
        let ws = hidden_stuff_whitespace();
        seq!(
            call_arg().plus_sep(tok(",", &ws), Trailing::Disallowed),
            tok(",", &ws).opt()
            => |items, _| build_arguments(items)
        )
    }

    fn call_arg() -> impl Parser<CallArg> {
        let ws = hidden_stuff_whitespace();
        choice!(
            seq!(identifier(), assign_token(), single_expression() => |name, _, value| {
                CallArg::Keyword(KeywordNode { arg: Some(name), value: Box::new(value) })
            }),
            seq!(tok("**", &ws), single_expression() => |_, value| {
                CallArg::Keyword(KeywordNode { arg: None, value: Box::new(value) })
            }),
            seq!(tok("*", &ws), single_expression() => |_, value| {
                CallArg::Positional(starred(value))
            }),
            single_expression().map(CallArg::Positional),
        )
    }

    fn atom() -> impl Parser<ExpressionNode> {
        let ws = hidden_stuff_whitespace();
        choice!(
            yield_expression(),
            number_literal().map(ExpressionNode::from),
            string_literal(),
            // Ellipsis
            tok("...", &ws).map(|_| constant_node(ConstantValue::None)),
            none_token().map(|_| constant_node(ConstantValue::None)),
            true_token().map(|_| constant_node(ConstantValue::Bool(true))),
            false_token().map(|_| constant_node(ConstantValue::Bool(false))),
            identifier().map(name_node),
            enclosed_in_paren(),
            enclosed_in_brackets(),
            enclosed_in_braces(),
        )
    }

    fn yield_expression() -> impl Parser<ExpressionNode> {
        seq!(
            yield_token(),
            choice!(
                seq!(from_token(), expression() => |_, value| -> ExpressionNode {
                    YieldFromNode { value: Box::new(value) }.into()
                }),
                expression_list().opt().map(|value| -> ExpressionNode {
                    YieldNode { value: value.map(Box::new) }.into()
                }),
            )
            => |_, node| node
        )
    }

    fn expression_list() -> impl Parser<ExpressionNode> {
        let ws = hidden_stuff_whitespace();
        seq!(
            single_expression().plus_sep(tok(",", &ws), Trailing::Disallowed),
            tok(",", &ws).opt()
            => |items, trailing| tuple_or_single(items, trailing.is_some())
        )
    }

    fn enclosed_in_paren() -> impl Parser<ExpressionNode> {
        let ws = hidden_stuff_whitespace();
        seq!(
            tok("(", &ws),
            ignore(choice!(generator_expr().map(ExpressionNode::from), tuple_or_single_expr()).opt()),
            tok(")", &ws)
            => |_, expression, _| expression.unwrap_or_else(|| TupleNode::default().into())
        )
    }

    fn tuple_or_single_expr() -> impl Parser<ExpressionNode> {
        let ws = hidden_stuff_whitespace();
        seq!(
            star_or_single_expr().plus_sep(tok(",", &ws), Trailing::Disallowed),
            tok(",", &ws).opt()
            => |items, trailing| tuple_or_single(items, trailing.is_some())
        )
    }

    fn star_or_single_expr() -> impl Parser<ExpressionNode> {
        let ws = hidden_stuff_whitespace();
        choice!(
            seq!(tok("*", &ws), single_expression() => |_, value| starred(value)),
            single_expression(),
        )
    }

    fn enclosed_in_brackets() -> impl Parser<ExpressionNode> {
        let ws = hidden_stuff_whitespace();
        seq!(
            tok("[", &ws),
            ignore(choice!(list_comp().map(ExpressionNode::from), list_items()).opt()),
            tok("]", &ws)
            => |_, expression, _| expression.unwrap_or_else(|| ListNode::default().into())
        )
    }

    fn list_items() -> impl Parser<ExpressionNode> {
        let ws = hidden_stuff_whitespace();
        seq!(
            star_or_single_expr().plus_sep(tok(",", &ws), Trailing::Disallowed),
            tok(",", &ws).opt()
            => |elements, _| -> ExpressionNode { ListNode { elements }.into() }
        )
    }

    fn enclosed_in_braces() -> impl Parser<ExpressionNode> {
        let ws = hidden_stuff_whitespace();
        seq!(
            tok("{", &ws),
            ignore(choice!(dict_or_set_comp(), dict_or_set_items()).opt()),
            tok("}", &ws)
            => |_, expression, _| expression.unwrap_or_else(|| DictNode::default().into())
        )
    }

    fn dict_or_set_items() -> impl Parser<ExpressionNode> {
        choice!(
            dict_items().map(ExpressionNode::from),
            set_items().map(ExpressionNode::from),
        )
    }

    fn dict_items() -> impl Parser<DictNode> {
        let ws = hidden_stuff_whitespace();
        seq!(
            dict_pair().plus_sep(tok(",", &ws), Trailing::Disallowed),
            tok(",", &ws).opt()
            => |pairs, _| {
                let (keys, values) = pairs.into_iter().unzip();
                DictNode { keys, values }
            }
        )
    }

    /// A key and value, or `**value` without a key.
    fn dict_pair() -> impl Parser<(Option<ExpressionNode>, ExpressionNode)> {
        let ws = hidden_stuff_whitespace();
        choice!(
            seq!(single_expression(), tok(":", &ws), single_expression() => |key, _, value| {
                (Some(key), value)
            }),
            seq!(tok("**", &ws), single_expression() => |_, value| (None, value)),
        )
    }

    fn set_items() -> impl Parser<SetNode> {
        let ws = hidden_stuff_whitespace();
        seq!(
            single_expression().plus_sep(tok(",", &ws), Trailing::Disallowed),
            tok(",", &ws).opt()
            => |elements, _| SetNode { elements }
        )
    }

    // expressions.dart: comprehensions

    fn generator_expr() -> impl Parser<GeneratorExpNode> {
        comprehension_clause().map(|(element, generators)| GeneratorExpNode {
            element: Box::new(element),
            generators,
        })
    }

    fn list_comp() -> impl Parser<ListCompNode> {
        comprehension_clause().map(|(element, generators)| ListCompNode {
            element: Box::new(element),
            generators,
        })
    }

    fn dict_or_set_comp() -> impl Parser<ExpressionNode> {
        let ws = hidden_stuff_whitespace();
        choice!(
            seq!(
                seq3(single_expression(), tok(":", &ws), single_expression()),
                for_if_clauses()
                => |(key, _, value), generators| -> ExpressionNode {
                    DictCompNode { key: Box::new(key), value: Box::new(value), generators }.into()
                }
            ),
            comprehension_clause().map(|(element, generators)| -> ExpressionNode {
                SetCompNode {
                    element: Box::new(element),
                    generators,
                }
                .into()
            }),
        )
    }

    /// An element and its `for` clauses: Dart's `(element:, generators:)`.
    fn comprehension_clause() -> impl Parser<(ExpressionNode, Vec<ComprehensionNode>)> {
        seq2(conditional_expression(), for_if_clauses())
    }

    fn for_if_clauses() -> impl Parser<Vec<ComprehensionNode>> {
        for_if_clause().plus()
    }

    fn star_targets() -> impl Parser<ExpressionNode> {
        let ws = hidden_stuff_whitespace();
        seq!(
            star_target().plus_sep(tok(",", &ws), Trailing::Disallowed),
            tok(",", &ws).opt()
            => |items, trailing| tuple_or_single(items, trailing.is_some())
        )
    }

    fn star_target() -> impl Parser<ExpressionNode> {
        let ws = hidden_stuff_whitespace();
        choice!(
            seq!(tok("*", &ws), star_target() => |_, value| starred(value)),
            bitwise_or(),
        )
    }

    fn for_if_clause() -> impl Parser<ComprehensionNode> {
        seq!(
            async_token().opt(),
            for_token(),
            star_targets(),
            in_token(),
            disjunction(),
            if_clause().star()
            => |is_async, _, target, _, iter, ifs| ComprehensionNode {
                target: Box::new(target),
                iter: Box::new(iter),
                ifs,
                is_async: is_async.is_some(),
            }
        )
    }

    fn if_clause() -> impl Parser<ExpressionNode> {
        seq!(if_token(), disjunction() => |_, test| test)
    }

    // declarations.dart

    pub fn declaration() -> impl Parser<StatementNode> {
        choice!(function_definition(), class_definition())
    }

    // declarations.dart: function definitions

    fn function_definition() -> impl Parser<StatementNode> {
        seq!(
            decorators().opt(),
            choice!(
                sync_function_def().map(StatementNode::from),
                async_function_def().map(StatementNode::from),
            )
            => |decorators, function| match decorators {
                None => function,
                Some(decorators) => decorate(function, decorators),
            }
        )
    }

    fn sync_function_def() -> impl Parser<FunctionDefNode> {
        let ws = hidden_stuff_whitespace();
        seq!(
            def_token(),
            identifier(),
            type_params().opt(),
            parameters(),
            seq!(tok("->", &ws), expression() => |_, returns| returns).opt(),
            seq!(tok(":", &ws), suite() => |_, body| body)
            => |_, name, type_params, args, returns, body| FunctionDefNode {
                name,
                args,
                body,
                decorator_list: vec![],
                returns: returns.map(Box::new),
                type_params: type_params.unwrap_or_default(),
            }
        )
    }

    fn async_function_def() -> impl Parser<AsyncFunctionDefNode> {
        let ws = hidden_stuff_whitespace();
        seq!(
            async_token(),
            def_token(),
            identifier(),
            type_params().opt(),
            parameters(),
            seq!(tok("->", &ws), expression() => |_, returns| returns).opt(),
            seq!(tok(":", &ws), suite() => |_, body| body)
            => |_, _, name, type_params, args, returns, body| AsyncFunctionDefNode {
                name,
                args,
                body,
                decorator_list: vec![],
                returns: returns.map(Box::new),
                type_params: type_params.unwrap_or_default(),
            }
        )
    }

    // declarations.dart: class definitions

    fn class_definition() -> impl Parser<StatementNode> {
        seq!(
            decorators().opt(),
            class_def_raw()
            => |decorators, class| match decorators {
                None => class.into(),
                Some(decorators) => decorate(class.into(), decorators),
            }
        )
    }

    fn class_def_raw() -> impl Parser<ClassDefNode> {
        let ws = hidden_stuff_whitespace();
        seq!(
            class_token(),
            identifier(),
            type_params().opt(),
            seq!(
                tok("(", &ws),
                ignore(class_arguments().opt()),
                tok(")", &ws)
                => |_, arguments, _| arguments
            )
            .opt(),
            seq!(tok(":", &ws), suite() => |_, body| body)
            => |_, name, type_params, arguments, body| {
                let arguments = arguments.flatten().unwrap_or_default();
                ClassDefNode {
                    name,
                    bases: arguments.args,
                    keywords: arguments.keywords,
                    body,
                    decorator_list: vec![],
                    type_params: type_params.unwrap_or_default(),
                }
            }
        )
    }

    fn class_arguments() -> impl Parser<CallArguments> {
        let ws = hidden_stuff_whitespace();
        seq!(
            class_arg().plus_sep(tok(",", &ws), Trailing::Disallowed),
            tok(",", &ws).opt()
            => |items, _| build_arguments(items)
        )
    }

    fn class_arg() -> impl Parser<CallArg> {
        let ws = hidden_stuff_whitespace();
        choice!(
            seq!(identifier(), assign_token(), single_expression() => |name, _, value| {
                CallArg::Keyword(KeywordNode { arg: Some(name), value: Box::new(value) })
            }),
            seq!(tok("**", &ws), single_expression() => |_, value| {
                CallArg::Keyword(KeywordNode { arg: None, value: Box::new(value) })
            }),
            seq!(tok("*", &ws), single_expression() => |_, value| {
                CallArg::Positional(starred(value))
            }),
            single_expression().map(CallArg::Positional),
        )
    }

    // declarations.dart: decorators

    fn decorators() -> impl Parser<Vec<ExpressionNode>> {
        decorator().plus()
    }

    fn decorator() -> impl Parser<ExpressionNode> {
        let ws = hidden_stuff_whitespace();
        seq!(
            tok("@", &ws),
            single_expression(),
            newline_token()
            => |_, decorator, _| decorator
        )
    }

    // declarations.dart: parameters

    fn parameters() -> impl Parser<ArgumentsNode> {
        let ws = hidden_stuff_whitespace();
        seq!(
            tok("(", &ws),
            ignore(parameter_list().opt()),
            tok(")", &ws)
            => |_, parameters, _| parameters.unwrap_or_default()
        )
    }

    fn parameter_list() -> impl Parser<ArgumentsNode> {
        parameter_list_of(param_item(), &hidden_stuff_whitespace())
    }

    fn param_item() -> impl Parser<ParamItem> {
        build_param_item(
            param_with_annotation(),
            assign_token(),
            single_expression(),
            &hidden_stuff_whitespace(),
        )
    }

    fn param_with_annotation() -> impl Parser<ArgNode> {
        let ws = hidden_stuff_whitespace();
        seq!(
            identifier(),
            seq!(tok(":", &ws), single_expression() => |_, annotation| annotation).opt()
            => |arg, annotation| ArgNode { arg, annotation: annotation.map(Box::new) }
        )
    }

    fn param_without_annotation() -> impl Parser<ArgNode> {
        identifier().map(|arg| ArgNode {
            arg,
            annotation: None,
        })
    }

    // declarations.dart: PEP 695 type parameters

    pub fn type_params() -> impl Parser<Vec<TypeParamNode>> {
        let ws = hidden_stuff_whitespace();
        seq!(
            tok("[", &ws),
            ignore(type_param_list()),
            tok("]", &ws)
            => |_, params, _| params
        )
    }

    fn type_param_list() -> impl Parser<Vec<TypeParamNode>> {
        let ws = hidden_stuff_whitespace();
        seq!(
            type_param_item().plus_sep(tok(",", &ws), Trailing::Disallowed),
            tok(",", &ws).opt()
            => |params, _| params
        )
    }

    fn type_param_item() -> impl Parser<TypeParamNode> {
        let ws = hidden_stuff_whitespace();
        choice!(
            seq!(tok("**", &ws), identifier() => |_, name| -> TypeParamNode {
                ParamSpecNode { name, default_value: None }.into()
            }),
            seq!(tok("*", &ws), identifier() => |_, name| -> TypeParamNode {
                TypeVarTupleNode { name, default_value: None }.into()
            }),
            seq!(
                identifier(),
                seq!(tok(":", &ws), single_expression() => |_, bound| bound).opt(),
                seq!(assign_token(), single_expression() => |_, default| default).opt()
                => |name, bound, default| -> TypeParamNode {
                    TypeVarParamNode {
                        name,
                        bound: bound.map(Box::new),
                        default_value: default.map(Box::new),
                    }
                    .into()
                }
            ),
        )
    }

    fn lambda_parameters() -> impl Parser<ArgumentsNode> {
        parameter_list_of(lambda_param_item(), &hidden_stuff_whitespace())
    }

    fn lambda_param_item() -> impl Parser<ParamItem> {
        build_param_item(
            param_without_annotation(),
            assign_token(),
            single_expression(),
            &hidden_stuff_whitespace(),
        )
    }

    // patterns.dart

    pub fn python_pattern() -> impl Parser<PatternNode> {
        or_pattern()
    }

    fn or_pattern() -> impl Parser<PatternNode> {
        let ws = hidden_stuff_whitespace();
        closed_pattern()
            .plus_sep(tok("|", &ws), Trailing::Disallowed)
            .map(|mut patterns| {
                if patterns.len() == 1 {
                    patterns.pop().expect("one pattern")
                } else {
                    MatchOrNode { patterns }.into()
                }
            })
    }

    fn closed_pattern() -> impl Parser<PatternNode> {
        choice!(as_pattern(), atom_pattern())
    }

    fn as_pattern() -> impl Parser<PatternNode> {
        seq!(
            atom_pattern(),
            as_token(),
            identifier()
            => |pattern, _, name| -> PatternNode {
                MatchAsNode { pattern: Some(Box::new(pattern)), name: Some(name) }.into()
            }
        )
    }

    fn atom_pattern() -> impl Parser<PatternNode> {
        choice!(
            wildcard_pattern(),
            literal_pattern(),
            class_or_capture_pattern(),
            sequence_pattern(),
            mapping_pattern(),
        )
    }

    /// `_`. Dart reads it as a star pattern without a name.
    fn wildcard_pattern() -> impl Parser<PatternNode> {
        let ws = hidden_stuff_whitespace();
        tok("_", &ws).map(|_| MatchStarNode::default().into())
    }

    fn literal_pattern() -> impl Parser<PatternNode> {
        choice!(
            none_token().map(|_| MatchSingletonNode { value: None }.into()),
            true_token().map(|_| MatchSingletonNode { value: Some(true) }.into()),
            false_token().map(|_| MatchSingletonNode { value: Some(false) }.into()),
            number_literal().map(|number| MatchValueNode {
                value: Box::new(number.into())
            }
            .into()),
            string_literal().map(|string| MatchValueNode {
                value: Box::new(string)
            }
            .into()),
        )
    }

    /// A class pattern, a capture, or a dotted name compared by value. As in Dart, a class
    /// pattern with no arguments, such as `Point()`, reads as a capture of `Point`, or as a value
    /// when the name is dotted: `.opt()` of an `.opt()` can't tell no arguments from no brackets.
    fn class_or_capture_pattern() -> impl Parser<PatternNode> {
        let ws = hidden_stuff_whitespace();
        seq!(
            dotted_name(),
            seq!(
                tok("(", &ws),
                ignore(pattern_arguments().opt()),
                tok(")", &ws)
                => |_, arguments, _| arguments
            )
            .opt()
            => |name, arguments| -> PatternNode {
                match arguments.flatten() {
                    None if !name.contains('.') => MatchAsNode { pattern: None, name: Some(name) }.into(),
                    None => MatchValueNode { value: Box::new(name_node(name)) }.into(),
                    Some(arguments) => MatchClassNode {
                        cls: Box::new(name_node(name)),
                        patterns: arguments.pos,
                        kwd_attrs: arguments.kwd_names,
                        kwd_patterns: arguments.kwd_patterns,
                    }
                    .into(),
                }
            }
        )
    }

    fn dotted_name() -> impl Parser<String> {
        let ws = hidden_stuff_whitespace();
        identifier()
            .plus_sep(tok(".", &ws), Trailing::Disallowed)
            .map(|names| names.join("."))
    }

    fn pattern_arguments() -> impl Parser<PatternArguments> {
        let ws = hidden_stuff_whitespace();
        let argument = choice!(
            keyword_pattern_arg(),
            python_pattern().map(|pattern| (None, pattern)),
        );
        seq!(
            argument.plus_sep(tok(",", &ws), Trailing::Disallowed),
            tok(",", &ws).opt()
            => |items, _| build_pattern_arguments(items)
        )
    }

    fn keyword_pattern_arg() -> impl Parser<(Option<String>, PatternNode)> {
        seq!(
            identifier(),
            assign_token(),
            python_pattern()
            => |keyword, _, pattern| (Some(keyword), pattern)
        )
    }

    fn sequence_pattern() -> impl Parser<PatternNode> {
        let ws = hidden_stuff_whitespace();
        choice!(
            seq!(
                tok("[", &ws),
                ignore(pattern_items().opt()),
                tok("]", &ws)
                => |_, patterns, _| -> PatternNode {
                    MatchSequenceNode { patterns: patterns.unwrap_or_default() }.into()
                }
            ),
            seq!(
                tok("(", &ws),
                ignore(pattern_items().opt()),
                tok(")", &ws)
                => |_, patterns, _| -> PatternNode {
                    MatchSequenceNode { patterns: patterns.unwrap_or_default() }.into()
                }
            ),
        )
    }

    fn pattern_items() -> impl Parser<Vec<PatternNode>> {
        let ws = hidden_stuff_whitespace();
        seq!(
            pattern_item().plus_sep(tok(",", &ws), Trailing::Disallowed),
            tok(",", &ws).opt()
            => |patterns, _| patterns
        )
    }

    fn pattern_item() -> impl Parser<PatternNode> {
        let ws = hidden_stuff_whitespace();
        choice!(
            seq!(tok("*", &ws), identifier().opt() => |_, name| -> PatternNode {
                MatchStarNode { name }.into()
            }),
            python_pattern(),
        )
    }

    fn mapping_pattern() -> impl Parser<PatternNode> {
        let ws = hidden_stuff_whitespace();
        seq!(
            tok("{", &ws),
            ignore(mapping_items().opt()),
            tok("}", &ws)
            => |_, mapping, _| -> PatternNode { mapping.unwrap_or_default().into() }
        )
    }

    fn mapping_items() -> impl Parser<MatchMappingNode> {
        let ws = hidden_stuff_whitespace();
        seq!(
            choice!(mapping_double_star_rest(), key_val_pattern())
                .plus_sep(tok(",", &ws), Trailing::Disallowed),
            tok(",", &ws).opt()
            => |items, _| build_mapping(items)
        )
    }

    fn mapping_double_star_rest() -> impl Parser<MappingItem> {
        let ws = hidden_stuff_whitespace();
        seq!(tok("**", &ws), identifier() => |_, rest| MappingItem::Rest(rest))
    }

    fn key_val_pattern() -> impl Parser<MappingItem> {
        let ws = hidden_stuff_whitespace();
        seq!(
            expression(),
            tok(":", &ws),
            python_pattern()
            => |key, _, pattern| MappingItem::KeyValue(key, pattern)
        )
    }

    // statements.dart

    fn statements() -> impl Parser<Vec<StatementNode>> {
        seq!(blank_lines(), statement_line() => |_, line| line)
            .plus()
            .map(|lines| lines.concat())
    }

    pub fn statement_line() -> impl Parser<Vec<StatementNode>> {
        choice!(
            compound_statement().map(|statement| vec![statement]),
            simple_statements(),
        )
    }

    fn suite() -> impl Parser<Vec<StatementNode>> {
        choice!(indented_block(), simple_statements())
    }

    fn indented_block() -> impl Parser<Vec<StatementNode>> {
        seq!(
            newline_token(),
            blank_lines(),
            during(indented_statements())
            => |_, _, statements| statements
        )
    }

    fn indented_statements() -> impl Parser<Vec<StatementNode>> {
        indented_statement_line().plus().map(|lines| lines.concat())
    }

    fn indented_statement_line() -> impl Parser<Vec<StatementNode>> {
        seq!(
            blank_lines(),
            same_indent(),
            statement_line()
            => |_, _, statements| statements
        )
    }

    // statements.dart: compound statements

    fn compound_statement() -> impl Parser<StatementNode> {
        choice!(
            if_statement(),
            while_statement(),
            for_statement(),
            try_statement(),
            with_statement(),
            match_statement(),
            function_definition(),
            class_definition(),
        )
    }

    /// An `if`, with each `elif` as an `IfNode` in the `orelse` of the one before.
    fn if_statement() -> impl Parser<StatementNode> {
        let ws = hidden_stuff_whitespace();
        seq!(
            if_token(),
            expression(),
            seq!(tok(":", &ws), suite() => |_, body| body),
            elif_clause().star(),
            else_clause().opt()
            => |_, test, body, elifs, orelse| -> StatementNode {
                let orelse = elifs.into_iter().rev().fold(
                    orelse.unwrap_or_default(),
                    |orelse, (test, body)| {
                        vec![IfNode { test: Box::new(test), body, orelse }.into()]
                    },
                );
                IfNode { test: Box::new(test), body, orelse }.into()
            }
        )
    }

    fn elif_clause() -> impl Parser<ElifClause> {
        let ws = hidden_stuff_whitespace();
        seq!(
            blank_lines(),
            same_indent(),
            elif_token(),
            expression(),
            seq!(tok(":", &ws), suite() => |_, body| body)
            => |_, _, _, test, body| (test, body)
        )
    }

    fn else_clause() -> impl Parser<Vec<StatementNode>> {
        let ws = hidden_stuff_whitespace();
        seq!(
            blank_lines(),
            same_indent(),
            else_token(),
            seq!(tok(":", &ws), suite() => |_, body| body)
            => |_, _, _, body| body
        )
    }

    fn while_statement() -> impl Parser<StatementNode> {
        let ws = hidden_stuff_whitespace();
        seq!(
            while_token(),
            expression(),
            seq!(tok(":", &ws), suite() => |_, body| body),
            else_clause().opt()
            => |_, test, body, orelse| -> StatementNode {
                WhileNode { test: Box::new(test), body, orelse: orelse.unwrap_or_default() }.into()
            }
        )
    }

    fn for_statement() -> impl Parser<StatementNode> {
        let ws = hidden_stuff_whitespace();
        seq!(
            async_token().opt(),
            for_token(),
            star_targets(),
            in_token(),
            expression_list(),
            seq!(tok(":", &ws), suite() => |_, body| body),
            else_clause().opt()
            => |is_async, _, target, _, iter, body, orelse| -> StatementNode {
                let target = Box::new(target);
                let iter = Box::new(iter);
                let orelse = orelse.unwrap_or_default();
                match is_async {
                    Some(_) => AsyncForNode { target, iter, body, orelse }.into(),
                    None => ForNode { target, iter, body, orelse }.into(),
                }
            }
        )
    }

    fn with_statement() -> impl Parser<StatementNode> {
        let ws = hidden_stuff_whitespace();
        seq!(
            async_token().opt(),
            with_token(),
            choice!(
                seq!(tok("(", &ws), ignore(with_items()), tok(")", &ws) => |_, items, _| items),
                with_items(),
            ),
            seq!(tok(":", &ws), suite() => |_, body| body)
            => |is_async, _, items, body| -> StatementNode {
                match is_async {
                    Some(_) => AsyncWithNode { items, body }.into(),
                    None => WithNode { items, body }.into(),
                }
            }
        )
    }

    fn with_items() -> impl Parser<Vec<WithItemNode>> {
        let ws = hidden_stuff_whitespace();
        seq!(
            with_item().plus_sep(tok(",", &ws), Trailing::Disallowed),
            tok(",", &ws).opt()
            => |items, _| items
        )
    }

    fn with_item() -> impl Parser<WithItemNode> {
        seq!(
            expression(),
            seq!(as_token(), expression() => |_, vars| vars).opt()
            => |context_expr, optional_vars| WithItemNode {
                context_expr: Box::new(context_expr),
                optional_vars: optional_vars.map(Box::new),
            }
        )
    }

    /// A `try`. It's a `TryStarNode` when its first handler's name starts with `*`, which is
    /// how `except_star_handler` marks one.
    fn try_statement() -> impl Parser<StatementNode> {
        let ws = hidden_stuff_whitespace();
        seq!(
            try_token(),
            seq!(tok(":", &ws), suite() => |_, body| body),
            choice!(except_star_handler().plus(), except_handler().star()),
            else_clause().opt(),
            finally_clause().opt()
            => |_, body, handlers, orelse, finalbody| -> StatementNode {
                let is_try_star = handlers
                    .first()
                    .and_then(|handler: &ExceptHandlerNode| handler.name.as_ref())
                    .is_some_and(|name| name.starts_with('*'));
                let orelse = orelse.unwrap_or_default();
                let finalbody = finalbody.unwrap_or_default();
                if is_try_star {
                    TryStarNode { body, handlers, orelse, finalbody }.into()
                } else {
                    TryNode { body, handlers, orelse, finalbody }.into()
                }
            }
        )
    }

    fn except_handler() -> impl Parser<ExceptHandlerNode> {
        let ws = hidden_stuff_whitespace();
        seq!(
            blank_lines(),
            same_indent(),
            except_token(),
            expression().opt(),
            seq!(as_token(), identifier() => |_, name| name).opt(),
            seq!(tok(":", &ws), suite() => |_, body| body)
            => |_, _, _, r#type, name, body| ExceptHandlerNode {
                r#type: r#type.map(Box::new),
                name,
                body,
            }
        )
    }

    /// An `except*` clause. Dart marks it by starting its name with `*`.
    fn except_star_handler() -> impl Parser<ExceptHandlerNode> {
        let ws = hidden_stuff_whitespace();
        seq!(
            blank_lines(),
            same_indent(),
            except_token(),
            tok("*", &ws),
            expression(),
            seq!(as_token(), identifier() => |_, name| name).opt(),
            seq!(tok(":", &ws), suite() => |_, body| body)
            => |_, _, _, _, r#type, name, body| ExceptHandlerNode {
                r#type: Some(Box::new(r#type)),
                name: Some(format!("*{}", name.unwrap_or_default())),
                body,
            }
        )
    }

    fn finally_clause() -> impl Parser<Vec<StatementNode>> {
        let ws = hidden_stuff_whitespace();
        seq!(
            blank_lines(),
            same_indent(),
            finally_token(),
            seq!(tok(":", &ws), suite() => |_, body| body)
            => |_, _, _, body| body
        )
    }

    fn match_statement() -> impl Parser<StatementNode> {
        let ws = hidden_stuff_whitespace();
        seq!(
            match_token(),
            expression(),
            tok(":", &ws),
            newline_token(),
            blank_lines(),
            during(case_block().plus())
            => |_, subject, _, _, _, cases| -> StatementNode {
                MatchNode { subject: Box::new(subject), cases }.into()
            }
        )
    }

    fn case_block() -> impl Parser<MatchCaseNode> {
        let ws = hidden_stuff_whitespace();
        seq!(
            blank_lines(),
            same_indent(),
            case_token(),
            python_pattern(),
            seq!(if_token(), expression() => |_, guard| guard).opt(),
            seq!(tok(":", &ws), suite() => |_, body| body)
            => |_, _, _, pattern, guard, body| MatchCaseNode {
                pattern,
                guard: guard.map(Box::new),
                body,
            }
        )
    }

    // statements.dart: simple statements

    pub fn simple_statements() -> impl Parser<Vec<StatementNode>> {
        let ws = hidden_stuff_whitespace();
        seq!(
            simple_statement().plus_sep(tok(";", &ws), Trailing::Disallowed),
            tok(";", &ws).opt(),
            choice_unit!(newline_token(), eof())
            => |statements, _, _| statements
        )
    }

    fn simple_statement() -> impl Parser<StatementNode> {
        choice!(
            assert_statement(),
            assignment_statement(),
            type_alias_statement(),
            pass_statement(),
            del_statement(),
            return_statement(),
            yield_statement(),
            raise_statement(),
            break_statement(),
            continue_statement(),
            import_statement(),
            global_statement(),
            nonlocal_statement(),
            expression_statement(),
        )
    }

    fn assert_statement() -> impl Parser<StatementNode> {
        let ws = hidden_stuff_whitespace();
        seq!(
            assert_token(),
            expression(),
            seq!(tok(",", &ws), expression() => |_, msg| msg).opt()
            => |_, test, msg| -> StatementNode {
                AssertNode { test: Box::new(test), msg: msg.map(Box::new) }.into()
            }
        )
    }

    fn assignment_statement() -> impl Parser<StatementNode> {
        choice!(
            aug_assign_statement(),
            ann_assign_statement(),
            standard_assign_statement(),
        )
    }

    fn aug_assign_statement() -> impl Parser<StatementNode> {
        let ws = hidden_stuff_whitespace();
        let operator = choice!(
            op("+=", &ws),
            op("-=", &ws),
            op("*=", &ws),
            op("/=", &ws),
            op("//=", &ws),
            op("%=", &ws),
            op("@=", &ws),
            op("&=", &ws),
            op("|=", &ws),
            op("^=", &ws),
            op("<<=", &ws),
            op(">>=", &ws),
            op("**=", &ws),
        );
        seq!(
            expression(),
            operator,
            expression()
            => |target, operator, value| -> StatementNode {
                AugAssignNode { target: Box::new(target), operator, value: Box::new(value) }.into()
            }
        )
    }

    fn ann_assign_statement() -> impl Parser<StatementNode> {
        let ws = hidden_stuff_whitespace();
        seq!(
            expression(),
            seq!(tok(":", &ws), expression() => |_, annotation| annotation),
            seq!(assign_token(), expression() => |_, value| value).opt()
            => |target, annotation, value| -> StatementNode {
                AnnAssignNode {
                    target: Box::new(target),
                    annotation: Box::new(annotation),
                    value: value.map(Box::new),
                }
                .into()
            }
        )
    }

    fn standard_assign_statement() -> impl Parser<StatementNode> {
        seq!(
            seq!(star_targets(), assign_token() => |target, _| target).plus(),
            expression_list()
            => |targets, value| -> StatementNode {
                AssignNode { targets, value: Box::new(value) }.into()
            }
        )
    }

    fn type_alias_statement() -> impl Parser<StatementNode> {
        seq!(
            type_token(),
            identifier().map(name_node),
            type_params().opt(),
            assign_token(),
            expression()
            => |_, name, type_params, _, value| -> StatementNode {
                TypeAliasNode {
                    name: Box::new(name),
                    value: Box::new(value),
                    type_params: type_params.unwrap_or_default(),
                }
                .into()
            }
        )
    }

    fn pass_statement() -> impl Parser<StatementNode> {
        pass_token().map(|_| PassNode.into())
    }

    fn del_statement() -> impl Parser<StatementNode> {
        seq!(
            del_token(),
            expression_list()
            => |_, targets| -> StatementNode {
                let targets = match targets {
                    ExpressionNode::Tuple(tuple) => tuple.elements,
                    target => vec![target],
                };
                DeleteNode { targets }.into()
            }
        )
    }

    fn return_statement() -> impl Parser<StatementNode> {
        seq!(
            return_token(),
            expression_list().opt()
            => |_, value| -> StatementNode { ReturnNode { value: value.map(Box::new) }.into() }
        )
    }

    fn yield_statement() -> impl Parser<StatementNode> {
        yield_expression().map(|value| {
            ExprStatementNode {
                value: Box::new(value),
            }
            .into()
        })
    }

    fn raise_statement() -> impl Parser<StatementNode> {
        seq!(
            raise_token(),
            expression().opt(),
            seq!(from_token(), expression() => |_, cause| cause).opt()
            => |_, exc, cause| -> StatementNode {
                RaiseNode { exc: exc.map(Box::new), cause: cause.map(Box::new) }.into()
            }
        )
    }

    fn break_statement() -> impl Parser<StatementNode> {
        break_token().map(|_| BreakNode.into())
    }

    fn continue_statement() -> impl Parser<StatementNode> {
        continue_token().map(|_| ContinueNode.into())
    }

    fn import_statement() -> impl Parser<StatementNode> {
        choice!(import_name(), import_from())
    }

    fn import_name() -> impl Parser<StatementNode> {
        seq!(
            import_token(),
            dotted_as_names()
            => |_, names| -> StatementNode { ImportNode { names }.into() }
        )
    }

    fn dotted_as_names() -> impl Parser<Vec<AliasNode>> {
        let ws = hidden_stuff_whitespace();
        seq!(
            dotted_as_name().plus_sep(tok(",", &ws), Trailing::Disallowed),
            tok(",", &ws).opt()
            => |names, _| names
        )
    }

    fn dotted_as_name() -> impl Parser<AliasNode> {
        seq!(
            dotted_name(),
            seq!(as_token(), identifier() => |_, asname| asname).opt()
            => |name, asname| AliasNode { name, asname }
        )
    }

    /// A `from` import. As in Dart, `level` counts the text of the dots with the whitespace the
    /// last one's token takes after it, so `from . import x` has level 2.
    fn import_from() -> impl Parser<StatementNode> {
        let ws = hidden_stuff_whitespace();
        seq!(
            from_token(),
            tok(".", &ws).star().input().map(|dots| dots.chars().count()),
            dotted_name().opt(),
            import_token(),
            choice!(
                tok("*", &ws).map(|_| vec![AliasNode { name: "*".to_string(), asname: None }]),
                seq!(tok("(", &ws), ignore(dotted_as_names()), tok(")", &ws) => |_, names, _| {
                    names
                }),
                dotted_as_names(),
            )
            => |_, level, module, _, names| -> StatementNode {
                ImportFromNode { module, names, level }.into()
            }
        )
    }

    fn global_statement() -> impl Parser<StatementNode> {
        let ws = hidden_stuff_whitespace();
        seq!(
            global_token(),
            identifier().plus_sep(tok(",", &ws), Trailing::Disallowed)
            => |_, names| -> StatementNode { GlobalNode { names }.into() }
        )
    }

    fn nonlocal_statement() -> impl Parser<StatementNode> {
        let ws = hidden_stuff_whitespace();
        seq!(
            nonlocal_token(),
            identifier().plus_sep(tok(",", &ws), Trailing::Disallowed)
            => |_, names| -> StatementNode { NonlocalNode { names }.into() }
        )
    }

    fn expression_statement() -> impl Parser<StatementNode> {
        expression_list().map(|value| {
            ExprStatementNode {
                value: Box::new(value),
            }
            .into()
        })
    }
}
