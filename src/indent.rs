//! Parsers for indentation-based grammars, a port of dart's `lib/src/indent/indent.dart`.
//!
//! Languages such as Python and YAML show block structure by leading whitespace, not by
//! delimiters. [`Indent`] keeps a stack of the indentations in force, so a grammar can match the
//! current level with [`Indent::same`] and parse a deeper block with [`Indent::during`].

use std::cell::RefCell;
use std::fmt::Debug;
use std::rc::Rc;

use crate::core::parser::Parser;
use crate::parser::character::{CharParser, pattern};
use crate::parser::combinator::choice::{ChoiceParser, SELECT_FIRST};
use crate::parser::ext::ParserExt;
use crate::parser::misc::epsilon::epsilon;
use crate::parser::misc::failure::failure;

/// What changes during a parse: the indentation in force, and the ones outside it.
#[derive(Debug, Default)]
struct State {
    stack: Vec<String>,
    current: String,
}

/// Parsers for a grammar where indentation shows structure. [`same`](Self::same) matches the
/// indentation of the current level, and [`during`](Self::during) parses a block indented
/// deeper:
///
/// ```
/// use rust_petitparser::prelude::*;
///
/// let indent = Indent::new();
/// let line = seq2(indent.same(), word().plus_string()).map2(|_, word| word);
/// let block = indent.during(line.plus_sep(newline(), Trailing::Disallowed));
/// let heading = word().plus_string().skip_right(seq2(char(':'), newline()));
/// let parser = seq2(heading, block).end();
///
/// let (name, lines) = parser.parse("list:\n  one\n  two").unwrap().value;
/// assert_eq!(name, "list");
/// assert_eq!(lines, ["one", "two"]);
/// // The second line is indented less than the first.
/// assert!(parser.parse("list:\n  one\n two").is_err());
/// ```
///
/// The parsers share state that changes as they run, so one `Indent` can't serve two parses at
/// once, and a parse that panics leaves the state as it was when it panicked. A copy made with
/// [`transform`](crate::prelude::transform) shares the state too. Make an `Indent` for each grammar
/// instead of sharing one. It isn't `Clone` for the same reason.
///
/// Based on <https://stackoverflow.com/a/56926044/82303>, as dart's is.
#[derive(Debug)]
pub struct Indent<T: Debug + 'static = char> {
    /// The parser for one step of indentation: by default a space or a tab.
    pub parser: Rc<dyn Parser<T>>,
    /// The message when an indentation is expected and missing.
    pub message: String,
    state: Rc<RefCell<State>>,
    same: Rc<dyn Parser<String>>,
    increase: Rc<dyn Parser<String>>,
    decrease: Rc<dyn Parser<()>>,
}

impl Indent<char> {
    /// An `Indent` whose steps are spaces and tabs, with the message "expected indentation".
    pub fn new() -> Self {
        Self::with_char_parser(pattern(" \t"), "expected indentation")
    }

    /// An `Indent` whose steps are characters `parser` accepts. Unlike
    /// [`with_parser`](Indent::with_parser), this reads a run of them with
    /// [`star_string`](CharParser::star_string) and [`plus_string`](CharParser::plus_string).
    pub fn with_char_parser(parser: CharParser, message: &str) -> Self {
        let star = parser.clone().star_string();
        let plus = parser.clone().with_message(message).plus_string();
        Self::build(Rc::new(parser), message, star, plus)
    }
}

impl Default for Indent<char> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Debug + 'static> Indent<T> {
    /// An `Indent` whose steps are what `parser` matches, such as `string("  ")` for two spaces.
    /// `message` is used when an indentation is expected and missing.
    pub fn with_parser(parser: impl Parser<T>, message: &str) -> Self {
        let parser: Rc<dyn Parser<T>> = Rc::new(parser);
        let star = parser
            .clone()
            .star()
            .input_with_message(message.to_string());
        let plus = parser
            .clone()
            .plus()
            .input_with_message(message.to_string());
        Self::build(parser, message, star, plus)
    }

    /// Builds the parsers from `star` and `plus`, which read zero or more and one or more steps.
    fn build(
        parser: Rc<dyn Parser<T>>,
        message: &str,
        star: impl Parser<String>,
        plus: impl Parser<String>,
    ) -> Self {
        let state = Rc::new(RefCell::new(State::default()));

        let shared = state.clone();
        let same = star.only_if(move |value: &String| *value == shared.borrow().current);

        // Reads a deeper indentation and makes it current, without consuming it.
        let shared = state.clone();
        let increase = plus
            .only_if(move |value: &String| {
                let mut state = shared.borrow_mut();
                let deeper = value.starts_with(&state.current) && value.len() > state.current.len();
                if deeper {
                    let previous = std::mem::replace(&mut state.current, value.clone());
                    state.stack.push(previous);
                }
                deeper
            })
            .and();

        // Restores the indentation outside the current one.
        let shared = state.clone();
        let decrease = epsilon().only_if(move |_: &()| {
            let mut state = shared.borrow_mut();
            match state.stack.pop() {
                Some(previous) => {
                    state.current = previous;
                    true
                }
                None => false,
            }
        });

        Self {
            parser,
            message: message.to_string(),
            state,
            same: Rc::new(same),
            increase: Rc::new(increase),
            decrease: Rc::new(decrease),
        }
    }

    /// The parser that reads an indentation and succeeds if it's the current one. Its value is the
    /// indentation. Every call returns the same parser.
    pub fn same(&self) -> Rc<dyn Parser<String>> {
        self.same.clone()
    }

    /// Runs `parser` one level deeper.
    ///
    /// First it checks, without consuming anything, that the indentation ahead is deeper than the
    /// current one, and makes it current. When `parser` is done, the indentation before it is
    /// current again. That happens when `parser` fails too, so its failure is returned as it was,
    /// and a choice can try another alternative from the same state.
    ///
    /// ```
    /// use rust_petitparser::prelude::*;
    ///
    /// let indent = Indent::new();
    /// let block = indent.during(seq2(indent.same(), char('a')));
    /// assert_eq!(block.parse("  a").unwrap().value, ("  ".to_string(), 'a'));
    /// assert_eq!(indent.current(), "");
    /// ```
    pub fn during<R: Debug + 'static, P: Parser<R>>(
        &self,
        parser: P,
    ) -> impl Parser<R> + use<T, R, P> {
        // When `parser` fails, restore the indentation, then fail; `SELECT_FIRST` reports
        // `parser`'s failure, not this one's.
        let restore = failure()
            .skip_left(self.decrease.clone())
            .map(|()| -> R { unreachable!("failure() never succeeds") });
        let alternatives: Vec<Rc<dyn Parser<R>>> = vec![Rc::new(parser), Rc::new(restore)];
        ChoiceParser::new(alternatives)
            .with_joiner(SELECT_FIRST)
            .skip(self.increase.clone(), self.decrease.clone())
    }

    /// The current indentation. Between parses it's `""`, unless a parse panicked.
    pub fn current(&self) -> String {
        self.state.borrow().current.clone()
    }

    /// The indentations outside the current one, outermost first. Between parses it's empty,
    /// unless a parse panicked.
    pub fn stack(&self) -> Vec<String> {
        self.state.borrow().stack.clone()
    }
}
