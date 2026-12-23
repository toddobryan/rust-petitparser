//! Dart's `parser.dart`: a grammar that builds Lisp values directly.

use std::fmt::Debug;
use std::rc::Rc;

use rust_petitparser::prelude::*;

use super::value::{Number, Value};

/// Dart's `bracket(brackets, parser)`, which it calls with `ref2`. A rule can't take arguments,
/// so the grammar has one rule per kind of bracket that calls this.
fn bracket<S, P>(open: char, close: char, cells: impl Parser<Value>, space: P) -> impl Parser<Value>
where
    S: Debug + 'static,
    P: Parser<S> + Clone,
{
    cells
        .trim_with(space.clone(), space)
        .skip(char(open), char(close))
}

/// `(name list)`, for the reader shorthands `` ` ``, `,` and `@`.
fn wrap(name: &str, list: Value) -> Value {
    Value::list([Value::name(name), list])
}

#[grammar]
pub mod lisp_grammar {
    pub fn start() -> impl Parser<Vec<Value>> {
        atom().star().end()
    }

    pub fn atom() -> impl Parser<Value> {
        atom_choice().trim_with(space(), space())
    }

    fn atom_choice() -> impl Parser<Value> {
        choice!(
            parens(),
            brackets(),
            braces(),
            number(),
            string_value(),
            symbol(),
            quote(),
            quasiquote(),
            unquote(),
            splice(),
        )
    }

    fn list() -> impl Parser<Value> {
        choice!(parens(), brackets(), braces())
    }

    fn parens() -> impl Parser<Value> {
        bracket('(', ')', cells(), space())
    }

    fn brackets() -> impl Parser<Value> {
        bracket('[', ']', cells(), space())
    }

    fn braces() -> impl Parser<Value> {
        bracket('{', '}', cells(), space())
    }

    fn cells() -> impl Parser<Value> {
        choice!(cell(), empty())
    }

    fn cell() -> impl Parser<Value> {
        seq!(atom(), cells() => Value::cons)
    }

    fn empty() -> impl Parser<Value> {
        epsilon_with(Value::Null)
    }

    fn number() -> impl Parser<Value> {
        number_token()
            .input_with_message("Number expected".to_string())
            .map(|text| Value::Number(Number::parse(&text)))
    }

    fn number_token() -> impl Parser<()> {
        seq!(
            one_of("-+").opt(),
            choice_unit!(char('0'), digit().plus()),
            seq!(char('.'), digit().plus()).opt(),
            seq!(one_of("eE"), one_of("-+").opt(), digit().plus()).opt(),
        )
        .unit()
    }

    /// Dart's `string`, renamed: a rule named `string` would hide the prelude's `string()`.
    fn string_value() -> impl Parser<Value> {
        character()
            .star()
            .skip(char('"'), char('"'))
            .map(|chars| Value::String(chars.into_iter().collect::<String>().into()))
    }

    fn character() -> impl Parser<char> {
        choice!(character_escape(), character_raw())
    }

    fn character_escape() -> impl Parser<char> {
        seq!(char('\\'), any() => |_, c| c)
    }

    fn character_raw() -> impl Parser<char> {
        pattern("^\"")
    }

    fn symbol() -> impl Parser<Value> {
        symbol_token()
            .input_with_message("Symbol expected".to_string())
            .map(|text| Value::name(&text))
    }

    fn symbol_token() -> impl Parser<()> {
        seq!(
            pattern(r"a-zA-Z!#$%&*/:<=>?@\_|~+-"),
            pattern(r"a-zA-Z0-9!#$%&*/:<=>?@\_|~+-").star_string(),
        )
        .unit()
    }

    fn quote() -> impl Parser<Value> {
        seq!(char('\''), atom() => |_, atom| Value::Quote(Rc::new(atom)))
    }

    fn quasiquote() -> impl Parser<Value> {
        seq!(char('`'), list() => |_, list| wrap("quasiquote", list))
    }

    fn unquote() -> impl Parser<Value> {
        seq!(char(','), list() => |_, list| wrap("unquote", list))
    }

    fn splice() -> impl Parser<Value> {
        seq!(char('@'), list() => |_, list| wrap("unquote-splicing", list))
    }

    fn space() -> impl Parser<()> {
        choice_unit!(whitespace(), comment())
    }

    fn comment() -> impl Parser<()> {
        seq!(char(';'), pattern("^\r\n").star_string()).unit()
    }
}
