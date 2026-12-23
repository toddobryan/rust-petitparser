//! Dart's `parser.dart`: `PrologParserDefinition`, which reads rules and terms into the nodes of
//! `evaluator.rs`, and the `rulesParser` and `termParser` that `Database::parse` and
//! `Term::parse` use.
//!
//! Dart's definition keeps a variable scope, cleared at the start of each rule and of each
//! `termParser` parse, so that the variables of one name share one object. Here the parser makes a
//! new variable for each occurrence, and once a rule is read (`scoped`) or a query (`parse_term`),
//! those of one name but `_` take the first one's id.

use std::collections::HashMap;
use std::fmt::Debug;

use rust_petitparser::prelude::*;

use super::evaluator::{Node, Rule, Term, Variable};

thread_local! {
    /// The definition behind Dart's `rulesParser`.
    static RULES_DEFINITION: PrologParserDefinition = PrologParserDefinition::new();
    /// The definition behind Dart's `termParser`.
    static TERM_DEFINITION: PrologParserDefinition = PrologParserDefinition::new();
}

/// Reads Prolog rules: Dart's `rulesParser`.
pub(super) fn parse_rules(source: &str) -> Result<Vec<Rule>, Failure> {
    RULES_DEFINITION.with(|definition| definition.parse(source).map(|success| success.value))
}

/// Reads a query, its variables of one name sharing an id: Dart's `termParser`.
pub(super) fn parse_term(source: &str) -> Result<Term, Failure> {
    TERM_DEFINITION.with(|definition| {
        let term = definition.term().end().parse(source)?.value;
        Ok(term.share_variables(&mut HashMap::new()))
    })
}

/// Dart's `rule` map: the body is `true`, its one goal, or a conjunction of its goals; and the
/// variables of one name, but `_`, share an id in the whole rule.
fn scoped(head: Term, mut body: Vec<Term>) -> Rule {
    let body = match body.len() {
        0 => Term::truth(),
        1 => body.pop().expect("we checked the length"),
        _ => Term::conjunction(body),
    };
    let mut scope = HashMap::new();
    let head = head.share_variables(&mut scope);
    Rule::new(head, body.share_variables(&mut scope))
}

/// Dart's `token(parser, message)`: the text `parser` matches, with `space` trimmed on both sides.
fn token<T, S>(parser: impl Parser<T>, message: &str, space: &S) -> impl Parser<String>
where
    T: Debug + 'static,
    S: Parser<()> + Clone,
{
    parser
        .input_with_message(message.to_string())
        .trim_with(space.clone(), space.clone())
}

/// Dart's `token(string)`: `text`, with Dart's message for it and `space` trimmed on both sides.
fn token_str<S: Parser<()> + Clone>(text: &str, space: &S) -> impl Parser<String> {
    string(text)
        .with_message(format!("{text} expected"))
        .trim_with(space.clone(), space.clone())
}

#[grammar]
pub mod prolog_parser_definition {
    pub fn start() -> impl Parser<Vec<Rule>> {
        rules().end()
    }

    pub fn rules() -> impl Parser<Vec<Rule>> {
        rule().star()
    }

    pub fn rule() -> impl Parser<Rule> {
        seq!(
            term(),
            seq!(
                token_str(":-", &space()),
                term().plus_sep(token_str(",", &space()), Trailing::Disallowed)
                => |_, body| body
            )
            .opt(),
            token_str(".", &space())
            => |head, body, _| scoped(head, body.unwrap_or_default())
        )
    }

    pub fn term() -> impl Parser<Term> {
        seq!(
            atom(),
            parameters().opt()
            => |atom, params| Term::new(atom.to_string(), params.unwrap_or_default())
        )
    }

    pub fn parameter() -> impl Parser<Node> {
        seq!(
            atom(),
            parameters().opt()
            => |atom, params| match params {
                None => atom,
                Some(params) => Node::Term(Term::new(atom.to_string(), params)),
            }
        )
    }

    pub fn parameters() -> impl Parser<Vec<Node>> {
        seq!(
            token_str("(", &space()),
            parameter().plus_sep(token_str(",", &space()), Trailing::Disallowed),
            token_str(")", &space())
            => |_, params, _| params
        )
    }

    pub fn atom() -> impl Parser<Node> {
        choice!(variable().map(Node::Var), value().map(Node::Term))
    }

    pub fn variable() -> impl Parser<Variable> {
        variable_token().map(Variable::new)
    }

    pub fn value() -> impl Parser<Term> {
        value_token().map(Term::value)
    }

    pub fn space() -> impl Parser<()> {
        choice_unit!(whitespace(), comment_single(), comment_multi())
    }

    pub fn comment_single() -> impl Parser<()> {
        seq!(char('%'), pattern("^\r\n").star()).unit()
    }

    pub fn comment_multi() -> impl Parser<()> {
        seq!(string("/*"), any().star_lazy(string("*/")), string("*/")).unit()
    }

    pub fn variable_token() -> impl Parser<String> {
        token(
            seq!(pattern("A-Z_"), pattern("A-Za-z0-9_").star()),
            "Variable expected",
            &space(),
        )
    }

    pub fn value_token() -> impl Parser<String> {
        token(
            seq!(pattern("a-z"), pattern("A-Za-z0-9_").star()),
            "Value expected",
            &space(),
        )
    }
}
