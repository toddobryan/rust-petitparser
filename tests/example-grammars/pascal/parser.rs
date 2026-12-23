//! Dart's `parser.dart`: `PascalParserDefinition` as a `#[grammar]`, with the rules in Dart's
//! order. Two are renamed: `type` is a Rust keyword, so it's `pascal_type`, and `constant` is
//! `pascal_constant`, since `ParserExt::constant` would be found before the rule's accessor.
//!
//! Dart's `token(String)` takes an argument, so it's a function outside the module, given the
//! `spacer` rule. Dart collects the words it's called with into `_keywords` as the grammar is
//! built, and `identifier` rejects them; here they're the fixed list `KEYWORDS`, and `token`
//! panics on a word that isn't in it.

use std::fmt::Debug;
use std::rc::Rc;

use rust_petitparser::prelude::*;

use super::ast::*;

/// Every word the grammar passes to `token`: Dart's `_keywords`, once the grammar is built.
const KEYWORDS: &[&str] = &[
    "and",
    "array",
    "begin",
    "case",
    "const",
    "div",
    "do",
    "downto",
    "else",
    "end",
    "exit",
    "file",
    "for",
    "function",
    "goto",
    "if",
    "in",
    "label",
    "mod",
    "nil",
    "not",
    "of",
    "or",
    "packed",
    "procedure",
    "program",
    "record",
    "repeat",
    "set",
    "then",
    "to",
    "type",
    "until",
    "var",
    "while",
    "with",
];

/// Whether `identifier` rejects `word`. Like Dart's, the check is case-sensitive, though a
/// keyword token matches in any case: `BEGIN` is an identifier.
fn is_keyword(word: &str) -> bool {
    KEYWORDS.contains(&word)
}

/// Dart's `token`: `literal`, trimmed by `spacer`. A word matches in any case, and not as the
/// start of a longer word.
fn token<S, P>(literal: &'static str, spacer: P) -> Rc<dyn Parser<String>>
where
    S: Debug + 'static,
    P: Parser<S> + Clone,
{
    let message = format!("\"{literal}\" expected");
    if literal.chars().all(|c| c.is_alphanumeric() || c == '_') {
        assert!(is_keyword(literal), "{literal:?} is missing from KEYWORDS");
        Rc::new(
            string_ignore_case(literal)
                .with_message(message)
                .skip_right(word().not())
                .trim_with(spacer.clone(), spacer),
        )
    } else {
        Rc::new(
            string(literal)
                .with_message(message)
                .trim_with(spacer.clone(), spacer),
        )
    }
}

/// One accessor after a variable's name: Dart's `(indices:, field:, isDeref:)` record.
#[derive(Debug)]
pub enum Accessor {
    /// `[i, j]`.
    Index(Vec<ExpressionNode>),
    /// `.field`.
    Field(String),
    /// `^`.
    Deref,
}

fn binary(operator: String, left: ExpressionNode, right: ExpressionNode) -> ExpressionNode {
    ExpressionNode::Binary(BinaryExpressionNode {
        operator,
        left: Box::new(left),
        right: Box::new(right),
    })
}

/// Dart's `buildTerm` in `simpleExpression`: the terms joined by `or`, then the sign.
fn build_term(prefix: Option<String>, terms: Vec<ExpressionNode>) -> ExpressionNode {
    let mut terms = terms.into_iter();
    let first = terms.next().expect("plus_sep gives at least one term");
    let term = terms.fold(first, |left, right| binary("or".to_string(), left, right));
    match prefix {
        Some(operator) => ExpressionNode::Unary(UnaryExpressionNode {
            operator,
            operand: Box::new(term),
        }),
        None => term,
    }
}

#[grammar]
pub mod pascal_parser_definition {
    pub fn start() -> impl Parser<ProgramNode> {
        program().end()
    }

    pub fn program() -> impl Parser<ProgramNode> {
        seq!(
            token("program", spacer()),
            identifier(),
            seq!(
                token("(", spacer()),
                identifier().plus_sep(token(",", spacer()), Trailing::Disallowed),
                token(")", spacer())
                => |_, params, _| params
            )
            .opt_with(Vec::new()),
            token(";", spacer()),
            block(),
            token(".", spacer())
            => |_, name, parameters, _, block, _| ProgramNode { name, parameters, block }
        )
    }

    // region statement

    pub fn statement() -> impl Parser<StatementNode> {
        seq!(
            statement_label().opt(),
            choice!(
                statement_assign().map(StatementNode::from),
                statement_call().map(StatementNode::from),
                statement_block().map(StatementNode::from),
                statement_if().map(StatementNode::from),
                statement_repeat().map(StatementNode::from),
                statement_while().map(StatementNode::from),
                statement_for().map(StatementNode::from),
                statement_case().map(StatementNode::from),
                statement_with().map(StatementNode::from),
                statement_goto().map(StatementNode::from),
                statement_exit().map(StatementNode::from),
            )
            .opt()
            => |label, statement| {
                let body = statement.unwrap_or_default();
                match label {
                    Some(label) => body.with_label(label),
                    None => body,
                }
            }
        )
    }

    pub fn statement_label() -> impl Parser<String> {
        seq!(unsigned_integer(), token(":", spacer()) => |n, _| n.to_string())
    }

    pub fn statement_assign() -> impl Parser<AssignmentStatementNode> {
        seq!(
            variable(),
            token(":=", spacer()),
            expression()
            => |variable, _, value| AssignmentStatementNode { label: None, variable, value }
        )
    }

    pub fn statement_call() -> impl Parser<ProcedureStatementNode> {
        seq!(
            identifier(),
            seq!(
                token("(", spacer()),
                expression().plus_sep(token(",", spacer()), Trailing::Disallowed),
                token(")", spacer())
                => |_, arguments, _| arguments
            )
            .opt_with(Vec::new())
            => |name, arguments| ProcedureStatementNode { label: None, name, arguments }
        )
    }

    pub fn statement_block() -> impl Parser<CompoundStatementNode> {
        seq!(
            token("begin", spacer()),
            statement().plus_sep(token(";", spacer()), Trailing::Disallowed),
            token("end", spacer())
            => |_, statements, _| CompoundStatementNode { label: None, statements }
        )
    }

    pub fn statement_if() -> impl Parser<IfStatementNode> {
        seq!(
            token("if", spacer()),
            expression(),
            token("then", spacer()),
            statement(),
            seq!(token("else", spacer()), statement() => |_, s| s).opt()
            => |_, condition, _, then_statement, else_statement| IfStatementNode {
                label: None,
                condition,
                then_statement: Box::new(then_statement),
                else_statement: else_statement.map(Box::new),
            }
        )
    }

    pub fn statement_repeat() -> impl Parser<RepeatStatementNode> {
        seq!(
            token("repeat", spacer()),
            statement().plus_sep(token(";", spacer()), Trailing::Disallowed),
            token("until", spacer()),
            expression()
            => |_, statements, _, condition| RepeatStatementNode {
                label: None,
                statements,
                condition,
            }
        )
    }

    pub fn statement_while() -> impl Parser<WhileStatementNode> {
        seq!(
            token("while", spacer()),
            expression(),
            token("do", spacer()),
            statement()
            => |_, condition, _, statement| WhileStatementNode {
                label: None,
                condition,
                statement: Box::new(statement),
            }
        )
    }

    pub fn statement_for() -> impl Parser<ForStatementNode> {
        seq!(
            token("for", spacer()),
            identifier(),
            token(":=", spacer()),
            expression(),
            choice!(token("to", spacer()), token("downto", spacer())),
            expression(),
            token("do", spacer()),
            statement()
            => |_, variable, _, initial_value, direction, final_value, _, statement| {
                ForStatementNode {
                    label: None,
                    variable,
                    initial_value,
                    is_down_to: direction.to_lowercase() == "downto",
                    final_value,
                    statement: Box::new(statement),
                }
            }
        )
    }

    pub fn statement_case() -> impl Parser<CaseStatementNode> {
        seq!(
            token("case", spacer()),
            expression(),
            token("of", spacer()),
            seq!(
                pascal_constant().plus_sep(token(",", spacer()), Trailing::Disallowed),
                token(":", spacer()),
                statement()
                => |constants: Vec<LiteralExpressionNode>, _, statement| CaseElementNode {
                    constants: constants.into_iter().map(ExpressionNode::from).collect(),
                    statement,
                }
            )
            .plus_sep(token(";", spacer()), Trailing::Disallowed),
            token("end", spacer())
            => |_, expression, _, cases, _| CaseStatementNode { label: None, expression, cases }
        )
    }

    pub fn statement_with() -> impl Parser<WithStatementNode> {
        seq!(
            token("with", spacer()),
            variable().plus_sep(token(",", spacer()), Trailing::Disallowed),
            token("do", spacer()),
            statement()
            => |_, records, _, statement| WithStatementNode {
                label: None,
                records,
                statement: Box::new(statement),
            }
        )
    }

    pub fn statement_goto() -> impl Parser<GotoStatementNode> {
        seq!(
            token("goto", spacer()),
            unsigned_integer()
            => |_, target| GotoStatementNode { label: None, target_label: target.to_string() }
        )
    }

    pub fn statement_exit() -> impl Parser<ProcedureStatementNode> {
        seq!(
            token("exit", spacer()),
            token("(", spacer()),
            choice!(token("program", spacer()), identifier()),
            token(")", spacer())
            => |_, _, target, _| ProcedureStatementNode {
                label: None,
                name: "exit".to_string(),
                arguments: vec![ExpressionNode::Variable(VariableExpressionNode { name: target })],
            }
        )
    }

    // endregion

    // region block

    pub fn block() -> impl Parser<BlockNode> {
        seq!(
            block_label().opt_with(Vec::new()),
            block_const().opt_with(Vec::new()),
            block_type().opt_with(Vec::new()),
            block_var().opt_with(Vec::new()),
            choice!(
                block_procedure().map(SubroutineNode::from),
                block_function().map(SubroutineNode::from),
            )
            .star(),
            block_statement()
            => |labels, constants, types, variables, subroutines, statement| BlockNode {
                labels,
                constants,
                types,
                variables,
                subroutines,
                statement,
            }
        )
    }

    pub fn block_label() -> impl Parser<Vec<String>> {
        seq!(
            token("label", spacer()),
            unsigned_integer().plus_sep(token(",", spacer()), Trailing::Disallowed),
            token(";", spacer())
            => |_, labels, _| labels.iter().map(i64::to_string).collect()
        )
    }

    pub fn block_const() -> impl Parser<Vec<ConstantDefinitionNode>> {
        seq!(
            token("const", spacer()),
            seq!(
                identifier(),
                token("=", spacer()),
                pascal_constant(),
                token(";", spacer())
                => |name, _, value, _| ConstantDefinitionNode {
                    name,
                    value: ExpressionNode::Literal(value),
                }
            )
            .plus()
            => |_, constants| constants
        )
    }

    pub fn block_type() -> impl Parser<Vec<TypeDefinitionNode>> {
        seq!(
            token("type", spacer()),
            seq!(
                identifier(),
                token("=", spacer()),
                pascal_type(),
                token(";", spacer())
                => |name, _, r#type, _| TypeDefinitionNode { name, r#type }
            )
            .plus()
            => |_, types| types
        )
    }

    pub fn block_var() -> impl Parser<Vec<VariableDeclarationNode>> {
        seq!(
            token("var", spacer()),
            seq!(
                identifier().plus_sep(token(",", spacer()), Trailing::Disallowed),
                token(":", spacer()),
                pascal_type(),
                token(";", spacer())
                => |names, _, r#type, _| VariableDeclarationNode { names, r#type }
            )
            .plus()
            => |_, variables| variables
        )
    }

    pub fn block_procedure() -> impl Parser<ProcedureNode> {
        seq!(
            token("procedure", spacer()),
            identifier(),
            parameter_list(),
            token(";", spacer()),
            block(),
            token(";", spacer())
            => |_, name, parameters, _, block, _| ProcedureNode { name, parameters, block }
        )
    }

    pub fn block_function() -> impl Parser<FunctionNode> {
        seq!(
            token("function", spacer()),
            identifier(),
            parameter_list(),
            token(":", spacer()),
            identifier(),
            token(";", spacer()),
            block(),
            token(";", spacer())
            => |_, name, parameters, _, return_type_name, _, block, _| FunctionNode {
                name,
                parameters,
                return_type: TypeNode::Simple(SimpleTypeNode { name: return_type_name }),
                block,
            }
        )
    }

    pub fn block_statement() -> impl Parser<CompoundStatementNode> {
        seq!(
            token("begin", spacer()),
            statement().plus_sep(token(";", spacer()), Trailing::Disallowed),
            token("end", spacer())
            => |_, statements: Vec<StatementNode>, _| {
                // Dart drops the empty statements, labelled or not, unless that leaves none.
                let list: Vec<StatementNode> = statements
                    .iter()
                    .filter(|s| !matches!(s, StatementNode::Empty(_)))
                    .cloned()
                    .collect();
                CompoundStatementNode {
                    label: None,
                    statements: if list.is_empty() { statements } else { list },
                }
            }
        )
    }

    // endregion

    // region type

    pub fn pascal_type() -> impl Parser<TypeNode> {
        choice!(
            simple_type(),
            type_pointer().map(TypeNode::from),
            seq!(
                token("packed", spacer()).opt(),
                choice!(
                    type_set().map(TypeNode::from),
                    type_array().map(TypeNode::from),
                    type_record().map(TypeNode::from),
                    type_file().map(TypeNode::from),
                )
                => |_, r#type| r#type
            ),
        )
    }

    pub fn type_pointer() -> impl Parser<PointerTypeNode> {
        seq!(
            token("^", spacer()),
            identifier()
            => |_, name| PointerTypeNode {
                base_type: Box::new(TypeNode::Simple(SimpleTypeNode { name })),
            }
        )
    }

    pub fn type_set() -> impl Parser<SetTypeNode> {
        seq!(
            token("set", spacer()),
            token("of", spacer()),
            simple_type()
            => |_, _, base| SetTypeNode { base_type: Box::new(base) }
        )
    }

    pub fn type_array() -> impl Parser<ArrayTypeNode> {
        seq!(
            token("array", spacer()),
            token("[", spacer()),
            simple_type().plus_sep(token(",", spacer()), Trailing::Disallowed),
            token("]", spacer()),
            token("of", spacer()),
            pascal_type()
            => |_, _, indices, _, _, element_type| ArrayTypeNode {
                indices,
                element_type: Box::new(element_type),
            }
        )
    }

    pub fn type_record() -> impl Parser<RecordTypeNode> {
        seq!(
            token("record", spacer()),
            field_list(),
            token("end", spacer())
            => |_, fields, _| RecordTypeNode { fields }
        )
    }

    pub fn type_file() -> impl Parser<FileTypeNode> {
        seq!(
            token("file", spacer()),
            seq!(token("of", spacer()), pascal_type() => |_, r#type| r#type).opt()
            => |_, base| FileTypeNode { base_type: base.map(Box::new) }
        )
    }

    pub fn simple_type() -> impl Parser<TypeNode> {
        choice!(
            seq!(
                token("(", spacer()),
                identifier().plus_sep(token(",", spacer()), Trailing::Disallowed),
                token(")", spacer())
                => |_, values, _| TypeNode::Enumerated(EnumeratedTypeNode { values })
            ),
            seq!(
                pascal_constant(),
                token("..", spacer()),
                pascal_constant()
                => |start, _, end| TypeNode::Subrange(SubrangeTypeNode {
                    start: ExpressionNode::Literal(start),
                    end: ExpressionNode::Literal(end),
                })
            ),
            identifier().map(|name| TypeNode::Simple(SimpleTypeNode { name })),
        )
    }

    pub fn field_list() -> impl Parser<Vec<VariableDeclarationNode>> {
        choice!(
            seq!(field_list_base(), field_list_case().opt() => |base, _| base),
            field_list_case().map(|_| Vec::new()),
        )
    }

    pub fn field_list_base() -> impl Parser<Vec<VariableDeclarationNode>> {
        seq!(
            identifier().plus_sep(token(",", spacer()), Trailing::Disallowed),
            token(":", spacer()),
            pascal_type()
            => |names, _, r#type| VariableDeclarationNode { names, r#type }
        )
        .plus_sep(token(";", spacer()), Trailing::Disallowed)
        .skip_right(token(";", spacer()).opt())
    }

    pub fn field_list_case() -> impl Parser<()> {
        seq!(
            token("case", spacer()),
            seq!(identifier(), token(":", spacer())).opt(),
            identifier(),
            token("of", spacer()),
            seq!(
                pascal_constant().plus_sep(token(",", spacer()), Trailing::Disallowed),
                token(":", spacer()),
                token("(", spacer()),
                field_list(),
                token(")", spacer()),
            )
            .plus_sep(token(";", spacer()), Trailing::Disallowed),
        )
        .unit()
    }

    // endregion

    pub fn identifier() -> impl Parser<String> {
        seq!(letter(), word().star())
            .input_with_message("identifier expected".to_string())
            .only_if(|each: &String| !is_keyword(each))
            .trim_with(spacer(), spacer())
    }

    pub fn variable() -> impl Parser<ExpressionNode> {
        seq!(
            identifier(),
            choice!(
                seq!(
                    token("[", spacer()),
                    expression().plus_sep(token(",", spacer()), Trailing::Disallowed),
                    token("]", spacer())
                    => |_, indices, _| Accessor::Index(indices)
                ),
                seq!(token(".", spacer()), identifier() => |_, field| Accessor::Field(field)),
                token("^", spacer()).map(|_| Accessor::Deref),
            )
            .star()
            => |name, accessors| {
                let mut current = ExpressionNode::Variable(VariableExpressionNode { name });
                for accessor in accessors {
                    current = match accessor {
                        Accessor::Deref => {
                            ExpressionNode::PointerDereference(PointerDereferenceExpressionNode {
                                pointer: Box::new(current),
                            })
                        }
                        Accessor::Field(field) => {
                            ExpressionNode::FieldAccess(FieldAccessExpressionNode {
                                record: Box::new(current),
                                field,
                            })
                        }
                        Accessor::Index(indices) => {
                            ExpressionNode::ArrayAccess(ArrayAccessExpressionNode {
                                array: Box::new(current),
                                indices,
                            })
                        }
                    };
                }
                current
            }
        )
    }

    /// An integer is a `LiteralValue::Int` and anything else a `Float`: Dart's `num`.
    pub fn unsigned_number() -> impl Parser<LiteralValue> {
        seq!(
            digit().plus(),
            seq!(char('.'), digit().plus()).opt(),
            seq!(pattern("eE"), pattern("+-").opt(), digit().plus()).opt(),
        )
        .input_with_message("unsigned number expected".to_string())
        .map(|text: String| LiteralValue::parse_number(&text))
        .trim_with(spacer(), spacer())
    }

    pub fn string_literal() -> impl Parser<String> {
        seq!(
            char('\''),
            choice_unit!(string("''"), pattern("^'")).star(),
            char('\''),
        )
        .input_with_message("string expected".to_string())
        .trim_with(spacer(), spacer())
    }

    pub fn expression() -> impl Parser<ExpressionNode> {
        seq!(
            simple_expression(),
            seq!(
                choice!(
                    token("<=", spacer()),
                    token("<>", spacer()),
                    token("<", spacer()),
                    token(">=", spacer()),
                    token(">", spacer()),
                    token("=", spacer()),
                    token("in", spacer()),
                ),
                simple_expression(),
            )
            .opt()
            => |left, right_part| match right_part {
                Some((operator, right)) => binary(operator, left, right),
                None => left,
            }
        )
    }

    /// Like Dart's, this joins the signed terms with `+` (so `a - b` is `a + (-b)`), and `or`
    /// binds tighter than either sign.
    pub fn simple_expression() -> impl Parser<ExpressionNode> {
        seq!(
            choice!(token("+", spacer()), token("-", spacer())).opt(),
            term().plus_sep(token("or", spacer()), Trailing::Disallowed),
        )
        .plus()
        .map(|list| {
            let mut list = list.into_iter();
            let (prefix, terms) = list.next().expect("plus gives at least one item");
            let first = build_term(prefix, terms);
            list.fold(first, |result, (prefix, terms)| {
                binary("+".to_string(), result, build_term(prefix, terms))
            })
        })
    }

    pub fn term() -> impl Parser<ExpressionNode> {
        factor()
            .plus_with_sep(
                choice!(
                    token("*", spacer()),
                    token("/", spacer()),
                    token("div", spacer()),
                    token("mod", spacer()),
                    token("and", spacer()),
                ),
                Trailing::Disallowed,
            )
            .map(|list| list.fold(|left, operator, right| binary(operator, left, right)))
    }

    pub fn factor() -> impl Parser<ExpressionNode> {
        choice!(
            seq!(
                token("(", spacer()),
                expression(),
                token(")", spacer())
                => |_, expression, _| expression
            ),
            seq!(
                token("not", spacer()),
                factor()
                => |_, operand| ExpressionNode::Unary(UnaryExpressionNode {
                    operator: "not".to_string(),
                    operand: Box::new(operand),
                })
            ),
            seq!(
                token("[", spacer()),
                seq!(
                    expression(),
                    seq!(token("..", spacer()), expression() => |_, e| e).opt()
                    => |start, end| SetElementNode { start, end }
                )
                .star_sep(token(",", spacer()), Trailing::Disallowed),
                token("]", spacer())
                => |_, elements, _| ExpressionNode::Set(SetExpressionNode { elements })
            ),
            seq!(
                identifier(),
                token("(", spacer()),
                expression().plus_sep(token(",", spacer()), Trailing::Disallowed),
                token(")", spacer())
                => |name, _, arguments, _| {
                    ExpressionNode::FunctionCall(FunctionCallExpressionNode { name, arguments })
                }
            ),
            variable(),
            unsigned_constant().map(ExpressionNode::from),
        )
    }

    pub fn unsigned_constant() -> impl Parser<LiteralExpressionNode> {
        choice!(
            token("nil", spacer()).map(|_| LiteralExpressionNode {
                raw: "nil".to_string(),
                value: LiteralValue::Nil,
            }),
            string_literal().map(|s: String| {
                let value = if s.len() >= 2 && s.starts_with('\'') && s.ends_with('\'') {
                    s[1..s.len() - 1].replace("''", "'")
                } else {
                    s.clone()
                };
                LiteralExpressionNode {
                    raw: s,
                    value: LiteralValue::Str(value),
                }
            }),
            unsigned_number().map(|n| LiteralExpressionNode {
                raw: n.to_string(),
                value: n
            }),
            identifier().map(|id| LiteralExpressionNode {
                raw: id.clone(),
                value: LiteralValue::Str(id),
            }),
        )
    }

    pub fn parameter_list() -> impl Parser<Vec<FormalParameterNode>> {
        seq!(
            token("(", spacer()),
            seq!(
                token("var", spacer()).opt(),
                identifier().plus_sep(token(",", spacer()), Trailing::Disallowed),
                token(":", spacer()),
                identifier()
                => |var_keyword, names, _, r#type| FormalParameterNode {
                    names,
                    r#type: Some(TypeNode::Simple(SimpleTypeNode { name: r#type })),
                    is_var: var_keyword.is_some(),
                    ..FormalParameterNode::default()
                }
            )
            .plus_sep(token(";", spacer()), Trailing::Disallowed),
            token(")", spacer())
            => |_, parameters, _| parameters
        )
        .opt_with(Vec::new())
    }

    /// Panics on a number that doesn't fit 64 bits, as Dart's `int.parse` throws.
    pub fn unsigned_integer() -> impl Parser<i64> {
        digit()
            .with_message("unsigned integer expected")
            .plus_string()
            .map(|digits: String| digits.parse::<i64>().unwrap())
            .trim_with(spacer(), spacer())
    }

    /// Dart's `constant`.
    pub fn pascal_constant() -> impl Parser<LiteralExpressionNode> {
        choice!(
            seq!(
                pattern("+-"),
                choice!(identifier().map(LiteralValue::Str), unsigned_number())
                => |sign, value| match value {
                    LiteralValue::Int(n) => LiteralExpressionNode {
                        raw: format!("{sign}{n}"),
                        value: LiteralValue::Int(if sign == '-' { -n } else { n }),
                    },
                    LiteralValue::Float(n) => LiteralExpressionNode {
                        raw: format!("{sign}{}", LiteralValue::Float(n)),
                        value: LiteralValue::Float(if sign == '-' { -n } else { n }),
                    },
                    other => LiteralExpressionNode {
                        raw: format!("{sign}{other}"),
                        value: LiteralValue::Str(format!("{sign}{other}")),
                    },
                }
            ),
            unsigned_constant(),
        )
    }

    // region custom helpers

    pub fn spacer() -> impl Parser<()> {
        choice_unit!(whitespace(), comment()).plus().unit()
    }

    pub fn comment() -> impl Parser<()> {
        seq!(
            string("(*"),
            choice_unit!(comment(), any()).star_lazy(string("*)")),
            string("*)"),
        )
        .unit()
    }

    // endregion
}
