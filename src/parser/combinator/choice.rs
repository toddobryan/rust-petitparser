use crate::core::context::{Context, HasContext};
use crate::core::node::{NodeKind, NodeShape, ParserNode, PtrKey};
use crate::core::parser::Parser;
use crate::core::result::Failure;
use crate::core::result::ParseResult;
use crate::reflection::transform::Rebuilder;
use std::fmt::Debug;
use std::rc::Rc;

/// Tries each choice in order, and returns the first success. `choice!` builds one from parsers of
/// different types, and wraps each in its own `Rc`.
#[derive(Debug)]
pub struct ChoiceParser<T> {
    choices: Vec<Rc<dyn Parser<T>>>,
    joiner: FailureJoiner,
}

impl<T> ChoiceParser<T> {
    /// Builds a choice from a `Vec`, such as one made at runtime. It can have any length: with no
    /// choices it always fails, consuming nothing, and with one it behaves like that parser.
    pub fn new(choices: Vec<Rc<dyn Parser<T>>>) -> Self {
        Self {
            choices,
            joiner: SELECT_FARTHEST,
        }
    }

    /// Sets how to combine the failures when every choice fails. The default, `SELECT_FARTHEST`,
    /// reports the one that got farthest into the input, or the last of those that got equally far.
    pub fn with_joiner(self, joiner: FailureJoiner) -> Self {
        Self { joiner, ..self }
    }
}

impl<T> Clone for ChoiceParser<T> {
    fn clone(&self) -> Self {
        Self {
            choices: self.choices.clone(),
            joiner: self.joiner,
        }
    }
}

impl<T: Debug + 'static> ParserNode for ChoiceParser<T> {
    fn shape(&self) -> NodeShape {
        NodeShape::Choice(
            self.choices
                .iter()
                .map(|choice| NodeShape::Child(choice.clone()))
                .collect(),
        )
    }

    fn kind(&self) -> NodeKind<'_> {
        NodeKind::Choice {
            joiner: self.joiner as PtrKey,
        }
    }

    fn children(&self) -> Vec<Rc<dyn ParserNode>> {
        self.choices
            .iter()
            .map(|choice| choice.clone() as Rc<dyn ParserNode>)
            .collect()
    }
}

impl<T: Debug + 'static> Parser<T> for ChoiceParser<T> {
    fn parse_on(&self, context: &Context) -> ParseResult<T> {
        let mut failure: Option<Failure> = None;

        for p in &self.choices {
            match p.parse_on(context) {
                Ok(s) => {
                    return Ok(s);
                }
                Err(f) => {
                    failure = Some(match failure {
                        None => f,
                        Some(prev) => (self.joiner)(prev, f),
                    });
                }
            }
        }

        match failure {
            Some(f) => Err(f),
            None => context.failure("no choices"),
        }
    }

    fn fast_parse_on(&self, context: &Context) -> Option<usize> {
        for p in &self.choices {
            if let Some(pos) = p.fast_parse_on(context) {
                return Some(pos);
            }
        }
        None
    }

    fn rebuild(self: Rc<Self>, r: &mut Rebuilder<'_>) -> Rc<dyn Parser<T>> {
        Rc::new(ChoiceParser {
            choices: self.choices.iter().map(|c| r.transformed(c)).collect(),
            joiner: self.joiner,
        })
    }
}

pub type FailureJoiner = fn(Failure, Failure) -> Failure;

pub static SELECT_FIRST: FailureJoiner = |failure1, _| failure1;
pub static SELECT_LAST: FailureJoiner = |_, failure2| failure2;
pub static SELECT_FARTHEST: FailureJoiner = |failure1, failure2| {
    if failure1.context.position() <= failure2.context.position() {
        failure2
    } else {
        failure1
    }
};
pub static SELECT_FARTHEST_JOINED: FailureJoiner = |failure1, failure2| {
    if failure1.context.position() < failure2.context.position() {
        failure2
    } else if failure2.context.position() < failure1.context.position() {
        failure1
    } else {
        Failure {
            context: failure1.context,
            message: format!("{} OR {}", failure1.message, failure2.message),
        }
    }
};
