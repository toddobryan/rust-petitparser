use std::fmt::Debug;

use rust_petitparser::prelude::*;

use crate::prolog::ast::{Node, Rule, Term, Variable};

fn token_parser<T, S, P>(p: impl Parser<T>, spacer: P) -> impl Parser<T>
where
    T: Debug + 'static,
    S: Debug + 'static,
    P: Parser<S> + Clone,
{
    p.trim_with(spacer.clone().star(), spacer.star())
}

fn token_str<S, P>(literal: &'static str, spacer: P) -> impl Parser<()>
where
    S: Debug + 'static,
    P: Parser<S> + Clone,
{
    token_parser(string(literal), spacer).constant(())
}

#[grammar]
pub mod prolog_grammar {
    pub fn start() -> impl Parser<Vec<Rule>> {
        rules().end()
    }

    pub fn rules() -> impl Parser<Vec<Rule>> {
        rule().star()
    }

    pub fn rule() -> impl Parser<Rule> {
        seq!(
            term(),
            term().plus_sep(token_str(",", space()), Trailing::Disallowed)
                .skip_left(token_str(":-", space())).opt(),
            token_str(".", space()),
            => |head, goals, _| Rule::new(head, goals.unwrap_or_default())
        )
    }

    pub fn term() -> impl Parser<Term> {
        seq!(
            atom(),
            parameters().opt(),
            => |atom, args| Term::new(atom.to_string(), args.unwrap_or_default())
        )
    }

    fn parameter() -> impl Parser<Node> {
        seq!(
            atom(),
            parameters().opt()
            => |atom, args| match args {
                None => atom,
                Some(args) => Node::Term(Term::new(atom.to_string(), args)),
            }
        )
    }

    fn parameters() -> impl Parser<Vec<Node>> {
        parameter()
            .plus_sep(token_str(",", space()), Trailing::Disallowed)
            .skip(token_str("(", space()), token_str(")", space()))
    }

    fn atom() -> impl Parser<Node> {
        choice!(variable().map(Node::Var), value().map(Node::Term),)
    }

    fn variable() -> impl Parser<Variable> {
        token_parser(
            seq!(pattern("A-Z_"), pattern("A-Za-z0-9_").star())
                .input_with_message("Variable expected".to_string()),
            space(),
        )
        .map(|name| Variable { id: 0, name })
    }

    fn value() -> impl Parser<Term> {
        token_parser(
            seq!(pattern("a-z"), pattern("A-Za-z0-9_").star())
                .input_with_message("Value expected".to_string()),
            space(),
        )
        .map(|name| Term::new(name, vec![]))
    }

    fn space() -> impl Parser<()> {
        choice!(whitespace().constant(()), comment_single(), comment_multi(),)
    }

    fn comment_single() -> impl Parser<()> {
        seq!(char('%'), pattern("^\r\n").star()).constant(())
    }

    fn comment_multi() -> impl Parser<()> {
        seq!(string("/*"), any().star_lazy(string("*/")), string("*/"),).constant(())
    }
}
